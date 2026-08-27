# Gates: event security, control notices and evolution

Scope: Close correlation, webhook, catch-up, compatibility and retention gaps without claiming exactly-once delivery.

- [x] E1: External event, causation and operation handles are application/subscription scoped and stable only inside their delivery scope; canonical internal IDs never cross that boundary.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: structurally consistent across declared consumers/
  EVIDENCE: `event-delivery-security-and-control-notices.md` keeps `DomainEventId` internal, defines per-subscription event/resource/stream/revision/sequence/cursor coordinates and (`source`, `id`) uniqueness; its non-correlation/retry fixtures cover two recipients, one-subscription retry and a shared endpoint. Declared-consumer checker passed.

- [x] E2: Signed delivery binds unpredictable subscription/delivery IDs, exact components/parameters/algorithm and trusted public-target reconstruction; receiver dedupe uses the same scope.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: structurally consistent across declared consumers/
  EVIDENCE: The event-delivery card fixes label `ratahq-webhook`, `ed25519`, ordered covered components, required parameters, `subscription_id`/`delivery_id` headers, scoped inbox keys, and registered-public-target reconstruction with authenticated proxy metadata. Declared-consumer checker passed.

- [x] E3: Signing metadata trust, rotation/revocation/compromise and endpoint SSRF/redirect/DNS/size/time protections are explicit.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: structurally consistent across declared consumers/
  EVIDENCE: The event-delivery card’s signing-metadata section defines issuer, endpoint, schema, trust anchor, a 300-second maximum cache, epoch rollback, rotation overlap, revocation and compromise; its hostile-destination section requires per-connection full-answer classification/pinning, TLS host validation, no redirects/credentials/proxy rerouting and finite connect/TLS/first-byte/total/header/body limits. Declared-consumer checker passed.

- [x] E4: Ordinary data catch-up and minimized mandatory lifecycle/control notices have separate authority, capacity, acknowledgement, retry, expiry and post-revocation rules.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check event-evolution
  EXPECT: /EVENT AND EVOLUTION MODEL: structurally consistent across declared consumers/
  EVIDENCE: The independent lifecycle/control-notice section denies ordinary catch-up after revocation, defines domain decision versus delivery ownership, minimized negative-only payload, seven notice states, reserved capacity, acknowledgement-versus-remedy, retry/dead-letter/expiry and application-deletion handling. Declared-consumer checker passed.

- [x] E5: Compatibility, explicit new-event enrollment, observable gap reconciliation and purpose-bounded schema-coordinate retention cover errors, events, privacy/authority tightening, identity scope, limits and emergency retirement; negative fixtures are mutation-tested.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: Every wildcard resolves to a frozen versioned explicit set; future types require authorized revision. Public resource revision, declared stream/contiguous sequence, scoped cursor/watermark, no-advance-across-gap, bounded catch-up, current-state/tombstone/unavailable, current authorization and independent control handling are defined. Cross-card/additive mutations pass within the 45-case suite.
