# AGENTS.md — entry point for AI agents

You are looking at **RataHQ**: a typed trust-ledger service — an Ed25519-keyed
consumer API over append-only contribution records, backed by PostgreSQL,
shipped as a signed single-container release. If this file exists, every other
doc you're about to read is authoritative *somewhere*; the problem is only
knowing which ones you need. This is that map.

**Read in this order. Skip nothing your persona needs.**

## Step 0 — what this is (30 seconds)

- North star: trust earned somewhere should help a person begin somewhere new.
  A durable ledger, not a reputation score. Records are scoped assertions +
  lifecycle events; nothing follows a person as a universal number.
- One versioned public contract: `api/production-consumer-v1/` (OpenAPI 3.1.2,
  closed `problem-types.json` registry, JSON Schema 2020-12). It is the single
  source of truth — read it before any code.
- Three personas, three surfaces:
  - **Authority operator** — runs RataHQ, decides registrations/lifecycle/disputes.
  - **Platform developer** — integrates a workload (claim submit, lifecycle,
    projection, history). *This is the primary consumer.*
  - **End subject** — sees and contests their record via `contest_path`.

## Pick your path

### I am integrating a consumer application

1. `api/production-consumer-v1/README.md` — the contract's rules:
   `/api/v1` only, `Idempotency-Key` on every consequential write
   (22–128 URL-safe chars, ≥128 bits CSPRNG, never in the body), present
   fields must be non-empty bounded UTF-8, unknown top-level fields refused.
   `lifecycleEvent.kind` is an exact wire enum — `Withdrawal | Correction |
   Supersession | Dispute | Revocation | Expiry | Finality` (PascalCase;
   anything else, e.g. `reinstate`, is refused as malformed). `Supersession`
   requires a distinct active `replacement_claim_id`; no `Reinstate` verb
   exists.
2. `api/production-consumer-v1/GETTING-STARTED.md` — the ceremony:
   credential file (`client_id`, `key_id`, Ed25519 `seed`) → signed
   `private_key_jwt` assertion (`EdDSA` JWT, ≤300 s, single-use `jti`) →
   `POST /api/v1/token` → `rt1_…` bearer → calls with `Idempotency-Key`,
   `Owner-Presentation-Grant-Id`, `Expected-Participation-Epoch` headers.
   Provisioning hands back `bootstrap-summary.json` (grant, epoch,
   `demo_context_ref`, `demo_recipient`, `demo_purpose`, period) — the
   membership handle itself comes from the provisioning operation, not that
   file (`demo_subject` is a display alias).
3. `openapi.json` + `schemas/` for shapes; `fixtures/` for request/response
   examples that pass/fail each rule; `problem-types.json` for every `code`
   you can receive (`typed-claim-invalid`, `operation-not-found`,
   `registration-decision-conflict`, `lifecycle-transition-invalid`, …).
4. Pick a client:
   - **Elixir** — `sdk/elixir` (`RatahqConsumer.Credentials.generate/2`,
     `Session.start_link`, `submit_typed_claim`, `submit_lifecycle_event`,
     `dispute_state`, `projection`, `history`). `sdk/elixir/live_smoke.exs`
     proves the ceremony against a live deployment; `README.md` has install +
     credential bootstrap.
   - **Rust** — `engine/ratahq-consumer-client` (lib + `ratahq-consumer` CLI:
     `key generate`, `onboard`, `submit-typed-claim`, `submit-lifecycle-event`,
     `get-passport-projection`, `get-history`, …).
   - **Anything else** — generate transport from `openapi.json`; the only
     hand-written part is ~30 lines of EdDSA assertion signing (see
     `GETTING-STARTED.md` Step 1).
5. The browser shells are the interactive reference: `/workbench` (demo loop —
   bindings → compose → send → exchange), `/consumer` (real workload console —
   record / correct / inspect / reconcile journeys). Their JSON editors show
   the exact wire envelope.

### I am operating or deploying an instance

1. `docs/index.md` → `operations` path; `deploy/development/README.md` for the
   dev host stack.
2. `operations/` — runbooks, custody, admission evidence.
3. `/operator` surface = management console (onboard, decide, lifecycle,
   dispute, reconcile); `/join` = registration portal; health via `/healthz`,
   `/readyz`, `/api/v1/*` for the operator tier.

### I am changing engine code

1. `docs/architecture.md` then `engine/` — the Rust 2024 modular monolith
   (api, authn, authz, identity, tenancy, store, shell BFF, consumer client,
   shared wire contract).
2. `engine/ratahq-shell/README.md` for the BFF/console surfaces.
3. `scripts/verify.sh` is the gate entry point.
4. `knowledge/` is *why* a rule exists (OKF 0.2 bundle, index-linted); cite it,
   don't paraphrase it into code comments.

## Hard rules an AI must not violate

- **Never mutate or guess provisioning state.** Membership handles, grants,
  epochs, context refs come from operator provisioning — never fabricate a
  32-hex handle, never rename `demo_*` aliases into real ones.
- **`/api/v1` is the only versioned path.** `/v1` was a corrected pre-release
  path and is not an alias; don't generate or assume it.
- **Idempotency-Key is a header, exactly once, never a body field.** Same key +
  same decision replays 200; cross-decision → `409 registration-decision-conflict`.
- **Credential files are 0600 secrets.** SDKs refuse looser modes; never log
  seeds, never commit them.
- **Audit/gates/readiness-evidence and `docs/records/` are append-only.** Cite
  by date; do not rewrite. Prose pins exist — check file headers for status.
- **`ratahq-cli` ≠ `ratahq-consumer`.** The first is the engine's offline
  operator tool (manifests/rosters/scores); the second is the consumer client
  binary. Do not conflate them in docs or code.
- **Current state ≠ recorded state.** A `claim-submitted` row shows the state
  at commit; later lifecycle events may have changed it — the consoles render
  it as "… at commit" for a reason.

## Verification loop

- `cargo test -p ratahq-shell` (engine) and `cd sdk/elixir && mix test`
  (Elixir SDK) are the two fast gates; `scripts/verify.sh` is the full one.
- `include_str!` statics: shell edits require `cargo build -p ratahq-shell` +
  process restart to take effect.

Everything else — dated audits, gates, knowledge bundle — is depth reading on
demand, not required onboarding.
