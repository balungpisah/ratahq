---
type: Architecture
title: Cryptographic key and secret custody
description: Cryptographic material has purpose-separated custody, rotation, compromise, recovery, migration, and destruction contracts without becoming evidence of human trustworthiness.
tags:
  - operations
  - cryptography
  - keys
  - secrets
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Cryptographic key and secret custody

Cryptography can authenticate possession, protect confidentiality, detect some changes, and bind signatures to bytes and key histories. It cannot establish that a signed claim is true, fairly obtained, semantically appropriate, independently observed, current, or evidence that its subject is trustworthy. A verified signature preserves provenance; it never overrides [authority and claims](../evidence/authority-and-claims.md), [semantic routing](../ontology/semantic-routing.md), contest, person control, or refusal.

## Custody inventory and purpose separation

The cryptographic custodian maintains a machine-reconcilable inventory of every secret, symmetric key, private/public key pair, certificate, trust anchor, signing identity, encryption key, token-signing key, webhook secret, database credential, service credential, recovery secret, backup key, and emergency credential. Each record names its owner, custodian, purpose, algorithm and parameters, provider or storage boundary, creation and activation times, cryptoperiod, allowed operations, consumers, environment, region, rotation and revocation method, recovery status, compromise procedure, dependencies, and destruction evidence.

Keys are separated by purpose, environment, tenant or risk boundary where required, and operation. Encryption, assertion signing, software/artifact signing, session or token signing, audit sealing, webhook verification, and backup protection do not reuse key material merely for convenience. Private material is nonexportable where the selected assurance requires it; public-key distribution is authenticated and versioned. Development and test credentials cannot authorize production.

Secret zero—the credential that permits access to further secrets—has an explicit bootstrap, workload-identity, recovery, and revocation design. Secrets do not live in source control, images, logs, metrics, traces, tickets, chat, client code, or general configuration. Applications retrieve only the secret versions and operations they require, prefer short-lived credentials, keep plaintext lifetime narrow, prevent accidental serialization, and handle retrieval failure without logging secret values or reverting to embedded defaults.

## Key and secret lifecycle

The lifecycle is `proposed -> generated/imported -> activated -> rotating -> deactivated -> revoked/compromised -> destroyed`, with archival or recovery copies as separately controlled states. Generation uses an approved entropy source and reviewed parameters. Import and export are authorized, authenticated, and audited. Activation requires a known owner, distribution path, consumers, rollback key, and monitoring. Deactivation prevents new use while allowing only explicitly required bounded verification or decryption. Revocation propagates to every verifier and cache with a declared maximum delay. Destruction covers primary, replica, cache, escrow, recovery, backup, and provider-held copies to the extent technically possible, preserving only nonsecret proof of disposition.

Routine rotation has a rehearsed overlap window, dual-key read/verification path where necessary, producer cutover, consumer convergence check, cache invalidation, old-key deactivation, and eventual destruction. Rotation success requires end-to-end evidence; creating a new key is not rotation. Revocation is distinct and urgent: suspected compromise stops new use, invalidates dependent sessions or grants where required, identifies affected records and time window, reissues material, and invokes incident and notification assessment.

## Signing and encryption semantics

Every signed object identifies the signature suite and version, key identifier, signer authority, canonicalization, signed fields, issuance and relevant expiry, audience or purpose where applicable, and verification result. Verification rejects unknown algorithms, keys, critical fields, ambiguous encodings, invalid time windows, revoked keys, and downgrade paths. Key possession does not grant admission, derivation, disclosure, community, governance, or interpretation authority; policy evaluates those independently.

Compromise handling distinguishes signatures or ciphertexts created before, during, and after the suspected window and records what can actually be established. Revocation does not silently relabel every historically signed assertion false or every signer malicious; it changes cryptographic assurance and triggers source, lifecycle, and policy review. Certificate expiry, revocation-service failure, and verifier clock uncertainty have explicit reject or bounded-degraded behavior.

Encryption is applied according to classification and threat model for transport, storage, backup, export, and especially sensitive fields such as identity linkage. The design states which metadata remains visible, who can decrypt, where plaintext exists, how access is audited, and what compromise it does not prevent. Encryption at rest does not protect against an authorized-but-abusive application path, a compromised runtime, a malicious recipient, or inference from outputs.

## Hardware-backed custody, backup, and recovery

For each material key class, architecture evaluates software custody, managed key service, hardware-backed module, external signer, split knowledge, quorum authorization, and offline recovery against threat, latency, availability, portability, region, and operator risk. “Hardware-backed” is an assurance claim only when configuration, key attributes, access paths, module/service scope, and attestation or independent evidence are recorded; a vendor label alone is insufficient.

Tenant-managed or customer-supplied keys, if offered, receive an explicit responsibility model for availability, revocation, rotation, export, deletion, support, and loss. They do not allow a tenant to decrypt other contexts, bypass RataHQ policy, or claim that key control creates ownership of another person's records.

Required recoverable keys have encrypted, access-separated, geographically appropriate backup or escrow with explicit purpose, quorum, inventory, integrity checks, restore drills, and destruction rules. Keys that must not be recoverable are labeled so and tested for the expected data-loss behavior. Recovery never silently creates a second unrestricted private-key copy.

Break-glass material is unavailable to ordinary paths, requires a declared emergency, strong authentication, least-privilege scope, two-person or independently reviewed authorization proportional to harm, time limit, conspicuous audit, immediate notification to accountable owners, post-use rotation, and post-incident review. A break-glass path cannot bypass the semantic, person-control, or disclosure constitution; when safety requires temporary access restriction, the decision and remedy remain reviewable.

