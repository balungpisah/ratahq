# Gates: OKF 0.2 tooling

Historical gate record: preserved as evidence of the initial passport-first build; not current readiness evidence.
historical: true

Scope: Deterministic validator and optional Penna zettelkasten manifest for the `knowledge/` bundle.

- [x] G1: The validator checks required type, reserved files, version authority, lifecycle values, legacy timestamp absence, links, and optional index coverage.
  CHECK: rg -n 'type|index\.md|okf_version|draft|stable|deprecated|timestamp|link|check-index-coverage' scripts/okf_lint.py
  EXPECT: /check-index-coverage/
  EVIDENCE: 530:        "--check-index-coverage", | 532:        help="require the root index to link every concept exactly once (writer policy)",

- [x] G2: The Penna manifest declares OKF 0.2 and a zettelkasten profile without becoming the version authority.
  CHECK: python3 -c 'import json; d=json.load(open("knowledge/okf.json")); assert d["okf"]=="0.2"; assert any(p["id"]=="penna.zettelkasten" for p in d["profiles"]); print("MANIFEST_OK")'
  EXPECT: MANIFEST_OK
  EVIDENCE: MANIFEST_OK; knowledge/okf.json `$comment` says it is not version authority and names root index.md as the authority.

- [x] G3: The validator accepts a minimal temporary conformant bundle and rejects a missing-type concept.
  CHECK: bash scripts/test_okf_lint.sh
  EXPECT: OKF_LINTER_TESTS_OK
  EVIDENCE: OKF_LINTER_TESTS_OK

- [x] G4: Expert reread confirms the validator's stricter house rules are identified as writer policy rather than false OKF core requirements.
  EVIDENCE: scripts/okf_lint.py:4-14 explicitly distinguishes permissive OKF core from house writer rules for timestamp, status, resolvable links, and optional index coverage; it also identifies root index.md as version authority.
