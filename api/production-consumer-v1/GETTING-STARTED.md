# Getting started: consumer integration

This is the shortest correct path from credentials to a first authenticated
call. The full contract is `openapi.json`; semantics and edge rules are in
`README.md` in this directory.

## What onboarding gives you

The operator onboards your application through the management plane and hands
you, over a secure channel:

- a **credential file** — JSON with `client_id`, `key_id`, and `seed`
  (base64url, 32 bytes, your Ed25519 private key material),
- the **public origin** (for example `https://ratahq.internal`),
- the **token audience** (for example `https://ratahq.internal/api/v1/token`),
- an **owner presentation grant id** — required on typed-claim submissions,
- the **expected participation epoch** — required on lifecycle events.

The seed is the only secret. It never appears in a request — you sign with it.
Store it like a private key: filesystem permission `0600`, owned by the workload
identity, never logged, never committed. The Rust reference client refuses to
load a credential file that grants any group or other permission.

The operator may provision members with `ratahq-api seed --file <seed.json>`. A workload can also
enrol its own application users through `POST /api/v1/memberships` after exchanging its assertion
for a token; that narrow route never links an account to an existing person or establishes human
consent. Claim and projection subjects are application-scoped membership handles: exactly 32
lowercase hexadecimal characters. Canonical person IDs and URI-shaped subject strings are not
accepted. Obtain the owner's purpose-, recipient-, and period-bound authorization before
submitting or presenting their records. Handles in OpenAPI examples are illustrative, not
provisioned identities.

## Step 1 — sign a client assertion

The token endpoint takes a self-signed JWT. Shape, exactly:

```
header:  {"alg": "EdDSA", "kid": "<key_id>", "typ": "JWT"}
payload: {"iss": "<client_id>", "sub": "<client_id>",
          "aud": "<token audience>",
          "iat": <unix now>, "exp": <unix now + up to 300>,
          "jti": "<unique random per assertion>"}
sign Ed25519 over: base64url(header) + "." + base64url(payload)
assertion = signing_input + "." + base64url(signature)
```

Constraints the service enforces: `exp - iat` may not exceed 300 seconds and
`iat` must be recent (max authentication fact age is 300 s — keep your clock
NTP-synced); `jti` is **single-use per client** — replaying one is an
authentication failure and returns `401 invalid-client` like every other bad
assertion; a `429` at this endpoint is only the bounded issuance capacity
(`assertion-replay-capacity-exhausted` or `access-token-capacity-exhausted`),
which means back off rather than mint new assertions; all base64url is
unpadded.

Reference in every supported language lives in the repo: the Rust client at
`engine/ratahq-consumer-client/src/lib.rs`, the Elixir package at `sdk/elixir`,
the TypeScript/Node.js package at `sdk/typescript`, and the Python package at
`sdk/python` implement exactly this ceremony. (Note: `engine/ratahq-cli` is
the engine's offline operator tool — manifests, rosters, scores — not the
consumer client; `engine/ratahq-consumer-client` builds the `ratahq-consumer`
binary.)

## What provisioning hands you back

For local/demo stacks, `ratahq-api seed` emits a `bootstrap-summary.json`
alongside the credential — it carries `owner_presentation_grant_id`,
`expected_participation_epoch`, `demo_context_ref`, `demo_recipient`,
`demo_purpose`, and the demo period bounds. Hand that file to the integrating
team: the workbench's bindings step loads it directly, and every field above
is one of its keys. `demo_subject` inside it is a display alias
(`subject-demo-alex`), *not* the membership handle — the handle comes from the
membership operation output.

## Step 2 — exchange the assertion for a token

```sh
curl -sS -X POST "$ORIGIN/api/v1/token" \
  -H 'Content-Type: application/json' \
  -d '{
    "client_id": "<client_id>",
    "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
    "client_assertion": "<assertion>"
  }'
```

Success is `200` with:

```json
{"access_token": "rt1_<64 hex>", "token_type": "Bearer",
 "expires_at": <unix>, "scope": ["trust-submit"]}
```

Cache the token and refresh it early — the reference client renews at
`expires_at - 30s`. Every failure is `application/problem+json` with a code
from `problem-types.json`; authentication failures deliberately collapse to
`invalid-client` / `invalid-token` regardless of cause, so do not retry
different credential shapes to probe the reason — check the credential, the
audience, and your clock instead.

## Step 3 — add your users

Your first authenticated call can enrol the users of your application. `account_ref` is your
stable, application-local identifier for one account: 1–128 ASCII letters, digits, `.`, `_`, or
`-`, starting and ending with a letter or digit. Do not send an email address, phone number,
display name, or access token. The service creates an application-scoped member and returns the
membership handle; save that exact handle for later calls. The same account always returns the
same handle. `created` is `false` when that account already has a non-terminal membership, even
when you use a new idempotency key.

