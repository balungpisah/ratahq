# ratahq-shell

`ratahq-shell` is the browser-facing backend-for-frontend for the landing page, integration
workbench, public registration/status journey, approved consumer console, and operator console
(including the in-process LLM Parameter Advisor & Adversarial Simulation Lab). It serves
deterministically compiled HTML, CSS, JavaScript, and agent-discovery (`/llms.txt`,
`/llms-full.txt`) documents built from `web/` under strict same-origin CSP, and forwards supported
same-origin actions through `ratahq-consumer-client`.

The binary entrypoint is `ratahq-shell`. `ratahq-shell --help`, `-h`, `--version`, and `-V` return
without reading runtime configuration, loading credentials, or contacting an upstream. Any other
argument is refused before startup.

## Boundaries

The process has two roles:

- **demo workbench** (no browser authentication, rate-limited): submit typed claims, submit
  lifecycle events, read dispute state, and page through owner-presented Passport signals;
- **public join/status** (no workload credential in the browser): file public application material
  and check pending/approved/refused status using a proof made from the applicant's downloaded
  credential file; the seed remains in that file and never crosses the BFF;
- **approved consumer** (caller-signed assertions): submit claims/lifecycle events, read Passport,
  and page durable business history scoped by the authenticated workload;
- **operator** (session login in the browser, bearer secret for scripts; via the
  `operator.<domain>` edge or the SSH tunnel fallback): the `/operator` console for shell
  health, readiness, alerts, activity, traffic, onboarding, client lifecycle, dispute reads,
  and management operations. Login exchanges the operator secret once for an `HttpOnly`,
  `Secure`, `SameSite=Strict` session cookie; the secret is never stored by the page, and
  cookie-authenticated mutations send a per-session CSRF token.

Browser → `ratahq-shell` → `ratahq-api`. The browser never talks directly to `ratahq-api`.

The browser may see the JSON it supplied, upstream result or problem JSON, HTTP status,
`x-request-id`, and a shell-generated `Idempotency-Key`. It never sees a workload private key,
client assertion, RataHQ bearer token, management credential, or operator token. Those stay in the
process and in owner-only files read at boot. Applicant status proofs and challenge nonces are
single-use transport values; they are never logged or stored by the page after use. Nothing secret
is logged or stored by the page.

This workbench submits as one configured demo workload. It is not a user login, a complete human
dossier, a cross-platform identity merge, or a person-scoring product. Passport counts are
selection summaries by signal type, not rankings.

## Configuration

| Variable | Required | Meaning |
|---|---|---|
| `RATAHQ_SHELL_LISTEN` | yes | Listener, for example `127.0.0.1:8890` |
| `RATAHQ_SHELL_BASE_URL` | yes | Public API edge origin, canonical form (`https://host[:port]`, `http` only for loopback); validated by `ratahq-consumer-client` itself |
| `RATAHQ_SHELL_TOKEN_AUDIENCE` | yes | Exact registered token URL, for example `https://ratahq.internal/api/v1/token`; for an `https` base URL it must be that origin's own token endpoint |
| `RATAHQ_SHELL_CREDENTIAL` | yes | Demo workload credential JSON |
| `RATAHQ_EDGE_ROOT` | no | PEM bundle (at least one certificate) of the private edge CA; replaces the web roots for API calls and the readiness probe alike |
| `RATAHQ_SHELL_MANAGEMENT_BASE_URL` | no | Tunnel origin such as `http://127.0.0.1:18791`; enables operator role |
| `RATAHQ_SHELL_OPERATOR_TOKEN_FILE` | with management URL | File containing one random secret of at least 16 bytes |
| `RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE` | no; needs the operator role | Owner-only (0600) identity adjudicator credential JSON (`client_id`, `key_id`, `seed`); enables the console's identity section. It must be a different client and key from `RATAHQ_SHELL_CREDENTIAL` |
| `RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS` | no | Upstream timeout; default 10, range 1 through 120 |
| `RATAHQ_SHELL_DEMO_ROUTES` | no | `enabled` (default when unset) or `disabled`; any other value refuses startup |
| `RATAHQ_SHELL_TRUSTED_PROXY` | no | One IP address or DNS name (for example `caddy`) whose `X-Forwarded-For` keys the demo rate limit; unset trusts no proxy |

