# Gates: event security, control notices and evolution

Scope: Close correlation, webhook, catch-up, compatibility and retention gaps without claiming exactly-once delivery.

- [x] E1: External event, causation and operation handles are application/subscription scoped and stable only inside their delivery scope; canonical internal IDs never cross that boundary.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: complete/
  EVIDENCE: `event-delivery-security-and-control-notices.md` “Authoritative records and identifier scopes” keeps `DomainEventId` internal, defines per-subscription CloudEvents/causal/operation aliases and (`source`, `id`) uniqueness; its three non-correlation/retry fixtures cover two recipients, one-subscription retry and a shared endpoint. Focused checker returned `EVENT AND EVOLUTION MODEL: complete` on 2026-08-28.

- [x] E2: Signed delivery binds unpredictable subscription/delivery IDs, exact components/parameters/algorithm and trusted public-target reconstruction; receiver dedupe uses the same scope.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: complete/
  EVIDENCE: The event-delivery card fixes label `ratahq-webhook`, `ed25519`, ordered covered components, required parameters, `subscription_id`/`delivery_id` headers, scoped inbox keys, and registered-public-target reconstruction with authenticated proxy metadata. Focused checker returned `EVENT AND EVOLUTION MODEL: complete`.

- [x] E3: Signing metadata trust, rotation/revocation/compromise and endpoint SSRF/redirect/DNS/size/time protections are explicit.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: complete/
  EVIDENCE: The event-delivery card’s signing-metadata section defines issuer, endpoint, schema, trust anchor, a 300-second maximum cache, epoch rollback, rotation overlap, revocation and compromise; its hostile-destination section requires per-connection full-answer classification/pinning, TLS host validation, no redirects/credentials/proxy rerouting and finite connect/TLS/first-byte/total/header/body limits. Security operations integrates the same fail-closed controls. Focused checker returned `EVENT AND EVOLUTION MODEL: complete`.

- [x] E4: Ordinary data catch-up and minimized mandatory lifecycle/control notices have separate authority, capacity, acknowledgement, retry, expiry and post-revocation rules.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: complete/
  EVIDENCE: The independent lifecycle/control-notice section denies ordinary catch-up after revocation, defines domain decision versus delivery ownership, minimized negative-only payload, seven notice states, reserved capacity, acknowledgement-versus-remedy, retry/dead-letter/expiry and application-deletion handling. Data-governance and incident-response cards preserve the narrow post-revocation duty. Focused checker returned `EVENT AND EVOLUTION MODEL: complete`.

- [x] E5: Compatibility and purpose-bounded schema-coordinate retention cover errors, events, privacy/authority tightening, identity scope, limits and emergency retirement; non-correlation and control-notice fixtures are mutation-tested.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: `api-schema-evolution-and-retention.md` classifies status/problem/retry/backoff/limit/identity/authority/event/ack changes, opt-in event types, behavior-breaking immediate security tightening, ordinary/emergency retirement and finite non-reconstructive record coordinates. `bash scripts/test_integration_protocol_repair_checks.sh` returned `INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK`; focused checker and `python3 scripts/okf_lint.py knowledge` returned complete/valid, and `git diff --check` passed on 2026-08-28.
