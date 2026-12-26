---
name: ratahq
description: Integrate external applications with RataHQ — the typed trust-ledger service with Ed25519 private_key_jwt auth, append-only contribution records, canonical platform evidence intake, exact-rational contextual trust opinions, and WebMCP browser verification.
---

# RataHQ Integration Skill

Use this skill whenever integrating an application with **RataHQ** (Production Consumer API v1: `api/production-consumer-v1/`).

> **Core philosophy:** RataHQ is a durable, scoped trust ledger — **not** a universal human reputation score. Records are scoped assertions + lifecycle events; trust opinions are contextual, exact-rational assessments with explicit uncertainty and abstentions.

---

## 1. Non-Negotiable Wire Rules (`/api/v1`)

1. **Path prefix is `/api/v1` only.** `/v1` was a pre-release path and is never an alias.
2. **`Idempotency-Key` is a header on every consequential write — NEVER a body field.**
   - Length: **22–128 URL-safe ASCII characters** (`A-Z`, `a-z`, `0-9`, `_`, `-`).
   - Entropy: **≥ 128 bits from a CSPRNG** (e.g. 16 random bytes as 32-char lowercase hex). Never use timestamps, counters, business IDs, or personal data.
   - Read-only POSTs (`/api/v1/token`, `/api/v1/history`, `/api/v1/history/detail`, `/api/v1/passport/trust-opinion`) **must not** send `Idempotency-Key`.
   - Same `Idempotency-Key` + identical payload replays `200`; conflicting payload returns `409 idempotency-conflict` (or `409 registration-decision-conflict` on decisions).
3. **Strict JSON & UTF-8 bounds:**
   - Unknown top-level fields are refused (`400 malformed-request`).
   - Present string fields must be non-empty bounded UTF-8.
   - Tenant, authority, role, and maintenance credentials never appear in request bodies — they are resolved server-side from the bearer token.
4. **Exact `lifecycleEvent.kind` wire enum (PascalCase):**
   - `Withdrawal | Correction | Supersession | Dispute | Revocation | Expiry | Finality`
   - Anything else (e.g. `reinstate`, `dispute`) is refused as `400 malformed-request`.
   - `Supersession` requires a distinct, active `replacement_claim_id`.
   - `Correction` must leave `replacement_claim_id` as `null`.
   - `Finality` means that your application no longer changes the claim. Its person can still dispute it, and while it is disputed you may withdraw it.
   - A disputed claim cannot be made final, and what replaces one is held as `disputed` too, so a final claim cannot replace one that was ever disputed.
   - A claim is replaced only once. After that, replace its replacement.
   - **No `Reinstate` verb exists.**
5. **Membership handles are 32 lowercase hex characters.** Never fabricate handles, never rename `demo_subject` aliases from `bootstrap-summary.json` into handles, and never send emails/phones/names as `account_ref`.
6. **Current state ≠ recorded state.** A `claim-submitted` business-history row shows state *at commit*; later lifecycle events may have changed it. Always check `/dispute-state` or current lifecycle state.

---

## 2. Authentication Ceremony (`Ed25519` `private_key_jwt` → `rt1_…`)

### Credential Custody (`0600`)
A workload credential file is JSON:
```json
{
  "client_id": "client-example",
  "key_id": "key-example-1",
  "seed": "<43-char unpadded base64url 32-byte Ed25519 seed>"
}
```
- Filesystem mode **must be `0600`** (owner read/write only). All official SDKs refuse looser permissions.
- **Never log, echo, commit, or embed the `seed` in browser storage.**

### Step 1: Mint a Single-Use EdDSA JWT Assertion
```text
header:  {"alg":"EdDSA","kid":"<key_id>","typ":"JWT"}
payload: {"iss":"<client_id>","sub":"<client_id>","aud":"<token_audience>","iat":<unix_now>,"exp":<unix_now + 120>,"jti":"<128-bit CSPRNG hex>"}
signing_input = base64url_nopad(header) + "." + base64url_nopad(payload)
assertion     = signing_input + "." + base64url_nopad(Ed25519.sign(seed, signing_input))
```
- `exp - iat` must be `≤ 300` seconds; keep clocks NTP-synced.
- `jti` is **single-use per client**. Replaying a `jti` returns `401 invalid-client`.

