from pathlib import Path
import json,subprocess,hashlib,collections
P=Path(__file__).resolve().parent
findings=[]
def add(id,priority,title,kind,steps,observed,expected,source,evidence):
 findings.append(dict(id=id,priority=priority,title=title,kind=kind,reproduce=steps,observed=observed,recommendation=expected,source=source,evidence=evidence))
add('B01','P1','Consumer projections are silently cut off at 480 characters','Functionality',
 'Unlock a valid consumer, submit a claim, and read its projection.',
 'The HTTP 200 body contains the complete signals, but the UI shows only the first 480 characters of JSON. Even the single-claim new-user projection ends at claim_text without showing its value. There is no expand, download, raw-response view, or paging control.',
 'Render the signals and full response; support next_cursor so a consumer can inspect every authorized record.',
 'engine/ratahq-shell/static/consumer.js:410', ['consumer-projection-success.json','consumer-projection-network.json','fullflow-projection.json','projection-truncated.png'])
add('B02','P1','Double submission saves a claim but tells the user it was refused','Functionality',
 'Unlock, enter a valid fresh claim, then activate Sign and submit claim twice before the first response finishes. The probe delays delivery of real responses by 800 ms to reproduce an ordinary slow connection.',
 'Both writes run: the first returns 200 and the second 409 claim-conflict. The last visible result is The claim was refused, despite the saved claim. The button remains enabled while requests are pending; consumer actions do not retain an idempotency key for retries.',
 'Disable each mutation while pending, show progress, preserve a key for the logical submission, and distinguish replay from a new write.',
 'engine/ratahq-shell/static/consumer.js:313', ['consumer-double-submit.json'])
add('B03','P1','A late unlock response reverses the visible Lock state','Functionality',
 'While unlocked, start Unlock and verify again. Delay delivery of its real verification response by two seconds, press Lock and forget seed, then let verification finish.',
 'The UI changes back to Unlocked and verified and re-enables actions. The credential has actually been cleared: clicking Read dispute sends no request and shows no result (four captured requests before and after). This is a stale-response/UI defect, not evidence of a server authorization bypass.',
 'Invalidate pending unlock attempts on lock/navigation and check that the same credential generation is still current before applying results.',
 'engine/ratahq-shell/static/consumer.js:202', ['consumer-lock-immediate.json','lock-race-confirmed.json','lock-race.png'])
add('B04','P2','Operator tables force the entire mobile page to shrink','Responsive layout',
 'Unlock the operator console with activity/operation data and set a 390 px viewport.',
 'documentElement.clientWidth is 390, but scrollWidth is 848 and visualViewport.scale is about 0.46. Tables escape their containers; the whole dashboard becomes tiny. The earlier, smaller dataset already expanded it to 640 px. Public surfaces do not show this overflow at 320/390/768/1366 px.',
 'Contain table overflow in named keyboard-accessible regions or render narrow-screen rows; keep document width equal to viewport width.',
 'engine/ratahq-shell/static/app.css:1933', ['operator-mobile-overflow.json','responsive-layout.json','operator-390.png'])
add('B05','P2','Correction instructions contradict the lifecycle contract','Functionality / guidance',
 'Admit a claim, select Correction, and follow the visible instruction to supply a real replacement claim ID.',
 'The backend returns 422 lifecycle-transition-invalid: only Supersession requires replacement_claim_id. Leaving replacement_claim_id null successfully creates corrected state. The page and README explicitly tell users Correction requires a replacement.',
 'Describe replacement_claim_id as Supersession-only, align the examples and documentation, and validate the distinction before sending.',
 'engine/ratahq-shell/static/index.html:148', ['all-lifecycle-transitions.json','correction-default-result.json'])
