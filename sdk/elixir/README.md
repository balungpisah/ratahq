# ratahq_consumer

Thin first-party Elixir client for the RataHQ `production-consumer-v1`
API — the client the Wala integration uses. Ed25519 signing is OTP `:crypto`, JSON is `:json`, and Mint provides streaming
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

`Session.request/5` is the authenticated escape hatch for contract
routes not yet wrapped. Tests inject `:transport` and `:now`, so the
unit tests need no external service. Transport regressions use loopback TCP/TLS servers.

## Status

Supports the endpoints Wala's first integration needs: typed claims,
lifecycle events, dispute state, passport projection, operation status.
Add routes through `Session.request/5` or extend the module as new
consumers need them.
