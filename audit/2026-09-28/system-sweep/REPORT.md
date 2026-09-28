# System sweep — 2026-09-28

Reviewed base: `d4bbcc3`, initially clean working tree. This report describes that
revision plus the accompanying shell, transport and capacity fixes. All five code
findings are addressed; deployed load/recovery admission remains an operational gate. This is a source and local-runtime review, not production admission.

The sweep traced API admission, owned mutations, cancellation and poison fencing,
PostgreSQL transaction/read limits, service staging, operator sessions/SSO, Rust
and Elixir clients, Kubernetes resource limits, and selected deployment scripts.
It used the repository's architecture decisions and existing remediation evidence.
It did not exhaustively audit the research mathematics, contact the deployed host,
run a production load test, or independently certify every previously closed gate.

## Findings, ordered by impact

### [High] R6 — Operator SSO did not bind callbacks to the initiating browser — FIXED

- **Evidence:** `engine/ratahq-shell/src/oidc.rs`, `login`, `callback`, and
  `PendingLogins`; regression in `tests/operator_oidc.rs` named
  `remediation_sweep_oidc_callback_requires_the_initiating_browser`.
- **Symptom:** A fresh HTTP client with only the issued code and state received an
  operator session, despite never starting the login. The failing regression
  returned 302 where 400 was required; see `oidc-before.txt`.
- **Source:** HMAC state, nonce and PKCE identified a server transaction, but no
  secret bound that transaction to its browser.
- **Consequence:** Callback injection/login CSRF and redemption of a captured,
  unspent operator callback from another browser. This does not bypass the
  provider signature or operator allowlist by itself.
- **Confidence:** High; reproduced against the actual shell router and mock provider.
- **Remedy:** A domain-separated secret in a ten-minute `__Host-` cookie, with
  Secure, HttpOnly, Path=/ and SameSite=Lax. Validate it before consuming state;
  reject missing, mismatched and duplicate cookies. The most recent login in one
  browser supersedes its earlier login cookie, documented in the operator runbook.
- **Verification:** Missing and foreign cookies refuse; the genuine cookie still
  completes the same unspent transaction. Existing signature, nonce, issuer,
  allowlist, replay, RS256 and HS256 journeys still execute with real login cookies.