add('B06','P2','The public landing page promotes a blocked workbench','Navigation',
 'Open the public site through its repository Caddy route policy; click Explore the workbench. Reproduced with that exact public-site block on a disposable local HTTP edge.',
 'Landing, Join, and Console return 200, but the advertised Workbench CTA and navigation return the edge-owned 404 Not available here. The failure is deterministic from the shipped allowlist. No deployed-site URL was provided, so this is local edge-policy evidence.',
 'Hide private-workbench navigation on the public host, or link to an explicitly described accessible demo location.',
 'deploy/development/Caddyfile:126; engine/ratahq-shell/static/landing.html:41', ['public-workbench-dead-end.json','public-route-status.json'])
add('B07','P2','Check on a successful registration approval returns operation-not-found','Functionality',
 'Approve a registration, then press Check on its Operations history row.',
 'Approval succeeds and is recorded, but Check uses the general management-operation lookup and returns 404 operation-not-found, operation is unavailable in this authority context. Directly pasting the issued approval operation ID does the same. Lifecycle-operation lookup works.',
 'Route registration decisions to a supported readback, or present the registration decision record instead of offering an incompatible operation lookup.',
 'engine/ratahq-shell/static/operator.js:798', ['approved.json','approval-check-result.json','approval-operation-lookup.json','rotate-lookup-confirmed.json'])
add('B08','P2','Consumer write results discard the IDs and state needed for the next action','Functionality / usability',
 'Submit a valid consumer claim, then try to use its lifecycle or dispute form.',
 'The response includes claim_id, participation_epoch and state, but the UI displays only Operation. It does not fill the claim ID or event editor and offers no raw response. Event success likewise omits the resulting state. The workbench already performs the useful handoff.',
 'Display/copy claim ID, state and epoch, expose the full response, and populate subsequent forms without overwriting user edits.',
 'engine/ratahq-shell/static/consumer.js:342', ['consumer-claim-settled.json','consumer-claim-network.json','consumer-claim-success.json','consumer-event-network.json'])
add('B09','P2','Revoked credentials remain labeled Unlocked and verified','Authentication UX',
 'Unlock a consumer, rotate its key in the operator console, then perform another consumer read using the old file.',
 'The backend correctly refuses invalid-client, but the green Unlocked and verified result remains and all action buttons stay enabled. The operator console handles expired sessions by returning to its gate; the consumer does not.',
 'On authentication-invalid responses, clear the active credential, disable actions, and explain that a current credential is needed.',
 'engine/ratahq-shell/static/consumer.js:428', ['revoked-credential-ui.json','operator-session-expired.json'])
add('B10','P2','Consumer network failures are presented as a server refusal with HTTP 0','Error recovery',
 'Unlock a consumer, simulate fetch rejecting as it does when offline, and submit a dispute read.',
 'The screen says The dispute state was refused / HTTP status 0. It does not say the server could not be reached or distinguish an unknown write outcome from a business refusal. api() records network:true, but action handlers discard it.',
 'Show an unreachable/offline state with a retry path; for interrupted writes, explicitly preserve the uncertain outcome and retry identity.',
 'engine/ratahq-shell/static/consumer.js:162', ['consumer-network-error.json','workbench-network-error.json'])
add('B11','P2','Secondary text fails contrast checks on all five surfaces','Accessibility',
 'Run axe-core 4.13.0 inside the GhostChrome-controlled browser on each page.',
 'All five pages have color-contrast violations. Example: #5f6c69 on #121819 is 3.27:1 at roughly 11–12 px, below 4.5:1 for normal text. Operator metadata, timestamps and table headers are particularly affected. The result counts depend on displayed data.',
 'Raise the faint-text token contrast and retest all surface/background combinations, including status and muted rows.',
 'engine/ratahq-shell/static/app.css:21', ['axe-landing.json','axe-workbench.json','axe-join.json','axe-consumer.json','axe-operator.json'])
