# 2026-10-26 — recovery notification requirement not met (P4 entry)

New entry; it does not amend `evidence.json` in this directory, which records the deleted
`ratahq-authn` crate's state and stays as written.

- Requirement: `knowledge/architecture/authentication-session-and-recovery.md:82` — during a
  recovery, "old and new channels receive actionable notice".
- Status: **not met.** RataHQ has no delivery channel (no email, SMS, push or application
  webhook), so neither the old nor a new channel is notified when a recovery begins, is
  contested, or completes.
- What exists instead (end-person authentication P4,
  `docs/plans/end-person-authentication.md` §6): in-band notice only. Every session of the
  person shows the pending recovery and its quarantine end (`GET /api/v1/subject/session`,
  field `recovery`); any sign-in through a still-working provider account during the 72 h
  quarantine can contest it (`POST /api/v1/subject/recovery/contest`); and completion requires
  an identity adjudicator other than the one who recorded the compromise it answers.
- Consequence: a person whose provider accounts are all lost or compromised learns of a
  recovery begun by someone holding their codes only by signing in during the quarantine. The
  mandatory adjudicator review is the remaining control.
- Not claimed: production validation of recovery; any notice delivery; that in-band notice
  satisfies the card requirement.
