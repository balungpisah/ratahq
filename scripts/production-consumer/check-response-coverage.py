#!/usr/bin/env python3
"""Refuse a documented success response that no router test produced.

Test builds of `ratahq-api` hold every response to the published contract
(`engine/ratahq-contract-conformance`) and, with RATAHQ_CONTRACT_OBSERVATIONS set, append each
checked success to that file as `METHOD PATH STATUS`. An operation missing from it was never held
to its schema, so its schema is only a claim. UNREACHABLE is the only exemption, and it is
refused once a test does produce the response.

Usage: check-response-coverage.py <observations file>
"""
import json
import pathlib
import sys

OPENAPI = pathlib.Path(__file__).resolve().parents[2] / "api/production-consumer-v1/openapi.json"

# A documented success that no request can produce today, and why.
UNREACHABLE = {
    "POST /management/identity/persons/{subject}/canonicalize 200": (
        "every enrolment already canonicalizes the person, so none is left provisional"
    ),
}


def unobserved(openapi: dict, observations: str) -> list[str]:
    observed = set(observations.splitlines())
    documented = {
        f"{method.upper()} {path} {status}"
        for path, operations in openapi["paths"].items()
        for method, operation in operations.items()
        for status in operation["responses"]
        if status < "400"
    }
    return sorted((documented - UNREACHABLE.keys()) - observed)


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: check-response-coverage.py <observations file>")
    observations = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
    missing = unobserved(json.loads(OPENAPI.read_text(encoding="utf-8")), observations)
    reached = sorted(UNREACHABLE.keys() & set(observations.splitlines()))
    if reached:
        raise SystemExit(
            "PRODUCTION_CONSUMER_RESPONSE_COVERAGE_REFUSED: no longer unreachable: "
            + "; ".join(reached)
        )
    if missing:
        raise SystemExit(
            "PRODUCTION_CONSUMER_RESPONSE_COVERAGE_REFUSED: no router test produced "
            + "; ".join(missing)
        )
    print("PRODUCTION_CONSUMER_RESPONSE_COVERAGE_OK")


if __name__ == "__main__":
    main()
