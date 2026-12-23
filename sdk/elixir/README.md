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

{:ok, member} =
  RatahqConsumer.Session.enrol_member(session, "member-042",
    idempotency_key: RatahqConsumer.Session.idempotency_key()
  )

{:ok, member_state} =
  RatahqConsumer.Session.membership(session, member["result"]["membership_handle"])

subject = member["result"]["membership_handle"]

# With provisioned presentation bindings:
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

Send `verifying_key` to the authority operator with your `application_id`. Provisioning comes
back as a `bootstrap-summary.json` (grant, expected epoch, context ref and demo bindings) — the
same file the workbench accepts. The membership handle itself comes from operator provisioning
or `Session.enrol_member/3` and is not in that summary.

`Session.enrol_member/3` accepts a stable application-local `account_ref`, returns its
application-scoped membership handle, and reports the membership's `state`: `"unclaimed"` for a new
member, otherwise the one it has (`"operator-declared"` or `"claimed"`). The
same reference returns the current non-terminal membership's handle, including after its
declaration binding is unlinked. Governed merge/split may change the current membership. A login
through the application's own provider does not claim it or
enable cross-application use. `Session.membership/2` (also `Session.get_membership/2`) reads the membership's current lifecycle
for the caller's application. `Session.get_trust_opinion/2` posts the contract's JSON request to
`/api/v1/passport/trust-opinion` as a read, without an idempotency key; inspect abstentions before
using any values. A membership handle has 32 lowercase hexadecimal characters and
is not a canonical person ID. Workload credentials do not establish human consent.
Historical declared accounts remain reserved after departure or an ambiguous split; if no current
membership resolves, workload enrolment cannot create a replacement in this step.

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

### Submitting evidence

`Session.submit_evidence_record/2` and `Session.submit_evidence_transition/2` sign evidence with
the session credential's key (the key its token assertions use) and post it to
`/api/v1/evidence/records` and `/api/v1/evidence/transitions`:

```elixir
{:ok, %{"result" => receipt}} =
  RatahqConsumer.Session.submit_evidence_record(session, %{
    "kind" => "assessment",
    "content" => %{
      "assessment_id" => "application-example:assessment-7f3a",
      "envelope" => %{
        "tenant_id" => "tenant-example",
        "application_id" => "application-example",
        "actor_handle" => actor_handle,
        "idempotency_key" => RatahqConsumer.Session.idempotency_key(),
        "key_epoch" => 1,
        "contexts" => [
          %{"context_id" => "moderation-context",
            "vocabulary_pack_id" => "community-vocabulary",
            "vocabulary_pack_version" => 1}
        ],
        "visibility" => "purpose-bound-recipient",
        "portability" => "portable-passport-evidence",
        "occurred_at" => occurred_at,
        "expires_at" => expires_at
      },
      "subject_handle" => subject_handle,
      "meaning" => "observation",
      "direction" => "favorable",
      "upstream_fact" => "application-example:exchange-42"
    },
    "provenance" => %{"channel" => "consumer-declaration",
                      "observation_opportunity_id" => "room-42-session-7"},
    "authority" => %{"purposes" => ["moderation"], "conflicts" => [],
                     "independence_dependencies" => []},
    "protected_references" => [],
    "retention" => "retained-until-expiry"
  })
```

A transition takes `%{"content" => ..., "provenance" => ...}`. `RatahqConsumer.Evidence` writes the
content's canonical bytes (members in the schema's declared order, `contexts` sorted without
duplicates, absent optional members as `null`), signs them, and fills `content_digest`,
`signature_sha256`, and `signature_hex`; the `Idempotency-Key` header is the content's own
`idempotency_key`. Unknown, missing, or mistyped members are refused locally as
`{:invalid_evidence, message}`, where the message names the member. A 401 retry resends the same
signed body, so it is the same delivery; to redeliver after a lost response, submit the same
content (and so the same key) again.

To state what the platform knows first-hand as itself (a completed order, a staff role), use the
application's platform handle as the `actor_handle`: `RatahqConsumer.Evidence.platform_handle/2`
computes it from the tenant and application ids, and `Session.platform_handle/1` reads it from
`GET /api/v1/evidence/platform-handle`. It is accepted only as an actor; see the contract README,
"The platform handle".

`Session.request/5` is the authenticated escape hatch for contract routes not yet wrapped;
`Session.public_request/5` is its unauthenticated counterpart. Tests inject `:transport` and
`:now`, so the unit tests need no external service. Transport regressions use loopback TCP/TLS
servers.

## Status

Supports the membership (`enrol_member` / `membership` / `issue_membership_invitation`),
contribution, lifecycle, dispute-state, passport projection, live trust opinions
(`get_trust_opinion`), contextual passport (reliability derivation / room-moderation projection),
grant (register / inspect / withdraw / supersede / narrow), history and history-detail, evidence
record / transition submission and `platform_handle`, management-operation, registration-request,
and public registration-status endpoints of the v1 contract. Credential bootstrap (`generate` /
`verifying_key` / `save`) is pure Elixir — no Rust toolchain. Add routes through
`Session.request/5` or extend the module as new consumers need them.
