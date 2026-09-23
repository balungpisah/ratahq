#!/usr/bin/env python3
"""Hot, immutable, repository-scoped CI tool cache for the shared CI host.

Layout (every path component root-owned, never a symlink, never group/world
writable):

    <root>/                                   0755
      <repo>/                                 0750
        entries/<name>/<version>/             0755   one immutable snapshot
          manifest.json                       0644
          payload/...                         0755 / 0644 / 0755(exec)
        .staging/                             0700   in-progress imports
        .trash/                               0700   atomic replace scratch
        .lock                                 0600   writer lock

A snapshot is written into `.staging` and promoted with one rename, so a
reader either sees a complete entry or none. Runners never write here: root
seeds a fresh runner from a verified snapshot, and a runner-produced tree is
only imported (scrubbed, validated as an unprivileged user, digested) by an
operator after the job.

Every command fails closed. Refusals print `TOOL_CACHE_REFUSED: <reason>`
and exit 1.

RataHQ owns this copy (forked 2026-09-24 from the shared-host original at
sha256 aa703af0...c77486, unchanged except that it manages only the
`ratahq` namespace) and installs it as /usr/local/sbin/ratahq-ci-tool-cache,
so RataHQ CI depends on no other repository.
"""

from __future__ import annotations

import argparse
import datetime as _dt
import fcntl
import fnmatch
import hashlib
import json
import os
import pwd
import re
import shlex
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

TOOL_VERSION = "1"
MANIFEST_SCHEMA = 1
DEFAULT_ROOT = "/var/cache/sabrang-ci"
ALLOWED_REPOSITORIES = ("ratahq",)
NAME_PATTERN = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$")
SHA256_PATTERN = re.compile(r"^[0-9a-f]{64}$")
ENV_VAR_PATTERN = re.compile(r"^[A-Z][A-Z0-9_]{0,63}$")
KINDS = ("file", "tree")
MAX_TEXT_SCAN_BYTES = 4 * 1024 * 1024

# Path names that must never enter a cache: credentials, keys, checkouts,
# runner registration state, dependency credentials.
FORBIDDEN_NAMES = (
    ".runner",
    ".credentials",
    ".credentials_rsaparams",
    ".netrc",
    ".npmrc",
    ".pypirc",
    ".git",
    ".ssh",
    ".gnupg",
    ".docker",
    "hex.config",
    ".env",
    "credentials",
    "credentials.json",
    "known_hosts",
    "authorized_keys",
    "token",
    ".token",
    "token.txt",
    "runner_token",
    "github_token",
)
# .pem is not listed: public CA bundles (certifi cacert.pem) are legitimate
# tool content; private keys inside any text file are caught by SECRET_CONTENT.
FORBIDDEN_SUFFIXES = (".key", ".p12", ".pfx", ".gpg", ".kdbx", ".ppk")
FORBIDDEN_PREFIXES = ("id_rsa", "id_ed25519", "id_ecdsa", "id_dsa")
SECRET_CONTENT = (
    re.compile(rb"gh[pousr]_[A-Za-z0-9]{20,}"),
    re.compile(rb"github_pat_[A-Za-z0-9_]{20,}"),
    re.compile(rb"AKIA[0-9A-Z]{16}"),
    re.compile(rb"xox[baprs]-[A-Za-z0-9-]{10,}"),
)
# A PEM private-key file starts with its header. Crypto libraries, PEM
# parsers and documentation legitimately mention the header mid-file, so the
# header is only a refusal when it opens the file.
PEM_PRIVATE_KEY_HEADER = re.compile(rb"\A\s*-----BEGIN [A-Z ]*PRIVATE KEY-----")


class Refused(Exception):
    """A fail-closed refusal with an operator-readable reason."""


# --------------------------------------------------------------------------
# helpers


