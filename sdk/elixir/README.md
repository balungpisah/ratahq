# ratahq_consumer

Thin first-party Elixir client for the RataHQ `production-consumer-v1` API.
Ed25519 signing is OTP `:crypto`, JSON is `:json`, and Mint provides streaming
HTTP transport. Each request owns a connection; slow API reads cannot queue token
mints. Redirects are returned to the caller without following them.

The authoritative contract is `api/production-consumer-v1/` in the RataHQ
repository — `openapi.json` for shapes, `problem-types.json` for the
closed error registry, `GETTING-STARTED.md` for the onboarding ceremony.

## What it implements

- Ed25519 client assertions (`EdDSA` JWT, 120-second lifetime, fresh
  single-use `jti` per assertion)
- Token exchange against `/api/v1/token`, cached in a `Session` process
  and refreshed 30 seconds before `expires_at`
- Typed `problem+json` errors — `code`, `status`, `type`, `request_id`
- Receive-time bounded responses (4 MiB body, 10 KiB headers) and contract-valid idempotency keys
- Pinned-CA TLS (`cacerts`/`cacertfile`); verification is never disabled,
  and `ssl_opts` accepts handshake tuning only — trust options such as
  `verify_fun` are refused
- Redirects are never followed; a 3xx is a typed error

## Usage

```elixir
{:ok, credentials} = RatahqConsumer.Credentials.load("consumer.json")

{:ok, session} =
  RatahqConsumer.Session.start_link(
    origin: "https://ratahq.internal",
    credentials: credentials,
    cacertfile: "edge-root.crt"
  )

{:ok, page} =
  RatahqConsumer.Session.projection(session, subject, [
    owner_presentation_grant_id: grant_id,
    purpose: "living_record",
    recipient: recipient_id,
    period_starts_at_unix_seconds: start,
    period_ends_at_unix_seconds: end_
  ], limit: 50)

{:ok, state} = RatahqConsumer.Session.dispute_state(session, claim_id)

{:ok, _} =
  RatahqConsumer.Session.submit_typed_claim(session, claim, grant_id, epoch,
    idempotency_key: RatahqConsumer.Session.idempotency_key()
  )
```

## Installation

Not on Hex yet — depend on the repo path or git source:

```elixir
{:ratahq_consumer, git: "https://github.com/balungpisah/ratahq.git", sparse: "sdk/elixir"}
```

`{:ratahq_consumer, path: "../ratahq/sdk/elixir"}` for a local checkout.

## Getting a credential

Pure Elixir, no Rust toolchain needed:

```elixir
{:ok, creds} = RatahqConsumer.Credentials.generate(client_id, key_id)
verifying_key = RatahqConsumer.Credentials.verifying_key(creds)   # hand to onboarding
:ok = RatahqConsumer.Credentials.save(creds, "consumer.json")    # 0600, never overwrites
```

Send `verifying_key` to the authority operator with your `application_id`.
Provisioning comes back as a `bootstrap-summary.json` (handle, context_ref,
owner-presentation-grant, expected epoch) — the same file the workbench accepts.


`subject` is the active, application-scoped membership handle supplied by trusted operator
provisioning: 32 lowercase hexadecimal characters, not a canonical person ID. Workload
credentials do not create identities or establish human consent.

For explicitly authorized cross-application selection, pass `sources: ["source-application"]`
alongside `limit` in the projection options. Every source application must first register its
own standalone presentation grant for its membership handle and the same grant ID, purpose,
recipient, and period. Identity linkage and source claim fields alone do not authorize access.
Each source must be a canonical application ID (1–128 ASCII `[A-Za-z0-9._-]`, starting and
ending alphanumeric), at most eight; anything else is refused locally as `{:invalid_sources, _}`.
An absent or empty `sources` option is omitted from the request.

Continue with `after_claim_id: page["next_cursor"]` until `next_cursor` is `nil`. The cursor is
opaque and orders complete application/claim keys; do not replace it with a local claim ID.

`Session.derive_reliability/2` and `Session.project_room_moderation/2` post contextual passport
requests with the workload bearer.

`Session.issue_status_challenge/2` and `Session.check_registration_status/2` are public
registration-status calls: they accept a session or a `%RatahqConsumer.Client{}`, send no
`Authorization` header, and never exchange a workload token. Bodies are closed maps (string or
atom keys) validated locally — canonical `application_id`/`key_id`, canonical unpadded base64url
`verifying_key`, bounded control-free `challenge_id` and three-segment `proof` — and refused as
`:invalid_registration_status_request` before anything is sent. The proof is caller-signed;
the SDK does not sign or verify it.

`Session.request/5` is the authenticated escape hatch for contract routes not yet wrapped;
`Session.public_request/5` is its unauthenticated counterpart. Tests inject `:transport` and
`:now`, so the unit tests need no external service. Transport regressions use loopback TCP/TLS
servers.

## Status

Supports the contribution, lifecycle, dispute-state, passport projection, contextual passport
(reliability derivation / room-moderation projection), grant (register / inspect / withdraw /
supersede / narrow), history and history-detail, management-operation, registration-request, and
public registration-status endpoints of the v1 contract. Credential bootstrap (`generate` /
`verifying_key` / `save`) is pure Elixir — no Rust toolchain. Add routes through
`Session.request/5` or extend the module as new consumers need them.
