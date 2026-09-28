# RataHQ browser audit — 2026-09-28

**20 findings: 3 P1, 15 P2, 2 P3.** P1 means fix first; P2 affects a workflow, accessibility, or recovery; P3 is a lower-impact clarity/state issue. B14 is an explicit usability assessment. All other findings are backed by a reproduced browser state or automated accessibility result.

GhostChrome v0.7.1 drove Chrome against freshly built local RataHQ binaries and a disposable PostgreSQL 18.6 instance. Public and operator shells were separate. All identities, registrations, claims, rotations, and disable actions were synthetic. The public-host route block was additionally exercised through a disposable Caddy edge. No product source files were changed.

Source revision: `c516687735617524f1c55d8c77e622d91ddd965f`. Binary hashes and tool versions: [manifest.json](manifest.json). Environment coordinates: [environment.json](environment.json).

## Priority list

| ID | Priority | Finding |
|---|---|---|
| [B01](#b01) | P1 | Consumer projections are silently cut off at 480 characters |
| [B02](#b02) | P1 | Double submission saves a claim but tells the user it was refused |
| [B03](#b03) | P1 | A late unlock response reverses the visible Lock state |
| [B04](#b04) | P2 | Operator tables force the entire mobile page to shrink |
| [B05](#b05) | P2 | Correction instructions contradict the lifecycle contract |
| [B06](#b06) | P2 | The public landing page promotes a blocked workbench |
| [B07](#b07) | P2 | Check on a successful registration approval returns operation-not-found |
| [B08](#b08) | P2 | Consumer write results discard the IDs and state needed for the next action |
| [B09](#b09) | P2 | Revoked credentials remain labeled Unlocked and verified |
| [B10](#b10) | P2 | Consumer network failures are presented as a server refusal with HTTP 0 |
| [B11](#b11) | P2 | Secondary text fails contrast checks on all five surfaces |
| [B12](#b12) | P2 | Operator activity is not keyboard-scrollable and has invalid list semantics |
| [B13](#b13) | P2 | A filed registration can be accidentally submitted again |
| [B14](#b14) | P2 | First successful consumer use requires out-of-band schema knowledge |
| [B15](#b15) | P2 | Roster omits applications this console just approved |
| [B16](#b16) | P3 | The approval queue initially looks blank rather than loading or empty |
| [B17](#b17) | P2 | Workbench submit feedback is several screens away from the action |
| [B18](#b18) | P2 | Blank consumer dates become Unix zero instead of validation errors |
| [B19](#b19) | P3 | Failed Passport reads retain stale paging status |
| [B20](#b20) | P2 | Registration throttling provides no useful recovery guidance |

## Reproduction and recommendations

<a id="b01"></a>
### B01 · P1 · Consumer projections are silently cut off at 480 characters

**Type:** Functionality.

**Reproduce:** Unlock a valid consumer, submit a claim, and read its projection.

**Observed:** The HTTP 200 body contains the complete signals, but the UI shows only the first 480 characters of JSON. Even the single-claim new-user projection ends at claim_text without showing its value. There is no expand, download, raw-response view, or paging control.

**Fix direction:** Render the signals and full response; support next_cursor so a consumer can inspect every authorized record.

**Source:** `engine/ratahq-shell/static/consumer.js:410`.

**Evidence:** [consumer-projection-success.json](evidence/consumer-projection-success.json), [consumer-projection-network.json](evidence/consumer-projection-network.json), [fullflow-projection.json](evidence/fullflow-projection.json), [projection-truncated.png](evidence/projection-truncated.png).

<a id="b02"></a>
### B02 · P1 · Double submission saves a claim but tells the user it was refused

**Type:** Functionality.

**Reproduce:** Unlock, enter a valid fresh claim, then activate Sign and submit claim twice before the first response finishes. The probe delays delivery of real responses by 800 ms to reproduce an ordinary slow connection.

**Observed:** Both writes run: the first returns 200 and the second 409 claim-conflict. The last visible result is The claim was refused, despite the saved claim. The button remains enabled while requests are pending; consumer actions do not retain an idempotency key for retries.

**Fix direction:** Disable each mutation while pending, show progress, preserve a key for the logical submission, and distinguish replay from a new write.

**Source:** `engine/ratahq-shell/static/consumer.js:313`.

**Evidence:** [consumer-double-submit.json](evidence/consumer-double-submit.json).

<a id="b03"></a>
### B03 · P1 · A late unlock response reverses the visible Lock state

**Type:** Functionality.

**Reproduce:** While unlocked, start Unlock and verify again. Delay delivery of its real verification response by two seconds, press Lock and forget seed, then let verification finish.

**Observed:** The UI changes back to Unlocked and verified and re-enables actions. The credential has actually been cleared: clicking Read dispute sends no request and shows no result (four captured requests before and after). This is a stale-response/UI defect, not evidence of a server authorization bypass.

**Fix direction:** Invalidate pending unlock attempts on lock/navigation and check that the same credential generation is still current before applying results.

**Source:** `engine/ratahq-shell/static/consumer.js:202`.

**Evidence:** [consumer-lock-immediate.json](evidence/consumer-lock-immediate.json), [lock-race-confirmed.json](evidence/lock-race-confirmed.json), [lock-race.png](evidence/lock-race.png).

<a id="b04"></a>
### B04 · P2 · Operator tables force the entire mobile page to shrink

**Type:** Responsive layout.

**Reproduce:** Unlock the operator console with activity/operation data and set a 390 px viewport.

**Observed:** documentElement.clientWidth is 390, but scrollWidth is 848 and visualViewport.scale is about 0.46. Tables escape their containers; the whole dashboard becomes tiny. The earlier, smaller dataset already expanded it to 640 px. Public surfaces do not show this overflow at 320/390/768/1366 px.

**Fix direction:** Contain table overflow in named keyboard-accessible regions or render narrow-screen rows; keep document width equal to viewport width.

**Source:** `engine/ratahq-shell/static/app.css:1933`.

**Evidence:** [operator-mobile-overflow.json](evidence/operator-mobile-overflow.json), [responsive-layout.json](evidence/responsive-layout.json), [operator-390.png](evidence/operator-390.png).

<a id="b05"></a>
### B05 · P2 · Correction instructions contradict the lifecycle contract

**Type:** Functionality / guidance.

**Reproduce:** Admit a claim, select Correction, and follow the visible instruction to supply a real replacement claim ID.

**Observed:** The backend returns 422 lifecycle-transition-invalid: only Supersession requires replacement_claim_id. Leaving replacement_claim_id null successfully creates corrected state. The page and README explicitly tell users Correction requires a replacement.

**Fix direction:** Describe replacement_claim_id as Supersession-only, align the examples and documentation, and validate the distinction before sending.

**Source:** `engine/ratahq-shell/static/index.html:148`.

**Evidence:** [all-lifecycle-transitions.json](evidence/all-lifecycle-transitions.json), [correction-default-result.json](evidence/correction-default-result.json).

<a id="b06"></a>
### B06 · P2 · The public landing page promotes a blocked workbench

**Type:** Navigation.

**Reproduce:** Open the public site through its repository Caddy route policy; click Explore the workbench. Reproduced with that exact public-site block on a disposable local HTTP edge.

**Observed:** Landing, Join, and Console return 200, but the advertised Workbench CTA and navigation return the edge-owned 404 Not available here. The failure is deterministic from the shipped allowlist. No deployed-site URL was provided, so this is local edge-policy evidence.

**Fix direction:** Hide private-workbench navigation on the public host, or link to an explicitly described accessible demo location.

**Source:** `deploy/development/Caddyfile:126; engine/ratahq-shell/static/landing.html:41`.

**Evidence:** [public-workbench-dead-end.json](evidence/public-workbench-dead-end.json), [public-route-status.json](evidence/public-route-status.json).

<a id="b07"></a>
### B07 · P2 · Check on a successful registration approval returns operation-not-found

**Type:** Functionality.

**Reproduce:** Approve a registration, then press Check on its Operations history row.

**Observed:** Approval succeeds and is recorded, but Check uses the general management-operation lookup and returns 404 operation-not-found, operation is unavailable in this authority context. Directly pasting the issued approval operation ID does the same. Lifecycle-operation lookup works.

**Fix direction:** Route registration decisions to a supported readback, or present the registration decision record instead of offering an incompatible operation lookup.

**Source:** `engine/ratahq-shell/static/operator.js:798`.

**Evidence:** [approved.json](evidence/approved.json), [approval-check-result.json](evidence/approval-check-result.json), [approval-operation-lookup.json](evidence/approval-operation-lookup.json), [rotate-lookup-confirmed.json](evidence/rotate-lookup-confirmed.json).

<a id="b08"></a>
### B08 · P2 · Consumer write results discard the IDs and state needed for the next action

**Type:** Functionality / usability.

**Reproduce:** Submit a valid consumer claim, then try to use its lifecycle or dispute form.

**Observed:** The response includes claim_id, participation_epoch and state, but the UI displays only Operation. It does not fill the claim ID or event editor and offers no raw response. Event success likewise omits the resulting state. The workbench already performs the useful handoff.

**Fix direction:** Display/copy claim ID, state and epoch, expose the full response, and populate subsequent forms without overwriting user edits.

**Source:** `engine/ratahq-shell/static/consumer.js:342`.

**Evidence:** [consumer-claim-settled.json](evidence/consumer-claim-settled.json), [consumer-claim-network.json](evidence/consumer-claim-network.json), [consumer-claim-success.json](evidence/consumer-claim-success.json), [consumer-event-network.json](evidence/consumer-event-network.json).

<a id="b09"></a>
### B09 · P2 · Revoked credentials remain labeled Unlocked and verified

**Type:** Authentication UX.

**Reproduce:** Unlock a consumer, rotate its key in the operator console, then perform another consumer read using the old file.

**Observed:** The backend correctly refuses invalid-client, but the green Unlocked and verified result remains and all action buttons stay enabled. The operator console handles expired sessions by returning to its gate; the consumer does not.

**Fix direction:** On authentication-invalid responses, clear the active credential, disable actions, and explain that a current credential is needed.

**Source:** `engine/ratahq-shell/static/consumer.js:428`.

**Evidence:** [revoked-credential-ui.json](evidence/revoked-credential-ui.json), [operator-session-expired.json](evidence/operator-session-expired.json).

<a id="b10"></a>
### B10 · P2 · Consumer network failures are presented as a server refusal with HTTP 0

**Type:** Error recovery.

**Reproduce:** Unlock a consumer, simulate fetch rejecting as it does when offline, and submit a dispute read.

**Observed:** The screen says The dispute state was refused / HTTP status 0. It does not say the server could not be reached or distinguish an unknown write outcome from a business refusal. api() records network:true, but action handlers discard it.

**Fix direction:** Show an unreachable/offline state with a retry path; for interrupted writes, explicitly preserve the uncertain outcome and retry identity.

**Source:** `engine/ratahq-shell/static/consumer.js:162`.

**Evidence:** [consumer-network-error.json](evidence/consumer-network-error.json), [workbench-network-error.json](evidence/workbench-network-error.json).

<a id="b11"></a>
### B11 · P2 · Secondary text fails contrast checks on all five surfaces

**Type:** Accessibility.

**Reproduce:** Run axe-core 4.13.0 inside the GhostChrome-controlled browser on each page.

**Observed:** All five pages have color-contrast violations. Example: #5f6c69 on #121819 is 3.27:1 at roughly 11–12 px, below 4.5:1 for normal text. Operator metadata, timestamps and table headers are particularly affected. The result counts depend on displayed data.

**Fix direction:** Raise the faint-text token contrast and retest all surface/background combinations, including status and muted rows.

**Source:** `engine/ratahq-shell/static/app.css:21`.

**Evidence:** [axe-landing.json](evidence/axe-landing.json), [axe-workbench.json](evidence/axe-workbench.json), [axe-join.json](evidence/axe-join.json), [axe-consumer.json](evidence/axe-consumer.json), [axe-operator.json](evidence/axe-operator.json).

<a id="b12"></a>
### B12 · P2 · Operator activity is not keyboard-scrollable and has invalid list semantics

**Type:** Accessibility.

**Reproduce:** Fill the operator activity feed, inspect keyboard focusability, and run axe.

**Observed:** The scrolling feed has no tabindex or focusable descendants. An ol has role=log, leaving its li children without a list parent; axe flags both role and listitem errors. The Operations table also has an empty action-column header.

**Fix direction:** Put the live-log role on an appropriate wrapper, retain list semantics, make the overflow region keyboard reachable and labeled, and give the action column a visually hidden heading.

**Source:** `engine/ratahq-shell/static/operator.html:144; engine/ratahq-shell/static/operator.js:792`.

**Evidence:** [operator-feed-keyboard.json](evidence/operator-feed-keyboard.json), [axe-operator.json](evidence/axe-operator.json).

<a id="b13"></a>
### B13 · P2 · A filed registration can be accidentally submitted again

**Type:** Functionality.

**Reproduce:** Successfully file a registration, then edit Contact or download the credential again.

**Observed:** Submit request becomes enabled again while the old success result remains. refreshFilingState checks only key generation/download, not whether that key/application was already filed. Each filing creates a fresh idempotency key, so this is not a safe replay.

**Fix direction:** Track the filed request, keep it in a submitted state, and require an explicit new-request/edit flow with a stable retry identity.

**Source:** `engine/ratahq-shell/static/join.js:102`.

**Evidence:** [join-resubmit-enabled.json](evidence/join-resubmit-enabled.json), [join-download-reenables-filed.json](evidence/join-download-reenables-filed.json).

<a id="b14"></a>
### B14 · P2 · First successful consumer use requires out-of-band schema knowledge

**Type:** Usability gap.

**Reproduce:** Follow registration and approval into a newly unlocked consumer console without consulting repository code.

**Observed:** Claim and event editors are empty; their placeholders contain ellipses rather than usable examples. There is no in-product schema/help link or template loader, and grant/context/purpose bindings are not guided. The full flow succeeded only after the audit copied and adapted a workbench example. This is a usability assessment, not a backend rejection bug.

**Fix direction:** Offer valid editable templates, explain how bindings relate, link complete schema documentation, and carry appropriate setup values into the first action.

**Source:** `engine/ratahq-shell/static/consumer.html:87`.

**Evidence:** [consumer-initial.txt](evidence/consumer-initial.txt), [consumer-default-fields.json](evidence/consumer-default-fields.json), [fullflow-claim.json](evidence/fullflow-claim.json), [fullflow-lifecycle.json](evidence/fullflow-lifecycle.json).

<a id="b15"></a>
### B15 · P2 · Roster omits applications this console just approved

**Type:** Functionality.

**Reproduce:** Approve a self-service application and inspect Applications seen by this shell.

**Observed:** It initially says No applications seen by this shell since it started, despite the successful approval in Operations. After another onboarding attempt, it lists that attempted app but still omits approved registrations. renderRosterApps discards every action other than onboard.

**Fix direction:** Include successful registration approvals in the shell-observed roster and label its intentionally limited scope precisely.

**Source:** `engine/ratahq-shell/static/operator.js:831`.

**Evidence:** [approved.json](evidence/approved.json), [operator-final-roster.json](evidence/operator-final-roster.json).

<a id="b16"></a>
### B16 · P3 · The approval queue initially looks blank rather than loading or empty

**Type:** Usability.

**Reproduce:** Sign in or reload an existing operator session while pending or approved registration data exists.

**Observed:** Requests and its count remain blank until Refresh queue is pressed. Neither initial entry nor normal polling loads approvals; there is no Not loaded message to distinguish this from an empty queue.

**Fix direction:** Load the default queue on entry and show loading, empty, error and refresh states explicitly.

**Source:** `engine/ratahq-shell/static/operator.js:1388`.

**Evidence:** [operator-dashboard.txt](evidence/operator-dashboard.txt), [operator-resume-queue.json](evidence/operator-resume-queue.json), [approvals-pending.json](evidence/approvals-pending.json).

<a id="b17"></a>
### B17 · P2 · Workbench submit feedback is several screens away from the action

**Type:** Usability.

**Reproduce:** Click Submit signal through GhostChrome’s semantic button click at a normal desktop viewport.

**Observed:** The button was at y≈357 in an 800 px viewport; the success/error exchange was at y≈2728. The page neither moves focus nor shows an adjacent capture result, so a sighted user receives no durable local confirmation and may resubmit.

**Fix direction:** Show concise status and a result ID next to each form, with a link to the detailed exchange; preserve accessible live announcements.

**Source:** `engine/ratahq-shell/static/app.js:451; engine/ratahq-shell/static/index.html:232`.

**Evidence:** [workbench-feedback-position.json](evidence/workbench-feedback-position.json).

<a id="b18"></a>
### B18 · P2 · Blank consumer dates become Unix zero instead of validation errors

**Type:** Validation / usability.

**Reproduce:** Fill valid projection bindings, clear both required date fields, and submit.

**Observed:** The novalidate form converts empty strings with Number("") to 0 and sends the request. The UI reports owner-presentation-refused instead of missing dates. Initial values 1 and 2 also represent January 1970, making the first projection need unnecessary epoch arithmetic.

**Fix direction:** Reject empty fields before numeric conversion, use safe integers, and provide date/time controls with meaningful defaults and visible timezone.

**Source:** `engine/ratahq-shell/static/consumer.js:379; engine/ratahq-shell/static/consumer.html:166`.

**Evidence:** [consumer-blank-dates.json](evidence/consumer-blank-dates.json), [consumer-default-fields.json](evidence/consumer-default-fields.json).

<a id="b19"></a>
### B19 · P3 · Failed Passport reads retain stale paging status

**Type:** State feedback.

**Reproduce:** Fetch a valid Passport page with a next cursor, then submit a mismatched grant.

**Observed:** The results correctly become an error and Next disables, but the page-status line still says After cursor: start · next cursor: <old claim>. It describes the old successful selection beside a failed current request.

**Fix direction:** Reset or clearly mark cursor metadata when a fetch fails, and keep the result, status line and controls synchronized.

**Source:** `engine/ratahq-shell/static/app.js:757`.

**Evidence:** [passport-failed-settled.json](evidence/passport-failed-settled.json).

<a id="b20"></a>
### B20 · P2 · Registration throttling provides no useful recovery guidance

**Type:** Error recovery.

**Reproduce:** After using the local join burst, attempt another filing (re-downloading a filed credential can re-enable this accidentally).

**Observed:** The UI says Filing refused / operation-capacity-exhausted / registration filing capacity is exhausted. This is the shell’s per-IP throttle (burst 3, replenishment one per ten minutes), but the response does not explain waiting, shared-IP effects, or when to retry. It can be mistaken for a full operator queue.

**Fix direction:** Use distinct rate-limit messaging and Retry-After guidance, preserve the form and credential, and avoid unnecessary duplicate filing attempts.

**Source:** `engine/ratahq-shell/src/app.rs:627; engine/ratahq-shell/src/join.rs:28`.

**Evidence:** [join-rate-or-duplicate.json](evidence/join-rate-or-duplicate.json).

## Coverage and passing behavior

- **Five surfaces:** landing, workbench, Join, consumer, operator; control inventory records 144 elements, including hidden controls and repeated links. This is an inventory count, not a claim that every element has an independent test.
- **Viewport sweep:** 1366, 768, 390, and 320 pixels; screenshots for desktop and phone. Public pages fit these widths. The data-filled operator page fails mobile containment.
- **Workbench:** all six canonical claim examples admitted; every lifecycle kind exercised. Dispute, Finality, Withdrawal, Supersession, Revocation and Expiry succeeded with matching readback; Correction succeeded with null replacement and failed when following the erroneous replacement guidance. Explicit-key replay returned the same operation; altered meaning under the same key correctly returned 409. Stale epochs, malformed JSON, invalid grants, native numeric validation and network failure were exercised.
- **Passport:** initial read, forward/back navigation, invalid grant, unknown subject and terminal-page navigation. See [pagination-verified.json](evidence/pagination-verified.json) for final remeasured page/signal counts.
- **Join → consumer:** generated a browser keypair, downloaded and reloaded its credential, filed a real request, observed a pending credential refusal, approved/refused requests with confirmation, and completed claim → projection → lifecycle → dispute as a newly approved client. Invalid JSON files and ordinary lock behavior were checked. Required bindings/templates were supplied manually from the shipped workbench.
- **Operator:** wrong/short token, successful login, session resume, logout and server-session invalidation; dashboard telemetry, activity filters, Pause/Resume; empty and invalid form inputs; onboarding confirmation cancellation and already-onboarded refusal; registration Pending/Approved/Refused/All filters; successful key rotation and authority disable; lifecycle operation lookup; valid/missing disputes; registration-history Check and roster consistency.
- **Accessibility:** axe-core executed inside Chrome via GhostChrome, plus skip-link focus, keyboard entry, control names, fragment targets, focus styling and scroll-region inspection. Skip links worked on all five surfaces. Automated checks are not a full assistive-technology evaluation.
- **Network/error evidence:** real response bodies and statuses were captured in the page where needed; ordinary successful consumer runs had no captured JavaScript errors. Offline handling and response-order races used explicitly documented fetch rejection/delay injection, with real backend responses for the races.

## Limits and interpretation

This is a broad local browser audit, not proof that every possible defect has been found. No deployed URL was supplied. TLS termination, real deployment drift, Safari/Firefox, real devices, actual screen readers, SSO against a configured identity provider, and natural 30-minute/12-hour session expiry were not exercised. Operator session invalidation was exercised directly. Production data and external contacts were not touched. The backend was real for functional flows; it was not replaced with canned success responses.

Native validation preventing an invalid workbench submit is not counted as a failed request. Expected authorization refusals (pending keys, another workload’s claim, stale epochs, invalid grants, already-onboarded applications) are passing boundary checks. The preserved exploratory logs include tool errors and a few reads taken before requests settled; the finding-specific evidence and final rechecks supersede those early readings. Full-page GhostChrome captures exhibited extra blank padding, so responsive findings use viewport screenshots and measured DOM geometry instead.

## Suggested fix order

1. Repair consumer response rendering, mutation retry behavior and lock races (B01–B03).
2. Repair Correction guidance, public navigation, registration Check and mobile operator layout (B04–B07).
3. Add consumer handoff/recovery and first-use guidance, then resolve accessibility and remaining state feedback issues.

Coverage ledger: [GATES.md](GATES.md). Exploratory scenario scripts and raw evidence are retained beside this report. The disposable environment is cleaned up after verification; the environment file records the original, no-longer-running addresses.