Management URL and operator token file must be set together or not at all. Configuration is frozen
at boot; malformed values refuse startup, naming the variable. Origins and the token audience are
checked with the consumer client's own validators, so the shell refuses exactly what the client
would; the management origin must also accept the configured audience (an `http` loopback tunnel
may name the public edge; another `https` edge may not). The same private CA policy and transport
rules (no redirects, no `HTTP(S)_PROXY`/`ALL_PROXY` from the environment) apply to ordinary API
calls and to the unauthenticated upstream readiness probe.

`RATAHQ_SHELL_DEMO_ROUTES=disabled` removes the unauthenticated workbench from the process: every
`/demo/*` route and the workbench document `GET /` answer `404 not-found` (they are not routed), so
the process credential is used only behind the operator bearer. `/static/*`, `/operator`,
`/operator/*`, `/healthz`, and `/readyz` still answer. Set it on any shell that holds a credential
the public must not drive, such as the operator shell holding the manager credential.

The new local initialization bootstrap emits demo-only, non-secret coordinates; they are generated fixture identities, not real person data:

- application `application-local-demo`;
- client `client-local-demo`;
- key `key-local-demo`;
- tenant `tenant-local-demo`;
- owner grant `owner-grant-local-demo`;
- example subject `subject-demo-alex`;
- purpose `living_record`;
- context and Passport recipient `context-local-demo`;
- expected participation epoch `1`.

The page uses those defaults. Each loaded claim example receives the current UTC day as its
declared period, and the Passport start/end controls update to the same interval. This keeps the
claim consent and projection selection internally consistent without pinning initialization-time
seconds. Claim, lifecycle, and idempotency identifiers are generated per page use rather than
reusing fixture identifiers.

## Run

```sh
RATAHQ_SHELL_LISTEN=127.0.0.1:8890 \
RATAHQ_SHELL_BASE_URL=https://<api-domain> \
RATAHQ_SHELL_TOKEN_AUDIENCE=https://<api-domain>/api/v1/token \
RATAHQ_SHELL_CREDENTIAL=/secure/bootstrap/demo-credential.json \
RATAHQ_EDGE_ROOT=/secure/edge-root.crt \
  cargo run --manifest-path engine/Cargo.toml -p ratahq-shell
```

Open `http://127.0.0.1:8890/`. Bind loopback or a private address only. The unauthenticated demo
role writes under the configured workload and its IP token bucket is the public friction. The
operator role remains on the SSH-tunnel or loopback boundary.

Up to 32 business upstream blocking calls may run at once; readiness has its own single-call
permit so public probes cannot consume the business pool. Additional calls fail closed with
`503 dependency-unavailable`; they do not create an unbounded blocking queue. Demo bodies are
limited to 1 MiB and Passport queries to 8 KiB.

## HTTP routes

### Workbench and process

- `GET /`, `/workbench`, `/join`, `/consumer`: same-origin HTML documents served when demo routes
  are enabled, compiled from `web/` with `<meta property="csp-nonce" />` and zero inline
  scripts/styles.
- `GET /llms.txt`, `/llms-full.txt`: `text/plain; charset=utf-8` agent-discovery index and full
  developer/agent integration handbook (served when demo routes are enabled).
- `GET /static/ratahq.css`, `/static/runtime.js`, `/static/signing.js`, `/static/operator.js`:
  shared styles, React/`@ui-sdk`/WebMCP runtime, canonical signing helper, and operator console
  bundle (served by every role).
- `GET /static/landing.js`, `/static/workbench.js`, `/static/join.js`, `/static/consumer.js`,
  `/static/noble-ed25519.js`: demo/public surface bundles (served when demo routes are enabled).
- `GET /healthz`: process liveness only.
- `GET /readyz`: performs `GET <RATAHQ_SHELL_BASE_URL>/readyz` with a separate unauthenticated
  client. A successful upstream status returns `200`; transport or non-success status returns
  `503 dependency-unavailable`. The probe never mints a bearer token.

### Demo BFF

