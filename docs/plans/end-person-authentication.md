# End-person (subject) authentication — design proposal

Date: 2026-10-26. Status: **approved 2026-10-26** for P1–P4. Owner decisions: (1) first binding
by single-use invitation delivered by the application; (2) replace operator provisioning's
SubjectController grant with a narrow `IdentityProvisioner` role now; (3) PostgreSQL session
store from P2. No deployment is authorized.

> **2026-12-23.** The owner replaced two points of this plan: passkeys no longer come later (§6), and a
> RataHQ sign-in shows all linked accounts (P3 review, decision 1). See
> [person control decisions](../../knowledge/passport/person-control-decisions-2026-12-23.md). Decided, not built.

Owner intent: a person can do the SubjectController identity actions themselves
(`leave_application`, `close_departure`, `link_binding`, `unlink_binding`, `begin_recovery`),
`complete_recovery` is done by an adjudicator who did not start it, and no operator or
adjudicator ever acts "as" the person.

## Problem

The identity register gates subject actions by role, and the role isn't tied to any subject.

- `ConstitutionalBootstrap::grant(role, actor_ref)` (`ratahq-identity/src/capability.rs:28`) mints
  any role for any actor reference. `RoleCapability` carries only `{role, actor_ref}`. One
  SubjectController grant can act on any `SubjectId`: `leave_application` (`register.rs:2118`),
  `close_departure` (`:2142`), `link_binding` (`:2161`), `unlink_binding` (`:2203`) and
  `begin_recovery` (`register_recovery.rs:84`) take the subject or membership as a separate
  argument and check only the role.
- No proof is verified. `authenticate_provider_assertion` (`register.rs:1108`) takes a
  caller-supplied `ProviderSubject`. `authenticate_account_login` (`:1141`) records a
  caller-asserted `ProofClass`. The crate says so itself (`lib.rs:156-167`, `register.rs:1104-1107`).
- Provider adapters hold no trust material. `ProviderAdapterConfig` (`domain.rs:549`) is
  `{provider_kind, canonical_issuer, namespace_scope_kind, namespace_version, sector}`, with no
  client id, audience, redirect or keys. Adapters are keyed globally by (kind, issuer)
  (`register.rs:978-994`), so one tenant administrator's registration affects every tenant.
- Today operators do act as the person. `provision_identity_membership` mints SubjectController
  for actor `identity-provisioning` (`ratahq-service/src/service.rs:476-478`) and runs
  `authenticate_account_login` and `create_or_bind` with it. `transition_identity_membership`
  (`service.rs:573`, grant at `:584`) mints whatever role the transition needs, including
  SubjectController for `Leave`.
- The only human login is operator SSO in the shell: code flow, PKCE, JWKS and nonce, an
  (`iss`,`sub`) allowlist, and sessions in memory under `/operator`
  (`ratahq-shell/src/oidc.rs:1-17`, `session.rs:9-12`). The service states that it "does not
  verify a human identity-provider ceremony" (`ratahq-service/src/lib.rs:50-52`).
- The edge forwards only an explicit list of `/api/v1` routes (`deploy/development/Caddyfile`),
  so every new public route must be added there. `check-edge-route-contract.py --static` refuses
  a served route that is missing there.

## Evaluation of the deleted `ratahq-authn`

Source is `git show 58318a7^:engine/ratahq-authn/…`: 13 files, about 11k lines. The history
runs from `feb0a15` (wave 1) through three adversarial repair rounds (`2cc79c5`, `e1d8ca0`,
`17d3ef9`) to `766fffb`/`63a4beb`.

**What it implements (read from the code).** `ProviderRoute::accept` (`provider.rs:366`) admits
an adapter-built `ProviderAssertion` only if an Ed25519 `verify_strict` signature under
`ratahq:authn:provider-assertion-sig:v1` is valid, the route binding matches exactly
(namespace, issuer, application, tenant, audience), the factor class is permitted, UV is present
when required, and the validity window passes with checked arithmetic. A
`VerifiedProviderAssertion` is not `Clone` and is consumed by value into a single-use
`AuthenticationFact`. `SessionAuthority` issues opaque 256-bit sessions with signed claims,
per-application and per-binding revocation epochs, a consumption ledger, a hash-chained
journal and a sealed snapshot restore. Recovery (`recovery.rs`) is a state machine:
`opened → factors-challenged → quarantined{until} → control-restored | refused`. It refuses
assurance upgrades, journals refusals, and has a fail-closed quarantine overflow.