## Algorithm migration and crypto agility

Every cryptographic use is discoverable by algorithm, parameters, library/provider, format, key class, data class, producer, verifier, and stored-object population. The crypto owner monitors authoritative deprecation and vulnerability notices. An algorithm migration plan supports new-key generation, dual-format or dual-verification only for a bounded period, backward data handling, signature-history validation, re-encryption or compensating containment, interoperability tests, downgrade prevention, rollback, old-algorithm disablement, and retained evidence.

Migration rollback returns to the last still-approved, uncompromised configuration; it may never re-enable an algorithm or key whose security boundary has failed. If neither new nor prior configuration meets the assurance need, affected signing, decryption, or disclosure becomes unavailable while data remains contained.

## Custody ledger and lifecycle state

Each control record names an accountable cryptographic owner, operational custodian, inventory scope, required evidence, verification gate, failure behavior, exception and expiry, and one distinct readiness state: **documented** (design only), **implemented** (isolated working control), **integrated** (all producers, consumers, replicas, and failure paths participate), **production-validated** (current production evidence and successful drills support the claim), or **retired** (use disabled, dependents migrated, access removed, and material destroyed or disposition-recorded). A key's cryptographic lifecycle and its control's readiness lifecycle are separate dimensions.

Compromise, failed rotation, inventory drift, untested recovery, algorithm deprecation, or lost custody demotes the affected control regardless of its former state. This card establishes requirements only; it does not assert that any key class is production-validated.

## Required production evidence

| Control area | Accountable owner | Required artifact or evidence | Verification gate | Failure and rollback behavior |
| --- | --- | --- | --- | --- |
| Inventory and purpose separation | Cryptographic owner | Reconciled key/secret/certificate inventory and dependency map | Deployed discovery matches ledger; no unowned or cross-purpose material | Block release; revoke or quarantine unknown material |
| Generation and custody | Cryptographic custodian | Generation/import ceremony, access policy, provider/module configuration, custody evidence | Independent review verifies approved parameters and nonexportability where claimed | Destroy and regenerate; do not promote dependents |
| Rotation and revocation | Service owner | Rotation/revocation runbook, maximum propagation time, end-to-end exercise results | All producers, verifiers, caches, replicas, and sessions converge within target | Revert only to safe uncompromised key; otherwise disable affected operation |
| Signing and encryption | Data/service owner | Format profiles, canonicalization tests, negative verification tests, encryption/plaintext flow map | Cross-version and downgrade tests pass; authorization remains separate | Reject object, stop disclosure/write, preserve explicit unavailable state |
| Backup and break-glass | Security operations owner | Escrow inventory, quorum record, restore drill, emergency-use exercise and post-use rotation | Recovery succeeds without uncontrolled copy; all emergency use is attributable | Disable emergency credential, rotate dependents, invoke incident response |
| Algorithm migration | Cryptographic owner | Crypto bill of materials, deprecation triggers, migration and rollback rehearsal | New path interoperates; downgrade is rejected; old use reaches zero | Hold migration or fail closed; never restore compromised/deprecated assurance |
| Destruction | Data and cryptographic custodians | Revocation, provider deletion, replica/cache/backup disposition, verification record | No active dependency or authorized use remains; residual copies are declared | Keep state deactivated and access denied until verified disposition |

## Release-blocking failures

Release is blocked by a missing owner or inventory entry; secret in source, artifact, log, or client; production/development credential overlap; unauthorized exportable private key; untested rotation, revocation, backup, restore, or break-glass behavior; ambiguous signature format; algorithm downgrade; stale verifier cache beyond the declared bound; compromised key without scoped containment; encryption claim without plaintext-flow analysis; or an algorithm/key outside current approved policy without an unexpired exception.

On failure, stop new signing, token issuance, protected writes, or disclosures using the material; revoke and rotate affected credentials; invalidate dependent grants or sessions where appropriate; quarantine unverifiable objects without recasting them as adverse evidence; restore only an independently verified safe configuration; and enter incident response when confidentiality or integrity may have failed.

## Technology-selection boundary

The later [authentication and cryptographic stack decision](../architecture/authentication-and-cryptographic-stack-decision.md) selects rustls/AWS-LC as the transport spike baseline, intent-level `CryptoCustody`, envelope encryption, explicit secret wrappers, and separate rotation/algorithm/provider migration ceremonies. It deliberately does not choose the KMS/HSM/vault, certificate authority, trust-ledger signature or credential format, final data-at-rest algorithm profile, or production dependency set. Architecture must select those remaining mechanisms against the actual threat and jurisdiction, record authoritative guidance and migration triggers, and prove portability and failure behavior. The selected programming language affects secret lifetime, memory exposure, library quality, constant-time support, and misuse resistance but does not change the semantic limits of cryptographic proof.

## Primary references and limitations

- [NIST SP 800-57 Part 1 Rev. 5](https://csrc.nist.gov/pubs/sp/800/57/pt1/r5/final) supplies general key-management lifecycle and protection guidance. NIST has newer draft work; architecture must track final publications rather than treating this citation as permanently current.
- [NIST Key Management publications](https://csrc.nist.gov/Projects/key-management/publications) provide the authoritative status of final and draft key-generation, transition, derivation, and custody guidance. Applicability outside U.S. federal profiles and to a selected provider must be evaluated.