- `POST /demo/contribution/typed-claims`

  ```json
  {
    "claim": "<complete canonical typed-claim request object>",
    "expected_participation_epoch": 1,
    "owner_presentation_grant_id": "owner-grant-local-demo",
    "idempotency_key": "optional 22..128 character URL-safe value"
  }
  ```

  The shell sends `claim` as the complete upstream request body. It generates a 128-bit random
  idempotency key (32 lowercase hex) when omitted and returns the key in the response header.

- `POST /demo/contribution/lifecycle-events`

  ```json
  {
    "event": {
      "event": {
        "event_id": "event-demo-dispute-unique",
        "target_claim_id": "claim-id-from-admission",
        "kind": "Dispute",
        "actor": "subject-demo-alex",
        "reason": "subject requested review",
        "occurred_at_unix_seconds": 1788609600,
        "replacement_claim_id": null
      }
    },
    "expected_participation_epoch": 1,
    "idempotency_key": "optional 22..128 character URL-safe value"
  }
  ```

  The outer BFF `event` contains the full upstream lifecycle request, including its own `event`
  member. The shell forwards that inner object unchanged and transports epoch and idempotency as
  upstream headers.

- `GET /demo/contribution/claims/{claim_id}/dispute-state`: reads the real lifecycle state. Claim
  IDs are opaque UTF-8 and must be encoded as one path segment.

- `GET /demo/passport/subjects/{subject}/projection`: forwards the required
  `owner_presentation_grant_id`, `purpose`, `recipient`,
  `period_starts_at_unix_seconds`, and `period_ends_at_unix_seconds` query bindings plus optional
  `after_claim_id` and `limit`. Limit defaults upstream to 50 and, when supplied, must be 1 through
  200. Returned signals retain provenance, finalized status, and disputed state. `next_cursor`
  drives stable forward paging.

Every successful demo response body is upstream JSON unchanged. Known upstream problems retain
their canonical code and status. Unknown or untrusted failures collapse to
`502 upstream-unavailable`. Every shell response gets a newly minted `x-request-id`; caller values
are ignored. There is no `/demo/token`, demo management route, browser credential input, or CORS
allowance.

### Public join and consumer BFF

- `POST /join/requests`: forwards only the public filing fields (`application_id`, `key_id`,
  `verifying_key`, `contact`, and `subjects`). The shell supplies the server timestamp and returns
  the idempotency key in a response header. A retry with the same key remains compatible with the
  service's stored filing fingerprint.
- `POST /join/status/challenge`: issues a uniform, short-lived applicant challenge for an
  application/key pair. It is separately rate-limited and never reveals whether a filing exists.
- `POST /join/status`: consumes one dedicated registration-status proof and returns only the typed
  pending/approved/refused/expired registration result. It never mints a workload token or returns
  credential seed material.
- `POST /consumer/verify`, `/consumer/typed-claims`, `/consumer/lifecycle-events`,
  `/consumer/projection`, and `/consumer/dispute-state`: exchange the caller-supplied assertion
  once and forward one scoped request.
- `POST /consumer/history`: pages committed business events with an opaque scope-bound cursor;
  the default page is 50 and the maximum is 200.
- `POST /consumer/history/detail`: reads one authorized event summary. History excludes failed
  attempts, reads, login telemetry, raw claims, evidence, assertions, tokens, and seeds.

The consumer history page renders each committed event with its authorized-detail action.
“Use in passport” and history’s “Read passport” apply the selected claim’s complete subject,
grant, purpose, and recipient bindings, replacing the current draft and clearing stale pagination
and results. Incomplete bindings leave the draft unchanged. Suggested grants follow client
switches only while untouched; explicit caller edits are preserved.

The operator BFF adds `GET /operator/history`, `GET /operator/history/{event_id}`, and
`GET /operator/clients`. These routes require the existing operator gate and use authoritative
management scope; query parameters cannot select another tenant or client. `GET
/operator/registration-requests/{request_id}` is a typed registration lookup and is never treated
as a generic management operation lookup.