add('B12','P2','Operator activity is not keyboard-scrollable and has invalid list semantics','Accessibility',
 'Fill the operator activity feed, inspect keyboard focusability, and run axe.',
 'The scrolling feed has no tabindex or focusable descendants. An ol has role=log, leaving its li children without a list parent; axe flags both role and listitem errors. The Operations table also has an empty action-column header.',
 'Put the live-log role on an appropriate wrapper, retain list semantics, make the overflow region keyboard reachable and labeled, and give the action column a visually hidden heading.',
 'engine/ratahq-shell/static/operator.html:144; engine/ratahq-shell/static/operator.js:792', ['operator-feed-keyboard.json','axe-operator.json'])
add('B13','P2','A filed registration can be accidentally submitted again','Functionality',
 'Successfully file a registration, then edit Contact or download the credential again.',
 'Submit request becomes enabled again while the old success result remains. refreshFilingState checks only key generation/download, not whether that key/application was already filed. Each filing creates a fresh idempotency key, so this is not a safe replay.',
 'Track the filed request, keep it in a submitted state, and require an explicit new-request/edit flow with a stable retry identity.',
 'engine/ratahq-shell/static/join.js:102', ['join-resubmit-enabled.json','join-download-reenables-filed.json'])
add('B14','P2','First successful consumer use requires out-of-band schema knowledge','Usability gap',
 'Follow registration and approval into a newly unlocked consumer console without consulting repository code.',
 'Claim and event editors are empty; their placeholders contain ellipses rather than usable examples. There is no in-product schema/help link or template loader, and grant/context/purpose bindings are not guided. The full flow succeeded only after the audit copied and adapted a workbench example. This is a usability assessment, not a backend rejection bug.',
 'Offer valid editable templates, explain how bindings relate, link complete schema documentation, and carry appropriate setup values into the first action.',
 'engine/ratahq-shell/static/consumer.html:87', ['consumer-initial.txt','consumer-default-fields.json','fullflow-claim.json','fullflow-lifecycle.json'])
add('B15','P2','Roster omits applications this console just approved','Functionality',
 'Approve a self-service application and inspect Applications seen by this shell.',
 'It initially says No applications seen by this shell since it started, despite the successful approval in Operations. After another onboarding attempt, it lists that attempted app but still omits approved registrations. renderRosterApps discards every action other than onboard.',
 'Include successful registration approvals in the shell-observed roster and label its intentionally limited scope precisely.',
 'engine/ratahq-shell/static/operator.js:831', ['approved.json','operator-final-roster.json'])
add('B16','P3','The approval queue initially looks blank rather than loading or empty','Usability',
 'Sign in or reload an existing operator session while pending or approved registration data exists.',
 'Requests and its count remain blank until Refresh queue is pressed. Neither initial entry nor normal polling loads approvals; there is no Not loaded message to distinguish this from an empty queue.',
 'Load the default queue on entry and show loading, empty, error and refresh states explicitly.',
 'engine/ratahq-shell/static/operator.js:1388', ['operator-dashboard.txt','operator-resume-queue.json','approvals-pending.json'])
add('B17','P2','Workbench submit feedback is several screens away from the action','Usability',
 'Click Submit signal through GhostChrome’s semantic button click at a normal desktop viewport.',
 'The button was at y≈357 in an 800 px viewport; the success/error exchange was at y≈2728. The page neither moves focus nor shows an adjacent capture result, so a sighted user receives no durable local confirmation and may resubmit.',
 'Show concise status and a result ID next to each form, with a link to the detailed exchange; preserve accessible live announcements.',
 'engine/ratahq-shell/static/app.js:451; engine/ratahq-shell/static/index.html:232', ['workbench-feedback-position.json'])
