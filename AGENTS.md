# AGENTS.md — entry point for AI agents

You are looking at **RataHQ**: a typed trust-ledger service — an Ed25519-keyed
consumer API over append-only contribution records and platform-submitted
evidence, with live per-area trust opinions, backed by PostgreSQL,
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
    projection, history, evidence submit, trust opinion). *This is the primary
    consumer.*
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
   exists. `Finality` means that the application no longer changes the claim: its
   person can still dispute it, and while it is disputed the application may withdraw
   it. A disputed claim cannot be made final, and what
   replaces one is held as `disputed` too, so a final claim cannot replace one that was
   ever disputed. A claim is replaced only once; replace its replacement after that.
2. `api/production-consumer-v1/GETTING-STARTED.md` — the ceremony:
   credential file (`client_id`, `key_id`, Ed25519 `seed`) → signed
   `private_key_jwt` assertion (`EdDSA` JWT, ≤300 s, single-use `jti`) →
   `POST /api/v1/token` → `rt1_…` bearer → calls with `Idempotency-Key`,
   `Owner-Presentation-Grant-Id`, `Expected-Participation-Epoch` headers.
   Provisioning hands back `bootstrap-summary.json` (grant, epoch,
   `demo_context_ref`, `demo_recipient`, `demo_purpose`, period) — the
   membership handle itself comes from the provisioning operation or the platform's
   `POST /api/v1/memberships` response, not that file (`demo_subject` is a display alias).
   After onboarding, add an account with `{"account_ref":"your-local-user"}` and an
   `Idempotency-Key` header. The issued membership is `unclaimed`; a sign-in through
   the platform's own provider, including an invitation, does not claim it or open
   cross-platform use. `GET /api/v1/memberships/{handle}` reads its state and lifecycle.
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
     `get-passport-projection`, `get-history`, `submit-evidence-record`,
     `submit-evidence-transition`, `sign-evidence-record`, …).
   - **TypeScript / Node.js** — `sdk/typescript` (zero-dependency ESM + TypeScript
     declarations for Node.js 22+, `Credential.load`, `RatahqClient`, canonical
     evidence signing).
   - **Python** — `sdk/python` (Python 3.12+ using stdlib `urllib.request` +
     `cryptography`, `Credential.load`, `RatahqClient`, canonical evidence
     signing).
   - **Anything else** — generate transport from `openapi.json`; the only
     hand-written part is ~30 lines of EdDSA assertion signing (see
     `GETTING-STARTED.md` Step 1).
5. **Submitting evidence** — `POST /api/v1/evidence/records` (seven record
   kinds) and `/evidence/transitions` (seven lifecycle verbs), `trust-submit`
   bearer, `Idempotency-Key` equal to the signed wire's own key. Sign the
   canonical `content` bytes (README "Platform evidence intake" defines them)
   with the client's registered Ed25519 workload key at its current key epoch;
   every identifier starts `<application_id>:`. Clients: Rust
   `ConsumerClient::submit_evidence_record` / `submit_evidence_transition`
   (`sign_evidence_content`, `canonical_evidence_*_content`); Elixir
   `Session.submit_evidence_record/2` / `submit_evidence_transition/2`;
   TypeScript `signEvidenceRecord` / `signEvidenceTransition`; Python
   `sign_evidence_record` / `sign_evidence_transition`.
6. **Reading a trust opinion** — `POST /api/v1/passport/trust-opinion`
   (`subject`, `context_id`, `view: community | personal`, `viewer` for
   personal, the passport grant coordinates, `explain`); authorized like the
   projection. Use Rust `ConsumerClient::get_trust_opinion` (also available on
   `AssertionBearer`), Elixir `Session.get_trust_opinion/2`, TypeScript
   `RatahqClient.getTrustOpinion`, or Python `RatahqClient.get_trust_opinion`. It works with
   no configuration: RataHQ's built-in counting rules (`ratahq-trust-defaults/1`)
   serve any context that appears in the application's evidence; the
   application's own **platform handle** (`GET /api/v1/evidence/platform-handle`)
   is the default anchor and verifier, and the platform speaks as itself by
   naming that handle as the actor of evidence it submits. A community view
   that the platform has not yet seeded answers `no-platform-attestation`; the
   personal view works from the first signal. Members without a roster entry
   count as provisional. A governor-signed *release* (`ratahq-trust-release/1`)
   is an optional override per (application, context); a configured release
   that cannot serve answers `release-unavailable`. Read
   `abstentions` before any number: an abstention withholds values, it is not
   a low value. Meaning: `knowledge/trust/evidence-flow-trust.md`.
