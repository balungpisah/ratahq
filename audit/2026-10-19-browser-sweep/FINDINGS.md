# QA Browser Sweep — 2026-10-19

Environment: `ratahq-api` (debug) on 127.0.0.1:18791 + Postgres 18.6 container (55432), `ratahq-shell` demo on :8890, `ratahq-shell` operator on :8891.

⚠️ Driven end-to-end in a real browser tab — **Tern PiP, which is native WKWebView, not Chromium/Blink**. Server-side behavior, JS logic, forms, cookies, CSRF, downloads-as-blob, dialogs, and all findings below are engine-independent. Blink-only rendering bugs, Chromium download plumbing, and `waitForDownload`-style events were *not* covered — Tern swallows Blob downloads, which is why the credential file was captured by intercepting `URL.createObjectURL`.

## Verified working
- Landing page renders; links land on /join and /consumer correctly.
- /join: full keygen → download → file → pending → status proof → refused state with operator reason. Status timestamps are fixed UTC (`Expires 2026-10-26 07:44:51Z`) — prior R04 fixed.
- /consumer: unlock with credential file, claim submit, lifecycle dispute, dispute-state read, passport projection, history with per-op detail + authorized-detail JSON, lock.
- /consumer templates no longer carry `subject-001`/`integration-001` placeholders — Subject/Actor/Context start empty. Prior R02 fixed.
- /consumer "Use in lifecycle" now copies the actor. Prior R05 fixed.
- /operator on :8891: token login, readiness/traffic/alerts/activity panels, registration queue, refuse flow with confirmation modal, business history, diagnostics, lock/logout.
- Operator login with wrong secret → typed `401 invalid-token` at UI.
- Cookie mutation without `x-csrf-token` → `403 access-denied`; wrong CSRF → 403; valid CSRF → through.
- Bearer `Authorization: Bearer <token>` works for operator mutations without CSRF (by design).
- Approve-after-refuse → `409 registration-decision-conflict`. Repeat same-decision replay returns the recorded decision (200) and preserves the original reason.
- `/operator/session` rate limits repeated exchanges → `429 operation-capacity-exhausted` + Retry-After (observed; capacity is small).
- Demo routes 404 on the operator shell (`RATAHQ_SHELL_DEMO_ROUTES=disabled` honored).
- Unknown paths → typed `404 not-found`.
- Landing CLI sample now uses `https://<your-ratahq-origin>` — prior R06 fixed.
- Unauthenticated `/operator/readiness`, `/operator/session` GET → `401` typed problems.

## Findings

### F1 (P2) — /workbench is undiscoverable
No navigation path reaches it. Landing `/` links only to /join and /consumer; join and consumer nav don't link to /workbench either. A consumer looking for the demo integration surface has to know the URL. Either link it from the landing/consumer pages or document it in `deploy/development`.

### F2 (P2) — Fresh `init` + seed leaves /workbench non-functional; seeded handle is not surfaced
**This affects every deployment, not just local init.** `app.js`/`index.html` hardcode `subject-demo-alex` (a human alias) and `actor: subject-demo-morgan`, but `admit_membership_subject` requires the canonical seeded membership **handle** — an opaque per-deployment value (`bc1432c1d2cee0edfe4373a48d807a17` here) that no browser path can ever know. The T02 harness only passes because its Python driver rewrites `bootstrap-summary` with the returned handle; no served config exposes it. Candidate fixes: a `/demo/config` route returning the seeded handle, or `init` writing it into the static shell config. Additionally, on local init the membership must be seeded **before** `serve` starts — I seeded after boot and the running process never re-read identity state (`IdentityRegister` is restored once at startup), so admission kept refusing until restart. Nothing in the UI, workbench, or init output tells the operator to seed, seed before serve, or use the returned `handle` as subject/actor. Repro: `ratahq-api init` → serve → `ratahq-api seed` → submit canonical claim.

### F3 (P2) — Consumer console "Apply guided fields" does not regenerate `contest_path`
With the Community appreciation template, filling Subject (handle) and pressing "Apply guided fields to JSON" left `contest_path` as `consumer://subjects//cases/e98ba32176` — double slash, empty subject segment. The service admitted the claim anyway (opaque URI path), so users silently produce malformed contest paths. The same template family in /workbench uses `demo://subjects/<subject>/cases/…`; whichever surface generates the path should rebuild it from the guided subject, or the template should leave `contest_path` editable/flagged.

### F4 (P3) — /operator page is served on shells without management
`GET /operator` on the demo shell (`management_enabled: false`, `RATAHQ_SHELL_MANAGEMENT_BASE_URL` unset) returns the full "Operator token required" unlock form — but `POST /operator/session` there 404s, so the form can never work. Either return 404 for the page too, or render an explanatory "management not configured" state instead of a dead login.

