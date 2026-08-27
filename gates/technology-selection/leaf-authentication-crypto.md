# Gates: Authentication and cryptographic stack selection

Scope: Select bounded authentication, session/token, transport and custody profiles without claiming implementation, dependency admission, deployment or production evidence.

- [x] A1: The reproducible research packet accounts for 27 exact arXiv candidates, six isolated full-text reads, current normative standards and source-specific limitations.
  CHECK: python3 scripts/check_authentication_crypto_decision.py knowledge --check research
  EXPECT: /AUTHENTICATION AND CRYPTO RESEARCH: complete/
  EVIDENCE: Four fixed no-widen screens preserve one zero-result query and the one allowed direct follow-up. Candidate accounting, full-text page records, scores, direct/inferred labels, single recommendation, first step, risk, alternates and unresolved decisions are explicit.

- [x] A2: OIDC code + PKCE, WebAuthn passkeys, opaque PostgreSQL-backed sessions/access tokens and a separate quarantined recovery ceremony are selected without expanding bounded control into product authority.
  CHECK: python3 scripts/check_authentication_crypto_decision.py knowledge --check decision
  EXPECT: /HUMAN AUTHENTICATION: OIDC code plus PKCE and WebAuthn passkeys/ and /SESSION MODEL: opaque PostgreSQL-backed keyed-verifier state/
  EVIDENCE: Provider transactions, passkey ceremonies, keyed token/session verifiers, exact scopes/epochs, multiple authenticators, offline recovery codes, notices and quarantine all preserve explicit identity-context binding and fail-closed current authorization.

- [x] A3: Workload authentication, rustls transport, one crypto provider and purpose/version-bound custody have exact selected seams and migration boundaries.
  CHECK: python3 scripts/check_authentication_crypto_decision.py knowledge --check decision
  EXPECT: /WORKLOAD AUTHENTICATION: mTLS or private_key_jwt/ and /TLS BASELINE: rustls with AWS-LC/ and /CRYPTO CUSTODY: purpose-level versioned port/
  EVIDENCE: Confidential clients use mTLS or private-key assertions; TLS prefers 1.3 and bounds 1.2; custody separates logical/exact key identity, envelope context, inventory, rotation, algorithm succession and provider relocation.

- [x] A4: Rust candidates have dated versions, explicit selected/preferred/conditional/counter/unselected dispositions, and caveats that prohibit automatic dependency acceptance.
  CHECK: python3 scripts/check_authentication_crypto_decision.py knowledge --check ecosystem
  EXPECT: /AUTHENTICATION AND CRYPTO ECOSYSTEM: dispositioned/
  EVIDENCE: The snapshot covers OIDC/OAuth, WebAuthn, generic sessions, rustls/AWS-LC, secret wrappers/zeroization, Argon2, generic JWT and unresolved KMS/HSM/provider dependencies.

- [x] A5: Selection is integrated through index, plan, root gates, mutations and prior suites while all implementation/production claims remain closed.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: New and prior decision checkers/mutations, OKF/index coverage, reference architecture, all four technology leaf ledgers, placeholder scan and diff hygiene pass without runtime proof.