The demo rate limit (10 requests/s, burst 20, per client) is keyed on the connection peer. Behind
a reverse proxy every peer is the proxy, which would make that limit global, so
`RATAHQ_SHELL_TRUSTED_PROXY` names the one proxy whose `X-Forwarded-For` is believed: from that
peer only, the key is the rightmost entry (the address the proxy itself appended). Entries to its
left are client-supplied and ignored; a missing or malformed entry falls back to the proxy's shared
bucket. `X-Forwarded-For` from any other peer is ignored. A DNS name is resolved at boot and again
(at most every 10 s, off the request path) when an unknown peer arrives, so a recreated proxy
container is recognized. It is never inferred from "any private address".

Every limiter (demo, operator login including SSO, join filing, and applicant status) groups client
addresses into buckets:
an IPv4 address is its own bucket (IPv4-mapped IPv6 counts as IPv4) and an IPv6 address shares
one bucket with its whole /64, so rotating addresses inside one prefix buys no extra requests.
Each limiter tracks at most 10,000 buckets; a new client at a full table evicts the
least-recently-seen bucket instead of being refused, so a flood of sources can reset buckets but
never lock anyone out.

The listener is bounded like the API's: request headers must arrive within 10 s, at most 1024
connections are served at once (excess connections are closed unserved), each connection serves
one request (`Connection: close`) and lives at most four times `RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS`
(floor 30 s), and on SIGTERM or Ctrl-C in-flight requests get 10 s to finish before they are
aborted.

### Operator

- `GET /operator/status`: shell configuration plus `version`, `started_at_unix_seconds`, and
  `uptime_seconds`.
- `POST /operator/applications`: onboard an application; every submission that passes local
  validation is recorded in the in-memory operation history and the activity feed.
- `GET /operator/operations/{operation_id}`: management operation lookup; a successful lookup
  stamps `last_checked_at_unix_ms` (and `last_state` when the result carries `state`/`status`) on
  matching history entries.
- `GET /operator/operations`: `{"operations":[...], "capacity":100}`, newest first. Each entry:
  `action` (`onboard`|`client-lifecycle`|`registration-approve`|`registration-refuse`), `application_id` (the subject: application id for
  onboard, client id for lifecycle), `submitted_at_unix_ms`, `outcome`
  (`accepted`|`refused`|`unavailable`), `status`, `code`, `request_id`, `operation_id`,
  `last_state`, `last_checked_at_unix_ms`, and optional `request_id_param` for a typed
  registration lookup after a decision leaves the pending queue.
- `POST /operator/session`: exchange the operator secret for a session cookie; `200` carries
  `{"csrf_token"}` plus a `Secure`, `HttpOnly`, `SameSite=Strict` cookie. `GET /operator/session`
  re-issues the CSRF token for a live cookie; `DELETE /operator/session` logs out. Login is
  per-client rate-limited (burst 5, one per minute); sessions idle-expire after 30 minutes and
  absolute-expire after 12 hours.
- `POST /operator/clients/{client_id}/lifecycle`: `{"action":"rotate-key",\
  "created_at_unix_seconds","expected_client_epoch","expected_key_epoch",\
  "expected_grant_epoch","key_id","verifying_key","idempotency_key"}` or `{"action":\
  "disable-authority" or "renew-access","created_at_unix_seconds","expected_*_epoch","idempotency_key"}`;
  journaled like onboarding with action `client-lifecycle`. Epochs are compare-and-swap
  expectations from the previous result; `created_at_unix_seconds` is minted once per
  logical submission and kept across retries so a replay is byte-identical.
- `GET /operator/client-lifecycle-operations/{operation_id}`: lifecycle operation lookup; stamps
  matching history entries like the management lookup.
- `GET /operator/applications/{application_id}/claims/{claim_id}/dispute-state`: exact
  application/claim dispute lookup using management authority. The application is required;
  local claim IDs may collide across applications. No contribution credential or workload
  fallback is used.
- `GET /operator/readiness`: `observed_at_unix_ms`, `shell` (`state`, `version`,
  `started_at_unix_seconds`), `probes` (`edge` and `management` `/readyz`: `state`
  `ready`|`not-ready`|`unreachable`, `http_status`, `latency_ms`), `process` (from management
  `/metrics`: `version`, `started_at_unix_seconds`, `components[{name,healthy}]`,
  `clock_drift_seconds`, `clock_steps{backward,forward}`) or `null` with `process_error`
  (`code` `unreachable`|`http-status`|`unparseable`, `http_status`).