### Step 2: Exchange at `POST /api/v1/token`
```http
POST /api/v1/token HTTP/1.1
Content-Type: application/json

{
  "client_id": "<client_id>",
  "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
  "client_assertion": "<assertion>"
}
```
Response `200 OK`:
```json
{
  "access_token": "rt1_<64 hex>",
  "token_type": "Bearer",
  "expires_at": 1796562300,
  "scope": ["trust-submit"]
}
```
Cache the bearer token in memory and refresh at `expires_at - 30s`. On `429` (`assertion-replay-capacity-exhausted` or `access-token-capacity-exhausted`), back off rather than minting new assertions.

---

## 3. Official SDK Quickstarts

### TypeScript / Node.js 22+ (`sdk/typescript`)
Zero-dependency ESM + TypeScript declarations using native `node:crypto` and `fetch`.
```ts
import {
  Credential,
  RatahqClient,
  generateIdempotencyKey,
} from "@ratahq/consumer-sdk";

const credential = Credential.load("/run/secrets/ratahq-consumer.json"); // enforces 0600
const client = new RatahqClient({ origin: "https://ratahq.internal", credential });

// 1. Enrol an application-local account (stable opaque ID, never PII)
const enrolled = await client.enrolMember("member-042");
const subject = enrolled.result.membership_handle; // 32 lowercase hex

// 2. Fetch the application's derived platform handle (default anchor & verifier)
const { result: { platform_handle } } = await client.getPlatformHandle();

// 3. Submit platform evidence: pass the unsigned record, the client signs it
await client.submitEvidenceRecord({
  kind: "event",
  content: {
    event_id: "application-example:event-9c1d",
    envelope: {
      tenant_id: "tenant-example",
      application_id: "application-example",
      actor_handle: platform_handle, // the platform speaking as itself
      idempotency_key: generateIdempotencyKey(),
      key_epoch: 1,
      contexts: [{
        context_id: "marketplace-fulfillment",
        vocabulary_pack_id: "community-vocabulary",
        vocabulary_pack_version: 1,
      }],
      visibility: "purpose-bound-recipient",
      portability: "portable-passport-evidence",
      occurred_at: occurredAt,
      expires_at: expiresAt,
    },
    subject_handle: subject,
    room_id: "room-42",
    event_type: "helpful-answer",
    upstream_fact: "application-example:exchange-42",
  },
  provenance: {
    channel: "consumer-declaration",
    observation_opportunity_id: "room-42-session-7",
  },
  authority: { purposes: ["moderation"], conflicts: [], independence_dependencies: [] },
  protected_references: [],
  retention: "retained-until-expiry",
});

// 4. Read a contextual trust opinion (read-only POST, no Idempotency-Key)
const opinion = await client.getTrustOpinion({
  subject,
  context_id: "marketplace-fulfillment",
  view: "community",
  owner_presentation_grant_id: grantId,
  purpose: "living_record",
  recipient: "app-consumer",
  period: { starts_at_unix_seconds: periodStart, ends_at_unix_seconds: periodEnd },
});

// ALWAYS check abstentions before reading any numeric values!
if (opinion.result.abstentions.length > 0) {
  // Withheld — render explicit abstention reason, NEVER 0 or distrust
}
```

### Python 3.12+ (`sdk/python`)
Uses stdlib `urllib.request` + `cryptography`.
```python
from ratahq_consumer import (
    Credential,
    RatahqClient,
    sign_evidence_record,
    sign_evidence_transition,
)

credential = Credential.load("/run/secrets/ratahq-consumer.json")  # enforces 0600
client = RatahqClient(origin="https://ratahq.internal", credential=credential)

enrolled = client.enrol_member("member-042")
subject = enrolled["result"]["membership_handle"]

platform_handle = client.get_platform_handle()["result"]["platform_handle"]

opinion = client.get_trust_opinion({
    "subject": subject,
    "context_id": "marketplace-fulfillment",
    "view": "community",
    "owner_presentation_grant_id": grant_id,
    "purpose": "living_record",
    "recipient": "app-consumer",
    "period": {
        "starts_at_unix_seconds": period_start,
        "ends_at_unix_seconds": period_end,
    },
})
if opinion["result"]["abstentions"]:
    # Handle withheld values explicitly; never coerce to 0
    ...
```

