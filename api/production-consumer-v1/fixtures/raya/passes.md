# Raya fixture four-pass record

1. **Implement completely.** Materialized F1–F8 as eight explicit directories, added request/response/test artifacts, sent source bytes directly from the Rust test, and added the structural/schema checker.
2. **Domain re-read.** Checked every artifact against seam §§2, 3.1, 5, 6, 9, and 10. Kept the F5 closed loop at exactly two claims, kept `flow_outcome` separate, and split F4 Finality from F6 Dispute→Revocation into isolated authenticated journeys because Finality is terminal.
3. **Defect hunt.** Corrected the harness to use the exact startup-preapproved application, routed four invalid OpenAPI problem-example request IDs back to wire ownership, tightened lowercase operation-ID checks, and verified all 14 tests in the shared seam target.
4. **Polish.** Added nested response-field drift checks, exact seam §4.1 inventory binding, and recursive whole-person/headline response-field rejection; measured the artifact inventory; moved lifecycle expected epoch into the required header after the wire-owner repair; removed receipt time from the static lifecycle bodies; and reran format/diff/compile checks plus the explicit-timeout gate runner.

The final fixture set has no time-window deviation: lifecycle receipt time is assigned by the authenticated API, while each static request body remains byte-identical to its source file.