- `GET /operator/traffic`: `observed_at_unix_ms`, `available`, `error`, `requests[{route,method,
  status,count}]` and `problems[{code,count}]` sorted by count descending, and
  `latency[{route,count,mean_seconds,p95_upper_bound_seconds}]` (the p95 bound is the smallest
  finite histogram bucket covering 95% of requests, or `null`).
- `GET /operator/alerts`: `{"observed_at_unix_ms","source":"shell-derived","alerts":[...]}`.
  Mirrors every rule in `deploy/observability/alerts.yaml` over the series `ratahq-api` exports,
  plus `ShellEdgeNotReady`. The shell samples upstream every 15 seconds in the background (and on
  reads, sharing one in-flight sample), so window history and `for:` timers accumulate without an
  open console.
  - Windowed rules (`increase`/`rate` over 5m or 15m, and `RataHQSlowRequests`' p99 over the
    `le="1"` bucket) are measured against the newest observation at least one window old, within
    one process incarnation (`ratahq_process_start_time_seconds`; a counter decrease also starts a
    new history). Before the shell has watched a full window, counts present at its first
    observation count only if the process started within the window; older counts are the
    baseline and never fire. `rate` divides by the full window length. Windowed rules are `unknown`
    on a failed scrape.
  - `RataHQClockStepped` fires only when the shell saw `ratahq_clock_steps_total` increase in the
    last 10 minutes. On the first observation of a process (shell boot, new process start time, or
    counter reset), a non-zero total fires if `ratahq_process_start_time_seconds` is within the last
    10 minutes; otherwise it is `unknown` until the shell has watched the counter for 10 minutes
    without an increase, then `ok`.
  - Each rule honors its YAML `for:` duration (`ShellEdgeNotReady`: none): a met condition is
    `pending` until it has held on every sample for that long, then `firing`. Any other state, or a
    new process start time, resets the timer.

  Each alert has `id`, `severity`, `state` (`firing`|`pending`|`ok`|`unknown`), `summary`,
  `runbook`, and `since_unix_ms`. Ordered firing page, firing warn, pending, unknown, ok.
- `GET /operator/activity?after=<seq>&limit=<1..500>`: `{"events":[...], "latest_seq",
  "capacity":500, "since_unix_ms"}`, newest first, only `seq > after` (default limit 100). Unknown
  or malformed query parameters are `400 malformed-request`. Events are flat objects with `seq`,
  `at_unix_ms`, `level` (`info`|`warn`|`error`), and a `kind` discriminant: `request`
  (`request_id`, `method`, `route` template or `unmatched`, `status`, `duration_ms`), `readiness`
  (`target`, `from`, `to`), `alert` (`alert`, `from`, `to`), or `operator` (`action`,
  `application_id`, `outcome`, `status`, `code`, `operation_id`, `request_id`). `method` is one of
  `GET`, `HEAD`, `POST`, `PUT`, `DELETE`, `PATCH`, `OPTIONS`, or `OTHER` (extension methods are
  never stored or logged verbatim). Successful GET/HEAD polling of `/`, `/operator`, `/static/*`,
  `/healthz`, `/readyz`, and `/operator/*` is not recorded; every refusal is. Request activity is
  recorded only when the operator role is enabled.

- `POST /operator/trust-advisor/simulate`: runs `ratahq_engine::trust::simulate::run_adversarial_suite`
  in a blocking worker against optional `{"parameters": <TrustParameterSet>}` (defaulting to
  `ratahq-trust-defaults/1`) and returns `SimulationReport` JSON.
- `POST /operator/trust-advisor/health`: accepts a `TrustRequest` (`AreaRequest`), runs
  `ratahq_engine::trust::advisor::analyze_area_health` in a blocking worker, and returns a
  PII-free `AreaHealthSnapshot` (`ratahq-trust-health/1`).