7. The browser shells are the interactive reference: `/workbench` (demo loop —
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
   (api, service, identity, tenancy, store, shell BFF, consumer client,
   shared wire contract, canonical bytes, copy-on-write state, and the engine
   with its `trust` and `beta` modules). The trust math is specified in
   `docs/plans/2026-11-10-trust-math-v2.md`; `ratahq-cli trust --input <file>
   [--exact] [--explain]` runs it offline on one self-contained request, and
   `ratahq-cli trust-health`, `trust-simulate`, and `trust-shadow-diff` run
   offline graph diagnostics, candidate parameter simulation, and shadow
   comparisons (see `docs/llm-parameter-advisor.md`).
2. `engine/ratahq-shell/README.md` for the BFF/console surfaces.
3. `scripts/verify.sh` is the gate entry point.
4. `knowledge/` is *why* a rule exists (OKF 0.2 bundle, index-linted); cite it,
   don't paraphrase it into code comments.

## Hard rules an AI must not violate

- **Never mutate or guess provisioning state.** Membership handles come from enrolment
  or operator provisioning; grants, epochs and context refs come from their authority
  operations — never fabricate a
  32-hex handle, never rename `demo_*` aliases into real ones.
- **`/api/v1` is the only versioned path.** `/v1` was a corrected pre-release
  path and is not an alias; don't generate or assume it.
- **Idempotency-Key is a header, exactly once, never a body field.** Same key +
  same decision replays 200; cross-decision → `409 registration-decision-conflict`.
- **Credential files are 0600 secrets.** SDKs refuse looser modes; never log
  seeds, never commit them.
- **Audit/gates/readiness-evidence and `docs/records/` are append-only.** Cite
  by date; do not rewrite. Prose pins exist — check file headers for status.
  The only exception is the owner-approved
  [archive removal of 2026-12-24](docs/records/2026-12-24-evidence-archive-removal.md).
- **`ratahq-cli` ≠ `ratahq-consumer`.** The first is the engine's offline
  operator tool (`trust`/`trust-health`/`trust-simulate`/`trust-shadow-diff`);
  the second is the consumer client binary. Do not conflate them in docs or code.
- **Never fabricate a trust release, anchors, verifiers or parameters.** The
  defaults are RataHQ's (`ratahq-trust-defaults/1`); an override is governance,
  signed by the tenant's continuity governor. Never invent anchor handles, and
  never compute a platform handle by hand when the route or the client helper
  can return it.
- **An abstention is not a low value.** Never render a withheld value as 0 or
  as distrust; absent fields stay absent.
- **A trust opinion is not a universal score.** It is one member, one context,
  one view, with uncertainty and lineage; never present it as a person's
  trustworthiness, and never merge it with the direct-evidence projection into
  one number.
- **Current state ≠ recorded state.** A `claim-submitted` row shows the state
  at commit; later lifecycle events may have changed it — the consoles render
  it as "… at commit" for a reason.

## Verification loop

- Local builds use [huacnlee/cargo](https://huacnlee.github.io/cargo/), installed as
  `~/.cargo/bin/cargo`. Put `~/.cargo/bin` before Homebrew's rustup proxy on `PATH`;
  `cargo --version` must name `huacnlee/cargo`. Agent shells can retain an older
  `PATH`, so set that order explicitly when starting gates.
- Let the fork share and collect build artifacts. Do not set `CARGO_TARGET_DIR`,
  `build.target-dir`, or `build.build-dir`, and do not clean between worktrees.
  During this continuation pass keep `CARGO_INCREMENTAL=0`; set
  `CARGO_FORK_AUTO_UPDATE=0` during recorded gate runs so the tool version stays fixed.
- `engine/Cargo.toml` disables stripping development build tools because Rust 1.97.1's
  LLVM can emit a proc-macro library macOS 27 refuses to load. This preserves the
  fork's shared cache and leaves release profiles unchanged.
- `cargo test -p ratahq-shell` (engine) and `cd sdk/elixir && mix test`
  (Elixir SDK) are the two fast gates; `scripts/verify.sh` is the full one.
- `include_str!` statics: shell edits require `cargo build -p ratahq-shell` +
  process restart to take effect.

Everything else — dated audits, gates, knowledge bundle — is depth reading on
demand, not required onboarding.
