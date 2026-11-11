# Phase 6 audit attachments — 2026-11-12

Status: append-only captured evidence. The
[admission record](../2026-11-12-authority-cleanup-gates.md) gives the final
disposition and limitations. These reports preserve their original audit
ranges, historical claims, local `/tmp` provenance and known parser errors;
they are not all statements about the final candidate.

| Attachment | Range and purpose |
| --- | --- |
| [Initial names](phase6-initial-names.md) | `ea788e4..853e17a`, mechanical named inventory |
| [Token/receipt delta names](phase6-token-receipt-delta-names.md) | `eb4cd34..853e17a` |
| [Identity/tenancy reasons](phase6-identity-tenancy-reasons.md) | `ea788e4..eb4cd34`, each test change and replacement |
| [Service/store reasons](phase6-service-store-reasons.md) | `ea788e4..eb4cd34`, each test change, replacement and helper effects |
| [Final cleanup names](phase6b-final-names.md) | `853e17a..63c84b4`, 32 deleted, 120 changed, 13 added |
| [Final cleanup reasons](phase6b-reasons.md) | Initial `853e17a..5d894fe` audit plus explicit `63c84b4` repair dispositions; header retains the initial range |
| [Builder history and summary](builder-history-and-summary.md) | Historical stages followed by final `63c84b4` section; stale claims in earlier stages are not final dispositions |
| [Inventory provenance](inventory-provenance.json) | Original local source paths, byte counts and SHA-256 values for the seven captured reports |
| [Candidate gates](candidate-gates.json) | Verified full-SHA log headers, commands, times, terminal exit codes and hashes |
| [Candidate status](candidate-status.txt) | Successful final runner status, including interruption and resume notice |
| [Merged identity gate](merged-identity-gate.json) | Additional pinned-journey gate on the tree-identical merge |
| [Interrupted attempts](interrupted-attempts.json) | Hashes and local paths; none accepted as a pass |

The initial name extractor misclassified four deleted tenancy tests as moves
because same-named service tests already existed. It also misparsed a brace
inside a string literal in an unchanged client-auth test, and omitted the
deleted Python preflight's `main()` test entry. The reasons documents explain
these corrections. Do not sum interval counts into a net test-count claim.

Raw gate logs remain at the recorded local paths; their hashes are durable
here, but the repository does not contain a copy of every raw log. Captured
audit reports are byte-for-byte copies, not rewritten historical evidence.
