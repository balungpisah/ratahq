# Is RataHQ ready for its job? One journey, step by step

Checked against `origin/main` a15872d on 2026-12-24.

**The job:** products send small signed facts. Trust earned in one place can help a person begin somewhere new, without a universal score.

**The journey:** Sari earns a good record as a seller on *TokoContoh* (product A). Sari then joins *AntarContoh* (product B), a delivery service that has never met them. Both products are made up.

**Answer today: no.** Sari can earn a record inside product A, and product A can read an opinion from it. Sari cannot get a RataHQ account alone, so everything that crosses to product B stops there.

## How this page is checked

An automated test walks this journey on every change: [`journey.rs`](../engine/ratahq-api/src/subject_http_tests/actions/journey.rs). It takes the steps, their labels and what they depend on from the tables below, and the expected result of each step from [`readiness-journey.json`](readiness-journey.json). The two must agree. CI prints the resulting table.

- A step marked `ready` must pass.
- A step marked `not-ready` is really attempted, and must be refused exactly as it is today. If it starts to work, or fails in a new way, CI fails until this page and the manifest say so.
- A step marked `not-built` has nothing to try yet. The manifest lists every published operation, so a new one fails CI until somebody has decided whether a step can now be tried.
- A step behind a missing one is shown as "not reached". A step the test cannot prove is shown as "needs a manual check". A step can also need both: the test, and one check with the real service. Such a step does not count as ready until the check is recorded in `docs/records/`.
- Refusals that must hold even when every step is ready, such as reading another product's records, are asserted by the test and are not steps. That sharing needs the source product's matching grant is covered by `source_scope_selection_fails_closed` in `consumer_service_journey.rs`.

## Labels

- **Working**: the code does it and a named test covers it.
- **Gap**: it cannot be done today.
- **Unclear**: parts exist, but nobody has shown the promised result, or the intended rule is not settled.

"Decided 2026-12-23, not built" marks a rule the owner has chosen and the code does not follow yet: see [the decisions](../knowledge/passport/person-control-decisions-2026-12-23.md). It does not change a label.