### F5 (P3) — History rows keep their commit-time state label, which reads as contradiction
Same pattern twice. (a) After refusing `8fa482e8…`, the `registration-filed` row still displays `pending` alongside the `registration-refused` row. (b) The `claim-submitted` row for `receipt-demo-…` still displays `ACTIVE` directly above the `lifecycle-changed → DISPUTED` row for the same claim. True at commit time but reads as two contradictory states; consider annotating submit-rows with a forward pointer (`superseded` / `see lifecycle`), or applying the current-state filter on `Business state` so `claim-submitted` shows its live state.

### F6 (P3) — Operator "Read operation" cannot resolve most operations
Looking up both the operator-journaled refuse op (`d69a04b1…`) and consumer business op (`8eec3556…`) returned `404 operation-not-found` ("operation is unavailable in this authority context"). The feature works — it returned a typed refusal — but in practice few operation IDs are resolvable, which limits the panel's usefulness for debugging.

### F7 (P3) — Operator lifecycle ops can brick the only demo credential
Rotate-key on `client-local-demo` would invalidate `key-local-demo`, the credential the demo shell itself runs on — with no re-issue path in this UI. Not a defect, but the console could warn when the target client is the shell's own workload identity.

### F8 (P3) — Sticky nav overlaps content when scrolling
On the landing page the fixed "Start / How it works / Record / Integrate" pill overlays the how-it-works diagram mid-scroll; readable but sloppy. Minor polish.

## Re-verification vs audit/2026-09-29
- R01 passport bindings: partially improved — "Read this subject's passport" and history "Read passport" links prefill bindings now; bare entry still requires knowing the handle/period.
- R02 claim templates: fixed (empty fields).
- R04 join status date: fixed (UTC).
- R05 "Use in lifecycle" actor: fixed.
- R06 ratahq.example copy: fixed.

## Notes for environment
- Postgres pinned to Docker `postgres:18.6-alpine` (port 55432); Homebrew PG17 on 5432 untouched.
- Seed ran before serve on the successful path; `identity-seed.json` used `participation_epoch: epoch-qa-demo`, `account_user: user-qa-demo`.


---

# Fix pass — same-day, verified in the live browser

All eight findings were fixed in `engine/ratahq-shell/` and re-verified against the same running stack. The `include_str!` statics required a `ratahq-shell` rebuild; services were restarted on the new binary.

| # | Fix | Verified |
|---|-----|----------|
| F1 | `Workbench` added to the surface-switch on `/`, `/join`, `/consumer` (workbench already linked back). | Nav shows Home·Workbench·Join·Console on every page. |
| F2 | `app.js`: removed every hardcoded `subject-demo-*`/`DEMO.subject`/`issuer-demo-*`/`method-demo-*` actor. `commonClaim` reads a new guided **Membership handle** field (also a new **Context reference** field) in the Admission bindings column; an **Apply bindings to JSON** button patches `subject`, `actor`, `contest_path` (rebuilt from the `/cases/` suffix, or from `receipt` when empty), and `context_ref`. All claim templates + the lifecycle template now derive actor from the provisioned handle instead of a fabricated identity. | Canonical claim submitted at `200 OK` after entering the seeded handle; earlier it always 422'd. |
| F3 | `consumer.js` `applyGuidedFields` rebuilds `contest_path` when the guided subject changes (preserves `/cases/` suffix; derives it from `receipt-consumer-*` when the path was empty). | Guided apply now yields `consumer://subjects/<handle>/cases/<suffix>`. |
| F4 | `app.rs` `operator_page` now requires `state.management_enabled()`; when the role is off the page falls through to the shared `404 not-found` fallback like the JSON routes (was: served a dead unlock form). | `GET /operator` on the demo shell → `404 not-found` typed problem; on the operator shell it still serves. |
| F5 | Operator history column renamed `Recorded state`; consumer history pills label submit-type rows `<state> at commit` and map tone (`disputed`/`pending`→degraded, `refused`/`revoked`/`expired`/`withdrawn`→refused) instead of always `is-ok`. | Rows now read `claim-submitted · active at commit` beside `lifecycle-changed · disputed` (amber). |
| F6 | Root cause was unlabeled scope, not a lookup bug: the journal Check button already routed `registration-*` to the record lookup. Relabeled the onboarding panel **Look up an onboarding operation** and added a note that registration decisions live under Registrations and other op kinds will typefully not-found here. | Heading + note render in the Operations panel. |
| F7 | Lifecycle confirm now adds a `Warning` row when the target `Client ID` equals this shell's own workload `client_id`. | Confirm for `client-local-management` shows the warning; other clients do not. |
| F8 | `.topbar` background changed from `rgba(12,18,19,.94)` + blur to opaque `var(--canvas)`; `scroll-padding-top` already correct. | Scrolled screenshots show no content bleed under the bar. |

Left intentionally: the demo workbench still needs a seeded membership handle supplied out-of-band — that is a bootstrap/documentation property (`ratahq-api seed` output), not something a static page can fabricate.


# Post-pass