### Elixir (`sdk/elixir`)
Pure OTP `:crypto` + `:json` + Mint streaming HTTP.
```elixir
{:ok, creds} = RatahqConsumer.Credentials.load("/run/secrets/ratahq-consumer.json")
{:ok, session} = RatahqConsumer.Session.start_link(
  origin: "https://ratahq.internal",
  credentials: creds,
  cacertfile: "/etc/ratahq/edge-root.crt"
)

{:ok, %{"result" => %{"membership_handle" => subject}}} =
  RatahqConsumer.Session.enrol_member(session, "member-042",
    idempotency_key: RatahqConsumer.Session.idempotency_key()
  )

{:ok, opinion} = RatahqConsumer.Session.get_trust_opinion(session, %{
  "subject" => subject,
  "context_id" => "marketplace-fulfillment",
  "view" => "community",
  "owner_presentation_grant_id" => grant_id,
  "purpose" => "living_record",
  "recipient" => "app-consumer",
  "period" => %{
    "starts_at_unix_seconds" => period_start,
    "ends_at_unix_seconds" => period_end
  }
})
```

### Rust (`engine/ratahq-consumer-client` & `ratahq-consumer` CLI)
> **Warning:** `ratahq-consumer` is the consumer client CLI; `ratahq-cli` is the offline operator/trust-math CLI. Never conflate them.

```sh
# Generate a 0600 workload credential
ratahq-consumer key generate --client-id client-app --key-id key-1 --output consumer.json

# Submit typed claim / lifecycle / evidence / trust opinion
ratahq-consumer submit-typed-claim --base-url "$ORIGIN" --credential consumer.json \
  --input claim.json --owner-presentation-grant-id "$GRANT_ID" --expected-participation-epoch 1
ratahq-consumer submit-lifecycle-event --base-url "$ORIGIN" --credential consumer.json \
  --input event.json --expected-participation-epoch 1
ratahq-consumer sign-evidence-record --credential consumer.json --input record.json
ratahq-consumer submit-evidence-record --base-url "$ORIGIN" --credential consumer.json \
  --input record.json
ratahq-consumer get-trust-opinion --base-url "$ORIGIN" --credential consumer.json \
  --input opinion.json
ratahq-consumer get-passport-projection --base-url "$ORIGIN" --credential consumer.json \
  --subject "$MEMBERSHIP_HANDLE" --owner-presentation-grant-id "$GRANT_ID" \
  --purpose living_record --recipient app-consumer --period-start 1700000000 --period-end 1800000000
```
In Rust library code, use `ConsumerClient::{submit_typed_claim, submit_lifecycle_event, submit_evidence_record, submit_evidence_transition, get_trust_opinion, get_passport_projection, get_history}` and `sign_evidence_content` / `canonical_evidence_*_content`.

---

## 4. Memberships & Unclaimed State

- `POST /api/v1/memberships` with `{"account_ref": "<1-128 ASCII [A-Za-z0-9._-]>"}` and `Idempotency-Key` header enrols a user and returns `{"result": {"membership_handle": "<32 hex>", "state": "unclaimed", "created": true|false}}`.
- `GET /api/v1/memberships/{handle}` reads `state` and `lifecycle` (`provisional | active | restricted | suspended | leaving | terminated | superseded | tombstoned`). `state` is `unclaimed`, `operator-declared` (set up directly by the RataHQ operator) or `claimed` (its person accepted a claim link). Unknown and foreign handles collapse to `422 membership-not-admitted`.
- `POST /api/v1/memberships/{handle}/invitations` issues a single-delivery `inv1_…` (24 h) first-binding invitation. It is only for a first sign-in; a member who signed in before, or is suspended, is `membership-not-admitted`.
- **Unclaimed boundary:** An enrolled member starts `unclaimed` (counts inside this application with a provisional budget). A sign-in through the platform's own provider, including an invitation, does not claim it or open cross-platform use.

