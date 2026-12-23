"""The routes that the API and shell routers serve, read from their Rust source.

The source must be in rustfmt style; CI checks that. A route call that this module cannot read
stops the caller: it is never skipped.
"""

from __future__ import annotations

import re
from pathlib import Path
from typing import NoReturn

ROOT = Path(__file__).resolve().parents[2]
ENGINE = ROOT / "engine"
SHELL_ROUTER = ENGINE / "ratahq-shell" / "src" / "app.rs"
# (file, function, path prefix) of every router function of the API process.
API_ROUTERS = (
    (ENGINE / "ratahq-api" / "src" / "consumer.rs", "fn build_consumer_router", "/api/v1"),
    (ENGINE / "ratahq-api" / "src" / "subject_page.rs", "pub(crate) fn router", ""),
    (ENGINE / "ratahq-api" / "src" / "main.rs", "async fn serve", ""),
)
HTTP_METHODS = ("GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "TRACE")
OPERATOR_PREFIX = "/operator"
PROBE_PATHS = ("/healthz", "/readyz")
ROUTE_CALL = re.compile(r'\.route\((?=\s*["A-Z])')


def refuse(message: str) -> NoReturn:
    raise SystemExit(f"SERVED_ROUTES_REFUSED: {message}")


def function_body(path: Path, signature: str) -> str:
    """The source of one rustfmt-formatted function, without comments."""
    match = re.search(rf"(?ms)^(\s*){re.escape(signature)}\b.*?^\1}}$", path.read_text(encoding="utf-8"))
    if match is None:
        refuse(f"{path.relative_to(ROOT)} has no {signature}")
    return re.sub(r"(?m)^\s*//.*$|\s//\s.*$", "", match[0])


def call_arguments(source: str, opening: int) -> str:
    """The text between the parenthesis at `opening` and its match, ignoring string content."""
    depth = 0
    for token in re.finditer(r'"(?:[^"\\]|\\.)*"|[()]', source[opening:]):
        depth += {"(": 1, ")": -1}.get(token[0], 0)
        if depth == 0:
            return source[opening + 1 : opening + token.start()]
    refuse("a route call is not closed")


def method_names(handler: str) -> list[str]:
    """The methods of an axum method router: `get(a).post(b)` gives GET and POST."""
    outer = handler
    while (inner := re.sub(r"\([^()]*\)", "\0", outer)) != outer:
        outer = inner
    names = re.findall(r"(?:^|\.)\s*(\w+)\0", outer.strip())
    if not names or any(name.upper() not in HTTP_METHODS for name in names):
        refuse(f"cannot read the methods of the route handler {handler.strip()!r}")
    return [name.upper() for name in names]


def shell_routes() -> tuple[list[tuple[str, str]], list[tuple[str, str]]]:
    """(demo and public routes, operator routes) that `build_router` serves."""
    text = SHELL_ROUTER.read_text(encoding="utf-8")
    constants = dict(re.findall(r'(?m)^const (\w+): &str = "([^"]+)";$', text))
    demo: list[tuple[str, str]] = []
    operator: list[tuple[str, str]] = []

    files = re.findall(
        r"(?s)    StaticFile \{\s*path: ([^,]+),.*?served_by: ServedBy::(\w+),\s*\}", text
    )
    if len(files) != len(re.findall(r"(?m)^    StaticFile \{$", text)) or not files:
        refuse("cannot read every entry of STATIC_FILES")
    for path, role in files:
        route = ("GET", constants.get(path) or path.strip('"'))
        if role not in {"Every", "OperatorRole", "DemoRoutes"}:
            refuse(f"unknown static file role {role}")
        if role != "OperatorRole":
            demo.append(route)
        if role != "DemoRoutes":
            operator.append(route)

    body = function_body(SHELL_ROUTER, "pub fn build_router")
    nested: dict[str, str] = {}
    for prefix, router in re.findall(r"\.nest\(([^,]+), (\w+)\)", body):
        nested[router] = constants.get(prefix) or prefix.strip('"')
    if len(nested) != len(re.findall(r"\.nest\(", body)):
        refuse("cannot read every nested shell router")
    current = ""
    for token in re.finditer(r"(?m)^\s*(?:let )?(?:mut )?(\w+) =(?!=)|\.route\(", body):
        if token[1]:
            current = token[1]
            continue
        path, _, handler = call_arguments(body, token.end() - 1).partition(",")
        path = path.strip()
        if path == "file.path":
            continue  # The STATIC_FILES loop, read above.
        if current != "router" and current not in nested:
            refuse(f"shell route {path} is in the router {current!r}, which is not nested")
        resolved = nested.get(current, "") + (constants.get(path) or path.strip('"'))
        for method in method_names(handler.strip().rstrip(",")):
            if resolved in PROBE_PATHS:
                demo.append((method, resolved))
                operator.append((method, resolved))
            elif resolved.startswith(OPERATOR_PREFIX + "/"):
                operator.append((method, resolved))
            else:
                demo.append((method, resolved))
    return demo, operator


def api_routes() -> list[tuple[str, str]]:
    routes = []
    for path, signature, prefix in API_ROUTERS:
        body = function_body(path, signature)
        if re.findall(r'\.nest\("([^"]*)"', body) != ([prefix] if prefix else []):
            refuse(f"{path.relative_to(ROOT)} does not nest its routes under {prefix!r} only")
        for call in re.finditer(r"\.route\(|register_post_read\(", body):
            arguments = call_arguments(body, call.end() - 1)
            if call[0].startswith("register"):
                # register_post_read(router, &mut admissions, path, handler)
                arguments = arguments.split(",", 2)[2]
            route, _, handler = arguments.partition(",")
            literal = re.fullmatch(r'\s*"(/[^"]*)"', route)
            if literal is None:
                refuse(f"cannot read the route path {route.strip()!r}")
            routes += [(method, prefix + literal[1]) for method in method_names(handler)]
    return routes


def check_no_other_router() -> None:
    """A route registered outside the functions above would not be compared."""
    known = {SHELL_ROUTER: "pub fn build_router", **{path: name for path, name, _ in API_ROUTERS}}
    for crate in ("ratahq-api", "ratahq-shell"):
        for path in sorted((ENGINE / crate / "src").rglob("*.rs")):
            if "test" in path.stem or any("test" in part for part in path.parent.parts[-2:]):
                continue
            text = path.read_text(encoding="utf-8")
            production = re.split(r"(?m)^#\[cfg\(test\)\]\n(?:pub\S* )?mod \w+ \{", text)[0]
            count = len(ROUTE_CALL.findall(production))
            inside = 0
            if path in known:
                inside = len(ROUTE_CALL.findall(function_body(path, known[path])))
            if count != inside:
                refuse(f"{path.relative_to(ROOT)} registers a route outside a known router function")