- **False-positive check:** PKCE and nonce must themselves be bound to the user
  agent; merely reconstructing them from a transferable state is insufficient.
  See [RFC 9700 §2.1.1](https://www.rfc-editor.org/rfc/rfc9700.html#section-2.1.1).

### [High] R1/R4 — Snapshot publication budget was not a runtime memory budget — FIXED

- **Evidence:** The original 512 MiB encoded ceiling matched the whole Kubernetes
  process limit. Staging cloned authority and serialized/signed it before checking
  capacity. Admission separately allowed 512 MiB of request bodies. The new
  regression failed before the fix; see `snapshot-capacity-before.txt`.
- **Remedy:** Count borrowed canonical serialization before staging and before
  candidate encoding/signing. Ordinary authority is limited to 4 MiB; a finite
  recovery reserve raises the hard payload ceiling to 6,288,381 bytes, fitting an
  8 MiB encoded envelope. PostgreSQL refuses oversized historical rows in its
  SELECT before transferring their bytes. Decoding and direct encoding also check
  their bounds. API admission is 64 total requests with separate 32-slot classes.
- **Allocation changes:** Borrow registry/session/client/composite wire values;
  stream nested policy JSON and base64 instead of allocating whole intermediate
  strings/maps; remove redundant snapshot copies. Snapshot signers use the already
  locked `hex` implementation instead of allocating a temporary string per byte.
  Version-8 bytes, signing domains and authority validation remain compatible.
- **Recovery:** Normal capacity refusal preserves the old live/durable revision
  and does not poison. Management token issuance and authenticated key rotation /
  client disable operations can use the reserve. Tests fill beyond ordinary
  capacity, obtain a manager token, disable an existing consumer, and prove its
  token stays invalid after restart. Trusted local recovery is explicitly bounded.
- **Verification:** Real PostgreSQL oversized-row refusal; state-based rollback,
  continued valid writes, recovery and restart tests; whole-workspace gates. See
  [`snapshot-capacity.md`](snapshot-capacity.md) for a constrained-container ramp,
  raw logs, peak RSS, write/restart latency and contending reads. The follow-up
  [`HTTP/PostgreSQL validation`](http-postgres-validation.md) adds 6,128 successful
  measured requests, eight graceful restarts, exact durable retry/pagination checks,
  and 520 slow writers with read capacity preserved. A read-only snapshot upgrade
  preflight now measures both encoded and raw authority budgets; boundary tests run
  in CI. These full-stack trials use small synthetic authority, so they complement
  the near-capacity fixture without claiming a worst-case combined load.
- **Limits:** This does not make whole-state writes constant-time. Fixture results
  do not certify every authority shape or the deployed HTTP/PostgreSQL SLO. The
  deployed CLOSE-05 load/recovery admission gate remains necessary. Existing rows
  above 8 MiB require a migration/capacity plan before upgrading; no history is
  silently discarded. Continued unbounded history growth needs a separately
  reviewed persistence change.

### [Medium] R4 — OIDC response checks happened after unbounded buffering — FIXED

- **Evidence:** The original callback called `response.text().await` before its
  65,536-byte check. The locked oauth2 reqwest adapter used by discovery and token
  exchange called `response.bytes().await` without a size limit.
- **Symptom:** The nominal signing-key limit did not bound memory consumption;
  metadata and token responses had no analogous limit.
- **Source:** Validation occurred above a transport that buffered the entire body.
- **Consequence:** A faulty or compromised configured provider could make the
  console allocate large bodies. Request timeouts limit time, not received bytes.
- **Confidence:** High; transport implementation inspected locally.
- **Remedy:** One bounded provider transport now serves discovery, signing keys and
  token exchange. It rejects oversized Content-Length immediately and counts
  streamed chunks before appending, with a 64 KiB payload ceiling.
- **Verification:** `remediation_sweep_oidc_provider_bodies_are_bounded_before_completion`
  refuses both oversized declared length and an unfinished chunked body without
  waiting for EOF. Successful SSO exercises all three provider endpoints.
- **False-positive check:** The egress proxy limits destinations, not response
  sizes. Existing downstream credential-client limits did not cover this OIDC path.

### [Medium] R4 — Elixir SDK's advertised limit was post-allocation — FIXED

- **Evidence:** The original `:httpc` call buffered the body before its 4 MiB check.
  An oversized Content-Length with no body was still awaited after one second;
  see `elixir-response-limit-probe.txt`. The repaired client immediately returns
  `:response_too_large`; see `elixir-response-limit-after.txt`.
- **Remedy:** Mint 1.10.1 emits status, headers and data incrementally for every
  response status/framing mode. The SDK rejects oversized declared lengths and
  counts body chunks before retaining them, coalescing tiny fragments and detaching
  sub-binaries so transport buffers/list overhead cannot dominate the retained body; body limit is 4 MiB, headers 10 KiB.
  Passive reads, one overall deadline, and closing the socket on every return
  bound the receive lifecycle. TLS peer/hostname checks and no-redirect behavior
  remain enforced. Each request owns its connection, keeping slow reads separate
  from token issuance; this trades connection reuse for simple bounded ownership.
- **Why transport changed:** A tested patched Inets 9.8 accepted the new native
  options but still waited for EOF on an oversized close-delimited response. A
  version requirement alone did not satisfy the regression. Streaming avoids
  depending on that buffering behavior. Hex dependencies are checksum-locked.
- **Verification:** Oversized Content-Length (including errors), one unfinished
  giant chunk, cumulative chunks, close-delimited success/error responses and
  unfinished oversized headers all refuse without EOF. Exact-limit success and
  small non-2xx bodies retain their status/data. All 36 SDK tests pass locally and
  in the pinned Elixir 1.18 and 1.20.4 containers; existing TLS and concurrency tests
  remain active. `mix hex.audit` reports no retired or security-advisory packages.
- **Scope:** Elixir remains the first-party Wala client SDK. The RataHQ service is
  Rust. This repair introduces Mint plus its hpax dependency only into that SDK.

### [Low] R3/R4 — Callback fetched provider keys twice — FIXED

- **Evidence:** Locked `openidconnect 4.0.1` discovery already invokes
  `JsonWebKeySet::fetch_async`; the original callback immediately fetched the same
  JWKS URL again and replaced the first result.
- **Symptom:** Two key requests per callback, plus duplicate HTTP/JSON error paths.
- **Source:** The caller repeated behavior owned by the provider-discovery module.
- **Consequence:** One extra provider round trip and failure opportunity on every
  successful callback, including a second full-body allocation.
- **Confidence:** High; dependency source inspected and request counts asserted.
- **Remedy:** Use the fresh keys returned by discovery; delete the second fetch.
- **Verification:** RS256 and HS256 journeys each complete two logins with four
  key fetches total (one per login and callback), versus six in the original path.
  No wall-clock latency improvement is claimed from request-count evidence alone.
- **False-positive check:** Both requests occurred within one callback. Removing
  one does not introduce a key cache or remove signature validation.

## Verification

See `verification.json` for final command outcomes, test counts and advisory database
revision. Local evidence establishes the tested contracts and capacity refusals; it does not
refresh deployed load/recovery admission evidence.

The Rust advisory scan passes **under the repository policy**, which ignores
`RUSTSEC-2023-0071` for `rsa 0.9.10`. Repeating the engine scan from `/tmp` without
that policy reports the one RSA timing advisory and exits 1; both reports are
recorded. The existing exception in `.cargo/audit.toml` is scoped to public-key
ID-token verification in production; private RSA signing is in the mock provider
tests. It remains a dependency exception to track, not an unconditional clean bill
of health. No additional advisory was found in either lockfile under current policy.