- `POST /operator/trust-advisor/shadow-diff`: accepts `{"request": <TrustRequest>, "proposal": <TrustParameterProposal>}`,
  runs `ratahq_engine::trust::advisor::evaluate_parameter_proposal` in a blocking worker, and
  returns a deterministic `ShadowDiffReport` (`ratahq-trust-shadow-diff/1`, always enforcing
  `governance_gate.auto_apply_permitted == false`).

All require the operator bearer secret or a live session cookie, and return `404 not-found` when management is disabled. Cookie-authenticated mutations additionally require the session CSRF token as `x-csrf-token` (absent or wrong is 403 `access-denied`); a dead session is 401 `invalid-token` like a wrong bearer secret.
`GET /operator` (with `/static/ratahq.css`, `/static/runtime.js`, `/static/signing.js`, and `/static/operator.js`) is the
operator console document; it holds no secret, is served only with the operator role (otherwise
`404 not-found`), and carries the document CSP while `/operator/*` JSON keeps the API CSP. Readiness, traffic, and alerts share one upstream sample cached for two
seconds, with at most one sample in flight even when callers disconnect mid-sample (the sample
finishes in the background and is cached); an unauthenticated or wrong-token read never reaches
upstream. The metrics body is bounded to 1 MiB and only parsed
numeric and label values reach the browser. Activity and operator operation telemetry remain
in-memory rings (500 and 100 entries) and reset on restart; committed business history is the
durable service-owned ledger exposed through the history routes above and retained independently
for the configured period. The public
edge never forwards private telemetry: `/operator`, `/operator/*`, `/metrics`, `/api/v1/token`, and retired
`/demo/trust` paths receive edge-owned 404s. The edge forwards the workbench GETs and the explicitly
listed Demo, join/status, consumer, and operator BFF routes above, with method restrictions and
encoded subject/claim matching.

### Operator identity adjudication

Present only when `RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE` names an adjudicator credential.
Without it every route below is `404 not-found`, before any gate, like the operator role when
management is unset. With it, the operator gates above still apply (bearer or session cookie;
writes also need `x-csrf-token`). Upstream calls use the adjudicator credential over the management
origin, never the management credential. Startup refuses an adjudicator credential without the
operator role, or one that reuses the process credential's client id or key.

- `GET /operator/identity`: `{"adjudicator_client_id": …}`; the console shows the section
  only when this answers 200.
- `GET /operator/identity/persons/{subject}`: person state (`{subject}` is the canonical
  person id).
- `POST /operator/identity/persons/{subject}/resolution-cases` `{case, decision, reason_class, idempotency_key}`.
- `POST /operator/identity/persons/{subject}/resolution-cases/{case}/close`,
  `…/canonicalize`, `…/compromise`, each `{reason_class, idempotency_key}`.
- `POST /operator/identity/merge-proposals` `{case, continuing, duplicate, rebind, reason_class, idempotency_key}`
  and `POST /operator/identity/split-proposals` `{case, merge_case, assignments, reason_class, idempotency_key}`.
- `GET /operator/identity/{merge,split}-proposals/{proposal_id}`. The console warns above the
  decision when a split would leave people without any sign-in (`left_without_sign_in`), would give
  a person no account back (`not_restored`), or marks memberships as ambiguous.
- `POST /operator/identity/{merge,split}-proposals/{proposal_id}/{approve,withdraw,refuse}`
  `{reason_class, idempotency_key, expected_payload_digest?}`.

Bodies are strict (unknown fields are `400 malformed-request`) and the idempotency key is
validated like the other operator writes and sent as the upstream `Idempotency-Key` header. The
shell adds `created_at_unix_seconds`. Upstream problem codes pass through with their canonical
status, and anything else fails closed to `502 upstream-unavailable`. Each write is journaled in
the operations ring under the case or proposal id, or `identity-person` for canonicalize and
compromise. The canonical person id is never journaled, and request logs carry route templates
only. The console page shows person state to the logged-in operator, because it is an
adjudicator tool. Compromise has its own confirmation dialog. Approve and refuse send the
`payload_digest` from the last proposal read as `expected_payload_digest`. The page approves only
the proposal it has read and still shows; after a change to its type, id or digest it must be read
again.

