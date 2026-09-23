---
type: Assurance Model
title: Software supply chain and delivery
description: Reviewed source, isolated reproducible builds, dependency provenance, SBOM, signing, scanning, attestation, and controlled promotion.
tags:
  - assurance
  - supply-chain
  - delivery
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Software supply chain and delivery

RataHQ must be able to answer which reviewed source, dependencies, build process, tests, configuration, and authorization produced every deployed artifact. A source review does not prove that the deployed binary came from that source; a signature does not prove the signer or build was trustworthy; an SBOM does not prove the listed components are safe or complete.

## Source and review

Protected branches require authenticated contributors, immutable history, reviewed changes, and passing required gates. The [owner-delegated AI admission policy](production-ai-admission-policy.md) permits disclosed AI review and release approval within the owner's workspace; external reviewers and admission signatures are optional. The external v1 route retains separation between author, approver, and production promoter. Reviews cover code, infrastructure, build definitions, migrations, policies, feature flags, schemas, dependencies, generated artifacts, and test changes. Override/break-glass use is least-privileged, logged, expires, and receives retrospective review under the selected policy.

The source owner records repository, revision, contributor/approver identities, review decision, required checks, exceptions, and change-ticket linkage. Generated code and vendored material retain their generator/upstream provenance and update procedure. Unreviewable binary inputs require an explicit owner, need, origin, integrity, isolation, replacement/exit plan, and accepted residual risk.

## Build integrity and reproducibility

Builds run from versioned build-as-code in ephemeral or resettable isolated workers with declared inputs, pinned/resolved dependencies, minimal network and secret access, and no developer-workstation promotion. The build service produces authenticated provenance binding artifact digest to source revision, build definition, external parameters, resolved dependencies, builder identity, and execution metadata. Downstream promotion verifies the attestation against policy rather than trusting its presence.

Reproducible builds are required where the selected toolchain and artifact permit them; otherwise the owner records nondeterministic fields, normalization strategy, independent rebuild comparison, limitation, and re-review. Lamb and Zacchiroli describe reproducible builds as a way to check that distributed binaries correspond to source, while detailing practical determinism challenges from Debian experience ([2021](https://arxiv.org/abs/2104.06020)). This supports independent rebuild evidence, but reproducibility alone cannot show that reviewed source is benign, dependencies are safe, or both builders are uncompromised.

## Dependencies and materials

Each release has a machine-readable SBOM covering direct, transitive, bundled, generated, runtime, build, infrastructure, policy, vocabulary, data/model, and external-service dependencies as applicable. Component identity, version/digest, source, license, relationship/scope, and known uncertainty are recorded. [SPDX 3.0.1](https://spdx.github.io/spdx-spec/v3.0.1/scope/) is an open BOM exchange standard; adopting it would standardize representation, not guarantee discovery completeness or risk disposition.

Dependencies are admitted by an owner against provenance, maintenance, vulnerability, license, operational, privacy, concentration, update, and exit criteria. Locking a version does not waive vulnerability response. Automated scanning covers source, dependencies, secrets, artifacts/images, infrastructure, licenses, and malicious-package signals, but findings are triaged by reachability, exposure, consequence, exploitability, and uncertainty—not severity score alone. False-positive disposition has evidence and expiry; absence from a scanner is not proof of safety.

## Signing, attestations, and promotion

Release artifacts, SBOM, provenance, verification summary, and promotion decision are content-addressed and signed by separate authorized identities where feasible. Key custody, rotation, revocation, compromise, time, and algorithm migration follow the cryptographic-custody contract. Verification occurs at every promotion and deployment boundary, with fail-closed behavior for missing, invalid, revoked, expired, or policy-incompatible attestations.

The [SLSA 1.2 specification](https://slsa.dev/spec/v1.2/) defines incremental source/build assurance and recommended provenance/verification-summary formats; its [provenance model](https://slsa.dev/spec/v1.2/provenance) describes verifiable origin across a supply chain. [NIST SSDF 1.1](https://csrc.nist.gov/pubs/sp/800/218/final) provides secure-development practices that can be integrated into an SDLC. They are baselines and vocabulary, not certifications that RataHQ is secure. The release owner must declare selected profiles/levels, gaps, local threats, and verification evidence.

Promotion uses exact immutable digests and moves one already-built artifact through environments. The production admission point verifies artifact identity, provenance policy, SBOM availability, vulnerability/risk disposition, required test attestations, configuration/policy compatibility, migration gate, approval, and rollback target. Deployment credentials cannot alter source or attestations; build identities cannot directly promote to production.

## CI/CD isolation and compromise response

CI jobs have least privilege, short-lived credentials, isolated untrusted contributions, pinned actions/plugins/images, controlled egress, cache provenance and poisoning protection, sanitized logs, and explicit artifact retention. Pull-request or fork code cannot access production/signing secrets. A compromised contributor, source host, dependency, builder, registry, signer, CI plugin, or deployment controller has a playbook for containment, credential/key revocation, artifact quarantine, provenance re-evaluation, rebuild, redeployment/rollback, downstream notification, and historical exposure analysis.

Rollback uses a previously verified artifact and compatible configuration/data state. A signed old artifact is not automatically safe after signer/dependency compromise or incompatible migration. If no trusted rollback target remains, RataHQ disables the affected capability and emits unavailable/refusal with no propagation or rating until a clean rebuild and recovery passes.

## Required production evidence

| Accountable owner | Required artifact/evidence | Verification gate | Release-blocking failure / rollback | Lifecycle state |
| --- | --- | --- | --- | --- |
| Source owner | Protected-history and review evidence for exact revision | Review/separation policy passes without unexpired high-risk exception | Reject source revision | `documented → implemented → integrated → production-validated → retired` |
| Build owner | Isolated build record, artifact digest, provenance, reproducibility/independent rebuild result | Independent verification of inputs, builder and output | Quarantine artifact; rebuild in clean trusted path |
| Dependency owner | Complete SBOM, provenance/risk/license dispositions and exit plan | Policy and scan gates pass with current intelligence | Pin/remove/replace dependency; block release |
| Release owner | Policy-bound AI approval or external v1 signed decision, and last-known-good rollback target | Production admission verifies exact evidence set under the selected policy | Deny deployment or roll back/disable capability |

Production validation requires a deployed digest independently matched to reviewed source, verified provenance, SBOM, gate attestations, configuration, and observed canary result. Documentation or a CI badge alone remains `documented` or `implemented`.

## Release-blocking failures

Release is blocked by unidentified source/artifact; sole-author approval; mutable promotion; untrusted or unisolated build; missing/invalid provenance; unexplained irreproducibility where required; incomplete SBOM without bounded exception; unowned dependency; unresolved applicable vulnerability/risk; exposed long-lived secret; failed signature/attestation; lack of trusted rollback/disable path; or any delivery route that can bypass refusal/no-propagation/no-rating gates.

## Technology-selection boundary

This card does not select a source host, CI/CD service, artifact format, signer, transparency log, SBOM tool, scanner, SLSA level, container system, or programming language. Architecture and tool selection must demonstrate the required provenance, isolation, reproducibility, policy verification, promotion separation, compromise response, and provider exit.

## Related concepts

- [Deployment, configuration, and change](deployment-configuration-and-change.md) governs staged promotion and rollback.
- [Verification and test evidence](verification-and-test-evidence.md) defines the attestable test claims.
- [Semantic object and dependency model](../trust/semantic-object-and-dependency-model.md) extends provenance beyond software artifacts.
- [Production-readiness checklist](production-readiness-checklist.md) records evidence state and exceptions.
