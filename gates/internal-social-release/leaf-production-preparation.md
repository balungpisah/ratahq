# Leaf gates: production integration preparation

- [x] PP1: Production has a release-authority boundary that can install only an exact approved contextual method/parameter/preregistration identity.
  EVIDENCE: `contextual_release::ContextualReleaseAuthority` validates exact candidate, preregistration schema/digest, implementation commit, held-out/interpretation digests, direct preservation, and a separately bound external authorization.
- [x] PP2: Without that authority, the current contextual channel remains `propagation-not-authorized` with zero coverage and direct evidence unchanged.
  EVIDENCE: service/API journeys and public fixtures return typed abstention, `0/0` coverage, null release lineage, and byte-stable direct admission. The failed synthetic artifact cannot populate authority.
- [x] PP3: Monitoring, automatic shutdown, rollback, versioning, and stale/foreign authorization refusal are executable and deterministic.
  EVIDENCE: contextual release tests refuse failed, absent, digest-drifted, expired, not-yet-valid, stale-epoch, rolled-back, revoked, deleted, monitoring-rollback, and unknown-control states; the operations runbook names alert and rollback behavior.
- [x] PP4: Public schemas, service/API tests, operations documentation, and strict Clippy pass without activating production propagation.
  EVIDENCE: strict engine Clippy passed; engine 73, service 127, API 31 environment-independent tests passed; all 3 PostgreSQL process journeys passed; public-contract checker emitted `PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK`.
