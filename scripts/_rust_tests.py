"""Index of the engine's Rust tests, read from source without compiling.

The index follows `mod` declarations from each crate's `lib.rs`, `main.rs` and `tests/*.rs`, so a
name is the exact path libtest prints. A file no `mod` reaches is not indexed, because Cargo does
not compile it either. The source must be in rustfmt style; CI checks that.
"""

from __future__ import annotations

import re
from pathlib import Path
from typing import NamedTuple

MOD = re.compile(r"^(\s*)(?:pub(?:\([^)]*\))? )?mod (\w+)( \{|;)$")
PATH_ATTRIBUTE = re.compile(r'^\s*#\[path = "([^"]+)"\]$')
TEST_ATTRIBUTE = re.compile(r"^\s*#\[(?:tokio::)?test(?:\(.*\))?\]$")
FUNCTION = re.compile(r"^\s*(?:pub(?:\([^)]*\))? )?(?:async )?fn (\w+)")


class RustTest(NamedTuple):
    package: str
    kind: str  # lib, bin or test
    target: str
    name: str
    ignored: bool


def _walk(path: Path, own_directory: Path, modules: tuple[str, ...]):
    """Yield (qualified name, ignored) for `path` and every module file it declares."""
    inline: list[tuple[str, str]] = []  # (closing line, module name)
    override = None
    is_test = ignored = False
    for line in path.read_text(encoding="utf-8").splitlines():
        if inline and line == inline[-1][0]:
            inline.pop()
            continue
        if match := PATH_ATTRIBUTE.match(line):
            override = match.group(1)
        elif TEST_ATTRIBUTE.match(line):
            is_test = True
        elif re.match(r"^\s*#\[ignore\b", line):
            ignored = True
        elif match := MOD.match(line):
            indent, name, ending = match.groups()
            nested = tuple(module for _, module in inline)
            if ending == ";":
                directory = own_directory.joinpath(*nested)
                if override is not None:
                    child = (directory if nested else path.parent) / override
                    child_directory = child.parent
                else:
                    child = directory / f"{name}.rs"
                    child_directory = directory / name
                    if not child.is_file():
                        child = child_directory / "mod.rs"
                yield from _walk(child, child_directory, (*modules, *nested, name))
            else:
                inline.append((f"{indent}}}", name))
            override = None
            is_test = ignored = False
        elif match := FUNCTION.match(line):
            if is_test:
                scope = (*modules, *(module for _, module in inline), match.group(1))
                yield "::".join(scope), ignored
            is_test = ignored = False


def index(engine: Path) -> list[RustTest]:
    tests: list[RustTest] = []
    for manifest in sorted(engine.glob("*/Cargo.toml")):
        crate = manifest.parent
        source = crate / "src"
        binary = re.search(
            r'^\[\[bin\]\]\nname = "([^"]+)"', manifest.read_text(encoding="utf-8"), re.MULTILINE
        )
        roots = [
            ("lib", crate.name, source / "lib.rs"),
            ("bin", binary.group(1) if binary else crate.name, source / "main.rs"),
            *(("test", path.stem, path) for path in sorted((crate / "tests").glob("*.rs"))),
        ]
        for kind, target, root in roots:
            if root.is_file():
                tests += [
                    RustTest(crate.name, kind, target, name, ignored)
                    for name, ignored in _walk(root, root.parent, ())
                ]
    return tests
