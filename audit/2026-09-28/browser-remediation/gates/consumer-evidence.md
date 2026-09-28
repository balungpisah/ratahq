# Consumer leaf evidence (2026-09-28)

The consumer leaf owns `engine/ratahq-shell/static/consumer.html` and
`engine/ratahq-shell/static/consumer.js`.

Checks run:

```text
node --check engine/ratahq-shell/static/consumer.js                 PASS
node engine/ratahq-shell/tests/consumer_signing_harness.mjs ...     PASS
python3 audit/2026-09-28/browser-remediation/static-semantics.py    PASS
git diff --check -- consumer.html consumer.js                       PASS
```

The signing harness still verifies the exact EdDSA JWT header/claim bytes and seed
boundary through the served noble bundle. A separate VM smoke confirmed that a
verification response delivered after Lock leaves the client identity empty and
all consumer actions disabled. A template-shape smoke confirmed all six guided
templates contain the required flat request fields and valid evidence combinations.

A second VM behavior smoke covered the mutation guard (two concurrent clicks produced one
write), protocol-invalid success and 5xx unknown outcomes, same-key retry, late credential
replacement, lock clearing, and three-page passport navigation in both directions. It passed
after the final pagination and response-shape fixes.

The focused reconciliation regression is runnable with:

```text
node audit/2026-09-28/browser-remediation/consumer-reconciliation-vm.mjs  PASS
node audit/2026-09-28/browser-remediation/consumer-review-regressions-vm.mjs  PASS
```

It verifies that a prior same-claim event with a different key stays unresolved, an exact
`summary.idempotency_key` plus domain kind resolves, reload metadata normalizes and resolves,
and a same-key event with the wrong kind stays unresolved. A top-level idempotency-key
compatibility event is covered as well.

The focused frontend-review regression covers stale unlock-file errors, Lock cancellation by
the actual lock-button click during delayed verification and delayed read signing, and strict
lifecycle kind/timestamp validation. The 429 response remains a definitive retryable refusal
with its Retry-After presentation; only network, malformed, timeout, and server failures stay
uncertain.

Live PostgreSQL/GhostChrome journey evidence is recorded by the integration leaf;
the repository-wide Rust build was unavailable during this leaf because the shared
backend work was still compiling with unrelated store adapter errors.
