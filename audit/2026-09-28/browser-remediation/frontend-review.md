# Independent frontend integration review

Date: 2026-09-28
Scope: the current worktree versions of `engine/ratahq-shell/static/consumer.js`, `consumer.html`, `join.js`, `join.html`, `app.js`, `index.html`, `operator.js`, `operator.html`, and the shared `app.css`.
Reviewer: independent frontend-review leaf. Production frontend files were not edited by this review.

The final re-review found all eight findings from the earlier browser sweep fixed in the current source and independently retested. The static preview was `http://127.0.0.1:58042`, as recorded in `evidence/static-preview.json`. Browser probes used a separate GhostChrome session and mocked `fetch` or delayed browser primitives; they do not establish production backend behavior.

The real backend was unavailable during this re-review because of the pending backfill restart issue. The integrated PostgreSQL/API/BFF journey, real cryptographic status/replay behavior, cross-browser matrix, and data-filled accessibility checks remain outside this leaf and must not be inferred from the static evidence below.

## Four-pass review

### Pass 1 — source, contract, and wiring review

The consumer mutation path still installs its pending guard before digesting or signing (`consumer.js:981-1023`), freezes the logical payload, retains one idempotency key through retry, and stores only `{client_id, action, idempotency_key, payload_digest}` (`consumer.js:321-362`). `setLocked` increments the credential generation, aborts tracked requests, clears the seed bytes, and disables action controls (`consumer.js:534-554`).

Consumer history reconciliation now requires both the exact scoped action kind and exact idempotency key (`consumer.js:1463-1495`). Reload metadata is normalized from `idempotency_key` and `payload_digest`, and the backend's nested `summary.idempotency_key` is accepted. A shared claim or target identifier cannot prove an unrelated write.

The join status proof uses the dedicated proof type and challenge audience (`join.js:730-750`), and the status endpoint receives only `{challenge_id, proof}` (`join.js:870-873`). Status credential loading checks the generation after each asynchronous boundary and clears stale seed bytes (`join.js:677-709`). Pending refresh scheduling remains visible-only and is invoked after transient failures (`join.js:605-639`, `815-880`).

The workbench prepares a generated or user-supplied key before the first Capture/Lifecycle request and freezes the complete pending payload (`app.js:304-337`, `752-846`). Operator registration decisions retain the pending object and exact key across unknown outcomes, require a successful record check before retry, and expose the same-key retry (`operator.js:1613-1775`). Operator lifecycle epochs are parsed as safe non-negative integers before confirmation (`operator.js:2092-2123`).

The redesigned documents have no duplicate IDs, missing label targets, broken ARIA references, or missing local script references. Consumer and operator generic containers used as grouping controls have explicit `role="group"` and labels. The operator epoch and radio rows use wrapping fieldsets with `min-width: 0`; history filters use bounded grid columns. This preserves the 320px no-body-overflow behavior while allowing the intentionally horizontally scrollable section navigation.

### Pass 2 — fixed-finding retests

Each earlier finding is retained here as a disposition so a reviewer can map the original trigger to current evidence.

#### FR-01 · P2 · Consumer stale credential-file error

**Disposition: fixed and retested.** The read catch now checks the captured generation before rendering (`consumer.js:623-639`). In an independent GhostChrome probe, an invalid file read delayed 220ms while a valid file was selected 25ms later. The final state was `UNLOCKED`, client `client-final`, and the result contained no stale “not JSON” error.

#### FR-02 · P1 · Consumer Lock and read-path awaits

**Disposition: fixed and retested.** `signedReadBody` checks the generation after signing and suppresses stale signing errors (`consumer.js:723-735`). Projection, dispute, history, and history-detail all use it before transport (`consumer.js:1242-1265`, `1340-1348`, `1520-1533`, `1580-1587`). `consumer-review-regressions-vm.mjs` returned `CONSUMER_REVIEW_REGRESSIONS_VM_OK`; its lock probe covers all four routes. A separate delayed-sign GhostChrome probe captured only `/consumer/config` and `/consumer/verify`, with zero `/consumer/projection` requests after Lock and the session left `LOCKED`.

#### FR-03 · P2 · Consumer lifecycle type validation

**Disposition: fixed and retested.** `validateLifecycle` now requires one of the supported lifecycle kinds and a non-negative safe numeric timestamp (`consumer.js:1162-1172`). A current browser probe submitted JSON `null`, numeric string, and `MadeUp` kind variants; all three were blocked locally and the lifecycle endpoint call count stayed zero. The consumer VM repeats those checks.

#### FR-04 · P2 · Join stale status-file error

**Disposition: fixed and retested.** `loadStatusCredential` checks generation after file text, after public-key derivation, and in the catch; stale normalized seed bytes are zeroed (`join.js:677-709`). The independent delayed-file probe ended with `Loaded client-review-race · key key-review`, an enabled Check status control, and an empty file-error element. `join-adversarial.py` also recorded `stale_file_error.error` as empty.

#### FR-05 · P2 · Join pending refresh after transient failure

**Disposition: fixed and retested.** `statusFailure` schedules another refresh whenever a stale pending result is visible (`join.js:605-639`), and the challenge failure branch routes through it (`join.js:836-846`). With a pending result, one transient challenge rejection, and a shortened mock timer, the independent probe observed repeated challenge attempts (`challengeCalls: 10`, `statusCalls: 8`) while the page remained visible. The reproducible adversarial script returned `refresh_recovered: true` and `challenge_calls: 3`.

#### FR-06 · P1 · Workbench blank-key unknown retry

