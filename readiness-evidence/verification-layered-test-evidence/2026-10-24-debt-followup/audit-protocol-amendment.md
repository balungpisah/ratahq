# Audit amendment before final-runtime measurement — 2026-10-24

The four-package remediation scan reports zero vulnerability errors in both lockfiles. Its machine-readable engine report also exposes the existing informational unsoundness warning `RUSTSEC-2026-0386` in Tokio 1.53.1: unsafe file-descriptor lifetime assumptions in `AsyncFd` constructors. The advisory lists 1.53.3 as a compatible patched version. No suppression or audit-policy change is proposed.

Amend `delivery-validation-protocol.md` to include this fifth targeted lockfile patch, Tokio 1.53.1 → 1.53.3, and rerun the affected static, workspace, profiler and release checks. Preserve the earlier four-package scan and completed checks separately. The final 56-trial campaign has not begun, so it will measure the five-package delivery candidate. The completed 112-trial original-runtime campaign remains unchanged. This changes no performance acceptance threshold, request count, repetition count, or reporting rule.