**What it does not do, by its own admission and by reading.**
- It verifies no provider protocol: no OIDC, no JWKS, no nonce or PKCE, no WebAuthn
  (`lib.rs` "IN-PROCESS TRUST BOUNDARY"). The adapter that would sign assertions never existed.
- **The caller chooses the subject.** `ProviderAssertion` has no provider-subject field.
  `AuthenticationFact::from_verified_assertion(verified, binding, …)` (`fact.rs:217`) takes a
  `SubjectBinding` built with the public `SubjectBinding::new(subject, application)`
  (`domain.rs:338`). Nothing links the authenticated principal to the subject. That is the
  exact gap this plan has to close.
- Sessions bind (subject, application) handles and the crate's own epochs. They don't bind
  `MembershipId`, person, participation or binding epochs (card `:51,:53`). A successor
  membership would get the same handle, which breaks "a successor membership requires a fresh
  authentication ceremony; no session is rebound."
- Recovery factors other than an enrolled passkey are "asserted by naming alone"
  (`recovery.rs:37-54`). No recovery code is generated or checked, and the reviewer-conflict
  rule for `DelayedManualReview` isn't enforced.
- The session lookup verifier is unkeyed SHA-256 (`session.rs:178`). The stack decision `:71`
  requires a keyed HMAC verifier.
- Step-up is a per-profile boolean (`assurance.rs:228`) with no `auth_time` freshness.
- It duplicates `ApplicationId`/`TenantId`/handle types that `ratahq-identity` already owns.

**Test quality.** In a scratch copy built against today's `ratahq-engine` (`/tmp`, nothing
written to the repo): 100 unit tests, 7 journey tests and 2 doctests (one is a
`compile_fail` single-use proof) all pass, and `cargo clippy --all-targets -D warnings` is
clean. The 2026-09-07 independent review mutation-checked three guards and all three were
CAUGHT (`audit/2026-09-05/remediation/evidence/close01-independent-review-2026-09-07.md:30-32`).
Review B listed matrix gaps: no skewed-family recovery quarantine and no exhausted-state
restart test (`close01-review-B-authn-authz.md:15`). The tests are good at what they test,
which is in-process shape, not protocol truth.

**Why it was likely removed.** No commit gives a reason; it went out with `ratahq-authz`,
`directory.rs` and `owning_service_journey.rs` in the "wip: engine snapshot" decoupling
(`58318a7`). Before the deletion, no HTTP route reached it. `open_session` and `whoami`
(`58318a7^:ratahq-service/src/service.rs:772-797`) had no `ratahq-api` caller. Its only
production role was a sealed snapshot component and an operator principal directory. The
consumer cutover had already replaced that with workload `private_key_jwt`. Even then, the
service minted capabilities as `bootstrap.grant(principal.role, …)`, so a session never bound
a capability to a subject. Inference: it was dead weight in the sealed-state composite, which
is now four components (`state_binding.rs:105`).

**Recommendation: rebuild, lifting parts.** Don't restore the whole crate. Its central
abstraction, a subjectless assertion plus a caller-chosen binding, is the wrong shape for this
goal, and its session identity sits on a different axis from Identity's membership and epochs.
Lift these with their tests, re-reviewed:
- the opaque `SessionId` with redacted `Debug` and constant-time compare;
- family-epoch revocation (`RevocationState`) and the "revocation checked before expiry"
  order;
- the recovery state machine skeleton (states, checked quarantine arithmetic, terminal
  refusal, no assurance upgrade) and the journal chain pattern;
- the Ed25519 adapter-signature idea, only if verification is ever split into another
  process.

Replace the verifier with a keyed HMAC verifier. Bind subject identity through the register,
never through the caller. Keep the 2026-09 audit paths as historical and don't reuse the crate
name: use working name `ratahq-subject-auth` so dated records aren't conflated.

## Binding constraints

- Login proves only account control, "never inferred" as broad authorization
  (`authentication-session-and-recovery.md:32-33`). The only success path is
  `initiated -> account-route-bound -> proof-validated -> principal/account-resolved ->
  membership-and-person-cut-validated -> policy-evaluated -> session-issued` (`:74`).
- Sessions record membership handle, internal `MembershipId`, and person, participation,
  membership and binding epochs. They never expose `SubjectId`, `ParticipationEpochId` or
  `MembershipId` (`:51`). "Suspended/recovery-held/uncontrolled control permits only the
  separately named rights/recovery/appeal session class". `leaving` and terminal memberships
  get no ordinary session (`:53`).
