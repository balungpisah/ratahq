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
NTP-synced); `jti` is **single-use per client** — replaying one returns
`429`; all base64url is unpadded.

Reference in every supported language lives in the repo: the Rust client at
`engine/ratahq-consumer-client/src/lib.rs` implements exactly this ceremony.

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
 "expires_at": <unix>, "scope": ["..."]}
```

Cache the token and refresh it early — the reference client renews at
`expires_at - 30s`. Every failure is `application/problem+json` with a code
from `problem-types.json`; authentication failures deliberately collapse to
`invalid-client` / `invalid-token` regardless of cause, so do not retry
different credential shapes to probe the reason — check the credential, the
audience, and your clock instead.

## Step 3 — call the API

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

# Submit a lifecycle event (same header set)
curl -sS -X POST "$ORIGIN/api/v1/contribution/lifecycle-events" \
  -H "Authorization: Bearer $TOKEN" \
  -H "Idempotency-Key: <fresh key>" \
  -H "Expected-Participation-Epoch: <epoch>" \
  -d @event.json

# Read a subject's passport projection — the five bindings are required
# query fields; purpose ∈ living_record | standing_evidence | safety
curl -sS "$ORIGIN/api/v1/passport/subjects/<url-encoded-subject>/projection\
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

Identifiers are opaque UTF-8 and may be URI-shaped (`example://...`). Encode
each identifier as **one** percent-encoded path segment — `%2F` inside an id
must stay encoded; never split on `/`.

## Errors and retry posture

Every non-2xx body is `application/problem+json` with a stable `code` from
`problem-types.json`, a `request_id` for support, and a `type` URI. Codes are a
closed registry — handle the codes, not the prose. `429` means back off;
`401`/`403` mean fix credentials or authority, not retry. `503
dependency-unavailable` is retryable: resend the identical request with the
same `Idempotency-Key`. When it carries a `Retry-After` header, the write
provably did not take effect; wait that many seconds first.

## Client libraries

- **Rust**: `engine/ratahq-consumer-client` — credential loading, assertion
  signing, token cache with early refresh, typed calls, bounded responses.
  The reference implementation of this ceremony.
- **Elixir**: `sdk/elixir` — the first-party client for the Wala integration.
- **Everything else**: generate the transport from `openapi.json`
  (openapi-generator or your stack's equivalent) and implement the ~30 lines of
  assertion signing per Step 1.