A new member's `state` is `unclaimed`. That means RataHQ knows the member only
through this application; its signals count there at once, with a provisional budget. A login
through your own provider, including an invitation redemption, does not claim the member or allow
cross-application use. An account that already has a membership reports the state it has, which can
also be `operator-declared` or `claimed`. The separate `lifecycle` field in a
membership read is one of `provisional`, `active`, `restricted`, `suspended`, `leaving`,
`terminated`, `superseded`, or `tombstoned`.

```sh
# Use a fresh 22–128 character URL-safe CSPRNG key (at least 128 bits).
curl -sS -X POST "$ORIGIN/api/v1/memberships" \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -H "Idempotency-Key: $MEMBERSHIP_IDEMPOTENCY_KEY" \
  -d '{"account_ref":"member-042"}'
# The key belongs in the header only. Save result.membership_handle verbatim.

curl -sS "$ORIGIN/api/v1/memberships/<membership-handle>" \
  -H "Authorization: Bearer $TOKEN"
```

The Rust client wraps the same routes and generates an idempotency key when you omit one:

```sh
ratahq-consumer enrol-member \
  --base-url "$ORIGIN" --credential consumer.json --account-ref member-042
ratahq-consumer get-membership \
  --base-url "$ORIGIN" --credential consumer.json --membership-handle "$MEMBERSHIP_HANDLE"
```

In the Rust library, use `ConsumerClient::enrol_member(account_ref, idempotency_key)` and
`ConsumerClient::get_membership(handle)`. The Elixir SDK exposes
`Session.enrol_member(session, account_ref, idempotency_key: ...)` and
`Session.membership(session, handle)` (`get_membership/2` is also available).

Both routes require the workload's `trust-submit` scope. The POST requires exactly one
`Idempotency-Key`; the GET does not. Unknown, foreign, and platform handles all return the same
`422 membership-not-admitted` response. Capacity exhaustion returns the typed retry-later problem
`503 registration-capacity-exhausted` with `Retry-After`; back off and retry. This sealed snapshot
capacity limit also applies to general authority mutations. Declared account keys remain reserved
after departure or ambiguous split; if no current membership resolves, the platform cannot enrol
the account again in this step.

## Step 4 — call the API

All calls carry `Authorization: Bearer rt1_…`. Consequential calls also carry
`Idempotency-Key` (22–128 URL-safe chars, ≥128 bits from your CSPRNG — a
UUIDv4 or 24 random bytes base64url-encoded qualifies; never a business id or
timestamp).

```sh
# Submit a typed claim (idempotency key + grant + epoch headers required)
curl -sS -X POST "$ORIGIN/api/v1/contribution/typed-claims" \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -H "Idempotency-Key: $(openssl rand -base64 24 | tr '+/' '-_' | tr -d '=')" \
  -H "Owner-Presentation-Grant-Id: <grant id>" \
  -H "Expected-Participation-Epoch: <epoch>" \
  -d @claim.json        # schema: schemas/typed-claim-request.schema.json

# Submit a lifecycle event (no grant header; the rest of the ceremony matches)
curl -sS -X POST "$ORIGIN/api/v1/contribution/lifecycle-events" \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -H "Idempotency-Key: <fresh key>" \
  -H "Expected-Participation-Epoch: <epoch>" \
  -d @event.json

# Read a subject's passport projection — the five bindings are required
# query fields; purpose ∈ living_record | standing_evidence | safety
curl -sS "$ORIGIN/api/v1/passport/subjects/<membership-handle>/projection\
?owner_presentation_grant_id=<grant id>\
&purpose=living_record\
&recipient=<url-encoded recipient id>\
&period_starts_at_unix_seconds=<start>\
&period_ends_at_unix_seconds=<end>\
&limit=50" \
  -H "Authorization: Bearer $TOKEN"
# next page: append &after_claim_id=<previous response's next_cursor>

# Read a claim's dispute state
curl -sS "$ORIGIN/api/v1/contribution/claims/<url-encoded-claim>/dispute-state" \
  -H "Authorization: Bearer $TOKEN"
```

Claim identifiers remain opaque UTF-8 and may be URI-shaped (`example://...`). Encode each
claim identifier as **one** percent-encoded path segment — `%2F` inside an ID must stay encoded;
never split on `/`. Membership handles have their separate 32-hex profile.