- Step-up is required for "binding, unlink, membership transfer/leave, … recovery changes,
  credential enrollment/removal" (`:70`).
- Recovery goes through `recovery-held`, with quarantine, notices to old and new channels, and
  contest paths. "Support agents cannot … both investigate and approve their own recovery
  action. Failed attempts do not reveal whether an identity … exists" (`:80-84`).
- Endpoints are non-enumerating, and logs never contain tokens, codes, cookies or recovery
  codes (`:92`).
- OIDC is code flow with PKCE `S256`, `state`/`nonce` and exact redirects, and "OAuth access
  tokens are never accepted as login identity". Sessions are opaque `__Host-` cookies over
  PostgreSQL records with an HMAC-SHA-256 verifier. Recovery codes are ≥128 bits, "shown
  once, stored … only as a keyed verifier, rotated as a set after any use", and "never
  sufficient for a sensitive post-recovery action until the quarantine and required
  independent factor/review finish" (`authentication-and-cryptographic-stack-decision.md:24,26,61,69-71`).
- A "subject controller proposes ordinary creation/link/unlink actions". Operators, tenant
  administrators and support "do not become person-identity authorities"
  (`identity-context-and-external-account-binding.md:35`). Link needs a current controller and
  "fresh exact account/principal proof". Unlink needs step-up. Leave fences and then closes as
  `terminated` (`:171-176`). The adapter selects the namespace and callers cannot choose it
  (`:46`).
- The subject is "proposer and necessary authorizer" (`governance/decision-rights.md:76-78`).
- Applications see only `ApplicationMembershipHandle` (`application-api-and-event-contract.md:22-24`).
- Human *delegation* to applications is a separate later ceremony: OAuth AS with PAR/RAR bound
  to `HumanAuthorityOrigin` (`multi-application-integration-protocol-decision.md:110-118`,
  `oauth-delegation-and-grant-lifecycle.md:18-34`). This plan builds login (RP) only. It
  issues no OAuth grant to applications.

## Design

### 1. Subject-bound capability

- Remove the SubjectController arm from `ConstitutionalBootstrap::grant`, with a test that
  proves it refuses (see decision 2 for provisioning). Add a sealed `SubjectCapability {
  subject, membership, binding, person_epoch, membership_epoch, binding_epoch, class,
  authenticated_at }`. It has no public constructor, no `Deserialize` and no `Clone`.
- The only way to mint it is `IdentityRegister::subject_capability(&self, anchor:
  &SubjectSessionAnchor, class, step_up: Option<MaxAge>, now)`. The register resolves
  anchor → active binding → pair-reserving membership → person, then applies the card `:53`
  predicate for the requested class and the freshness bound.
- `SubjectSessionAnchor` is minted only from a `VerifiedProviderLogin` (see 2) or a verified
  recovery code (see 6). It is Serialize-only, persisted with the session record, and
  revalidated against live epochs at every use.
- Every subject command takes `&SubjectCapability` and refuses with a new
  `IdentityError::SubjectMismatch` when its `subject`/`membership`/`binding` argument differs
  from the capability's, or when any epoch has moved. `create_or_bind` for a first IdP
  membership takes a `PrincipalCapability` bound to the verified principal key, not to a
  subject.
- Journal actor for subject actions: `actor_ref = subject-session:<session-family digest>`,
  never the `SubjectId`.

### 2. Per-application provider trust material

- Keep `ProviderAdapter` for namespace semantics. Add a per-application `ProviderRoute`
  registered by the owning tenant's administrator (management-onboard client, tenant-checked).
  It holds: adapter (kind + issuer), `client_id`, client auth (`private_key_jwt` preferred;
  any secret is held by custody, never in the snapshot), exact redirect URI, audience, allowed
  `alg` set, and a versioned pinned key set (JWKS `kid` → key). Registration, key-set
  rotation and withdrawal are journaled. Registering a `provider-public` adapter stays
  ConstitutionalPolicyAuthority-only, so no tenant can redefine a shared issuer.
- **Verification sits where the principal is minted.** Add a `provider_verify` module in
  `ratahq-identity` that does no network I/O. It verifies a compact ID token against the
  route's pinned key set, issuer, audience/`azp`, nonce, `exp`/`iat`/`auth_time`, and the
  transaction's PKCE/redirect binding. It returns `VerifiedProviderLogin`
  (`pub(crate)` constructor), which is the only input to `authenticate_provider_assertion`.
  The service does discovery, code exchange and JWKS refresh. A new `kid` becomes usable only
  after a journaled key-set version advance. Use the selected `openidconnect` 4 building
  blocks (stack decision `:108`); check current API docs at implementation time.
  `ProviderSubject` stops being a caller argument, which closes the residual at `lib.rs:156`
  for provider logins.