- `cargo test -p ratahq-shell`: **195 passed, 0 failed** after updating `operator_console.rs::operator_page_uses_document_csp_and_json_keeps_api_csp` — it asserted the old "page served even when disabled" contract; now asserts 200 on the enabled shell and typed `404 not-found` on the disabled shell.
- Operator history now applies the same `at commit` annotation as the consumer console (`registration-filed · pending at commit`, `claim-submitted · active at commit`); `lifecycle-changed`/`client-onboarded` rows stay raw. Verified live.
- `app.js` grep confirms zero remaining `DEMO.subject`/`subject-demo-*`/`demo-morgan`/`demo-samira` references.


# Intent-rail restructure (follow-up feature)

`#overview` and the five stacked chapters on `/consumer` replaced by an intent-picker + status-marked step rail + single step pane. Same pattern applied to `/workbench`. Free-jump rail, credential = step 0 of every consumer journey, `consumer-claim-to-*` buttons now switch intents instead of scrolling.

Verified live end-to-end:
- `/consumer`: chooser → "Record a signal" → unlock (step ✓ across all four journeys) → guided fields → `200` claim commit → `Read this subject's passport` handed off to Inspect with subject prefilled → projection read (2 active / 2 disputed).
- `/workbench`: chooser → "Run the demo loop" → handle bindings → `200` admission → all 5 steps ✓ → Exchange pane shows raw request/response.
- `cargo test -p ratahq-shell`: 195 green.

Residual: `/operator` keeps the stacked layout (persona different, sections already journey-shaped but not railed) — candidate for the same pattern later.


# Post-pass 2 (advisory follow-ups)

- Dispute handoff verified: `consumer-claim-to-dispute` → `change.dispute` with the committed claim ID prefilled (`receipt-consumer-a08a9a5d41`). Cross-intent context carry is correct for both passport and dispute.
- Empty-required-fields gap closed two ways:
  - `/consumer` submit: locally refuses when `subject`/`actor`/`context_ref`/`claim` are present-but-empty strings (the API's actual refusal class is "non-empty bounded UTF-8" — absent keys are legal, proven by the signing harness). Refusal names the fields, bounces the user to Compose, no request fires.
  - `/workbench` submit: same check, warn-only — the exchange still fires because a refused response is itself the teaching moment on that surface.
- First-pass guard over-blocked (checked missing rather than empty) — `page_signed_assertions_verify_with_exact_bytes` caught it immediately; the DOM-less harness claim has no subject/actor keys and must still send. Test suite back to 195 green.


# Post-pass 3 — distribution + operator rail

- `/operator` restructured to the same intent-rail contract (5 intents: Onboard an application, Decide a registration, Manage a client's lifecycle, Resolve a dispute, Reconcile committed actions; token unlock = shared step 0; ambient dashboards stay above the rail). Verified live: unlock → credential ✓ on all 5 journeys; dispute read → `dispute.result` shows `disputed` + epoch + lifecycle events. 195 tests green.
- Workbench bindings step now loads `bootstrap-summary.json` (the seed's provisioning artifact): fills context_ref, owner grant, epoch, passport purpose/recipient/period; deliberately skips `demo_subject` (display alias, not a handle). Verified live.
- `sdk/elixir`: `Credentials.generate/2`, `verifying_key/1`, `save/2` added — pure-Elixir keygen, 0600 write, never-overwrite, round-trip test. `mix.exs` Hex-ready (ex_doc, maintainers, links); README gains Installation + Getting a credential. `mix test` 40/40; format clean. `mix.lock` updated for ex_doc.
- `api/production-consumer-v1/GETTING-STARTED.md`: SDK references (Rust + Elixir), `bootstrap-summary.json` handoff documented, `ratahq-cli` vs `ratahq-consumer` naming disambiguated.
- Elixir SDK live-verified earlier this session: `history` read + `submit_typed_claim` → `receipt-consumer-elixir-df79` committed.


# Post-pass 4 — advisory corrections

- **Over-mark fixed**: `loadHistory` marked `reconcile.detail` on any history page load; the mark now lives in `loadHistoryDetail`'s success path only. Verified: unlock leaves Detail unmarked; clicking a history View marks it after the real render.
- **Passport date inputs**: the summary loader set only unix fields, but `passport-start-date`/`end-date` are `required` and only sync date→unix — they would have stayed empty and blocked submission. Loader now fills both via `unixSecondsToUTCDate`. Verified: `2026-10-18` / `2027-10-19` populate.
- **Broken published URLs fixed**: `git remote` is `balungpisah/ratahq`, not `ratahq/ratahq` — `@source_url`, package `links`, and the README `git:` install line all updated.
- Also: `save/2` chmod errors now surface as `%RatahqConsumer.Error{}` (transient open-perms window documented); loader note dedupes repeated labels; README Status now lists grants/history/registration verbs accurately. `mix format` clean; 40/40 SDK tests; 195 shell tests.
