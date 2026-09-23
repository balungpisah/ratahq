# Security

## Reporting a vulnerability

Use **GitHub private vulnerability reporting** (Security → Advisories → Report a
vulnerability) on this repository. Do not open a public issue for security
reports.

If the advisory workflow is unavailable to you, open a minimal public issue
saying you have a security report and a maintainer will establish a private
channel — include no details in the public issue.

Expect acknowledgment within 72 hours. This project is maintained by a small
team; resolution timelines depend on severity and are communicated in the
advisory thread.

## Scope

In scope for reports:

- the consumer API contract and its enforcement (`engine/`, `api/`),
- authentication, authorization, tenancy, and replay/idempotency handling,
- cryptographic custody and the backup/restore path,
- the release pipeline's signing and verification logic,
- the shell BFF's operator gate and session handling.

Out of scope: the `experiments/` tree (research oracles, not shipped), the
`gates/` ledgers (historical records), and deployment topology of any specific
operator's host.

## Design notes

The service fails closed: configuration is cryptographically bound, backups are
bound to the producing image digest and configuration, and public refusal codes
are intentionally non-enumerating. The private edge uses a local CA and pins it
— clients must not disable verification.
