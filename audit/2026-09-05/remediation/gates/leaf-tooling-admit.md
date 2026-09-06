# Gates: admission verifier

Scope: T01. Own `scripts/production-admission/**` related to evidence packets (not compose-only files owned by tooling-edge). PLAN.md 29.

- [x] G1: Preserved fabricated/expired/demoted admission counterexamples fail; the probe never prints COUNTEREXAMPLE ACCEPTED.
  CHECK: python3 scripts/production-admission/test_check_evidence_packet.py
  EXPECT: PROBE_COUNTEREXAMPLES_REFUSED
  EVIDENCE: `python3 audit/2026-09-05/probe_admission.py` exits 1 after `PRODUCTION_ADMISSION_EVIDENCE_CHECKER_OK`; first counterexample raises `InvalidPacket` (`lacks complete evidence ['image_digest', 'source_commit']`); stdout/stderr contain no `COUNTEREXAMPLE ACCEPTED`. Unittest prints `PROBE_COUNTEREXAMPLES_REFUSED` (17 tests OK).

- [x] G2: Expired, future-observed, wrong-environment, wrong-candidate, missing artifact, digest mismatch, and required-control demotion each fail independently.
  CHECK: python3 scripts/production-admission/test_check_evidence_packet.py
  EXPECT: INDEPENDENT_DEFECTS_REFUSED=expired,future-observed,wrong-environment,wrong-candidate,missing-artifact,digest-mismatch,required-control-demotion
  EVIDENCE: Independent builders in `test_check_evidence_packet.py` (not the verifier oracle, not probe 0-digest/"trust me") each refuse one axis. Sentinel: `INDEPENDENT_DEFECTS_REFUSED=expired,future-observed,wrong-environment,wrong-candidate,missing-artifact,digest-mismatch,required-control-demotion`. 17 tests OK.

- [x] G3: Repository packet and checker self-test remain schema-valid and NOT_ADMITTED.
  CHECK: python3 scripts/production-admission/check_evidence_packet.py --self-test && python3 scripts/production-admission/check_evidence_packet.py operations/production-admission/evidence.json
  EXPECT: PRODUCTION_ADMISSION_STATUS: NOT_ADMITTED
  EVIDENCE: `PRODUCTION_ADMISSION_EVIDENCE_CHECKER_OK` | `PRODUCTION_ADMISSION_STATUS: NOT_ADMITTED`

- [x] G4: Schema-valid complete packets cannot print ADMITTED without an injected verified receipt.
  CHECK: python3 scripts/production-admission/test_check_evidence_packet.py
  EXPECT: SCHEMA_ONLY_ADMITTED_UNREACHABLE
  EVIDENCE: All-mandatory verified packet with current hashed artifact and dummy 64-byte receipt, no `--receipt-pubkey`, CLI exits nonzero and does not print `PRODUCTION_ADMISSION_STATUS: ADMITTED`. Sentinel: `SCHEMA_ONLY_ADMITTED_UNREACHABLE`.

- [x] G5: ADMITTED is reachable only through actual signature verification of a test-key-signed complete fixture, or remains unreachable.
  CHECK: python3 scripts/production-admission/test_check_evidence_packet.py
  EXPECT: /ADMITTED_REACHABLE=(yes|no)/
  EVIDENCE: OpenSSL Ed25519 test-key fixture verifies and CLI prints `PRODUCTION_ADMISSION_STATUS: ADMITTED` only with `--receipt-pubkey`; tampered environment and wrong pubkey fail. Sentinel: `ADMITTED_REACHABLE=yes`. Default CLI without a pubkey cannot admit.

## Passes

1. Implement: froze `MANDATORY_RELEASE_IDS` (ignore caller `release_required` for the required set); injectable `--now`; candidate/environment/artifact digest binding; Ed25519 receipt over evidence-index; schema-valid ≠ ADMITTED; independent tests; `check-all.sh` evidence path runs them.
2. Expert reread: replaced schema-only digest regex and `expires > observed` with clock-vs-now, file hash, frozen flags, and injected-key signatures. Evidence index binds every evidence field, not a subset.
3. Defect hunt: remote `https://` URI refused; newline/control characters refused; receipt/pubkey size-capped; wrong pubkey does not admit; probe still fails without editing it.
4. Polish: distinct independent error strings; streaming artifact hash; CLI states schema-valid is not admitted; combined regression sentinel for gate evidence.

## Residual

- Trust anchor is operator-injected (`--receipt-pubkey`). This is OpenSSL Ed25519, not Sigstore/Rekor/cosign or a shipped production PKI.
- `check-all.sh` still invokes `check-engineering.sh` first (compose/`RATAHQ_SHELL_CREDENTIAL` is tooling-edge / T07).
- `probe_admission.py` is preserved; it fails closed and is not a passing suite.
