# Operations

## Runbooks

| Need | Read |
| --- | --- |
| Deploy or rebuild the development stack | [the stack runbook](../deploy/development/README.md) — edge policy, onboarding, console, smoke |
| Deploy doctrine / environment contract | [clean-cut-deployment](../operations/clean-cut-deployment.md) |
| Day-to-day consumer ops | [production-consumer-v1](../operations/production-consumer-v1.md) |
| Kinds of host secrets and who is responsible | [development-host-custody](../operations/development-host-custody.md) |
| Rollback and what is deliberately hard to delete | [rollback-and-deletion-limits](../operations/rollback-and-deletion-limits.md) |
| Admission evidence packet + validator | [`operations/production-admission/`](../operations/production-admission/) |
| CI verification & runner isolation | [ci-runner-isolation](../operations/ci-runner-isolation.md) — verification runs on fresh, disposable public GitHub-hosted `ubuntu-24.04` runners ([`verification.yml`](../.github/workflows/verification.yml)) with read-only `contents` scope |

## Live surfaces on the development host

- Public tenant site: `https://ratahq.org` — landing, join and the
  approved-consumer console (`PUBLIC_HOST`; workbench, demo and `/api/*`
  refuse on that name). Live record:
  [`audit/2026-09-29/deployment/REPORT.md`](../audit/2026-09-29/deployment/REPORT.md).
- Consumer edge: open to the internet by owner decision (2026-09-24);
  authentication is the boundary and Caddy 404s every non-allowlisted route.
  Private workloads keep `*.ratahq.internal` names on the Caddy local CA.
- Demo workbench: `https://shell.<domain>` — internet-reachable, no browser
  auth, demo rate limit only.
- Operator console: `https://op.ratahq.org/operator` on the public edge
  (`OPERATOR_PUBLIC_HOST` / `operator.<domain>`). When the edge is closed the
  SSH tunnel is the fallback:
  `scripts/development/open-management-tunnel.sh <user@host> 18890 8890`,
  then `http://127.0.0.1:18890/operator`. The bearer lives in
  `runtime/operator-token` (0600, uid 65532) on the host.
- Paging: Alertmanager → Telegram (`@Ratahq_bot`). Rehearse with
  `scripts/development/check-paging.sh` on the host.

## Scheduled duties

- Nightly encrypted backup (03:17 UTC) — manifests bind the running image
  digest; restore rehearsal procedure and the latest record are in the
  admission packet ([`artifacts/`](../operations/production-admission/artifacts/)).
- The host source checkout at `/opt/sabrang/ratahq` is a file copy, not a
  clone — rsync `Dockerfile` + `engine/` before rebuilding `shell-operator`.

## Verification entry points

```sh
bash scripts/test_all_gates.sh            # aggregate gate
bash scripts/test_production_docs.sh      # documentation + evidence gates
python3 scripts/production-admission/check_evidence_packet.py --self-test
bash scripts/production-consumer/check-public-contract.sh
```
