# Consumer integration

## The contract is the source of truth

[`api/production-consumer-v1/`](../api/production-consumer-v1/) packages the
public surface: [`openapi.json`](../api/production-consumer-v1/openapi.json)
(3.1.2), per-request JSON schemas, the closed
[`problem-types.json`](../api/production-consumer-v1/problem-types.json)
registry, and positive/negative/boundary fixtures.
`scripts/production-consumer/check-public-contract.sh` keeps the package
internally consistent.

## Onboarding ceremony

[GETTING-STARTED](../api/production-consumer-v1/GETTING-STARTED.md) is the
shortest correct path: credential file (`client_id`, `key_id`, Ed25519
`seed`) → signed client assertion (`EdDSA` JWT, ≤300s, single-use `jti`) →
`POST /api/v1/token` → `rt1_…` bearer → authenticated calls with
`Idempotency-Key` (and `Owner-Presentation-Grant-Id` /
`Expected-Participation-Epoch` where the contract requires).

## Rules decided but not built

The owner decided these on 2026-12-23. They will apply to every product. Plan for them, but do
not code against them yet. The [decision record](../knowledge/passport/person-control-decisions-2026-12-23.md)
has the details.

- Once a person agrees to share, your product cannot stop facts about them from counting in
  another product's opinion. The other product will not receive the facts. Safety reports never
  travel, and facts already sent as staying in your product stay there. RataHQ will set a narrow
  rule for facts that would expose another person.
- When a person disputes a fact, it is set aside at once. You have 14 days to answer, and an
  independent reviewer decides.
- When a person leaves, facts about them are erased. Items in an open dispute or under a legal
  duty are hidden until that ends. You need their consent to add them again.

## Client libraries

- **Rust** — [`engine/ratahq-consumer-client`](../engine/ratahq-consumer-client/):
  the reference implementation, library + CLI (`ratahq-consumer`).
  It refuses a non-canonical origin or token audience rather than repairing it.
  The audience must be the origin's own `https://host[:port]/api/v1/token`;
  only an `http://` loopback origin (SSH tunnel or local proxy) may sign for
  the public edge it reaches. On unix it refuses a credential file whose mode
  grants any group or other permission (keep it `0600`).
- **Elixir** — [`sdk/elixir`](../sdk/elixir/): the first-party Elixir client, OTP
  `:crypto`/`:json` plus Mint as the only hex dependency for HTTP transport.
  [`live_smoke.exs`](../sdk/elixir/live_smoke.exs) proves the ceremony against
  a live deployment.
- **TypeScript / Node.js** — [`sdk/typescript`](../sdk/typescript/): zero-dependency
  ESM client with TypeScript declarations for Node.js 22+ (native `node:crypto`
  Ed25519 and native `fetch`), enforcing `0600` credential custody, strict
  `Idempotency-Key` discipline, and canonical evidence signing.
- **Python** — [`sdk/python`](../sdk/python/): Python 3.12+ client using stdlib
  `urllib.request` for HTTP and `cryptography` for Ed25519 signing, with `0600`
  credential custody, strict `Idempotency-Key` discipline, and canonical
  evidence signing.
- **Anything else** — generate transport from `openapi.json`; the only
  non-obvious part is ~30 lines of assertion signing.

## Working example

`fixtures/` holds generic positive, negative, and boundary request/response examples
checked against the schemas, and the shell's demo workbench
(`https://shell.<domain>`) exercises the same onboarding-to-projection flow
interactively. Consumers map their own domain vocabulary into the contract's
platform-neutral `signal_type`/`category` wire; RataHQ owns the versioned protocol
and its invariants, not any consumer's domain mapping.

## Error handling

Every non-2xx is `application/problem+json` with a `code` from the closed
registry and a `request_id` for support. Handle codes, not prose. `429`
backs off; `401`/`403` mean fix credentials or authority, not retry.