def utc_now() -> str:
    return _dt.datetime.now(_dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def expected_uid(args: argparse.Namespace) -> int:
    if getattr(args, "expect_uid", None) is not None:
        return int(args.expect_uid)
    env = os.environ.get("SABRANG_CI_CACHE_EXPECT_UID")
    return int(env) if env else 0


def check_repo(repo: str) -> str:
    if repo not in ALLOWED_REPOSITORIES:
        raise Refused(f"repository {repo!r} is not in the allowlist {ALLOWED_REPOSITORIES}")
    return repo


def check_token(value: str, label: str) -> str:
    if not NAME_PATTERN.match(value) or value in (".", ".."):
        raise Refused(f"{label} {value!r} contains unsupported characters")
    return value


def check_sha256(value: str, label: str) -> str:
    if not SHA256_PATTERN.match(value):
        raise Refused(f"{label} must be a lowercase 64-character SHA-256 digest")
    return value


def file_sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def is_forbidden_name(name: str) -> bool:
    lowered = name.lower()
    if lowered in FORBIDDEN_NAMES:
        return True
    if any(lowered.endswith(suffix) for suffix in FORBIDDEN_SUFFIXES):
        return True
    return any(lowered.startswith(prefix) for prefix in FORBIDDEN_PREFIXES)


def scan_secret_content(path: Path, size: int) -> None:
    if size > MAX_TEXT_SCAN_BYTES:
        return
    data = path.read_bytes()
    if b"\0" in data[:8192]:
        return  # binary; digests still bind it, names are still screened
    if PEM_PRIVATE_KEY_HEADER.search(data):
        raise Refused(f"PEM private key file {path}")
    for pattern in SECRET_CONTENT:
        if pattern.search(data):
            raise Refused(f"secret-looking content in {path}")


def require_boundary(path: Path, uid: int, *, is_dir: bool, allow_group_read: bool = True) -> os.stat_result:
    """One trust-boundary path component: real, root-owned, not writable by others."""
    try:
        info = os.lstat(path)
    except FileNotFoundError:
        raise Refused(f"missing path {path}")
    if stat.S_ISLNK(info.st_mode):
        raise Refused(f"symlink at trust boundary {path}")
    if is_dir and not stat.S_ISDIR(info.st_mode):
        raise Refused(f"expected directory at {path}")
    if not is_dir and not stat.S_ISREG(info.st_mode):
        raise Refused(f"expected regular file at {path}")
    if info.st_uid != uid:
        raise Refused(f"wrong owner uid {info.st_uid} (expected {uid}) at {path}")
    if info.st_mode & 0o022:
        raise Refused(f"group/world writable mode {oct(info.st_mode & 0o777)} at {path}")
    if info.st_mode & (stat.S_ISUID | stat.S_ISGID):
        raise Refused(f"setuid/setgid bit at {path}")
    return info


class Layout:
    def __init__(self, root: Path, repo: str, uid: int):
        self.root = root
        self.repo = repo
        self.uid = uid
        self.repo_dir = root / repo
        self.entries = self.repo_dir / "entries"
        self.staging = self.repo_dir / ".staging"
        self.trash = self.repo_dir / ".trash"
        self.lock_path = self.repo_dir / ".lock"

    def entry_dir(self, name: str, version: str) -> Path:
        return self.entries / check_token(name, "name") / check_token(version, "version")

    def require_root_chain(self) -> None:
        # Refuse relative or oddly resolved roots; the resolved root must equal
        # the configured root component-by-component (no symlink anywhere).
        if not self.root.is_absolute():
            raise Refused("cache root must be absolute")
        for parent in reversed(self.root.parents):
            if parent == Path("/"):
                continue
            info = os.lstat(parent)
            if stat.S_ISLNK(info.st_mode):
                raise Refused(f"symlink at trust boundary {parent}")
        require_boundary(self.root, self.uid, is_dir=True)
        require_boundary(self.repo_dir, self.uid, is_dir=True)
        require_boundary(self.entries, self.uid, is_dir=True)

    def require_entry_chain(self, name: str, version: str) -> Path:
        self.require_root_chain()
        entry = self.entry_dir(name, version)
        require_boundary(entry.parent, self.uid, is_dir=True)
        require_boundary(entry, self.uid, is_dir=True)
        resolved = entry.resolve(strict=True)
        if resolved != entry:
            raise Refused(f"entry {entry} resolves outside its declared path: {resolved}")
        if self.repo_dir not in resolved.parents:
            raise Refused(f"cross-repository path {resolved}")
        return entry


def writer_lock(layout: Layout):
    handle = open(layout.lock_path, "a+")
    os.chmod(layout.lock_path, 0o600)
    fcntl.flock(handle.fileno(), fcntl.LOCK_EX)
    return handle


# --------------------------------------------------------------------------
# payload digesting and screening


def walk_payload(payload: Path, uid: int, *, screen: bool) -> tuple[str, int, int]:
    """Return (tree_sha256, entry_count, size_bytes) for a payload directory.

    Refuses symlinks that escape the payload, special files, wrong owners,
    writable-by-others modes, setuid/setgid, forbidden names and, when
    `screen` is set, secret-looking text content.
    """
    require_boundary(payload, uid, is_dir=True)
    digest = hashlib.sha256()
    count = 0
    size = 0
    payload_resolved = payload.resolve(strict=True)
    for current, dirnames, filenames in os.walk(payload, followlinks=False):
        current_path = Path(current)
        dirnames.sort()
        filenames.sort()
        for dirname in list(dirnames):
            child = current_path / dirname
            info = os.lstat(child)
            if stat.S_ISLNK(info.st_mode):
                dirnames.remove(dirname)
                filenames.append(dirname)
                continue
            if is_forbidden_name(dirname):
                raise Refused(f"forbidden path name {child}")
            require_boundary(child, uid, is_dir=True)
            rel = child.relative_to(payload).as_posix()
            digest.update(f"dir {rel} {info.st_mode & 0o777:o}\n".encode())
            count += 1
        filenames.sort()
        for filename in filenames:
            child = current_path / filename
            info = os.lstat(child)
            rel = child.relative_to(payload).as_posix()
            if is_forbidden_name(filename):
                raise Refused(f"forbidden path name {child}")
            if info.st_uid != uid:
                raise Refused(f"wrong owner uid {info.st_uid} (expected {uid}) at {child}")
            if stat.S_ISLNK(info.st_mode):
                target = os.readlink(child)
                if os.path.isabs(target):
                    raise Refused(f"absolute symlink {child} -> {target}")
                resolved = (child.parent / target).resolve()
                if payload_resolved != resolved and payload_resolved not in resolved.parents:
                    raise Refused(f"symlink escapes payload {child} -> {target}")
                digest.update(f"link {rel} {target}\n".encode())
                count += 1
                continue
            if not stat.S_ISREG(info.st_mode):
                raise Refused(f"special file {child}")
            if info.st_mode & 0o022:
                raise Refused(f"group/world writable mode at {child}")
            if info.st_mode & (stat.S_ISUID | stat.S_ISGID):
                raise Refused(f"setuid/setgid bit at {child}")
            if screen:
                scan_secret_content(child, info.st_size)
            digest.update(f"file {rel} {info.st_mode & 0o777:o} {file_sha256(child)}\n".encode())
            count += 1
            size += info.st_size
    return digest.hexdigest(), count, size


def normalize_tree(payload: Path, uid: int) -> None:
    """Root-own the staged tree, strip dangerous bits, refuse special files."""
    gid = pwd.getpwuid(uid).pw_gid
    for current, dirnames, filenames in os.walk(payload, followlinks=False):
        for name in dirnames + filenames:
            child = Path(current) / name
            info = os.lstat(child)
            os.lchown(child, uid, gid)
            if stat.S_ISLNK(info.st_mode):
                continue
            if stat.S_ISDIR(info.st_mode):
                os.chmod(child, 0o755)
            elif stat.S_ISREG(info.st_mode):
                os.chmod(child, 0o755 if info.st_mode & 0o111 else 0o644)
            else:
                raise Refused(f"special file {child}")
    os.lchown(payload, uid, gid)
    os.chmod(payload, 0o755)


def copy_tree_staged(source: Path, dest: Path, excludes: list[str] | None = None) -> int:
    """Copy without following symlinks; symlinks are recreated verbatim.

    `excludes` are fnmatch patterns against the source-relative POSIX path;
    matching files or directories (and everything below them) are skipped and
    the count of skipped top-level matches is returned.
    """
    patterns = list(excludes or [])
    skipped = 0

    def ignore(directory: str, names: list[str]) -> set[str]:
        nonlocal skipped
        rel_dir = Path(directory).relative_to(source).as_posix()
        drop = set()
        for name in names:
            rel = name if rel_dir == "." else f"{rel_dir}/{name}"
            if any(fnmatch.fnmatchcase(rel, pattern) for pattern in patterns):
                drop.add(name)
        skipped += len(drop)
        return drop

    shutil.copytree(source, dest, symlinks=True, ignore=ignore, ignore_dangling_symlinks=False)
    return skipped


# --------------------------------------------------------------------------
# validation


def run_validations(commands: list[list[str]], cwd: Path, run_as: str | None) -> list[dict]:
    results = []
    for argv in commands:
        wrapped = list(argv)
        if os.geteuid() == 0:
            if run_as is None:
                raise Refused("validations must not run as root; pass --validate-as USER")
            runuser = shutil.which("runuser", path="/usr/sbin:/sbin:/usr/bin:/bin")
            if runuser is None:
                raise Refused("runuser is required to run validations unprivileged")
            wrapped = [runuser, "-u", run_as, "--"] + wrapped
        env = {"PATH": "/usr/bin:/bin", "HOME": str(cwd), "LANG": "C.UTF-8"}
        completed = subprocess.run(
            wrapped, cwd=cwd, env=env, capture_output=True, text=True, timeout=600, check=False
        )
        head = (completed.stdout or completed.stderr).strip().splitlines()[:5]
        record = {
            "command": argv,
            "run_as": run_as if os.geteuid() == 0 else pwd.getpwuid(os.geteuid()).pw_name,
            "exit_code": completed.returncode,
            "stdout_sha256": hashlib.sha256(completed.stdout.encode()).hexdigest(),
            "output_head": "\n".join(head)[:1024],
        }
        results.append(record)
        if completed.returncode != 0:
            raise Refused(f"validation failed ({completed.returncode}): {' '.join(argv)}\n{record['output_head']}")
    return results


# --------------------------------------------------------------------------
# manifest


def load_manifest(entry: Path, uid: int) -> dict:
    manifest_path = entry / "manifest.json"
    require_boundary(manifest_path, uid, is_dir=False)
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except ValueError as error:
        raise Refused(f"manifest is not valid JSON at {manifest_path}: {error}")
    return manifest


def check_manifest_shape(manifest: dict, repo: str, name: str, version: str) -> None:
    for key in ("schema", "owner_repository", "name", "version", "kind", "source", "payload", "created_at", "producer", "validation"):
        if key not in manifest:
            raise Refused(f"manifest missing field {key!r}")
    if manifest["schema"] != MANIFEST_SCHEMA:
        raise Refused(f"manifest schema {manifest['schema']!r} != {MANIFEST_SCHEMA}")
    if manifest["owner_repository"] != repo:
        raise Refused(f"manifest owner {manifest['owner_repository']!r} != {repo!r} (cross-repository entry)")
    if manifest["name"] != name or manifest["version"] != version:
        raise Refused("manifest name/version do not match the entry path")
    if manifest["kind"] not in KINDS:
        raise Refused(f"manifest kind {manifest['kind']!r} unsupported")
    payload = manifest["payload"]
    if manifest["kind"] == "file":
        check_sha256(str(payload.get("sha256", "")), "manifest payload.sha256")
    else:
        check_sha256(str(payload.get("tree_sha256", "")), "manifest payload.tree_sha256")
    if not isinstance(payload.get("size_bytes"), int):
        raise Refused("manifest payload.size_bytes must be an integer")


def verify_entry(layout: Layout, name: str, version: str, *, expect_sha256: str | None = None, expect_source: str | None = None, screen: bool = True) -> tuple[dict, Path]:
    entry = layout.require_entry_chain(name, version)
    manifest = load_manifest(entry, layout.uid)
    check_manifest_shape(manifest, layout.repo, name, version)
    payload_rel = manifest["payload"]["path"]
    if not isinstance(payload_rel, str) or payload_rel.startswith("/") or ".." in Path(payload_rel).parts or not payload_rel.startswith("payload"):
        raise Refused(f"manifest payload.path {payload_rel!r} is not inside the entry")
    payload = entry / payload_rel
    if manifest["kind"] == "file":
        require_boundary(entry / "payload", layout.uid, is_dir=True)
        info = require_boundary(payload, layout.uid, is_dir=False)
        observed = file_sha256(payload)
        if observed != manifest["payload"]["sha256"]:
            raise Refused(f"digest mismatch: manifest {manifest['payload']['sha256']} observed {observed}")
        if info.st_size != manifest["payload"]["size_bytes"]:
            raise Refused("size mismatch against manifest")
        if is_forbidden_name(payload.name):
            raise Refused(f"forbidden payload name {payload.name}")
        digest = observed
    else:
        digest, count, size = walk_payload(payload, layout.uid, screen=screen)
        if digest != manifest["payload"]["tree_sha256"]:
            raise Refused(f"tree digest mismatch: manifest {manifest['payload']['tree_sha256']} observed {digest}")
        if count != manifest["payload"]["entry_count"] or size != manifest["payload"]["size_bytes"]:
            raise Refused("tree entry count or size mismatch against manifest")
    if expect_sha256 is not None and digest != expect_sha256:
        raise Refused(f"digest {digest} does not match the expected pin {expect_sha256}")
    if expect_source is not None and manifest["source"].get("url") != expect_source:
        raise Refused(f"source {manifest['source'].get('url')!r} does not match expected {expect_source!r}")
    return manifest, payload


# --------------------------------------------------------------------------
# commands


def make_dir(path: Path, uid: int, mode: int) -> None:
    if path.exists() or path.is_symlink():
        require_boundary(path, uid, is_dir=True)
        os.chmod(path, mode)
        return
    os.mkdir(path, mode)
    os.chmod(path, mode)
    if os.geteuid() == 0:
        os.chown(path, uid, pwd.getpwuid(uid).pw_gid)


def cmd_init(args: argparse.Namespace) -> int:
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    make_dir(layout.root, layout.uid, 0o755)
    make_dir(layout.repo_dir, layout.uid, 0o750)
    make_dir(layout.entries, layout.uid, 0o755)
    make_dir(layout.staging, layout.uid, 0o700)
    make_dir(layout.trash, layout.uid, 0o700)
    layout.require_root_chain()
    print(f"TOOL_CACHE_INIT_OK root={layout.root} repo={layout.repo} entries={layout.entries}")
    return 0


def parse_validations(raw: list[str] | None) -> list[list[str]]:
    return [shlex.split(item) for item in (raw or [])]


def cmd_import(args: argparse.Namespace) -> int:
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    layout.require_root_chain()
    require_boundary(layout.staging, layout.uid, is_dir=True)
    name = check_token(args.name, "name")
    version = check_token(args.version, "version")
    if args.kind not in KINDS:
        raise Refused(f"kind must be one of {KINDS}")
    source_path = Path(args.source_path)
    if source_path.is_symlink():
        raise Refused(f"source path is a symlink: {source_path}")
    if args.kind == "file" and not source_path.is_file():
        raise Refused(f"source file is absent: {source_path}")
    if args.kind == "tree" and not source_path.is_dir():
        raise Refused(f"source directory is absent: {source_path}")
    if args.kind == "file":
        expected = check_sha256(args.sha256 or "", "--sha256")
    elif args.sha256:
        raise Refused("--sha256 applies to kind=file only; tree digests are computed")
    validations = parse_validations(args.validate)
    if not validations:
        raise Refused("at least one --validate command is required")
    if is_forbidden_name(source_path.name):
        raise Refused(f"forbidden source name {source_path.name}")

    target = layout.entry_dir(name, version)
    with writer_lock(layout):
        if target.exists() and not args.replace:
            raise Refused(f"entry already exists (immutable): {target}; use --replace for an atomic swap")
        stage = Path(tempfile.mkdtemp(prefix=f"{name}-{version}.", dir=layout.staging))
        try:
            os.chmod(stage, 0o755)
            payload_dir = stage / "payload"
            if args.kind == "file":
                os.mkdir(payload_dir, 0o755)
                dest = payload_dir / source_path.name
                shutil.copyfile(source_path, dest)
                os.chmod(dest, 0o755 if (args.executable or os.access(source_path, os.X_OK)) else 0o644)
                if os.geteuid() == 0:
                    gid = pwd.getpwuid(layout.uid).pw_gid
                    os.chown(payload_dir, layout.uid, gid)
                    os.chown(dest, layout.uid, gid)
                observed = file_sha256(dest)
                if observed != expected:
                    raise Refused(f"digest mismatch: expected {expected} observed {observed}")
                scan_secret_content(dest, dest.stat().st_size)
                payload_record = {
                    "path": f"payload/{source_path.name}",
                    "sha256": observed,
                    "size_bytes": dest.stat().st_size,
                }
            else:
                excluded = copy_tree_staged(source_path, payload_dir, args.exclude)
                normalize_tree(payload_dir, layout.uid if os.geteuid() == 0 else os.geteuid())
                digest, count, size = walk_payload(payload_dir, layout.uid, screen=True)
                for relative in args.expect_file or []:
                    candidate = payload_dir / relative
                    if ".." in Path(relative).parts or relative.startswith("/") or not candidate.is_file():
                        raise Refused(f"expected payload file is absent: {relative}")
                payload_record = {
                    "path": "payload",
                    "tree_sha256": digest,
                    "entry_count": count,
                    "size_bytes": size,
                    "excluded_patterns": list(args.exclude or []),
                    "excluded_matches": excluded,
                }
            # Validations run as an unprivileged user that must be able to
            # traverse (not list) the private staging chain: tools such as the
            # elixir launcher resolve their own absolute path.
            os.chmod(layout.repo_dir, 0o751)
            os.chmod(layout.staging, 0o711)
            try:
                results = run_validations(validations, payload_dir, args.validate_as)
            finally:
                os.chmod(layout.staging, 0o700)
                os.chmod(layout.repo_dir, 0o750)
            manifest = {
                "schema": MANIFEST_SCHEMA,
                "tool_version": TOOL_VERSION,
                "owner_repository": layout.repo,
                "name": name,
                "version": version,
                "kind": args.kind,
                "source": {
                    "kind": args.source_kind,
                    "url": args.source,
                    "imported_from": str(source_path),
                },
                "payload": payload_record,
                "created_at": utc_now(),
                "producer": {
                    "repository_revision": args.producer_revision,
                    "run": args.producer_run,
                    "host": socket.gethostname(),
                    "operator_uid": os.geteuid(),
                },
                "validation": results,
                "retention": {"max_age_days": args.max_age_days},
                "notes": args.notes or "",
            }
            manifest_path = stage / "manifest.json"
            manifest_path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8")
            os.chmod(manifest_path, 0o644)
            if os.geteuid() == 0:
                gid = pwd.getpwuid(layout.uid).pw_gid
                os.chown(manifest_path, layout.uid, gid)
                os.chown(stage, layout.uid, gid)
            os.chmod(stage, 0o755)
            make_dir(target.parent, layout.uid, 0o755)
            # fsync payload metadata before the promoting rename
            fd = os.open(stage, os.O_RDONLY)
            try:
                os.fsync(fd)
            finally:
                os.close(fd)
            if target.exists():
                trash = layout.trash / f"{name}-{version}.{os.getpid()}"
                os.rename(target, trash)
                os.rename(stage, target)
                shutil.rmtree(trash)
            else:
                os.rename(stage, target)
            stage = None
        finally:
            if stage is not None and stage.exists():
                shutil.rmtree(stage, ignore_errors=True)
    manifest_out, _ = verify_entry(layout, name, version)
    digest_out = manifest_out["payload"].get("sha256") or manifest_out["payload"]["tree_sha256"]
    print(f"TOOL_CACHE_IMPORT_OK repo={layout.repo} name={name} version={version} kind={args.kind} digest={digest_out} size_bytes={manifest_out['payload']['size_bytes']} path={target}")
    return 0


def cmd_verify(args: argparse.Namespace) -> int:
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    manifest, payload = verify_entry(
        layout, args.name, args.version,
        expect_sha256=check_sha256(args.expect_sha256, "--expect-sha256") if args.expect_sha256 else None,
        expect_source=args.expect_source,
    )
    digest = manifest["payload"].get("sha256") or manifest["payload"]["tree_sha256"]
    print(f"TOOL_CACHE_VERIFY_OK repo={layout.repo} name={args.name} version={args.version} kind={manifest['kind']} digest={digest} path={payload}")
    return 0


def cmd_path(args: argparse.Namespace) -> int:
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    _, payload = verify_entry(layout, args.name, args.version, screen=not args.no_screen)
    print(payload)
    return 0


def cmd_manifest(args: argparse.Namespace) -> int:
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    manifest, _ = verify_entry(layout, args.name, args.version)
    print(json.dumps(manifest, indent=2, sort_keys=True))
    return 0


def load_pins(path: Path) -> list[dict]:
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise Refused(f"pins file unreadable: {error}")
    if data.get("schema") != 1 or not isinstance(data.get("entries"), list):
        raise Refused("pins file must have schema 1 and an entries list")
    for entry in data["entries"]:
        for key in ("name", "version", "kind", "export_as"):
            if key not in entry:
                raise Refused(f"pin missing {key!r}: {entry}")
        check_token(entry["name"], "pin name")
        check_token(entry["version"], "pin version")
        if entry["kind"] not in KINDS:
            raise Refused(f"pin kind unsupported: {entry['kind']}")
        if not ENV_VAR_PATTERN.match(entry["export_as"]):
            raise Refused(f"pin export_as is not a safe variable name: {entry['export_as']}")
        if entry["kind"] == "file":
            check_sha256(entry.get("sha256", ""), f"pin {entry['name']} sha256")
    return data["entries"]


def cmd_resolve(args: argparse.Namespace) -> int:
    """Print shell exports for every pinned entry that is present and valid.

    Absent entries are cold (reported, not exported) unless --strict. Any
    present-but-invalid entry is a refusal: the cache never falls open.
    """
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    pins = load_pins(Path(args.pins))
    if not layout.repo_dir.exists():
        if args.strict:
            raise Refused(f"hot cache namespace absent: {layout.repo_dir}")
        print(f"# TOOL_CACHE_COLD repo={layout.repo} reason=namespace-absent")
        return 0
    layout.require_root_chain()
    hits = 0
    for pin in pins:
        entry = layout.entry_dir(pin["name"], pin["version"])
        if not entry.exists() and not entry.is_symlink():
            if args.strict:
                raise Refused(f"pinned entry absent: {pin['name']} {pin['version']}")
            print(f"# TOOL_CACHE_MISS name={pin['name']} version={pin['version']}")
            continue
        manifest, payload = verify_entry(
            layout, pin["name"], pin["version"],
            expect_sha256=pin.get("sha256"), expect_source=pin.get("source"),
            screen=not args.no_screen,
        )
        if manifest["kind"] != pin["kind"]:
            raise Refused(f"pin kind {pin['kind']} != entry kind {manifest['kind']} for {pin['name']}")
        digest = manifest["payload"].get("sha256") or manifest["payload"]["tree_sha256"]
        print(f"# TOOL_CACHE_HIT name={pin['name']} version={pin['version']} digest={digest}")
        print(f"export {pin['export_as']}={shlex.quote(str(payload))}")
        hits += 1
    print(f"# TOOL_CACHE_RESOLVED repo={layout.repo} hits={hits} pins={len(pins)}")
    return 0


def cmd_seed(args: argparse.Namespace) -> int:
    """Copy a verified snapshot to a destination owned by an unprivileged user."""
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    manifest, payload = verify_entry(layout, args.name, args.version, screen=not args.no_screen)
    dest = Path(args.dest)
    if dest.is_symlink():
        raise Refused(f"destination is a symlink: {dest}")
    owner = pwd.getpwnam(args.owner) if args.owner else None
    if manifest["kind"] == "file":
        if dest.exists() and dest.is_dir():
            dest = dest / payload.name
        if dest.exists():
            raise Refused(f"destination already exists: {dest}")
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(payload, dest)
        os.chmod(dest, payload.stat().st_mode & 0o777)
        if owner is not None:
            os.chown(dest, owner.pw_uid, owner.pw_gid)
    else:
        if dest.exists():
            raise Refused(f"destination already exists: {dest}")
        copy_tree_staged(payload, dest)
        if owner is not None:
            for current, dirnames, filenames in os.walk(dest, followlinks=False):
                for name in dirnames + filenames:
                    os.lchown(Path(current) / name, owner.pw_uid, owner.pw_gid)
            os.lchown(dest, owner.pw_uid, owner.pw_gid)
    print(f"TOOL_CACHE_SEED_OK repo={layout.repo} name={args.name} version={args.version} dest={dest}")
    return 0


def iter_entries(layout: Layout):
    if not layout.entries.exists():
        return
    for name_dir in sorted(layout.entries.iterdir()):
        if not name_dir.is_dir() or name_dir.is_symlink():
            continue
        for version_dir in sorted(name_dir.iterdir()):
            if not version_dir.is_dir() or version_dir.is_symlink():
                continue
            yield name_dir.name, version_dir.name, version_dir


def cmd_list(args: argparse.Namespace) -> int:
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    layout.require_root_chain()
    total = 0
    for name, version, entry in iter_entries(layout):
        try:
            manifest = load_manifest(entry, layout.uid)
            check_manifest_shape(manifest, layout.repo, name, version)
            size = manifest["payload"]["size_bytes"]
            state = "ok" if not args.deep else "verified"
            if args.deep:
                verify_entry(layout, name, version)
        except Refused as error:
            size = 0
            state = f"INVALID({error})"
            manifest = {"created_at": "?", "kind": "?"}
        total += size
        print(f"{name}\t{version}\t{manifest['kind']}\t{size}\t{manifest['created_at']}\t{state}")
    print(f"TOOL_CACHE_LIST_OK repo={layout.repo} total_bytes={total}")
    return 0


def cmd_prune(args: argparse.Namespace) -> int:
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    layout.require_root_chain()
    keep = set()
    for item in args.keep or []:
        if "=" not in item:
            raise Refused(f"--keep expects name=version, got {item!r}")
        keep.add(tuple(item.split("=", 1)))
    now = _dt.datetime.now(_dt.timezone.utc)
    rows = []
    total = 0
    for name, version, entry in iter_entries(layout):
        row = {"name": name, "version": version, "entry": entry, "size": 0, "reason": None, "created": now}
        try:
            manifest = load_manifest(entry, layout.uid)
            check_manifest_shape(manifest, layout.repo, name, version)
            row["created"] = _dt.datetime.strptime(manifest["created_at"], "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=_dt.timezone.utc)
            row["size"] = int(manifest["payload"]["size_bytes"])
            total += row["size"]
            age_days = (now - row["created"]).total_seconds() / 86400
            limit = args.max_age_days if args.max_age_days is not None else manifest.get("retention", {}).get("max_age_days")
            if limit is not None and age_days > float(limit):
                row["reason"] = f"age {age_days:.1f}d > {limit}d"
        except Refused as error:
            row["reason"] = f"invalid: {error}"
        rows.append(row)
    plan = [r for r in rows if r["reason"] and (r["name"], r["version"]) not in keep]
    if args.max_bytes is not None:
        remaining = total - sum(r["size"] for r in plan)
        for row in sorted((r for r in rows if not r["reason"] and (r["name"], r["version"]) not in keep), key=lambda r: r["created"]):
            if remaining <= args.max_bytes:
                break
            row["reason"] = f"size bound {total} > {args.max_bytes}"
            plan.append(row)
            remaining -= row["size"]
    with writer_lock(layout):
        for row in plan:
            print(f"PRUNE\t{row['name']}\t{row['version']}\t{row['size']}\t{row['reason']}\t{'applied' if args.apply else 'planned'}")
            if args.apply:
                trash = layout.trash / f"{row['name']}-{row['version']}.{os.getpid()}"
                os.rename(row["entry"], trash)
                shutil.rmtree(trash)
                if not any(row["entry"].parent.iterdir()):
                    row["entry"].parent.rmdir()
    print(f"TOOL_CACHE_PRUNE_OK repo={layout.repo} planned={len(plan)} applied={len(plan) if args.apply else 0} total_bytes_before={total}")
    return 0


def cmd_remove(args: argparse.Namespace) -> int:
    layout = Layout(Path(args.root), check_repo(args.repo), expected_uid(args))
    entry = layout.require_entry_chain(args.name, args.version)
    if not args.apply:
        print(f"REMOVE\t{args.name}\t{args.version}\tplanned\t{entry}")
        return 0
    with writer_lock(layout):
        trash = layout.trash / f"{args.name}-{args.version}.{os.getpid()}"
        os.rename(entry, trash)
        shutil.rmtree(trash)
        if not any(entry.parent.iterdir()):
            entry.parent.rmdir()
    print(f"TOOL_CACHE_REMOVE_OK repo={layout.repo} name={args.name} version={args.version}")
    return 0


# --------------------------------------------------------------------------
# CLI


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=os.environ.get("SABRANG_CI_CACHE_ROOT", DEFAULT_ROOT))
    parser.add_argument("--expect-uid", type=int, default=None, help="owner uid every cache path must have (default 0)")
    sub = parser.add_subparsers(dest="command", required=True)

    def common(p: argparse.ArgumentParser, *, entry: bool = True) -> None:
        p.add_argument("--repo", required=True)
        if entry:
            p.add_argument("--name", required=True)
            p.add_argument("--version", required=True)

    p = sub.add_parser("init", help="create the repository namespace")
    common(p, entry=False)
    p.set_defaults(func=cmd_init)

    p = sub.add_parser("import", help="stage, scrub, validate and atomically promote a snapshot")
    common(p)
    p.add_argument("--kind", required=True, choices=KINDS)
    p.add_argument("--source-path", required=True)
    p.add_argument("--source", required=True, help="origin URL, or a runner/run identifier for produced trees")
    p.add_argument("--source-kind", default="download", choices=("download", "runner-produced", "operator"))
    p.add_argument("--sha256", default=None, help="required for kind=file")
    p.add_argument("--executable", action="store_true", help="file: store the payload with mode 0755")
    p.add_argument("--validate", action="append", help="validation command (shell-split), run inside payload; repeatable")
    p.add_argument("--validate-as", default=None, help="unprivileged user that runs validations when invoked as root")
    p.add_argument("--expect-file", action="append", help="tree: relative payload file that must exist")
    p.add_argument("--exclude", action="append", help="tree: fnmatch pattern (source-relative path) to leave out; recorded in the manifest; repeatable")
    p.add_argument("--producer-revision", required=True)
    p.add_argument("--producer-run", default="operator-manual")
    p.add_argument("--max-age-days", type=int, default=90)
    p.add_argument("--notes", default="")
    p.add_argument("--replace", action="store_true", help="atomically swap an existing same-version entry")
    p.set_defaults(func=cmd_import)

    p = sub.add_parser("verify", help="fail-closed verification of one snapshot")
    common(p)
    p.add_argument("--expect-sha256", default=None)
    p.add_argument("--expect-source", default=None)
    p.set_defaults(func=cmd_verify)

    p = sub.add_parser("path", help="verify then print the payload path")
    common(p)
    p.add_argument("--no-screen", action="store_true")
    p.set_defaults(func=cmd_path)

    p = sub.add_parser("manifest", help="verify then print the manifest")
    common(p)
    p.set_defaults(func=cmd_manifest)

    p = sub.add_parser("resolve", help="print shell exports for pinned entries")
    common(p, entry=False)
    p.add_argument("--pins", required=True)
    p.add_argument("--strict", action="store_true", help="every pin must be present (hot-only run)")
    p.add_argument("--no-screen", action="store_true")
    p.set_defaults(func=cmd_resolve)

    p = sub.add_parser("seed", help="copy a verified snapshot to a runner-owned destination")
    common(p)
    p.add_argument("--dest", required=True)
    p.add_argument("--owner", default=None)
    p.add_argument("--no-screen", action="store_true")
    p.set_defaults(func=cmd_seed)

    p = sub.add_parser("list", help="list snapshots")
    common(p, entry=False)
    p.add_argument("--deep", action="store_true", help="re-verify digests")
    p.set_defaults(func=cmd_list)

    p = sub.add_parser("prune", help="bounded age/size retention")
    common(p, entry=False)
    p.add_argument("--max-age-days", type=float, default=None)
    p.add_argument("--max-bytes", type=int, default=None)
    p.add_argument("--keep", action="append", help="name=version never pruned; repeatable")
    p.add_argument("--apply", action="store_true")
    p.set_defaults(func=cmd_prune)

    p = sub.add_parser("remove", help="remove one snapshot")
    common(p)
    p.add_argument("--apply", action="store_true")
    p.set_defaults(func=cmd_remove)
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        return args.func(args)
    except Refused as error:
        print(f"TOOL_CACHE_REFUSED: {error}", file=sys.stderr)
        return 1
    except (OSError, KeyError, ValueError, subprocess.SubprocessError) as error:
        print(f"TOOL_CACHE_REFUSED: {type(error).__name__}: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