### 3. Subject login flow

- **Where it lives.** The service owns the subject session authority, and `ratahq-api` exposes
  it under `/api/v1/subject/*`. The shell serves only a static `/me` page whose browser JS
  calls those routes directly on the same origin. The shell must not proxy subject actions:
  it holds the management credential, so proxying would mean the shell acts as the person.
- **Transactions.** Single-use, server-side, ≤10 min. Each binds application, route, `state`,
  nonce, PKCE verifier digest, purpose (`login | step-up | link`), requested `max_age`, and a
  browser-binding cookie (the pattern from `oidc.rs:83`).
- **Session store.** Durable PostgreSQL table `subject_sessions`, separate from the sealed
  composite. It holds the HMAC verifier (custody domain `subject-session-verifier`, versioned
  for rotation), anchor, class, issue/idle/absolute expiry, epochs and revocation state.
  Raw handles are never stored or logged. Restart keeps sessions valid only after epoch
  revalidation. Lifetimes: idle 15 min, absolute 8 h; recovery class 30 min. These are
  proposed numbers; the stack decision leaves them to deployment (`:158`).
- **Cookie.** `__Host-ratahq-subject`, `Secure; HttpOnly; Path=/; SameSite=Strict`, rotated at
  login, step-up and class change. Mutations also need a per-session CSRF header, as the
  operator session does. The name stays distinct from operator cookies, and operator routes
  ignore it.
- **Non-enumerating.** Login, callback and recovery-attempt failures return one generic
  outcome: a redirect to `/me?signin=failed`, or `401 invalid-token` (already a collapsed
  code). Timing is bounded and attempts are rate-limited per peer and per route. An unbound
  IdP principal gets the same outcome as a refused one. Binding a principal is a separate
  step (decision 1), never implicit at login (card `:76`).

### 4. Step-up

The actions leave, close_departure, link, unlink, recovery-code enrollment/rotation and
recovery contest need a capability with `authenticated_at` ≥ now − 300 s. That value must come
from a `purpose=step-up` transaction sent with `prompt=login&max_age=0`, with the ID token's
`auth_time` verified against the transaction start. A plain session refresh never satisfies
step-up, and a missing or stale `auth_time` refuses with `401 subject-step-up-required`. Link
additionally needs the *new* principal's own fresh login transaction (`purpose=link`) in the
same session.

### 5. Session classes

| Class | Issued when | Permits |
| --- | --- | --- |
| `ordinary` | person control current, membership `active` (or policy-reduced `provisional`/`restricted`) | read own status/bindings, step-up actions above |
| `departure` | in-session, immediately after `leave` | `close_departure`, logout; revoked after close |
| `rights-recovery` | control `suspended`/`compromised`/`recovery-held`, or a verified recovery code | read own status, `begin_recovery` (code-origin only), contest a pending recovery, logout |

`leaving`, `terminated`, `superseded` and `tombstoned` memberships issue no session. Each
identity transition advances the epochs a session binds, so the old session fails its next
revalidation with no extra plumbing.

### 6. Recovery (first build: pre-enrolled recovery codes)

- **Enrollment.** From an `ordinary` session with step-up: 10 codes, each
  `rc1_<16-byte lookup>_<16-byte secret>` (128-bit secret from the OS CSPRNG), shown once.
  RataHQ stores an HMAC-SHA-256 verifier (custody domain `recovery-code-verifier`) with
  lookup → membership. Re-enrolling rotates the whole set. Passkeys (WebAuthn L3) come later,
  as a second factor class. *(Replaced 2026-12-23: a passkey is needed from the start, before
  linking, sharing, disputing or leaving. Decided, not built.)*
- **Begin.** `POST /api/v1/subject/recovery/attempts {application, code}` is public,
  rate-limited and non-enumerating. A valid unused code consumes the whole set and issues a
  `rights-recovery` session. `begin_recovery` then runs with the subject-bound capability
  (code origin), records `begun_at` and `quarantine_until = begun_at + delay`, and revokes
  every session family of that person.