One console holds one adjudicator credential. Dual control (merge and split) therefore needs two
operators, each on their own shell instance with their own adjudicator credential: one proposes,
the other approves. These routes are tunnel-only: no edge forwards `/operator/identity/*`, not
even the operator site.

## Browser verification journeys

Run these against a real initialized local stack. Selectors are stable and intended for Playwright
or manual browser verification.

1. **Boundary and navigation**
   - Open `/`; expect `#main`, `#capture`, `#lifecycle`, `#passport`, and `#exchange`.
   - Inspect the document response CSP; `script-src`, `style-src`, and `connect-src` allow only
     `'self'`.
   - Confirm there is no password input, token input, `Authorization` request header, local storage
     credential, or operator control.

2. **Capture an observation**
   - Select `collaboration` in `#capture-example`.
   - Keep `#capture-epoch` at `1` and `#capture-grant` at `owner-grant-local-demo`.
   - Submit `#capture-form`; expect `#exchange-state.is-success`, HTTP `200` in
     `#response-status`, and non-empty `#response-request-id` and `#response-idempotency`.
   - Confirm `#response-output` contains the real `result.claim_id`. The claim ID must be copied
     into `#dispute-claim-id` and the lifecycle editor target.

3. **Capture distinct meanings**
   - Repeat with `community`, `marketplace`, `learning`, `credential`, and `inference` in
     `#capture-example`.
   - Confirm the editor uses `signal_type` and `category`, community and marketplace examples use
     human `claimed_at`, collaboration uses app `observed_at`, self-declaration has actor equal to
     subject, and interpretation uses `vantage: inferred` with basis and criteria.
   - Re-select an example before replaying it so `receipt` is fresh. A negative marketplace
     reaction must remain a real admitted signal, not a filtered UI result.

4. **Lifecycle and dispute**
   - With an admitted claim ID present, choose `Dispute` in `#lifecycle-kind` and submit
     `#lifecycle-form`.
   - Expect HTTP `200`, a real upstream lifecycle result in `#response-output`, and an admitted
     state in `#dispute-summary`.
   - Submit `#dispute-form`; expect the real state and participation epoch. Select `Revocation` or
     `Finality` only when valid for the current state. `Correction` must leave
     `replacement_claim_id` null; `Supersession` must name a real admitted replacement claim ID.

5. **Passport and pagination**
   - Use the same subject, grant, recipient, and a period covering the captured claims in
     `#passport-form`; set `#passport-limit` to `1`.
   - Submit the form; expect signal articles under `#passport-results .signal`, raw entries under
     `#passport-results details`, type counts with separate active and disputed values, and no
     headline total or person score.
   - When `next_cursor` is present, `#passport-next` must enable and fetch the next real page.
     `#passport-previous` must return to the prior cursor. The editable cursor is
     `#passport-cursor`.

6. **Refusals stay visible**
   - Enter epoch `0`, malformed JSON, a mismatched grant, or an out-of-range Passport limit.
   - Local shape errors must produce `#exchange-state.is-error` without claiming a request was
     sent. Upstream refusals must show their real non-2xx status, problem JSON, and request ID.
   - `#passport-results` must not retain or render a result page after a failed Passport request.

## Local smoke

From the repository root, run `scripts/development/local-stack.sh`, or
`LOCAL_STACK_KEEP=1 scripts/development/local-stack.sh` to keep it available for browser journeys.
Requires Docker, Compose 2.24.4+, Python 3, and curl. No existing runtime material is needed: the
script generates bootstrap credentials, migrates/grants PostgreSQL, onboards the demo client using
the manager only through the API's private loopback listener, and runs both live edge-policy checks.

The summary JSON gives the loopback HTTP browser URL, HTTPS edge URLs, generated demo coordinates,
the pinned root path, and an exact teardown command. Browser → shell uses loopback HTTP;
shell → Caddy uses pinned-root TLS, and Caddy → API stays on the private container network.
Only this disposable project's resources are removed on exit unless explicitly kept. See
[`deploy/development/README.md`](../../deploy/development/README.md#local-smoke) for port overrides,
credential permissions, and cleanup details.
