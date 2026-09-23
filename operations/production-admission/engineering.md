# Production engineering evidence procedure

Status: executable handoff, not production evidence. Run these checks from the governed target
environment and store outputs in the governed evidence system. Do not commit evidence containing
host identifiers, internal addresses, credentials, tokens, database URLs, backup contents, or key
material. A command existing here proves no real control ran.

## 1. Signed release image

Dispatch or push the exact candidate only after release owners approve the Sigstore/Rekor model.
Download `image-digest-record.json`, `cosign-verify.json`, and `trivy-report.json` from the exact
`release-image.yml` run. Confirm the source commit, workflow URL, 64-hex digest, attached SBOM and
provenance, verified signature identity, and zero fixed Critical/High findings. Independently run
the `cosign verify` command in `operations/production-consumer-v1.md`; hash all three records and
retain the workflow artifact and transparency-log references. Pin the deployment to the digest,
never its tag.

## 2. DNS, TLS, ingress, and secret delivery

From at least two networks, resolve the governed domain and record the expected address set. For a
private edge the two networks are two distinct workload hosts on the private cloud network, and a
public resolver must fail; record both outcomes. Use
`openssl s_client -connect <domain>:443 -servername <domain>` and a validating HTTPS client to
record certificate subject/SAN, issuer, serial/fingerprint, not-before/not-after, chain validation,
TLS protocol/cipher, and UTC time. Verify `/healthz` and `/readyz`; run
`scripts/development/check-edge-policy.sh https://<domain>`; prove `/metrics` and every management
route are unavailable publicly. Record the observed image/config/migration digests on the target.
Inspect the deployment—not secret values—to prove PostgreSQL TLS, secret references, filesystem
modes, workload identity, and least-privilege roles match the runbook. A public health response
without those bindings is insufficient.

## 3. Clock health

On the host, capture the time service, configured peers/sources, synchronization state, offset,
frequency/skew and leap status before deployment and after at least 24 hours. On systemd hosts use
`timedatectl show-timesync --all` plus the selected daemon's status (`chronyc tracking` and
`chronyc sources -v`, or the equivalent). Preserve `ratahq_clock_drift_seconds`, zero unexpected
step increments, readiness, process restart history, and alert state over the same interval.
Inject a bounded clock-step signal only in a disposable host rehearsal: prove readiness withdrawal,
the `RataHQClockStepped` alert, nonzero exit, and full startup reconciliation. Never step a live
production clock for a test.

## 4. Prometheus and Alertmanager

The Compose stack now loads `prometheus.yaml`, all shipped rules, and Alertmanager on the private
network. Verify locally with `scripts/production-admission/check-engineering.sh`. For admission,
replace the development retained-alert receiver with the assigned governed paging receiver. Query
Prometheus `/api/v1/rules` and Alertmanager `/-/ready` internally, inject one uniquely identified
synthetic page and warning, and retain: rule evaluation, alert transition, Alertmanager grouping,
receiver delivery acknowledgement, responder acknowledgement time, resolution delivery, and
redaction review. Delete/inhibit no real alert to make the test pass. The development receiver does
not satisfy paging.

## 5. Encrypted production backup restore and restart

Select a real, policy-created encrypted backup by immutable backup ID and ciphertext SHA-256.
Record creation time, source database identity, encryption key ID (never material), retention,
access approval, compatible image/config/migration digests, and expected recovery objectives.
Under dual control, restore into a newly created isolated database with ingress disabled. Do not
overwrite or modify the source. Follow the complete procedure in
`operations/production-consumer-v1.md`: migration/sealed-state checks, replay refusal, byte-identical
read/retry, conflicting retry refusal, unknown-operation non-enumeration, tenant isolation,
readiness, graceful stop/restart, repeated reads, and source immutability. Record elapsed RTO,
measured data cutoff/RPO, checksums, commands/tool versions, typed outcomes, target destruction,
and witness/approver receipts. Any mismatch keeps the restore quarantined.

## Evidence promotion

Copy `operations/production-admission/evidence.json` into the governed evidence system. Promote a
release-required control to `verified` only with an object containing `artifact_sha256`,
`observed_at`, `expires_at`, `environment`, `issuer`, `immutable_uri`, `verification`, `source_commit`,
and `image_digest`. The owner-delegated AI reviewer checks the raw observations and exact bindings
under `governance.md`. External reviewers and external signatures are optional in schema 2.
Structural validation catches omissions and contradictory admission; it does not authenticate an
issuer or prove an observation. For production release use `--require-admitted` and supply the
expected source commit, image digest and environment as described in the governance procedure.
