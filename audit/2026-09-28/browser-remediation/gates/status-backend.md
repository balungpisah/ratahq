# Applicant status service gates

- [x] status-backend-1: Dedicated credential-file EdDSA proof validates exact type/audience/identity/key/challenge/time and only authorizes archived registration status
  EVIDENCE: Parent real API `evidence/status-proof-live.json`: wrong type/algorithm/audience/nonce/key and expired proof/challenge rejected; valid proof remains usable after invalid attempt; status proof cannot mint a workload token (401).

- [x] status-backend-2: Database-backed nonce is issued uniformly, consumed once atomically, expires and rejects replay/concurrent use
  EVIDENCE: Parent real API `evidence/status-proof-live.json`: known/unknown issuance response shape equal, concurrent use returns200/422, nonce survives API restart and then replay422. Native PostgreSQL suite54/54 in `evidence/process-1.log`.

- [x] status-backend-3: Original key archive selection and pending/approved/refused/expired statuses tested, API contract aligned, no secrets exposed
  EVIDENCE: `evidence/applicant-pending.json`, `applicant-approved.json`, `registration-retry-refused-expired.json`, wrong filed key404 in `status-proof-live.json`, restored database serves original-file status in `backup-restore-api.json`; dedicated public status routes and schemas checked by public-contract/edge gates.
