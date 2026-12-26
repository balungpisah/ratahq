# Contributing

RataHQ is a single-team project at an early stage. External code contributions
are not being accepted yet — the surface is still moving and the review
pipeline assumes internal context.

What is welcome now:

- **Bug reports** — open an issue with the problem code or `request_id` the API
  returned, the contract version (`api/production-consumer-v1`), and the
  smallest reproduction you can share without credentials.
- **Contract observations** — the consumer contract lives in
  `api/production-consumer-v1/` and is checkable. If the documented contract
  and observed behavior diverge, that divergence is a bug worth reporting.
- **Documentation fixes** — typos, stale commands, broken links.

Security vulnerabilities are not issues: use the private advisory path in
[`SECURITY.md`](SECURITY.md).

When external contributions open, they will be announced in this file and the
README. All changes to the public contract go through the gate and fixture
checks described in `api/production-consumer-v1/README.md`; code changes must
pass `scripts/verify.sh`.

<!-- Temporary CI skip-path verification; do not merge. -->