- **Quarantine.** Proposed delay 72 h, configurable but never 0 in production. While it runs,
  link/unlink/leave/export stay frozen (card `:82`), and any `rights-recovery` login through a
  still-working IdP binding sees the pending attempt and can contest it. A contest refuses the
  attempt.
- **Complete.** `POST /api/v1/management/identity/persons/{subject}/recovery/complete`
  (adjudicator scope). It is refused before `quarantine_until`, refused if the attempt was
  contested, and refused if the adjudicator client equals the one that recorded the compromise
  this attempt answers, or any adjudicator recorded on the attempt (no investigate-and-approve).
  The subject's own begin can never be an adjudicator act. After completion the person links
  one new principal through the `rights-recovery` session plus a fresh `purpose=link` login,
  then re-enrolls codes.
- **Notification gap.** RataHQ has no delivery channel (email, app webhook). In the first
  build, notice is in-band only: a pending recovery is shown at every login, and an adjudicator
  review is mandatory. Readiness evidence must say card `:82` "old and new channels receive
  actionable notice" is **not met**.

### 7. Contract changes

- New routes, all with exactly one `Idempotency-Key` on POST mutations. GET routes:
  `subject/login`, `subject/login/callback`, `subject/session`, `subject/bindings`. POST routes:
  `subject/logout`, `subject/step-up`, `subject/memberships/current/leave`,
  `subject/memberships/current/close-departure`, `subject/bindings/link`,
  `subject/bindings/{binding_ref}/unlink`, `subject/recovery-codes`,
  `subject/recovery/attempts`, `subject/recovery/begin`, `subject/recovery/contest`. Plus the
  management routes `provider-routes` (register/rotate/withdraw) and
  `persons/{subject}/recovery/complete`.
- `binding_ref` is an opaque per-session reference, never `BindingId`. No subject response
  carries `SubjectId`, `MembershipId` or `ParticipationEpochId`; `subject/session` returns the
  membership handle, class and step-up expiry.
- New problem codes: `subject-step-up-required` (401), `subject-session-class-insufficient`
  (403), `subject-recovery-quarantine-active` (409), `subject-recovery-contested` (409),
  `identity-recovery-adjudicator-conflict` (409). Login and recovery failures collapse into
  the existing `invalid-token`.
- OpenAPI, schemas, fixtures, `SHA256SUMS`, `check-surface.sh`, Caddyfile public matchers for
  `/me` and `/api/v1/subject/*`, `check-edge-route-contract.py`.
- History: tenant business history records `subject-left`, `subject-binding-linked`/`-unlinked`,
  `subject-recovery-begun`/`-completed` under the membership handle only. The internal identity
  journal keeps internal ids, as it does today.

## Self-view of the person's own record (added 2026-10-26, owner request)

The person can read their own record directly at `/me`, not only through a platform
(AGENTS.md: the end subject "sees and contests their record").

- Route: `GET /api/v1/subject/record` under an ordinary or rights/recovery session. Read-only;
  no step-up needed. It lists only the memberships the session's subject holds, and for each one
  the platform (application), membership state, and that membership's Passport projection and
  claim lifecycle state, as the platform would read it.
- Scope: only the session's own subject; never another person, never a merged-away record's
  successor data beyond what the person already controls. Tenants and platforms gain nothing new:
  the route is subject-only and its reads are not journaled with canonical ids in tenant history.
- Each claim shows its `contest_path` so the person knows where to contest it. Filing a contest
  from `/me` is out of scope for this build.
- Acceptance (P3): a session for A sees only A's memberships and projections; a suspended or
  recovery-held person still sees their record (rights class); a terminated membership shows as
  terminated with no live projection; no canonical id of another subject appears; HTTP and
  PostgreSQL parity tests.

### Owner decisions — 2026-10-26 (P3 review)

1. **Scope: the signed-in membership only.** `GET /api/v1/subject/record` shows only the
   membership the session was signed in through (its own application). It never shows the
   person's memberships, claims, handles or counts in any other application or tenant. This
   narrows "lists only the memberships the session's subject holds" above to that one
   membership. A consequence: a terminated membership issues no session, so its "terminated,
   no live projection" form is never reachable through this route; the response shape keeps it.
   *(Replaced 2026-12-23 for a RataHQ sign-in: the person sees all linked accounts on one page,
   and facts open only after a fresh check. It still holds for a sign-in through an application.
   Decided, not built.)*
2. **Confidential claims are shown to the person themself**, marked `confidential: true`.
   Confidential still means hidden from other platforms; nothing else changes.

## Phases

