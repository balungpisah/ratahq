# Verification protocol

All live checks use disposable synthetic credentials and a separate PostgreSQL database. No production registration, approval or lifecycle mutation is permitted by this harness.

## Functional regression matrix

| Audit | Required observation |
|---|---|
| B01 | Full projection records remain readable; all pages reachable; raw copy/download retains complete data. |
| B02 | Two immediate activations produce one business mutation and one successful result; retry preserves idempotency identity. |
| B03 | Lock during verification leaves UI locked after response arrival; no old result or action can reappear. |
| B04 | Populated operator dashboard keeps document width within viewport at 320/390/768/1366/1920. |
| B05 | Correction submits with null replacement; Supersession requires existing replacement; invalid combination caught locally. |
| B06 | Public entrypoints never advertise unavailable private workbench; private workbench still reachable on intended host. |
| B07 | Approved registration Check reads registration target and succeeds. |
| B08 | Successful mutation shows claim/event ID, state, epoch and explicit next actions. |
| B09 | Invalid client after rotation/disable locks credential state; no green stale identity. |
| B10 | Network loss reports unknown mutation outcome and offers safe reconciliation/retry; no HTTP 0 wording. |
| B11 | Applicable axe color contrast checks pass on all five surfaces and representative result states. |
| B12 | Valid log/list semantics, named table headings and keyboard scroll regions. |
| B13 | Editing/re-downloading after filed never creates a second logical request; same-key retry remains compatible. |
| B14 | All six guided claim types can be submitted without manually sourcing workbench JSON. |
| B15 | Approved registration is present in authoritative client inventory. |
| B16 | Registrations load initially and display loading/empty/data/error accurately. |
| B17 | Workbench actions report adjacent feedback with full technical exchange available. |
| B18 | Empty/reversed/unsafe dates cannot send a request; defaults are current UTC dates. |
| B19 | Failed Passport read clears page and cursor state together. |
| B20 | Filing429 includes Retry-After and UI communicates when to retry without confusing it with duplicate filing. |

## New-feature matrix

- Registration proof: pending, approval, refusal, effective expiry, wrong key, wrong audience/type/algorithm, expired challenge, consumed challenge, simultaneous replay, restart/multiple instances, no lookup existence leak.
- Durable history: committed write and failed write; exact replay; response loss; atomic rollback; pagination/filter/scope/cursor tampering; detail scopes; lifecycle/client/registration events; server time; expiry cleanup; restart and backup/restore; redaction/erasure.
- Browser credentials: existing file compatibility, seed absent from network and storage; pending metadata includes no raw payload; lock clears sensitive results.
- Browser journeys: keyboard-only registration/console; all seven lifecycle events; 50+ projection/history records and long identifiers; 200% zoom; Chromium/Firefox/WebKit smoke; screen-reader checks where actual assistive technology is available.

## Evidence rules

Every assertion fails the test when unmet. Observable DOM/network/server conditions replace fixed sleeps. Screenshots use real viewport captures. Error probes record status/result summaries only; assertions and seeds must not be persisted in audit logs. Each report identifies exact executed binary hash and source revision/diff. A missing browser or assistive technology check remains explicitly unverified.

## Reproduction

Build `ratahq-api` and `ratahq-shell` from the pinned engine toolchain, then run
`python3 audit/2026-09-28/browser-remediation/start-fixture.py` in a separate terminal.
It creates its own PostgreSQL container and temporary credentials; SIGTERM cleans only
those resources. Run `journey.py`, `consumer-journey.py`, `lifecycle-journey.py`,
`pagination-probes.py`, `projection-journey.py`, and `atomic-probe.py` in that order.
`workbench-journey.py`, `rate-lock-probes.py`, `status-probes.py`,
`cursor-restart-probe.py`, `registration-states.py`, `retention-probe.py`,
`restore-api-probe.py`, `layout.py`, `cross-browser.mjs`, and `keyboard-probe.py` cover
additional acceptance. Run `revocation-probe.py` last because it disables the synthetic
applicant. Then run `final-upgrade-probe.py` to check idempotent migrations, exact grants,
affected-client history and status after workload disablement. Run `key-reuse-probe.py`
after `workbench-journey.py` to verify history survives shorter operation receipt retention
and that conflicts cannot poison the next valid write. `legacy-replay-probe.py` additionally
requires a workbench lifecycle receipt created before upgrading the API writer; it verifies
that surviving old receipts keep their exact response and operation ID. Do not run browser reads concurrently
with deliberate API restarts.

`run-verification.py` groups static, Rust, contracts and process checks. The process
suite uses disposable databases; limit `RUST_TEST_THREADS=2` when this workstation is
also building container images. For real edge validation, build current runtime and
shell images and pass `REAL_EDGE_RUNTIME_IMAGE` / `REAL_EDGE_SHELL_IMAGE` to
`scripts/development/check-real-edge-journey.sh`; otherwise that existing harness may
select older shared development image tags.

Mocked frontend regressions use `static-preview.py`; their evidence explicitly labels
the mocked transport. The live browser helper requires the installed GhostChrome CLI.
Cross-browser testing additionally requires local Playwright browser binaries and
layout testing uses a local axe-core bundle. Runtime environment/journey files contain
only disposable configuration and credential-file paths and are regenerated by the
fixture/journey scripts.
