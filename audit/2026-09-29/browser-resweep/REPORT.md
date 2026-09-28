# Live browser resweep — 2026-09-29

User/operator walk-through of the **deployed** surfaces at `https://ratahq.org` and
`https://op.ratahq.org/operator` (revision `53feb67`, the remediation commit for
`audit/2026-09-28/browser-sweep`). Goal: would a first-time user/operator
immediately understand every screen? GhostChrome drove a real Chrome against the
live host.

## Result

The remediation commit lands. All 20 prior findings verified fixed — 8 exercised
live, 7 verified in shipped code. Full user journey completed on live:

**file registration → pending status → operator refuse (confirm dialog) →
applicant reads refused + reason; consumer unlock with the live demo credential →
claim → handoff to lifecycle → dispute → passport projection (full JSON) →
history.**

New findings: **2 P2, 4 P3** — all clarity/discoverability, no crashes, no
missing-error states, zero console errors. Detail: [findings.json](findings.json).

## What still breaks "immediately understood"

| # | Pri | Finding |
|---|---|---|
| R01 | P2 | Passport bindings (grant/purpose/recipient) are undiscoverable — nothing in the status response, verify response, or console returns them; three `owner-presentation-refused` refusals were needed to infer the binding rule. |
| R02 | P2 | Claim templates default to `subject-001`/`integration-001`, which no shown grant covers — a committed claim is then unreadable via the displayed passport defaults. |
| R03 | P3 | Join status `Expires 10/6/2026, 3:32:40 AM` — locale-ambiguous date, no timezone (`join.js:812` uses `toLocaleString`; everything else is ISO+Z). |
| R04 | P3 | `snapshot N` in history status is unexplained (it is the ledger `upper_revision`). |
| R05 | P3 | `Use in lifecycle` handoff leaves Actor empty though the claim's subject is known. |
| R06 | P3 | Copy nits: vague `Path` nav label; `https://ratahq.example` in the live CLI sample; "seed held until download" understates its real lifecycle; roster vs live-inventory lists read as contradictory on a skim. |

## Fix order

1. R01 — expose the approved client's grant/purpose/recipient bindings (status
   response or `/consumer/verify`) and prefill the passport form. This unblocks R02.
2. R02 — bind templates to the caller's own identifiers or annotate the contract.
3. R03–R06 — one-pass copy polish.

## Live side effects (disposable/synthetic)

- `sweep-ux-2909` registration filed, then **refused** — no workload access granted.
- Two claims + one dispute committed under the existing `client-local-demo`
  workload (its designed purpose): `receipt-consumer-2d3adc8454`,
  `receipt-sweep-1d43d221`, `event-consumer-dispute-8205b58fbcaa`.
- No operator writes beyond the refuse; no rotations or disables.

Not exercised: key rotation/authority disable (would disturb the live demo
client), onboarding writes, private-network workbench, SSO, rate-limit trips.