add('B18','P2','Blank consumer dates become Unix zero instead of validation errors','Validation / usability',
 'Fill valid projection bindings, clear both required date fields, and submit.',
 'The novalidate form converts empty strings with Number("") to 0 and sends the request. The UI reports owner-presentation-refused instead of missing dates. Initial values 1 and 2 also represent January 1970, making the first projection need unnecessary epoch arithmetic.',
 'Reject empty fields before numeric conversion, use safe integers, and provide date/time controls with meaningful defaults and visible timezone.',
 'engine/ratahq-shell/static/consumer.js:379; engine/ratahq-shell/static/consumer.html:166', ['consumer-blank-dates.json','consumer-default-fields.json'])
add('B19','P3','Failed Passport reads retain stale paging status','State feedback',
 'Fetch a valid Passport page with a next cursor, then submit a mismatched grant.',
 'The results correctly become an error and Next disables, but the page-status line still says After cursor: start · next cursor: <old claim>. It describes the old successful selection beside a failed current request.',
 'Reset or clearly mark cursor metadata when a fetch fails, and keep the result, status line and controls synchronized.',
 'engine/ratahq-shell/static/app.js:757', ['passport-failed-settled.json'])
add('B20','P2','Registration throttling provides no useful recovery guidance','Error recovery',
 'After using the local join burst, attempt another filing (re-downloading a filed credential can re-enable this accidentally).',
 'The UI says Filing refused / operation-capacity-exhausted / registration filing capacity is exhausted. This is the shell’s per-IP throttle (burst 3, replenishment one per ten minutes), but the response does not explain waiting, shared-IP effects, or when to retry. It can be mistaken for a full operator queue.',
 'Use distinct rate-limit messaging and Retry-After guidance, preserve the form and credential, and avoid unnecessary duplicate filing attempts.',
 'engine/ratahq-shell/src/app.rs:627; engine/ratahq-shell/src/join.rs:28', ['join-rate-or-duplicate.json'])