**Disposition: fixed and retested.** `prepareMutation` mints a key for a blank field, stores it with the immutable payload, and reuses it when the logical payload is unchanged (`app.js:304-337`). The current Capture and Lifecycle handlers pass the prepared payload (`app.js:759-773`, `834-846`). `frontend-regressions.py` returned `FRONTEND_REGRESSIONS_OK`; its evidence records generated keys and byte-identical first/retry bodies for both actions, changed payloads receiving a new key, and user-supplied keys preserved exactly.

#### FR-07 · P1 · Operator decision unknown retry

**Disposition: fixed and retested.** Unknown network, protocol, rate-limit, timeout, and 5xx results retain `state.pendingDecision` and its key (`operator.js:1613-1765`). A record check must confirm pending before enabling “Retry same decision”; the confirmed retry calls the same endpoint with the same key (`operator.js:1625-1685`, `1732-1775`). `frontend-regressions.py` returned `FRONTEND_REGRESSIONS_OK`; its current evidence records one record check, two decision bodies with the same key, and final decision success.

#### FR-08 · P2 · Operator unsafe lifecycle epochs

**Disposition: fixed and retested.** `readEpoch` rejects values that are not safe non-negative integers (`operator.js:2092-2105`), and all three client/key/grant epoch fields use it before opening the confirmation dialog (`operator.js:2118-2123`). The current regression probe entered `9999999999999999999` in each field, observed the safe-integer refusal with the corresponding field focused, and captured zero lifecycle requests.

#### Final follow-up · P2 · Operator queue refresh preserves draft and focus

**Disposition: fixed and retested.** `refreshApprovals` saves an in-progress refusal reason before fetching and only replaces the queue with a loading/error panel before the first successful load (`operator.js:1477-1511`). After a successful refresh it restores the focused control and text selection (`operator.js:1520-1529`); after a failed refresh of an already loaded queue it keeps the existing DOM and reports `Refresh failed · showing previous queue` in the adjacent metadata. The current `frontend-regressions.py` branch returned `FRONTEND_REGRESSIONS_OK`; evidence records the same reason node, value, focus, and selection on success and synthetic failure.

### Pass 3 — browser, storage, proof, and static checks

The following checks passed against the current source:

- `node --check` passed for `consumer.js`, `join.js`, `app.js`, and `operator.js`.
- `python3 audit/2026-09-28/browser-remediation/static-semantics.py` returned `STATIC_DOCUMENT_SEMANTICS_OK` for landing, index, join, consumer, and operator. It reported no duplicate IDs, missing labels, broken ARIA or fragment targets, or missing scripts.
- `node consumer-review-regressions-vm.mjs` returned `CONSUMER_REVIEW_REGRESSIONS_VM_OK`; `node consumer-reconciliation-vm.mjs` returned `CONSUMER_RECONCILIATION_VM_OK`. These cover stale unlock, lock during verification, all four read paths, lifecycle type validation, exact kind/key reconciliation, reload metadata normalization, wrong-kind and wrong-key non-reconciliation, and a well-formed JSON 429 remaining an actionable refusal.
- `python3 join-adversarial.py` returned `JOIN_ADVERSARIAL_FRONTEND_OK`, including stale-file recovery, hidden-page timer behavior, malformed status handling, and pending refresh recovery. `python3 frontend-probes.py` returned `FRONTEND_PROBES_OK`, `JOIN_FRONTEND_PROBES_OK`, and `LIFECYCLE_PAGINATION_FRONTEND_OK`; the probes cover correction replacement rejection, local result handoff, filed no-refile after re-download, empty-date validation, and failed-third-page cursor reset.
- `python3 frontend-regressions.py` returned `FRONTEND_REGRESSIONS_OK` for workbench key identity, operator decision recovery, typed epoch refusal, and queue refresh draft/focus preservation.
- An independent current browser reconciliation probe stored only secret-free pending metadata, matched a nested exact-key `claim-submitted` event, cleared the metadata, and left an unrelated same-target/wrong-kind event unresolved. `consumer-reconciliation-vm.mjs` repeats the compatibility and wrong-key cases.
- An independent storage-boundary probe found no seed or raw claim payload in `sessionStorage` after an unknown write; only the pending client/action/key/digest metadata record remained. The seed was present only in the page's in-memory credential object and was cleared by Lock.
- An independent status-proof probe captured status request keys exactly `challenge_id` and `proof`; the decoded JWT header used `typ: ratahq-registration-status+jwt`, claims used the challenge audience and client/key identity, and the seed did not occur in the request body. This is a mocked transport check.
- At a 320px GhostChrome viewport, the landing page, workbench, join page, consumer page, and operator page each had `document.documentElement.scrollWidth === 320` and `document.body.scrollWidth === 320`; the consumer's section navigation was the only intentionally scrollable child. This is a static empty-state geometry check, not the full data-filled responsive gate.
- `git diff --check` passed for the reviewed source files and review artifacts.

### Pass 4 — final-version review and release boundary

The eight original triggers and the final operator queue-refresh follow-up were re-read against the final source and retested after the latest consumer history, consumer Lock, join status, workbench key, operator decision, epoch, queue-preservation, and responsive CSS changes. No additional frontend correctness defect was found in the reviewed scope.

This leaf is complete as an independent static/mock frontend review. It is not a production-ready verdict: the real backend/API/BFF integration, PostgreSQL durability and restart journey, browser-engine matrix, live status nonce/replay checks, data-filled accessibility and responsive checks, and deployment rollout gates remain authoritative and unresolved here.
