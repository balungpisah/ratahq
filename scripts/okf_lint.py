#!/usr/bin/env python3
"""Deterministic, dependency-free checks for the repository's OKF 0.2 bundle.

The OKF core checks are deliberately permissive about producer extensions and
unknown concept types.  This repository also applies stricter *writer policy*:
new concepts may not use the legacy ``timestamp`` key, lifecycle ``status``
must use an OKF 0.2 value, and internal Markdown links must resolve.  Upstream
OKF consumers are required to tolerate broken links and may read ``timestamp``;
those two failures here are house authoring rules, not extra OKF core claims.

``--check-index-coverage`` is another house policy. It makes the root index a
complete, non-duplicating inventory of concept cards, although OKF itself makes
indexes optional. Markdown files below ``references/`` are preserved source
documents rather than concept cards; they are checked only as readable files
and may intentionally lack OKF frontmatter.
The optional ``okf.json`` profile manifest is never version authority: only the
bundle-root ``index.md`` may declare ``okf_version``.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import sys
from collections import Counter
from pathlib import Path
from urllib.parse import unquote, urlsplit


RESERVED = {"index.md", "log.md"}
VALID_STATUSES = {"draft", "stable", "deprecated"}
KEY_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_.-]*\Z")
LINK_RE = re.compile(r"(?<!!)\[[^\]\n]+\]\(([^)\n]+)\)")
INDEX_ENTRY_RE = re.compile(r"\s*[*+-]\s+\[[^\]\n]+\]\([^)\n]+\)(?:\s+-\s+.*)?\s*\Z")
DATE_HEADING_RE = re.compile(r"##\s+(\d{4}-\d{2}-\d{2})\s*\Z")


class FrontmatterError(ValueError):
    """A deterministic frontmatter syntax failure."""


def _strip_yaml_comment(value: str) -> str:
    quote: str | None = None
    escaped = False
    depth = 0
    for index, char in enumerate(value):
        if quote == '"':
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                quote = None
            continue
        if quote == "'":
            if char == "'":
                if index + 1 < len(value) and value[index + 1] == "'":
                    continue
                quote = None
            continue
        if char in {'"', "'"}:
            quote = char
        elif char in "[{":
            depth += 1
        elif char in "]}":
            depth -= 1
        elif char == "#" and depth == 0 and (index == 0 or value[index - 1].isspace()):
            return value[:index].rstrip()
    return value.rstrip()


def _mapping_parts(content: str, line_number: int) -> tuple[str, str]:
    quote: str | None = None
    escaped = False
    for index, char in enumerate(content):
        if quote == '"':
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                quote = None
            continue
        if quote == "'":
            if char == "'":
                quote = None
            continue
        if char in {'"', "'"}:
            quote = char
        elif char == ":" and (index + 1 == len(content) or content[index + 1].isspace()):
            key = content[:index].strip()
            value = content[index + 1 :].strip()
            if not KEY_RE.fullmatch(key):
                raise FrontmatterError(f"line {line_number}: invalid mapping key {key!r}")
            return key, value
    raise FrontmatterError(f"line {line_number}: expected a YAML mapping entry")


def _validate_flow_or_quote(value: str, line_number: int) -> None:
    """Validate the balanced part of YAML scalar/flow syntax we consume.

    This is intentionally a syntax checker, not a schema parser.  Nested maps,
    lists, anchors, tags, and producer-defined values remain opaque and allowed.
    """

    if not value:
        return
    if value.startswith('"'):
        yaml_escapes = set('0abtnvfre "\\/N_LP')
        index = 1
        while index < len(value):
            char = value[index]
            if char == '"':
                if index != len(value) - 1:
                    raise FrontmatterError(f"line {line_number}: text follows quoted scalar")
                return
            if char == "\\":
                index += 1
                if index >= len(value) or value[index] not in yaml_escapes | {"x", "u", "U"}:
                    raise FrontmatterError(f"line {line_number}: invalid YAML escape")
                widths = {"x": 2, "u": 4, "U": 8}
                width = widths.get(value[index], 0)
                if width:
                    digits = value[index + 1 : index + 1 + width]
                    if len(digits) != width or not re.fullmatch(r"[0-9A-Fa-f]+", digits):
                        raise FrontmatterError(f"line {line_number}: invalid hexadecimal YAML escape")
                    index += width
            index += 1
        raise FrontmatterError(f"line {line_number}: unterminated double-quoted scalar")
    if value.startswith("'"):
        if len(value) < 2 or not value.endswith("'"):
            raise FrontmatterError(f"line {line_number}: unterminated single-quoted scalar")
        inner = value[1:-1]
        if re.search(r"(?<!')'(?!')", inner):
            raise FrontmatterError(f"line {line_number}: invalid single-quoted scalar")
        return
    if value[0] not in "[{":
        # Quotes and brackets are ordinary characters once a YAML plain scalar
        # has begun (for example: ``description: Grid's [first] consumer``).
        return

    opening = {"[": "]", "{": "}"}
    closing = {"]": "[",
        "}": "{",
    }
    stack: list[str] = []
    quote: str | None = None
    escaped = False
    for char in value:
        if quote == '"':
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                quote = None
            continue
        if quote == "'":
            if char == "'":
                quote = None
            continue
        if char in {'"', "'"}:
            quote = char
        elif char in opening:
            stack.append(char)
        elif char in closing:
            if not stack or stack.pop() != closing[char]:
                raise FrontmatterError(f"line {line_number}: unbalanced flow collection")
    if quote is not None or stack:
        raise FrontmatterError(f"line {line_number}: unterminated YAML scalar or flow collection")


def _scalar_text(value: str) -> str | None:
    value = _strip_yaml_comment(value).strip()
    if not value or value in {"~", "null", "Null", "NULL", "[]", "{}"}:
        return None
    if value.startswith('"'):
        try:
            decoded = json.loads(value)
        except json.JSONDecodeError:
            # YAML has a few escapes JSON lacks. Their exact decoded spelling is
            # irrelevant to house keys, while extension values must stay allowed.
            return value[1:-1]
        return decoded if isinstance(decoded, str) else None
    if value.startswith("'") and value.endswith("'"):
        return value[1:-1].replace("''", "'")
    if re.fullmatch(r"[-+]?(?:\d+(?:\.\d*)?|\.\d+)", value):
        return None
    if value.lower() in {"true", "false"}:
        return None
    if value[0] in "[{":
        return None
    return value


def parse_frontmatter(lines: list[str]) -> dict[str, str | None]:
    """Check a conservative YAML mapping syntax and return top-level scalars."""

    metadata: dict[str, str | None] = {}
    known_indents = {0}
    previous_indent = 0
    previous_can_nest = False
    block_scalar_indent: int | None = None

    for line_number, raw_line in enumerate(lines, start=2):
        if "\t" in raw_line[: len(raw_line) - len(raw_line.lstrip(" \t"))]:
            raise FrontmatterError(f"line {line_number}: tabs are not valid indentation")
        if not raw_line.strip() or raw_line.lstrip().startswith("#"):
            continue
        indent = len(raw_line) - len(raw_line.lstrip(" "))
        content = raw_line[indent:]

        if block_scalar_indent is not None:
            if indent > block_scalar_indent:
                continue
            block_scalar_indent = None

        if indent > previous_indent:
            if not previous_can_nest:
                raise FrontmatterError(f"line {line_number}: unexpected indentation")
            known_indents.add(indent)
        elif indent < previous_indent:
            known_indents = {level for level in known_indents if level <= indent}
            if indent not in known_indents:
                raise FrontmatterError(f"line {line_number}: inconsistent indentation")

        is_list_item = content == "-" or content.startswith("- ")
        entry = content[1:].lstrip() if is_list_item else content
        previous_can_nest = False
        block_scalar_value: str | None = None

        if not entry:
            previous_can_nest = True
        else:
            try:
                key, raw_value = _mapping_parts(entry, line_number)
            except FrontmatterError:
                if not is_list_item:
                    raise
                raw_value = entry
                key = ""
            clean_value = _strip_yaml_comment(raw_value).strip()
            if clean_value and re.fullmatch(r"[|>][+-]?[1-9]?", clean_value):
                block_scalar_indent = indent
                previous_can_nest = True
                scalar_lines: list[str] = []
                for following in lines[line_number - 1 :]:
                    if not following.strip():
                        scalar_lines.append("")
                        continue
                    following_indent = len(following) - len(following.lstrip(" "))
                    if following_indent <= indent:
                        break
                    scalar_lines.append(following.strip())
                joined = "\n".join(scalar_lines).strip()
                block_scalar_value = joined or None
            else:
                _validate_flow_or_quote(clean_value, line_number)
                previous_can_nest = not clean_value or (is_list_item and bool(key))
                if is_list_item and key:
                    # A sequence mapping starts after "- "; remember that
                    # continuation column for a later dedent from a nested value.
                    known_indents.add(indent + 2)

            if indent == 0:
                if is_list_item:
                    raise FrontmatterError(f"line {line_number}: frontmatter root must be a mapping")
                if key in metadata:
                    raise FrontmatterError(f"line {line_number}: duplicate top-level key {key!r}")
                metadata[key] = block_scalar_value if block_scalar_indent is not None else _scalar_text(raw_value)

        previous_indent = indent

    return metadata


def split_frontmatter(text: str) -> tuple[dict[str, str | None], str] | None:
    lines = text.splitlines()
    if not lines or lines[0] != "---":
        return None
    try:
        closing = lines.index("---", 1)
    except ValueError as exc:
        raise FrontmatterError("frontmatter has no closing '---' delimiter") from exc
    metadata = parse_frontmatter(lines[1:closing])
    return metadata, "\n".join(lines[closing + 1 :])


def _markdown_without_fences(body: str) -> str:
    output: list[str] = []
    fence: str | None = None
    for line in body.splitlines():
        marker_match = re.match(r"\s*(`{3,}|~{3,})", line)
        if marker_match:
            marker = marker_match.group(1)
            if fence is None:
                fence = marker[0]
            elif marker[0] == fence:
                fence = None
            continue
        if fence is None:
            output.append(line)
    return "\n".join(output)


def markdown_destinations(body: str) -> list[str]:
    destinations: list[str] = []
    for match in LINK_RE.finditer(_markdown_without_fences(body)):
        value = match.group(1).strip()
        if value.startswith("<"):
            close = value.find(">")
            if close < 0:
                destinations.append(value)
                continue
            value = value[1:close]
        else:
            value = value.split(maxsplit=1)[0]
        destinations.append(value)
    return destinations


def resolve_internal_link(bundle: Path, source: Path, destination: str) -> Path | None:
    if not destination or destination.startswith("#") or destination.startswith("//"):
        return None
    parsed = urlsplit(destination)
    if parsed.scheme:
        return None
    decoded_path = unquote(parsed.path)
    if not decoded_path:
        return None
    if decoded_path.startswith("/"):
        target = bundle / decoded_path.lstrip("/")
    else:
        target = source.parent / decoded_path
    return target.resolve()


def validate_links(bundle: Path, source: Path, body: str, errors: list[str]) -> None:
    bundle_resolved = bundle.resolve()
    for destination in markdown_destinations(body):
        target = resolve_internal_link(bundle, source, destination)
        if target is None:
            continue
        try:
            target.relative_to(bundle_resolved)
        except ValueError:
            errors.append(f"{source.relative_to(bundle)}: internal link escapes bundle: {destination}")
            continue
        if not target.exists():
            errors.append(f"{source.relative_to(bundle)}: dangling internal link: {destination}")


def validate_index(bundle: Path, path: Path, text: str, errors: list[str]) -> str:
    relative = path.relative_to(bundle)
    try:
        parsed = split_frontmatter(text)
    except FrontmatterError as exc:
        errors.append(f"{relative}: invalid frontmatter: {exc}")
        return ""

    if parsed is None:
        metadata: dict[str, str | None] = {}
        body = text
    else:
        metadata, body = parsed

    if relative != Path("index.md") and parsed is not None:
        errors.append(f"{relative}: only the root index may contain frontmatter")
    if relative == Path("index.md"):
        extra_keys = sorted(set(metadata) - {"okf_version"})
        if extra_keys:
            errors.append(f"{relative}: root index frontmatter may only contain okf_version")
        if "okf_version" in metadata and metadata["okf_version"] != "0.2":
            errors.append(f"{relative}: okf_version must be the string '0.2'")

    section_seen = False
    section_has_entry = False
    for line_number, line in enumerate(body.splitlines(), start=1):
        stripped = line.strip()
        if not stripped:
            continue
        if re.fullmatch(r"#\s+.+", stripped):
            if section_seen and not section_has_entry:
                errors.append(f"{relative}: index section before body line {line_number} has no entries")
            section_seen = True
            section_has_entry = False
        elif INDEX_ENTRY_RE.fullmatch(line):
            if not section_seen:
                errors.append(f"{relative}: index entry before first level-1 section")
            section_has_entry = True
        else:
            errors.append(f"{relative}: body line {line_number} is not a level-1 section or link entry")
    if not section_seen:
        errors.append(f"{relative}: index must contain at least one level-1 section")
    elif not section_has_entry:
        errors.append(f"{relative}: final index section has no entries")
    validate_links(bundle, path, body, errors)
    return body


def validate_log(bundle: Path, path: Path, text: str, errors: list[str]) -> None:
    relative = path.relative_to(bundle)
    try:
        parsed = split_frontmatter(text)
    except FrontmatterError as exc:
        errors.append(f"{relative}: invalid frontmatter: {exc}")
        return
    if parsed is not None:
        errors.append(f"{relative}: log.md must not contain frontmatter")
        _, body = parsed
    else:
        body = text

    significant = [(number, line) for number, line in enumerate(body.splitlines(), start=1) if line.strip()]
    if not significant or not re.fullmatch(r"#\s+.+", significant[0][1].strip()):
        errors.append(f"{relative}: log must begin with one level-1 title")
        return

    dates: list[dt.date] = []
    entries_for_date = 0
    in_entry = False
    for line_number, line in significant[1:]:
        stripped = line.strip()
        date_match = DATE_HEADING_RE.fullmatch(stripped)
        if date_match:
            if dates and entries_for_date == 0:
                errors.append(f"{relative}: date group before line {line_number} has no entries")
            try:
                date = dt.date.fromisoformat(date_match.group(1))
            except ValueError:
                errors.append(f"{relative}: invalid ISO date at body line {line_number}")
            else:
                if dates and date >= dates[-1]:
                    errors.append(f"{relative}: date groups must be unique and newest first")
                dates.append(date)
            entries_for_date = 0
            in_entry = False
        elif re.match(r"[*+-]\s+\S", stripped):
            if not dates:
                errors.append(f"{relative}: log entry before first date group")
            entries_for_date += 1
            in_entry = True
        elif line[:1].isspace() and in_entry:
            continue
        else:
            errors.append(f"{relative}: body line {line_number} is not a date heading or list entry")
    if not dates:
        errors.append(f"{relative}: log must contain at least one YYYY-MM-DD date group")
    elif entries_for_date == 0:
        errors.append(f"{relative}: final date group has no entries")
    validate_links(bundle, path, body, errors)


def validate_concept(bundle: Path, path: Path, text: str, errors: list[str]) -> None:
    relative = path.relative_to(bundle)
    try:
        parsed = split_frontmatter(text)
    except FrontmatterError as exc:
        errors.append(f"{relative}: invalid frontmatter: {exc}")
        return
    if parsed is None:
        errors.append(f"{relative}: concept requires YAML frontmatter")
        return
    metadata, body = parsed
    type_value = metadata.get("type")
    if not type_value or not type_value.strip():
        errors.append(f"{relative}: concept requires a non-empty string type")
    if "okf_version" in metadata:
        errors.append(f"{relative}: only the bundle-root index.md may declare okf_version")
    if "timestamp" in metadata:
        errors.append(f"{relative}: legacy timestamp is forbidden by writer policy; use generated.at")
    if "status" in metadata and metadata["status"] not in VALID_STATUSES:
        values = ", ".join(sorted(VALID_STATUSES))
        errors.append(f"{relative}: status must be one of: {values}")
    validate_links(bundle, path, body, errors)


def validate_index_coverage(bundle: Path, concepts: list[Path], root_body: str, errors: list[str]) -> None:
    root_index = bundle / "index.md"
    if not root_index.is_file():
        errors.append("index.md: --check-index-coverage requires a root index")
        return
    concept_set = {path.resolve() for path in concepts}
    counts: Counter[Path] = Counter()
    for destination in markdown_destinations(root_body):
        target = resolve_internal_link(bundle, root_index, destination)
        if target in concept_set:
            counts[target] += 1
    for concept in sorted(concept_set, key=lambda item: item.relative_to(bundle.resolve()).as_posix()):
        count = counts[concept]
        relative = concept.relative_to(bundle.resolve())
        if count == 0:
            errors.append(f"index.md: concept is missing from root index: {relative}")
        elif count > 1:
            errors.append(f"index.md: concept is listed {count} times: {relative}")


def lint(bundle: Path, check_index_coverage: bool) -> list[str]:
    errors: list[str] = []
    if not bundle.is_dir():
        return [f"{bundle}: bundle root is not a directory"]

    markdown_files = sorted(bundle.rglob("*.md"), key=lambda path: path.relative_to(bundle).as_posix())
    concepts = [
        path
        for path in markdown_files
        if path.name not in RESERVED and path.relative_to(bundle).parts[0] != "references"
    ]
    root_index_body = ""
    for path in markdown_files:
        relative = path.relative_to(bundle)
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeError) as exc:
            errors.append(f"{relative}: cannot read as UTF-8: {exc}")
            continue
        if path.name == "index.md":
            body = validate_index(bundle, path, text, errors)
            if relative == Path("index.md"):
                root_index_body = body
        elif path.name == "log.md":
            validate_log(bundle, path, text, errors)
        elif relative.parts[0] == "references":
            # Preserved source documents are deliberately not concept cards.
            continue
        else:
            validate_concept(bundle, path, text, errors)

    if check_index_coverage:
        validate_index_coverage(bundle, concepts, root_index_body, errors)
    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Validate an OKF 0.2 knowledge bundle")
    parser.add_argument("bundle", nargs="?", type=Path, default=Path("knowledge"))
    parser.add_argument(
        "--check-index-coverage",
        action="store_true",
        help="require the root index to link every concept exactly once (writer policy)",
    )
    args = parser.parse_args(argv)

    errors = lint(args.bundle, args.check_index_coverage)
    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    if args.check_index_coverage:
        print("INDEX COVERAGE: complete")
    print("OKF 0.2 VALID")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