---

## 5. Platform Evidence Intake & Canonical Signing

- **Endpoints:** `POST /api/v1/evidence/records` (7 record kinds) and `POST /api/v1/evidence/transitions` (7 lifecycle verbs).
- **Platform handle:** Call `GET /api/v1/evidence/platform-handle` (never compute by hand). The application speaks as itself by naming its platform handle as the actor of submitted evidence.
- **Identifiers:** Every evidence identifier starts with `<application_id>:`.
- **Canonical signing:** Sign the canonical `content` bytes defined in `api/production-consumer-v1/README.md` with the workload's registered Ed25519 key at its current `key_epoch`, and set the HTTP `Idempotency-Key` header equal to the signed wire's own `idempotency_key`. Always use the SDK helpers (`signEvidenceRecord`, `sign_evidence_record`, `sign_evidence_content`, `Session.submit_evidence_record/2`).

---

## 6. Contextual Trust Opinions, Abstentions & Founding Law 8

`POST /api/v1/passport/trust-opinion` works out of the box with zero configuration using RataHQ's built-in counting rules (`ratahq-trust-defaults/1`), with the application's platform handle as default anchor and verifier.

### Mandatory Interpretation Rules
1. **Read `abstentions` FIRST.** An abstention withholds numeric values — it is **NOT** `0` and **NOT** distrust. Absent fields must stay absent in UI and downstream logic.
   - A `community` view with no platform attestation yet answers `no-platform-attestation`; a `personal` view works from the first signal.
   - A configured governor override (`ratahq-trust-release/1`) that cannot serve answers `release-unavailable`.
2. **Never turn a trust opinion into a universal person score.** It is bound to one `(subject, context_id, view)` with uncertainty (`expected`, `lower_bound`, `band`) and provenance. Never merge it with the direct-evidence Passport projection into one number.
3. **Founding Law 8 — Cross-Application Bootstrap Transition (sharing between applications is not published yet: naming another application in `sources` is refused with `422 owner-presentation-refused`):**
   - When a member arrives from another application with cross-application provenance, borrowed trust decays deterministically as direct local experience accumulates (`borrowed_factor` progression: `1/2 → 1/4 → 1/10`).
   - Inspect `sources` and `is_platform` lineage in the response to distinguish direct platform experience from cross-application bootstrap evidence.
4. **Governor-Signed Overrides Only:** Never fabricate a `ratahq-trust-release/1` or invent anchor handles. Parameter tuning uses the offline LLM Parameter Advisor (`ratahq-cli trust-health`, `trust-simulate`, `trust-shadow-diff`) where `governance_gate.auto_apply_permitted` is always `false` and activation requires a continuity-governor cryptographic signature.

---

## 7. Browser Verification via WebMCP & `window.__ratahqAgent`

RataHQ's browser surfaces (`/`, `/workbench`, `/join`, `/consumer`, `/operator`, and `/me`) are built with `@ui-sdk/react` and expose structured agent control without screenshots:

- **WebMCP:** Registered automatically via `navigator.modelContext` / `document.modelContext`.
- **Direct handle:** `window.__ratahqAgent` provides `snapshot()` (accessible tree of labeled controls, values, and states) and `act(...)` (switch tabs, fill drafts, run read-only lookups and simulations).
- **Non-bypassable safety boundaries:**
  - `data-agent-confirm="<consequence>"`: Every consequential mutation (submitting claims/evidence, approving registrations, rotating keys, accepting claim links, filing disputes) triggers an accessible human confirmation dialog; agents can draft payloads and prepare forms, while humans confirm execution.
  - `data-agent-secret`: Credential JSON uploads and operator tokens never leak into `snapshot()`.
  - `data-agent-hidden`: Recovery codes and newly generated private seeds are completely invisible to `snapshot()`.

Use `/workbench` (with `bootstrap-summary.json`) to test the claim → lifecycle → dispute → projection loop, and `/consumer` to test your real `0600` workload credential end-to-end.