| Phase | Scope | Acceptance |
| --- | --- | --- |
| P1 | `SubjectCapability` + `SubjectMismatch`, bootstrap SubjectController grant removed, provisioning per decision 2; per-application `ProviderRoute` with pinned keys and management routes; `provider_verify` offline verifier | Identity tests: a capability for A refuses every subject command on B and on a stale epoch; bootstrap cannot mint SubjectController; verifier negative suite (wrong iss/aud/azp, `alg` confusion, unknown `kid`, bad nonce, expired, missing `auth_time`); cross-tenant route registration refused; `cargo test -p ratahq-identity`, `scripts/verify.sh` |
| P2 | `ratahq-subject-auth` (lifted session parts, HMAC verifier), PostgreSQL `subject_sessions`, login/callback/logout/session routes, `/me` page, edge matchers | HTTP tests against the mock OP: full login, replayed state/code/nonce, swapped browser cookie, unbound principal = same outcome as refused, fixation (rotation), CSRF, idle/absolute expiry, restart revalidation, epoch change revokes; PostgreSQL parity; edge contract check |
| P3 | Step-up transactions; leave → departure → close_departure; link (dual transaction); unlink; history entries; read-only self-view of the person's own record (see below) | Each action refused without fresh `auth_time`, with another subject's ids, in the wrong class; leave fences sessions; link of a principal bound elsewhere → conflict that reveals nothing; journal actor is never a `SubjectId` |
| P4 | Recovery-code enrollment, attempts, `begin_recovery`, quarantine, contest, adjudicator `complete_recovery` with conflict rule | Code shown once, only the verifier at rest, set rotates on use; brute force is rate-limited and non-enumerating; complete refused early / contested / same adjudicator; old sessions revoked at begin; recovery revives no terminal membership; readiness evidence records the notification gap |

**External setup.** A real IdP (one OIDC provider and one registered client per pilot
application) is needed only for a live pilot. Dev and test need none: extract the in-process
mock OP from `ratahq-shell/tests/operator_oidc.rs` into a dev-only `ratahq-test-idp` binary
(Discovery, authorize, token, JWKS; Ed25519/RS256 keys; knobs for `auth_time`, wrong nonce,
key rotation). Run it in `deploy/development` compose and keep it out of the release image,
with `scripts/verify.sh` checking its absence. The live-host smoke against a real IdP is a
separate evidence step. A mock OP is not a real provider.

## Decisions needed from the owner

1. **First binding: how a provisioned person first connects their IdP account.** Today memberships
   are provisioned with only a `local` account binding, so no person can log in.
   *Recommended:* provisioning returns a single-use enrollment invitation (`ProofClass::InvitationRedemption`,
   128-bit secret, 24 h, shown once). The *application* delivers it to the person, never an
   operator console. Redeeming it at `/me`, together with a fresh IdP login, runs
   `link_binding`, and the event appears in tenant history. *Alternative:* the tenant pre-registers
   (`iss`,`sub`) at provisioning. That is simpler, but then the tenant asserts the person's
   account, which is close to acting as them.
2. **Operator provisioning's SubjectController grant** (`service.rs:476-478`, `:584`).
   *Recommended:* replace it with an explicit `IdentityProvisioner` role whose register commands
   are limited to create-provisional-person, join and activate, journaled as provisioning, never
   as the subject. Remove `Leave`/`CloseTermination` from the operator channel, so only the person
   (or an adjudicator's narrowing commands) can end a membership. *Alternative:* keep it as is
   for the pilot and document it as an open exception to the owner rule.
3. **Session store durability in P2.** *Recommended:* PostgreSQL from P2, as the stack decision
   `:26,:69-71` requires, so that revocation and recovery holds survive restarts.
   *Alternative:* in-memory like the operator console (restart logs everyone out). That fails
   closed for sessions, but recovery attempts and code verifiers must be durable either way.

### Approved exception — 2026-10-26 (P1 review)

`IdentityProvisioner` may join an existing person to a further application and activate that
membership without the subject's own consent. This is an owner-approved exception to
`knowledge/governance/decision-rights.md:78` ("the subject is proposer and necessary authorizer
for new participation, memberships, aliases, and private material"). It holds only until
invitation-based consent (decision 1) lands in P2/P3; then provisioning's join and activate
of an existing person must require the subject's redeemed invitation or capability.

**Ended 2026-12-24.** Provisioning no longer joins an existing person to a further application. Only
test fixtures can, behind a feature that a release build refuses.
