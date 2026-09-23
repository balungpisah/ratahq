# Operations

## Runbooks

| Need | Read |
| --- | --- |
| Deploy or rebuild the development stack | [the stack runbook](../deploy/development/README.md) — edge policy, onboarding, console, smoke |
| Deploy doctrine / environment contract | [clean-cut-deployment](../operations/clean-cut-deployment.md) |
| Day-to-day consumer ops | [production-consumer-v1](../operations/production-consumer-v1.md) |
| Custody and host access rules | [development-host-custody](../operations/development-host-custody.md) |
| Rollback and what is deliberately hard to delete | [rollback-and-deletion-limits](../operations/rollback-and-deletion-limits.md) |
| Admission evidence packet + validator | [`operations/production-admission/`](../operations/production-admission/) |
| CI runner isolation | [ci-runner-isolation](../operations/ci-runner-isolation.md) |

## Live surfaces on the development host

- Consumer edge: `https://ratahq.internal` (private CA, Caddy)
- Demo workbench: `https://shell.ratahq.internal`
- Operator console: **not** on the edge — SSH tunnel only:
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
