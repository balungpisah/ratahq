# Response-size and offered-rate controls — 2026-10-24

The 256-seed plan probe passed: its reproduced receipt plan uses operations_pkey
both before and after the mid-trial ANALYZE, unlike the original tiny fixture.
All 2,000 requests, 2,256 admissions, replay/conflict and restart checks passed.
The controlled pool comparison completed with no headroom benefit: write goodput
−0.04%, mixed goodput −0.49%; write p99 increased 3.36% and 1.27%. Keep three
connections and automatic planning; no application optimization is accepted.

Code inspection identifies another workload difference in the original fixture:
Passport defaults to a 200-row page, but initially only 64 claims exist. As writes
grow the ledger, read response sizes change. Faster read cohorts can finish with
smaller pages than slower cohorts. This is separate from the request-arrival
effect. Preserve the old finite-load measurements and disclose their workload.

For the final two ordinary campaigns, explicitly request **64-row read pages** on
the analyzed 256-seed ledger. All timed reads now have enough admitted claims to
fill the same page, including a pagination cursor. Record response byte lengths
without retaining bodies. Verification still pages over every admitted claim.
This is a new normalized workload, not directly comparable absolute timing to
the historical changing-page fixture. All other warm-ledger conditions stand.

Before measuring the paced campaign, calibrate its common total arrival rate from
the completed saturation campaign, using this rule (not latency results): take
75% of the lowest median goodput among BOTH variants' write/8, write/32, mix/8
and mix/32 cases, cap at 80 requests/s, then round DOWN to a multiple of five
(retain the positive fractional value if below five). Save the inputs, selected
rate and command before starting the paced campaign. This prospective rule
supersedes the provisional fixed 80 requests/s for the new warm fixture and
keeps the offered rate below both variants' observed local saturation.

Retain eight AB/BA pairs, 1,000 requests and all earlier margins/checks. Report
the chosen rate, all outcomes and scheduling backlog. Do not use goodput at a
fixed offered rate as saturation-capacity equivalence. No competing builds or
heavy checks, selected retries, dropped requests or excluded outliers.