(P/'findings.json').write_text(json.dumps(findings,indent=2)+'\n')
counts=collections.Counter(x['priority'] for x in findings)
revision=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
manifest={'revision':revision,'ghostchrome':'v0.7.1','axe_core':'4.13.0','date':'2026-09-28','scope':'local checkout and locally reproduced public Caddy policy','binaries':{n:hashlib.sha256(Path('engine/target/debug',n).read_bytes()).hexdigest() for n in ['ratahq-api','ratahq-shell']},'finding_counts':dict(counts)}
(P/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
lines=['# RataHQ browser audit — 2026-09-28','',f'**{len(findings)} findings: {counts["P1"]} P1, {counts["P2"]} P2, {counts["P3"]} P3.** P1 means fix first; P2 affects a workflow, accessibility, or recovery; P3 is a lower-impact clarity/state issue. B14 is an explicit usability assessment. All other findings are backed by a reproduced browser state or automated accessibility result.','',
'GhostChrome v0.7.1 drove Chrome against freshly built local RataHQ binaries and a disposable PostgreSQL 18.6 instance. Public and operator shells were separate. All identities, registrations, claims, rotations, and disable actions were synthetic. The public-host route block was additionally exercised through a disposable Caddy edge. No product source files were changed.', '',f'Source revision: `{revision}`. Binary hashes and tool versions: [manifest.json](manifest.json). Environment coordinates: [environment.json](environment.json).', '',
'## Priority list','', '| ID | Priority | Finding |','|---|---|---|']
lines += [f'| [{f["id"]}](#{f["id"].lower()}) | {f["priority"]} | {f["title"]} |' for f in findings]
lines += ['', '## Reproduction and recommendations','']
for f in findings:
 lines += [f'<a id="{f["id"].lower()}"></a>',f'### {f["id"]} · {f["priority"]} · {f["title"]}', '',f'**Type:** {f["kind"]}.', '',f'**Reproduce:** {f["reproduce"]}', '',f'**Observed:** {f["observed"]}', '',f'**Fix direction:** {f["recommendation"]}', '',f'**Source:** `{f["source"]}`.', '', '**Evidence:** '+', '.join(f'[{e}](evidence/{e})' for e in f['evidence'])+'.','']
lines += ['## Coverage and passing behavior','',
'- **Five surfaces:** landing, workbench, Join, consumer, operator; control inventory records 144 elements, including hidden controls and repeated links. This is an inventory count, not a claim that every element has an independent test.',
'- **Viewport sweep:** 1366, 768, 390, and 320 pixels; screenshots for desktop and phone. Public pages fit these widths. The data-filled operator page fails mobile containment.',
'- **Workbench:** all six canonical claim examples admitted; every lifecycle kind exercised. Dispute, Finality, Withdrawal, Supersession, Revocation and Expiry succeeded with matching readback; Correction succeeded with null replacement and failed when following the erroneous replacement guidance. Explicit-key replay returned the same operation; altered meaning under the same key correctly returned 409. Stale epochs, malformed JSON, invalid grants, native numeric validation and network failure were exercised.',
'- **Passport:** initial read, forward/back navigation, invalid grant, unknown subject and terminal-page navigation. See [pagination-verified.json](evidence/pagination-verified.json) for final remeasured page/signal counts.',
'- **Join → consumer:** generated a browser keypair, downloaded and reloaded its credential, filed a real request, observed a pending credential refusal, approved/refused requests with confirmation, and completed claim → projection → lifecycle → dispute as a newly approved client. Invalid JSON files and ordinary lock behavior were checked. Required bindings/templates were supplied manually from the shipped workbench.',
'- **Operator:** wrong/short token, successful login, session resume, logout and server-session invalidation; dashboard telemetry, activity filters, Pause/Resume; empty and invalid form inputs; onboarding confirmation cancellation and already-onboarded refusal; registration Pending/Approved/Refused/All filters; successful key rotation and authority disable; lifecycle operation lookup; valid/missing disputes; registration-history Check and roster consistency.',
'- **Accessibility:** axe-core executed inside Chrome via GhostChrome, plus skip-link focus, keyboard entry, control names, fragment targets, focus styling and scroll-region inspection. Skip links worked on all five surfaces. Automated checks are not a full assistive-technology evaluation.',
'- **Network/error evidence:** real response bodies and statuses were captured in the page where needed; ordinary successful consumer runs had no captured JavaScript errors. Offline handling and response-order races used explicitly documented fetch rejection/delay injection, with real backend responses for the races.', '',
'## Limits and interpretation','',
'This is a broad local browser audit, not proof that every possible defect has been found. No deployed URL was supplied. TLS termination, real deployment drift, Safari/Firefox, real devices, actual screen readers, SSO against a configured identity provider, and natural 30-minute/12-hour session expiry were not exercised. Operator session invalidation was exercised directly. Production data and external contacts were not touched. The backend was real for functional flows; it was not replaced with canned success responses.', '',
'Native validation preventing an invalid workbench submit is not counted as a failed request. Expected authorization refusals (pending keys, another workload’s claim, stale epochs, invalid grants, already-onboarded applications) are passing boundary checks. The preserved exploratory logs include tool errors and a few reads taken before requests settled; the finding-specific evidence and final rechecks supersede those early readings. Full-page GhostChrome captures exhibited extra blank padding, so responsive findings use viewport screenshots and measured DOM geometry instead.', '',
'## Suggested fix order','',
'1. Repair consumer response rendering, mutation retry behavior and lock races (B01–B03).',
'2. Repair Correction guidance, public navigation, registration Check and mobile operator layout (B04–B07).',
'3. Add consumer handoff/recovery and first-use guidance, then resolve accessibility and remaining state feedback issues.', '',
'Coverage ledger: [GATES.md](GATES.md). Exploratory scenario scripts and raw evidence are retained beside this report. The disposable environment is cleaned up after verification; the environment file records the original, no-longer-running addresses.']
(P/'REPORT.md').write_text('\n'.join(lines)+'\n')
print(json.dumps({'findings':len(findings),'priorities':dict(counts),'report':str(P/'REPORT.md')}))
