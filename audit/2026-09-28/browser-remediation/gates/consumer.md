# consumer acceptance gates

- [x] consumer-1: Guided console redesign with complete projection paging, history and explicit result handoffs
  EVIDENCE: consumer.html/consumer.js implement six claim templates plus guided fields, complete JSON copy/download, cursor-bound projection/history pages, typed history detail, and non-overwriting claim handoff. Static semantics and node smoke pass (2026-09-28).

- [x] consumer-2: Pending/idempotency/unknown outcome and lock generation invariants implemented
  EVIDENCE: consumer.js sets the mutation guard before digest/signing, preserves one idempotency key through unknown/retry, stores only client/action/key/digest metadata, blocks ordinary writes until reconciliation or explicit abandonment, and aborts/invalidate callbacks on Lock. `consumer-reconciliation-vm.mjs` covers same-target/different-key, exact summary key plus kind, reload normalization, and wrong-kind regressions. Code reviewed against UI-CONTRACT.md; live GhostChrome evidence is owned by integration gate.

- [x] consumer-3: Validation, accessibility, auth errors and signing regression checks pass
  EVIDENCE: node --check consumer.js, consumer_signing_harness.mjs against wrapped noble bundle, static-semantics.py, consumer-review-regressions-vm.mjs, and git diff --check pass. Dates, supported lifecycle kinds and strict UTC timestamps, auth lock, full response rendering, focus/error regions and valid list semantics are wired; cross-browser/axe evidence is owned by integration gate.