To select another application, add `sources=application-a,application-b` (at
most eight). Two independent authorizations then apply. Your own scope is
authorized either by a standalone grant registered under your application and
the presented `owner_presentation_grant_id`, or by your admitted claims whose
consent fields match those bindings exactly. Every named source application's
scope is authorized only by a standalone grant that source registered through
`POST /api/v1/passport/grants` under its own credential, keyed by its own
application and active membership handle for the same person, carrying the
same grant id, purpose, recipient, and a period containing the request.
Identity linkage or a source claim's consent fields alone never authorize
cross-application disclosure. Follow emitted cursors unchanged.
Missing, inactive, cross-tenant, and unconsented source memberships all return
the same `422 owner-presentation-refused` problem. A refusal does not reveal
whether the person belongs to a named source application.

## Owner consent grants

Standalone grants are registered and maintained by the owning application
through `/api/v1/passport/grants`, never by the reading consumer:

```sh
# Register consent for your membership handle (grant id is a required header)
curl -sS -X POST "$ORIGIN/api/v1/passport/grants" \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -H "Idempotency-Key: <fresh key>" \
  -H "Owner-Presentation-Grant-Id: <grant id>" \
  -d '{
    "subject": "<membership handle>",
    "purpose": "living_record",
    "recipient": "<recipient id>",
    "period_starts_at_unix_seconds": <start>,
    "period_ends_at_unix_seconds": <end>,
    "expected_consent_revision": 0
  }'

# Inspect: returns {"consent_revision": <n>, "grant": <object or null>}
curl -sS "$ORIGIN/api/v1/passport/grants/<grant id>?subject=<membership handle>" \
  -H "Authorization: Bearer $TOKEN"
```

`expected_consent_revision` is a compare-and-swap on the membership's consent
revision: it is `0` before the first effective grant mutation, every effective
mutation (register, supersede, narrow, withdraw) advances it by one, and a
stale value is refused as `409 owner-presentation-revision`. Read it from the
inspect response before any mutation; never guess. An identical live replay
returns the current revision without advancing it, so retries are safe.

Lifecycle routes take `Idempotency-Key` and the grant id in the path:

- `POST /api/v1/passport/grants/{id}/withdraw` — body `{subject,
  expected_consent_revision}`; revokes consent and remains available while
  the membership is suspended or terminal.
- `POST /api/v1/passport/grants/{id}/supersede` — same body as registration;
  replaces the terms wholesale and binds them to the current active
  membership epochs.
- `POST /api/v1/passport/grants/{id}/narrow` — body `{subject,
  expected_consent_revision, period_starts_at_unix_seconds,
  period_ends_at_unix_seconds}` naming a strict subinterval; purpose and
  recipient cannot change and narrowing never revives an invalidated grant.

Two invariants to plan around. **Period containment is strict**: a read or
submission is authorized only when the grant's period fully contains the
requested interval — a wider request is refused, never clipped, so size the
grant for the largest intended period. **Membership epochs invalidate**:
grants bind the membership and binding epochs live at registration, and any
membership transition — suspend, reactivate, supersede, terminate — advances
them, so a pre-transition grant satisfies no further read and the owner must
reconsent through supersede (or a fresh grant) under the current epochs.

Finally, `recipient` and other bounded text fields are measured in **UTF-8
encoded bytes, at most 512** — not 512 characters. The schema `maxLength`
is only a code-point ceiling; the service enforces the byte bound, so a
multi-byte-heavy string may refuse below 512 characters.

## Errors and retry posture

Every non-2xx body is `application/problem+json` with a stable `code` from
`problem-types.json`, a `request_id` for support, and a `type` URI. Codes are a
closed registry — handle the codes, not the prose. `429` means back off;
`401`/`403` mean fix credentials or authority, not retry. `409
owner-presentation-revision` means the consent revision moved — re-inspect
and resubmit, do not blind-retry. `503 dependency-unavailable` is retryable:
resend the identical request with the same `Idempotency-Key`. When it
carries a `Retry-After` header, the write provably did not take effect;
wait that many seconds first.

## Client libraries

- **Rust**: `engine/ratahq-consumer-client` — credential loading, assertion
  signing, token cache with early refresh, typed calls, bounded responses.
  The reference implementation of this ceremony.
- **Elixir**: `sdk/elixir` — the first-party Elixir client for this contract.
- **TypeScript / Node.js**: `sdk/typescript` — zero-dependency ESM client
  (Node 22+ native Ed25519 `node:crypto` + `fetch`, with `.d.ts` types).
- **Python**: `sdk/python` — first-party Python 3.12+ client for this contract.
- **Everything else**: generate the transport from `openapi.json`
  (openapi-generator or your stack's equivalent) and implement the ~30 lines of
  assertion signing per Step 1.