Path short forms: `service/` = `engine/ratahq-service/src/`, `identity/` = `engine/ratahq-identity/src/`, `api/` = `engine/ratahq-api/src/`, `contract/` = `api/production-consumer-v1/`. B and M numbers are the bugs and gaps in the repository map (PR #20). Bugs that are fixed on `main` are left out. N numbers are gaps found while writing this file.

## The journey

| # | What must be true | Today | Evidence | Depends on | Result that proves it |
|---|---|---|---|---|---|
| 1 | Both products register and get their own keys | Working | `engine/ratahq-api/tests/consumer_api.rs:1399` (register, operator approves, token) and `:618` (another product's member is refused) | none | Each product exchanges its key for a token. Neither can read the other's members |
| 2 | Product A adds Sari's account without asking RataHQ staff | Working | `engine/ratahq-api/tests/consumer_api.rs:494` | none | The reply has a membership handle and the state `unclaimed` |
| 3 | Product A sends signed facts about Sari and reads an opinion from them | Working | `production_consumer_process.rs:1115`. "Cannot tell": `service/trust_opinion_tests.rs:1089` | M5 (the product states the consent itself) | The opinion for that one subject area has a value, its uncertainty and its sources. With no facts it says it cannot tell |
| 4 | Sari signs in to RataHQ itself for the first time and gets an account | **Gap** | An unknown person is refused: `subject_http_tests.rs:403`. The function that could create the account, `identity/register.rs:876`, is called only by tests. The function that sets up a RataHQ-level sign-in, `identity/register_enrolment.rs:180`, is also called only by a test | M1, N1 | A person nobody prepared signs in once and sees an empty RataHQ page |
| 5 | The sign-in page needs no technical knowledge | **Gap** | The page asks for an application ID and a provider route: the "Application ID" and "Provider route" fields in `web/src/surfaces/me/MeApp.tsx` | N2 | Sari presses one button, "Sign in to RataHQ" |
| 6 | Sari links the product A account and sees which account it is before agreeing | **Gap** | The steps exist (`preview_claim_link` and `accept_claim_link` in `api/subject.rs`) and work in `a_claim_link_is_accepted_only_from_a_ratahq_sign_in_and_keeps_the_handle` in `subject_http_tests/actions/person_controls.rs`, where the test sets up the RataHQ sign-in itself. A real person still needs step 4. The page says before Sari agrees which product it is and what ends, but not which account there. Linking needs a passkey and saved recovery codes, and ends the product's own sign-in for that account. Pending links are lost on restart (`claim_links` in `api/subject.rs`). Linking also ends every earlier grant (`matches_owner_presentation_grant` in `service/owner_grants.rs`) | M1, N1, N3, N10 | The page names the product and account. After Sari agrees, product A reads the state `claimed`, the handle is unchanged, and product A can read its own opinion again after one documented step |
| 7 | Sari links the product B account the same way | **Gap** | Same as step 6 | M1, N1, N3, N10 | Both accounts belong to one person. Neither product is told about the other |
| 8 | Sari can undo a link | **Gap** | The steps work in `an_unlinked_account_stands_by_itself` in `subject_http_tests/actions/linked_accounts.rs`, where the test sets up the RataHQ sign-in itself. A real person still needs step 4. The page says before Sari confirms what ends. An older copy does not bring the link back: `an_older_copy_does_not_link_an_unlinked_account_again` | M1, N1 | Product A reads `unclaimed` again, and sharing that used the link stops |
| 9 | Sari agrees to share product A's facts with product B, after seeing what product B will learn | **Gap** | A person can create and withdraw a grant, but only for the account they signed in with. Sharing needs matching grants on both accounts: `source_scope_selection_fails_closed` in `engine/ratahq-service/tests/consumer_service_journey.rs`. Decided 2026-12-23, not built: all linked accounts are on one page, facts open only after a fresh check, and once Sari agrees a product cannot stop its facts from counting. Facts already sent as staying in their product stay there, and RataHQ sets a narrow rule for facts that would expose another person | M1, M5, N5 | One confirmation lists the products, subject area, purpose and end date. Nothing is shared before it |
| 10 | Product B gets an honest opinion that includes product A's facts, or "cannot tell" | **Unclear** | A product reads only its own records until sharing is published. The code that includes other records runs only in tests: `scenario_cross_application_portable_evidence_and_unclaimed_refusal` and `scenario_cross_application_borrowed_trust_yields_to_local_direct_experience` in `service/trust_opinion_scenario_tests.rs`. The request field is not in the published contract (`contract/schemas/trust-opinion-request.schema.json`), and borrowed facts do not follow all the local counting rules. Decided 2026-12-23, not built: product B gets the opinion, never the facts, and safety reports never travel | M1, M3 | With consent, the opinion changes by the right limited amount. Without consent, product B gets the same refusal whether or not Sari has another account (`source_membership_refusals_do_not_disclose_linkage` in `engine/ratahq-service/tests/consumer_service_journey.rs` checks this for the older read) |
| 11 | Sari sees every fact that shapes an opinion about them | **Gap** | The page shows typed claims for one account (`service/persistence/subject.rs:507-511`). Trust opinions use evidence records, which the page never shows. Decided 2026-12-23, not built: one page for all linked accounts, with facts open only after a fresh check | N6 | Every fact counted in step 10 appears on Sari's page, with the product that sent it |
| 12 | Sari disputes a wrong fact and gets an answer | **Gap** | A person can contest a typed claim: `subject_http_tests/actions/person_controls.rs:258`. The facts behind an opinion are evidence records, and the person cannot reach those. A dispute of an evidence record must be signed by a product. Any active member may be named as the disputer: `service/evidence_contracts.rs:1423-1428`. Decided 2026-12-23, not built: a disputed fact is set aside at once, the product has 14 days to answer, and an independent reviewer decides. No reviewer is named yet, so a person cannot dispute the facts behind an opinion, or take such a dispute back. Both are built together once the reviewer is named. Until then a dispute that a product files by mistake stays open | M8, N6 | The fact is marked disputed, the next opinion says one record was set aside, and Sari sees the outcome |
| 13 | Sari withdraws the sharing, and it stays withdrawn | Working for the page, **Gap** for "stays" | The page lists a live grant and withdraws it: `subject_http_tests/actions/grants.rs:25`. The product can register the same grant again | M1, M5 | Product B's next request is refused. No product can switch the sharing back on |
| 14 | Sari leaves product A, or RataHQ altogether | Working for one account, **Gap** for all | `subject_http_tests/actions.rs:384`: leave, then a second fresh sign-in to close. From RataHQ Sari leaves one linked account, or RataHQ with a decision for every linked account: `leaving_ratahq_names_every_linked_account` in `subject_http_tests/actions/linked_accounts.rs`. A real person still needs step 4 for that. An operator's repeated setup does not add the person back: `consumer_service_journey.rs`, `terminal_membership_transition_reclaims_owner_grants`. Decided 2026-12-23, not built: leaving erases the facts products sent about Sari, and a product needs Sari's consent to add them again | M1, N1 | All Sari's sessions end, no product can use the link, and re-running the setup does not add Sari back |
| 14a | Sari loses the RataHQ sign-in and gets back in | **Gap** | Recovery codes work for a product sign-in while Sari has no other account (`subject_http_tests/actions/recovery.rs`). Recovery gives no new sign-in, and a product's invitation is only for a first one. The return of an account is built: two adjudicators check the person, the person is told, waits 72 hours and signs in with a new account (`subject_http_tests/actions/returns.rs`). No deployment can finish one, because the RataHQ sign-in of step 4 does not exist; the test sets it up itself | M1, N1, N11 | After the wait and review, Sari signs in with a new method and finds the same links |

## Running it safely

| # | What must be true | Today | Evidence | Depends on | Result that proves it |
|---|---|---|---|---|---|
| 15 | RataHQ-level sign-in works with a real provider | **Gap** | A route can send a client secret, which Google's published settings require: `subject_http_tests/client_secret.rs`. No real provider has been tried. A passkey can be added and used, but a release build has no way to create the first one | N7 | A real provider account signs in on a test server |
| 16 | Sensitive actions ask for a fresh sign-in | Working for leaving and sign-in methods with the test provider. **Gap** for linking accounts: linking is not ready (M1). **Unclear** with a real provider | `subject_http_tests/actions.rs:259`. RataHQ needs the time of the last sign-in (`identity/provider_verify.rs:389`). Google can send it if asked and enabled, but documents no way to force a new sign-in. The RataHQ passkey confirms these actions for a RataHQ sign-in: `subject_http_tests/actions/passkeys.rs`. It cannot be used yet, because step 4 does not work | M1, N7 | Linking, sharing, disputing and leaving are refused without a fresh check with the RataHQ passkey, and accepted with one |
| 17 | Sign-in survives the provider changing its keys | Working with the test provider | The service fetches the keys of a route that has a key-set address (`api/provider_keys.rs`), and the route in this walk has one. A route without an address still needs a management request. No real provider has been tried | N7 for the real provider | The test provider changes its key, and the next sign-in works with no staff action |
| 18 | A product's access is renewed before it ends | Working | One year at a time, renewed by the operator in its last 60 days: `consumer_service_journey.rs`, `a_products_access_is_renewed_before_it_ends`. The product reads the warning from `GET /api/v1/access`, the operator from the client list. The operator's own access follows the same rules and is renewed with a command on the server: `the_operators_own_access_is_renewed_on_the_server_every_year` | none | Two months before the end the product and operator see a warning. Approval extends access with no break, year after year |
| 19 | RataHQ's own secret keys can be replaced | **Gap**, can wait | Replacing them is not supported yet. How it will work must be decided before real people's data is stored | Deferred | The replacement steps work on a copy |
| 20 | A backup restores a linked person correctly | Working in general. **Unclear** for linked people | `production_consumer_process.rs:642` restores into an empty database, with no linked person | M1 | A restore returns Sari's links exactly as they were at backup time. Sharing stays paused until Sari confirms it, and later erasures are applied again |
| 21 | Someone is told when it breaks | Working for evidence, trust and expiring provider keys. **Gap** for a provider that refuses sign-ins, and for linking | `deploy/observability/alerts.yaml` | N9 | Stopping the test provider raises an alert that names sign-in |
| 22 | Sari's data is erased when it should be | **Gap** for typed claims. Evidence records can be erased, but only on a product's or operator's signature | `engine/ratahq-store-postgres/permissions.json:7`, `postgres_semantics.rs:5858`. Decided 2026-12-23, not built: on leaving, what Sari wrote, the links and the facts about the linked accounts are erased. Items in an open dispute or under a legal duty are hidden until that ends. The law is not checked yet | M9 | The text is gone from the live database at once. A separate check shows it gone from backups when they expire. A small marker stops it from coming back |

## Gaps found here that the map does not list

- **N1** No first sign-up. Setting up the RataHQ sign-in alone is not enough.
- **N2** The sign-in page is written for developers.
- **N3** The preview before linking names the product, not the account there. Pending links live only in memory.
- **N5** No single action to share between two linked accounts.
- **N6** The person cannot see or dispute evidence records.
- **N7** Sign-in has not been tried with a real provider such as Google.
- **N9** Monitoring of sign-in and linking is not finished.
- **N10** Linking ends the grants made before it. From then on only the person gives a new one, from RataHQ, one account at a time.
- **N11** The return of an account gives a new sign-in, but it needs the RataHQ sign-in of step 4 (N1).

## When may we say "ready"?

- Steps 1 to 14a, 17, 18 and 20 to 22 pass in one automated run with two made-up products and a simulated clock.
- Steps 4, 15, 16 and 17 pass once with the real sign-in on a test server.
- Backup expiry has been checked once.
- Step 19 is done before the first real person's data is stored.
- The owner has named the independent reviewer. After that, a person can dispute a fact and take back their own dispute.
- The law on erasure and retention is checked before the first real person's data is stored.

This also blocks real people's data: A person who is separated again after a mistaken merge cannot sign in to their account until a return of an account can be finished, which needs step 4.

Until then the honest sentence is: "RataHQ gives a product an opinion from its own facts. Carrying trust between products is not ready."

Two limits remain even then. One sign-in account is not proof of one human. And product B only learns what Sari chose to share, so a missing record is never a sign of a bad one.
