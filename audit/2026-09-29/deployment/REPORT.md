# Browser remediation deployment — 2026-09-29 Jakarta

Code commit `53feb676688cf575fc35b9997d9356a90b290c92` was pushed to origin/main and deployed to `ratahq-dev-contabo-01`. Public site: https://ratahq.org/. Operator: https://op.ratahq.org/operator.

The host built API and shell images from an exact git archive of that commit. An encrypted live database backup was copied off-host, decrypted locally for checksum verification, restored into an isolated PostgreSQL instance, and compared against every original table count. The candidate applied migrations 0002/0003 and exact runtime grants; API readiness and restart passed, with eight surviving business actions backfilled. All rehearsal resources were removed.

For the live switch, API and shell writers were stopped, a second quiesced encrypted backup was taken and verified off-host, then migrations, grants, API, both shells and Caddy were updated in order. Existing database, runtime authority, credentials, TLS root and SSO configuration were preserved. Old tree and images remain under `ratahq-pre-53feb676688c` / `pre-53feb676688c` references. Rollback must preserve the new history writer; the old images are recovery evidence, not an automatic backend rollback.

Passed live checks:

- All application and supporting service health checks.
- `DEPLOYED_CONTRACT_OK`, `SHELL_EDGE_POLICY_OK`, `EDGE_FIREWALL_POSTURE_OK policy=open`.
- `DEPLOYMENT_RECORD_MATCHES` for the code commit and exact deployment-file hashes.
- Authenticated operator history and authoritative client inventory reads.
- GhostChrome public landing/console and operator login.
- Synthetic registration `deploy-smoke-53feb676-d0339905`: filing succeeded; original downloaded credential proved pending status, then refused status after an operator decision. It remains inactive; no workload access was granted. Its two committed events appear in history. Temporary credential material and the browser profile were removed.

The first operator probe needed sudo to read the existing uid-65532-owned token file; it was rerun without changing file permissions. This was a probe permission issue, not an application failure.

`ci-status.json` records the GitHub Verification run at the last observation. Broader CI was still running when the deployment checks finished; it is not represented as passed. The earlier implementation report records the completed local native, PostgreSQL, process, browser and rebuilt-image edge checks.

The unrelated pre-existing root `GATES.md` edit was excluded from the release commit. Deployment evidence in this directory is a local operational record; the authoritative live marker is `/opt/sabrang/ratahq/DEPLOYED-REVISION`.
