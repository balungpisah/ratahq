//! Evidence admission for third-party assertions → control dispositions.
//!
//! This is the second decided algorithm of the register. Where control facts arrive as
//! receipts rather than as a first-party roster, the disposition is *derived* from verified
//! receipts under an explicit authority policy. The rule is reproduced from the closed
//! ledger `gates/standing-anchor-assurance/leaf-control-evidence-admission.md` (9/9),
//! in order:
//!
//! 1. a policy that requires no authority at all admits nothing — here a zero threshold is
//!    refused at construction, so the vacuous policy is unrepresentable rather than merely
//!    rejected on every call;
//! 2. a receipt is applicable only if its issuer is configured as authorized, the issuer is
//!    not the subject, and subject, evidence epoch and policy scope all match the policy
//!    exactly;
//! 3. applicable receipts collapse by derived evidence digest, so replay and reordering
//!    cannot inflate anything;
//! 4. no applicable receipt leaves the subject `UnknownOrUnavailable`;
//! 5. any independence assertion alongside any common-control assertion, or two different
//!    asserted controllers, is `ProvisionalOrContested`;
//! 6. one asserted controller alone is `KnownCommonControl`, with no threshold;
//! 7. independence requires the configured number of distinct *authority groups*, never
//!    distinct issuers;
//! 8. anything else stays `UnknownOrUnavailable`, and the run refuses.
//!
//! # Where authenticity ends and admission begins
//!
//! The experiment modelled admission as beginning *after* authenticity verification and
//! performed no cryptography, because a test contract that simulates signatures claims
//! authentication it does not perform. Production is exactly the place where that outside
//! step lives, so this module supplies it: an [`AuthorityPolicy`] carries an ed25519
//! verification key for every member issuer, and [`VerifiedControlReceipt`] has no public
//! constructor. The only way to obtain one is [`AuthorityPolicy::verify_receipt`], which
//! checks a domain-separated, length-prefixed ed25519 signature against the *policy's* key
//! for that issuer. Verified-receipt entry is therefore the only path to an admitted
//! assertion, enforced by the type system rather than by convention.
//!
//! The admission rule itself is unchanged by this: verification only decides which receipts
//! exist, and every rule above is applied afterwards. In particular the issuer's authority
//! group is supplied by the policy and never by the receipt, so an actor-supplied issuer
//! can never authorize itself or name its own independence.
//!
//! # Recorded limitations — preserved, not solved
//!
//! - **Hidden collusion.** Two configured authority groups that are secretly one controller
//!   are indistinguishable here from two genuinely separate authorities. Configured groups
//!   are local *configuration*, never discovered evidence of real-world independence.
//! - **Alias self-assertion.** Literal self-assertion is refused (issuer equal to subject),
//!   but an authorized issuer that is secretly an alias of the subject produces evidence
//!   byte-identical to genuine third-party evidence. Closing it needs a policy input naming
//!   the subject's own authority group, which the decided contract does not have.
//! - This module verifies receipt *authenticity* — origin and integrity — and never
//!   real-world truth. An authenticated self-declaration remains a self-declaration.
//! - The common-control branch deliberately has **no** threshold. Requiring a quorum before
//!   believing an adverse assertion would be the fail-open choice; the accepted cost is that
//!   one authorized issuer can conservatively suppress a subject. The contract is
//!   fail-closed against over-crediting, not against under-crediting.
//! - The minimum threshold of two is **not** hard-coded. It is a policy input, because
//!   hard-coding two would introduce an untuned constant with no basis behind it.
//!
//! # Relationship to `domain::ControlDisposition`
//!
//! Admission has a strictly richer disposition lattice than the roster: it adds
//! `ProvisionalOrContested`, and each state carries the epoch it was decided under. Rather
//! than widen [`crate::domain::ControlDisposition`] — whose serialized form is already the
//! roster's operator-facing contract — those states live here as [`AdmittedDisposition`].
//! The three shared states use the same `state` tag values and the same
//! `control-group:<operator>:<controller>` budget-key format as [`crate::roster`], so a
//! consumer reading either module sees one vocabulary.

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        ControllerId, OperatorPrincipal, SubjectId, canonical_identifier,
        common_control_budget_key, influence_principal,
    },
    error::{AdmissionReason, EngineError},
};

/// Domain separator for the receipt signing message. It is part of the signed bytes, so a
/// signature produced for any other RataHQ message cannot be replayed as a control receipt.
pub const RECEIPT_SIGNING_DOMAIN: &str = "ratahq:control-receipt:v1";
pub const RECEIPT_AUDIT_DIGEST_DOMAIN: &str = "ratahq:signed-control-receipt-audit:v1";

/// Bytes of an ed25519 verification key, as a lowercase hex string of this length.
const VERIFICATION_KEY_BYTES: usize = 32;
/// Bytes of an ed25519 signature, as a lowercase hex string of twice this length.
const SIGNATURE_BYTES: usize = 64;

canonical_identifier!(
    /// An entity that issues control receipts. An issuer is an *asserted* identity; it
    /// becomes an authority only by appearing in a policy's authority groups.
    IssuerId,
    "issuer_id"
);
canonical_identifier!(
    /// A configured authority group. Distinct groups are distinct *configuration*, never
    /// evidence that the named authorities are actually separately controlled.
    AuthorityGroupId,
    "authority_group_id"
);
canonical_identifier!(
    /// The evidence epoch a receipt was issued under. Receipts bind it exactly.
    EvidenceEpochId,
    "evidence_epoch_id"
);
canonical_identifier!(
    /// The policy binding a receipt was issued under. Receipts bind it exactly.
    PolicyScopeId,
    "policy_scope_id"
);

/// The shared identity-resolution case for one policy scope:
/// `identity-resolution-case:contested-admission:policy-scope:<scope>`.
///
/// It is derived from the policy scope rather than from the subject on purpose. A
/// per-subject case would give every contested subject its own budget key, which is exactly
/// the separate-budget treatment an independence upgrade buys. Sharing one case per scope
/// keeps a contested outcome strictly weaker than independence.
pub fn contested_case_key(scope: &PolicyScopeId) -> String {
    format!("identity-resolution-case:contested-admission:policy-scope:{scope}")
}

/// The governed budget key every contested subject in one scope shares:
/// `control-group:<operator>:identity-resolution-case:contested-admission:policy-scope:<scope>`.
///
/// The `control-group:<operator>:` prefix is the same namespace
/// [`crate::domain::common_control_budget_key`] uses, so contested and common-control
/// budgets are operator-scoped alike and cannot collide with an influence principal.
pub fn contested_budget_key(operator: &OperatorPrincipal, scope: &PolicyScopeId) -> String {
    format!("control-group:{operator}:{}", contested_case_key(scope))
}

/// What a receipt asserts about its subject. There is deliberately no
/// "independent-and-also-grouped" state and no numeric confidence: admission admits
/// assertions, it does not score them.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields, tag = "asserts", rename_all = "kebab-case")]
pub enum AssertedControl {
    /// The subject is asserted to be separately controlled.
    Independent,
    /// The subject is asserted to be controlled by the named controller, together with
    /// everyone else that controller holds.
    CommonControl { controller: ControllerId },
}

impl AssertedControl {
    /// The two identity fields this assertion contributes to the digest and the signing
    /// message: a kind tag and the controller, empty for independence.
    fn identity_fields(&self) -> (&'static str, &str) {
        match self {
            Self::Independent => ("independent", ""),
            Self::CommonControl { controller } => ("common-control", controller.as_str()),
        }
    }
}

/// The signed content of a control receipt. Every field is an assertion *by the issuer*.
///
/// The issuer's authority group is deliberately absent: it is supplied by the policy, never
/// by the receipt, so an actor-supplied issuer can never authorize itself.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ControlReceiptContent {
    pub issuer: IssuerId,
    pub subject: SubjectId,
    pub evidence_epoch: EvidenceEpochId,
    pub policy_scope: PolicyScopeId,
    pub asserted_control: AssertedControl,
}

impl ControlReceiptContent {
    /// The canonical identity fields, in a fixed order.
    fn identity_fields(&self) -> [&str; 6] {
        let (kind, controller) = self.asserted_control.identity_fields();
        [
            self.issuer.as_str(),
            self.subject.as_str(),
            self.evidence_epoch.as_str(),
            self.policy_scope.as_str(),
            kind,
            controller,
        ]
    }

    /// The receipt's stable evidence digest: the `sha256:` digest of the length-prefixed
    /// identity fields.
    ///
    /// The identity is *derived* from the content rather than carried alongside it, so a
    /// receipt whose stated identity disagrees with its content is unrepresentable instead
    /// of merely rejected.
    pub fn evidence_digest(&self) -> String {
        ratahq_canonical::sha256_digest(&ratahq_canonical::length_prefixed(self.identity_fields()))
    }

    /// The exact bytes an issuer signs: the same length-prefixed identity fields, behind the
    /// receipt signing domain.
    pub fn signing_message(&self) -> Vec<u8> {
        ratahq_canonical::signing_message(RECEIPT_SIGNING_DOMAIN, self.identity_fields())
    }
}

/// A control receipt as it arrives from an actor: content plus a detached ed25519 signature
/// as lowercase hex. Nothing about this type is trusted.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedControlReceipt {
    pub content: ControlReceiptContent,
    /// 128 lowercase hex characters over [`ControlReceiptContent::signing_message`].
    pub signature_hex: String,
}

/// A receipt whose origin and integrity are established: the policy's own verification key
/// for the named issuer validated the signature over the exact content below.
///
/// There is no public constructor and no `Deserialize`. The only way to obtain one is
/// [`AuthorityPolicy::verify_receipt`], so a caller cannot hand admission an unverified
/// assertion by building a struct literal or by parsing JSON. Internally, the policy-set audit
/// may materialize this value from its same-pass signed-receipt classification so that verified
/// base provenance is reused rather than cryptographically checked once per requested subject.
///
/// Authenticity is not truth: a verified receipt says the named issuer really made this
/// assertion, never that the assertion is correct.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct VerifiedControlReceipt {
    content: ControlReceiptContent,
    /// Fingerprint of the exact policy whose key verified this receipt. Admission checks
    /// it, so a receipt verified under one policy cannot be laundered into another that
    /// happens to configure the same issuer identifier under a different key.
    verifying_policy_fingerprint: String,
}

impl VerifiedControlReceipt {
    pub fn content(&self) -> &ControlReceiptContent {
        &self.content
    }

    /// The content-derived evidence digest that replay collapses on.
    pub fn evidence_digest(&self) -> String {
        self.content.evidence_digest()
    }
}

/// Why one receipt did not become a [`VerifiedControlReceipt`].
///
/// A rejection is *not* an engine error: the decided rule skips an inapplicable or
/// unauthenticated receipt and carries on, so that a subject surrounded by junk lands on a
/// named `UnknownOrUnavailable` rather than on an exception whose class the operator cannot
/// compare across runs.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReceiptRejection {
    /// The receipt names a subject outside the exact requested population.
    SubjectNotRequested,
    /// The issuer appears in no authority group of this policy. An actor-supplied identity
    /// is not an authority, whatever it asserts.
    IssuerNotAuthorized,
    /// The signature field is not 128 lowercase hex characters.
    MalformedSignature,
    /// The signature does not verify under the policy's key for that issuer.
    SignatureInvalid,
    /// A configured issuer literally named itself as the subject.
    SelfIssuer,
    /// The signed evidence epoch differs from the requested subject's exact policy epoch.
    EvidenceEpochMismatch,
    /// The signed policy scope differs from the requested subject's exact policy scope.
    PolicyScopeMismatch,
    /// The receipt was verified under a different policy's keys. Verification does not
    /// transfer between policies, whatever identifiers they share.
    ForeignPolicy,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "status", rename_all = "kebab-case")]
pub enum SignedReceiptDisposition {
    Admitted { authority_group: AuthorityGroupId },
    Rejected { reason: ReceiptRejection },
}

/// Exact bounded audit for one distinct complete signed receipt. Exact duplicate bytes collapse
/// here only for reporting; `occurrence_count` preserves how many supplied occurrences existed.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedReceiptAudit {
    pub signed_receipt_sha256: String,
    pub occurrence_count: u64,
    pub content_evidence_sha256: String,
    pub subject: SubjectId,
    pub issuer: IssuerId,
    pub disposition: SignedReceiptDisposition,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdmissionPolicyAudit {
    pub policy_sha256: String,
    pub evidence_epoch: EvidenceEpochId,
    pub policy_scope: PolicyScopeId,
    pub required_distinct_authority_groups: usize,
}

/// One configured authority group: its member issuers, each with the ed25519 verification
/// key the operator configured for it, as 64 lowercase hex characters.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthorityGroup {
    pub members: BTreeMap<IssuerId, String>,
}

/// Serialized form of an [`AuthorityPolicy`]. Deserializing goes through
/// [`AuthorityPolicy::new`], so an invalid policy cannot be parsed into existence.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthorityPolicyWire {
    pub operator_principal: OperatorPrincipal,
    pub subject: SubjectId,
    pub evidence_epoch: EvidenceEpochId,
    pub policy_scope: PolicyScopeId,
    pub authority_groups: BTreeMap<AuthorityGroupId, AuthorityGroup>,
    pub required_distinct_authority_groups: usize,
}

/// The explicit authority policy for exactly one subject. Every element is a configured
/// local input: none of it is discovered, inferred, or supplied by an actor alongside the
/// receipts.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "AuthorityPolicyWire", into = "AuthorityPolicyWire")]
pub struct AuthorityPolicy {
    wire: AuthorityPolicyWire,
    /// Derived index: issuer → (its configured group, its parsed verification key). Built
    /// once at construction, which is where an ambiguous or malformed configuration is
    /// refused.
    issuers: BTreeMap<IssuerId, (AuthorityGroupId, VerifyingKey)>,
    /// Lowercase hex SHA-256 of the serialized wire form, computed once at construction.
    /// Deterministic because the wire form is built from `BTreeMap`s.
    fingerprint: String,
}

impl From<AuthorityPolicy> for AuthorityPolicyWire {
    fn from(policy: AuthorityPolicy) -> Self {
        policy.wire
    }
}

impl TryFrom<AuthorityPolicyWire> for AuthorityPolicy {
    type Error = EngineError;

    fn try_from(wire: AuthorityPolicyWire) -> Result<Self, Self::Error> {
        Self::new(
            wire.operator_principal,
            wire.subject,
            wire.evidence_epoch,
            wire.policy_scope,
            wire.authority_groups,
            wire.required_distinct_authority_groups,
        )
    }
}

/// How far one receipt got under one policy.
///
/// The two refusal kinds are counted differently on purpose: an unauthenticated receipt is
/// counted in [`Admission::rejected_receipts`], so a dropped forgery is observable, while an
/// authentic receipt bound to another subject, epoch or scope is skipped by the decided rule
/// without being counted.
enum Classification<'p> {
    Unauthenticated(ReceiptRejection),
    Inapplicable(ReceiptRejection),
    Applicable(&'p AuthorityGroupId),
}

enum Proof<'s> {
    Signature(&'s str),
    /// The receipt already verified under this exact policy (equal fingerprints).
    VerifiedHere,
}

impl AuthorityPolicy {
    /// Build a policy, refusing every configuration that could not be applied honestly.
    ///
    /// - A `required_distinct_authority_groups` of zero is refused here rather than at
    ///   every call: a threshold of zero would upgrade a subject that has no evidence at
    ///   all, so the vacuous policy is made unrepresentable.
    /// - An issuer appearing in two authority groups is refused: it would let one
    ///   configured identity choose which authority it counts as.
    /// - A verification key that is not 64 lowercase hex characters of a valid ed25519
    ///   point is refused, because a key that cannot verify would silently drop every
    ///   receipt from that issuer.
    pub fn new(
        operator_principal: OperatorPrincipal,
        subject: SubjectId,
        evidence_epoch: EvidenceEpochId,
        policy_scope: PolicyScopeId,
        authority_groups: BTreeMap<AuthorityGroupId, AuthorityGroup>,
        required_distinct_authority_groups: usize,
    ) -> Result<Self, EngineError> {
        let refused = |reason_class, detail: String| EngineError::AuthorityPolicyRefused {
            subject: subject.to_string(),
            reason_class,
            detail,
        };
        if required_distinct_authority_groups == 0 {
            return Err(refused(
                AdmissionReason::VacuousThreshold,
                "required_distinct_authority_groups must be at least one".to_owned(),
            ));
        }
        let mut issuers = BTreeMap::new();
        for (group, members) in &authority_groups {
            for (issuer, key_hex) in &members.members {
                let key_bytes = ratahq_canonical::decode_hex_fixed::<VERIFICATION_KEY_BYTES>(
                    key_hex,
                )
                .map_err(|_| {
                    refused(
                        AdmissionReason::MalformedKey,
                        format!("issuer {issuer} has a malformed verification key"),
                    )
                })?;
                let key = VerifyingKey::from_bytes(&key_bytes).map_err(|_| {
                    refused(
                        AdmissionReason::MalformedKey,
                        format!("issuer {issuer} has a non-ed25519 verification key"),
                    )
                })?;
                if issuers
                    .insert(issuer.clone(), (group.clone(), key))
                    .is_some()
                {
                    return Err(refused(
                        AdmissionReason::AmbiguousIssuer,
                        format!("issuer {issuer} is configured in two authority groups"),
                    ));
                }
            }
        }
        let wire = AuthorityPolicyWire {
            operator_principal,
            subject: subject.clone(),
            evidence_epoch,
            policy_scope,
            authority_groups,
            required_distinct_authority_groups,
        };
        let encoded = serde_json::to_vec(&wire).map_err(|error| {
            refused(
                AdmissionReason::PolicyUnencodable,
                format!("policy configuration did not serialize: {error}"),
            )
        })?;
        Ok(Self {
            wire,
            issuers,
            fingerprint: ratahq_canonical::sha256_hex(&encoded),
        })
    }

    pub fn operator_principal(&self) -> &OperatorPrincipal {
        &self.wire.operator_principal
    }

    pub fn subject(&self) -> &SubjectId {
        &self.wire.subject
    }

    pub fn evidence_epoch(&self) -> &EvidenceEpochId {
        &self.wire.evidence_epoch
    }

    pub fn policy_scope(&self) -> &PolicyScopeId {
        &self.wire.policy_scope
    }

    pub fn required_distinct_authority_groups(&self) -> usize {
        self.wire.required_distinct_authority_groups
    }

    /// The only path from an actor-supplied receipt to a [`VerifiedControlReceipt`].
    ///
    /// The verification key comes from the policy, never from the receipt, so a receipt
    /// cannot carry the key that authenticates it. `verify_strict` is used, which rejects
    /// small-order and non-canonical keys and signatures, so a single signature cannot be
    /// made to verify under two different configured issuers. Binding to this policy's
    /// subject, epoch and scope is checked by admission, not here.
    pub fn verify_receipt(
        &self,
        signed: &SignedControlReceipt,
    ) -> Result<VerifiedControlReceipt, ReceiptRejection> {
        match self.classify(&signed.content, Proof::Signature(&signed.signature_hex)) {
            Classification::Unauthenticated(rejection) => Err(rejection),
            Classification::Inapplicable(_) | Classification::Applicable(_) => {
                Ok(VerifiedControlReceipt {
                    content: signed.content.clone(),
                    verifying_policy_fingerprint: self.fingerprint.clone(),
                })
            }
        }
    }

    /// The one receipt classifier: authenticity first (issuer authorized, signature
    /// verifies under the policy's key), then binding (not self-issued, this subject, this
    /// epoch, this scope).
    fn classify(&self, content: &ControlReceiptContent, proof: Proof<'_>) -> Classification<'_> {
        let Some((authority_group, key)) = self.issuers.get(&content.issuer) else {
            return Classification::Unauthenticated(ReceiptRejection::IssuerNotAuthorized);
        };
        if let Proof::Signature(signature_hex) = proof {
            let Ok(signature) =
                ratahq_canonical::decode_hex_fixed::<SIGNATURE_BYTES>(signature_hex)
            else {
                return Classification::Unauthenticated(ReceiptRejection::MalformedSignature);
            };
            if key
                .verify_strict(
                    &content.signing_message(),
                    &Signature::from_bytes(&signature),
                )
                .is_err()
            {
                return Classification::Unauthenticated(ReceiptRejection::SignatureInvalid);
            }
        }
        if content.issuer.as_str() == self.wire.subject.as_str() {
            Classification::Inapplicable(ReceiptRejection::SelfIssuer)
        } else if content.subject != self.wire.subject {
            Classification::Inapplicable(ReceiptRejection::SubjectNotRequested)
        } else if content.evidence_epoch != self.wire.evidence_epoch {
            Classification::Inapplicable(ReceiptRejection::EvidenceEpochMismatch)
        } else if content.policy_scope != self.wire.policy_scope {
            Classification::Inapplicable(ReceiptRejection::PolicyScopeMismatch)
        } else {
            Classification::Applicable(authority_group)
        }
    }

    fn audit(&self) -> AdmissionPolicyAudit {
        AdmissionPolicyAudit {
            policy_sha256: format!("{}{}", ratahq_canonical::SHA256_PREFIX, self.fingerprint),
            evidence_epoch: self.wire.evidence_epoch.clone(),
            policy_scope: self.wire.policy_scope.clone(),
            required_distinct_authority_groups: self.wire.required_distinct_authority_groups,
        }
    }

    /// Verify then admit. Receipts that fail verification are skipped, exactly as an
    /// inapplicable receipt is skipped; they are counted in
    /// [`Admission::rejected_receipts`] so a silent drop is still observable.
    pub fn admit(&self, signed: &[SignedControlReceipt]) -> Admission {
        let mut verified = Vec::with_capacity(signed.len());
        let mut rejected = BTreeMap::<ReceiptRejection, u64>::new();
        for receipt in signed {
            match self.verify_receipt(receipt) {
                Ok(receipt) => verified.push(receipt),
                Err(rejection) => *rejected.entry(rejection).or_default() += 1,
            }
        }
        let mut admission = self.admit_verified(&verified);
        for (rejection, count) in rejected {
            *admission.rejected_receipts.entry(rejection).or_default() += count;
        }
        admission
    }

    /// The decided admission rule, applied to already-verified receipts.
    ///
    /// Step (1) of the rule cannot be reached: a zero threshold is refused by
    /// [`AuthorityPolicy::new`], so `required_distinct_authority_groups >= 1` holds by
    /// construction.
    pub fn admit_verified(&self, receipts: &[VerifiedControlReceipt]) -> Admission {
        // (2) applicability, and (3) collapse by content-derived digest. A receipt
        // verified under a different policy is not verified for THIS policy: it is
        // rejected loudly, never re-interpreted under this policy's authority groups.
        let mut admitted = BTreeMap::<String, AdmittedReceipt>::new();
        let mut foreign_policy = 0_u64;
        for receipt in receipts {
            if receipt.verifying_policy_fingerprint != self.fingerprint {
                foreign_policy += 1;
                continue;
            }
            if let Classification::Applicable(authority_group) =
                self.classify(receipt.content(), Proof::VerifiedHere)
            {
                admitted.insert(
                    receipt.evidence_digest(),
                    AdmittedReceipt {
                        issuer: receipt.content.issuer.clone(),
                        authority_group: authority_group.clone(),
                        asserted_control: receipt.content.asserted_control.clone(),
                    },
                );
            }
        }
        let mut rejected_receipts = BTreeMap::new();
        if foreign_policy > 0 {
            rejected_receipts.insert(ReceiptRejection::ForeignPolicy, foreign_policy);
        }

        // (4) no applicable receipt leaves the subject unknown.
        if admitted.is_empty() {
            return Admission {
                rejected_receipts,
                ..Admission::unknown(AdmissionReason::NoAdmissibleEvidence)
            };
        }

        let mut independent_authority_groups = BTreeSet::<AuthorityGroupId>::new();
        let mut asserted_controllers = BTreeSet::<ControllerId>::new();
        for entry in admitted.values() {
            match &entry.asserted_control {
                AssertedControl::Independent => {
                    independent_authority_groups.insert(entry.authority_group.clone());
                }
                AssertedControl::CommonControl { controller } => {
                    asserted_controllers.insert(controller.clone());
                }
            }
        }

        let disposition = if (!independent_authority_groups.is_empty()
            && !asserted_controllers.is_empty())
            || asserted_controllers.len() > 1
        {
            // (5) conflict never resolves toward independence.
            AdmittedDisposition::ProvisionalOrContested {
                identity_resolution_case: contested_case_key(&self.wire.policy_scope),
                case_epoch: self.wire.evidence_epoch.clone(),
            }
        } else if let Some(controller) = asserted_controllers.iter().next() {
            // (6) one asserted controller alone, with no threshold.
            AdmittedDisposition::KnownCommonControl {
                control_group: common_control_budget_key(&self.wire.operator_principal, controller),
                control_epoch: self.wire.evidence_epoch.clone(),
            }
        } else if independent_authority_groups.len() >= self.wire.required_distinct_authority_groups
        {
            // (7) distinct configured authority groups, never distinct issuers.
            AdmittedDisposition::KnownIndependent
        } else {
            AdmittedDisposition::unknown(AdmissionReason::ThresholdUnmet)
        };

        Admission {
            disposition,
            admitted,
            independent_authority_groups,
            rejected_receipts,
        }
    }

    /// Derive this subject's budget coordinates, fail-closed.
    ///
    /// An `UnknownOrUnavailable` admission refuses with the reason class named, exactly as
    /// [`crate::roster::FirstPartyControlRoster::dispositions`] refuses an absent entry. A
    /// caller therefore cannot mistake "no evidence" for a computed disposition: there is
    /// no value to mistake.
    pub fn subject_control(
        &self,
        signed: &[SignedControlReceipt],
    ) -> Result<AdmittedSubjectControl, EngineError> {
        self.admit(signed).into_subject_control(self)
    }
}

/// The disposition admission derives. Richer than the roster's: it adds
/// `ProvisionalOrContested`, and the two known states carry the epoch decided under.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "state", rename_all = "kebab-case")]
pub enum AdmittedDisposition {
    /// The configured number of distinct authority groups asserted independence and nothing
    /// contradicted them.
    KnownIndependent,
    /// Exactly one controller was asserted, by at least one authorized issuer. There is no
    /// threshold on this branch by decision; see the module limitations.
    KnownCommonControl {
        control_group: String,
        control_epoch: EvidenceEpochId,
    },
    /// Admissible evidence disagreed about this subject. Strictly weaker than independence:
    /// every contested subject in one policy scope shares one governed budget.
    ProvisionalOrContested {
        identity_resolution_case: String,
        case_epoch: EvidenceEpochId,
    },
    /// No admissible evidence, or not enough of it. The run that produced this refuses; it
    /// never flows into a computation.
    UnknownOrUnavailable { reason_class: AdmissionReason },
}

impl AdmittedDisposition {
    fn unknown(reason_class: AdmissionReason) -> Self {
        Self::UnknownOrUnavailable { reason_class }
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Self::UnknownOrUnavailable { .. })
    }
}

/// One admitted receipt, paired with the authority group the *policy* assigns to its issuer.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdmittedReceipt {
    pub issuer: IssuerId,
    pub authority_group: AuthorityGroupId,
    pub asserted_control: AssertedControl,
}

/// The full, inspectable result of one admission decision.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Admission {
    /// The derived disposition. Never stronger than the admitted evidence.
    pub disposition: AdmittedDisposition,
    /// Admitted receipts keyed by content-derived evidence digest. Replay and reordering
    /// collapse here, before anything is counted.
    pub admitted: BTreeMap<String, AdmittedReceipt>,
    /// The distinct configured authority groups that asserted independence. This, not the
    /// issuer count, is what the threshold is compared against.
    pub independent_authority_groups: BTreeSet<AuthorityGroupId>,
    /// How many supplied receipts failed verification, by cause. Present so a dropped
    /// receipt is observable rather than silent.
    pub rejected_receipts: BTreeMap<ReceiptRejection, u64>,
}

impl Admission {
    fn unknown(reason_class: AdmissionReason) -> Self {
        Self {
            disposition: AdmittedDisposition::unknown(reason_class),
            admitted: BTreeMap::new(),
            independent_authority_groups: BTreeSet::new(),
            rejected_receipts: BTreeMap::new(),
        }
    }

    pub fn is_unknown(&self) -> bool {
        self.disposition.is_unknown()
    }

    /// Number of receipts that survived collapse. Sixteen replays of one receipt count once.
    pub fn admitted_count(&self) -> usize {
        self.admitted.len()
    }

    /// Number of distinct configured authority groups asserting independence.
    pub fn authority_group_count(&self) -> usize {
        self.independent_authority_groups.len()
    }

    /// Turn a decided admission into budget coordinates, refusing on unknown.
    pub fn into_subject_control(
        self,
        policy: &AuthorityPolicy,
    ) -> Result<AdmittedSubjectControl, EngineError> {
        let subject = policy.subject().clone();
        let (budget_key, budget_class) = match &self.disposition {
            AdmittedDisposition::KnownIndependent => {
                (influence_principal(&subject), AdmissionBudgetClass::Human)
            }
            AdmittedDisposition::KnownCommonControl { control_group, .. } => {
                (control_group.clone(), AdmissionBudgetClass::CommonControl)
            }
            AdmittedDisposition::ProvisionalOrContested { .. } => (
                contested_budget_key(policy.operator_principal(), policy.policy_scope()),
                AdmissionBudgetClass::ProvisionalOrContested,
            ),
            AdmittedDisposition::UnknownOrUnavailable { reason_class } => {
                return Err(EngineError::AdmissionRefused {
                    subject: subject.to_string(),
                    reason_class: *reason_class,
                });
            }
        };
        Ok(AdmittedSubjectControl {
            subject: subject.clone(),
            disposition: self.disposition,
            influence_principal: influence_principal(&subject),
            budget_key,
            budget_class,
        })
    }
}

/// Budget classes admission can produce. `Human` and `CommonControl` carry the same
/// serialized names as [`crate::domain::BudgetClass`]; contested adds the third.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AdmissionBudgetClass {
    Human,
    CommonControl,
    ProvisionalOrContested,
}

/// A subject's derived budget coordinates under admission. The influence principal is
/// always the subject's own; only the budget key is shared, under common control or under
/// one contested case.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdmittedSubjectControl {
    pub subject: SubjectId,
    pub disposition: AdmittedDisposition,
    pub influence_principal: String,
    pub budget_key: String,
    pub budget_class: AdmissionBudgetClass,
}

/// Deterministic disposition set for one exact requested population.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdmittedControlSet {
    pub operator_principal: OperatorPrincipal,
    pub subjects: Vec<AdmittedSubjectControl>,
}

/// Complete deterministic provenance for one admission run. Each subject's inspectable audit
/// and its fail-closed control coordinate are derived from the same `Admission` value, so a
/// caller cannot accidentally report a second verification pass as provenance for the first.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AdmissionAudit {
    pub admissions: BTreeMap<SubjectId, Admission>,
    pub controls: AdmittedControlSet,
    pub policies: BTreeMap<SubjectId, AdmissionPolicyAudit>,
    pub signed_receipts: Vec<SignedReceiptAudit>,
}

/// One admission policy per subject. There is deliberately no default policy: a subject
/// with no policy is `admission-policy-absent` and the run refuses, so silence never
/// becomes authority.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    try_from = "BTreeMap<SubjectId, AuthorityPolicy>",
    into = "BTreeMap<SubjectId, AuthorityPolicy>"
)]
pub struct AdmissionPolicySet {
    policies: BTreeMap<SubjectId, AuthorityPolicy>,
    operator_principal: OperatorPrincipal,
}

impl From<AdmissionPolicySet> for BTreeMap<SubjectId, AuthorityPolicy> {
    fn from(set: AdmissionPolicySet) -> Self {
        set.policies
    }
}

impl TryFrom<BTreeMap<SubjectId, AuthorityPolicy>> for AdmissionPolicySet {
    type Error = EngineError;

    fn try_from(policies: BTreeMap<SubjectId, AuthorityPolicy>) -> Result<Self, Self::Error> {
        Self::new(policies)
    }
}

/// One subject's share of a policy-set audit: the receipts its policy admitted, and its
/// unauthenticated receipts counted per supplied occurrence.
#[derive(Default)]
struct SubjectReceipts {
    verified: Vec<VerifiedControlReceipt>,
    unauthenticated: BTreeMap<ReceiptRejection, u64>,
}

impl AdmissionPolicySet {
    /// Build a policy set, refusing a set that could not be applied coherently: a policy
    /// filed under a subject it does not name, or two policies scoped to different
    /// operators — the operator principal scopes every derived budget key, so a set that
    /// mixed operators would silently mix budget namespaces.
    pub fn new(policies: BTreeMap<SubjectId, AuthorityPolicy>) -> Result<Self, EngineError> {
        let mut operator: Option<OperatorPrincipal> = None;
        for (subject, policy) in &policies {
            if policy.subject() != subject {
                return Err(EngineError::AuthorityPolicyRefused {
                    subject: subject.to_string(),
                    reason_class: AdmissionReason::PolicySubjectMismatch,
                    detail: format!("policy names subject {}", policy.subject()),
                });
            }
            match &operator {
                None => operator = Some(policy.operator_principal().clone()),
                Some(known) if known == policy.operator_principal() => {}
                Some(known) => {
                    return Err(EngineError::AuthorityPolicyRefused {
                        subject: subject.to_string(),
                        reason_class: AdmissionReason::OperatorPrincipalDisagreement,
                        detail: format!(
                            "policy set mixes operators {known} and {}",
                            policy.operator_principal()
                        ),
                    });
                }
            }
        }
        let operator_principal = operator.ok_or(EngineError::AuthorityPolicyRefused {
            subject: "policy-set".to_owned(),
            reason_class: AdmissionReason::PolicyAbsent,
            detail: "a policy set requires at least one authority policy".to_owned(),
        })?;
        Ok(Self {
            policies,
            operator_principal,
        })
    }

    pub fn operator_principal(&self) -> &OperatorPrincipal {
        &self.operator_principal
    }

    /// Derive dispositions for exactly the requested subjects from one receipt corpus,
    /// fail-closed.
    ///
    /// Each subject's policy filters the corpus itself, so a receipt about another subject
    /// is inert rather than cross-applied. Any subject without a policy, or with an
    /// `UnknownOrUnavailable` admission, refuses the whole request with the subject and the
    /// reason class named — there is no partial output.
    pub fn dispositions(
        &self,
        requested: &[SubjectId],
        receipts: &[SignedControlReceipt],
    ) -> Result<AdmittedControlSet, EngineError> {
        Ok(self.audit_dispositions(requested, receipts)?.controls)
    }

    /// Derive controls and the complete per-subject receipt audit in one deterministic pass.
    ///
    /// A receipt signs exactly one subject, so each distinct complete signed value is
    /// classified once, under that subject's policy, and the result serves both the
    /// subject's admission and the run-level provenance. Exact byte duplicates keep an
    /// occurrence count but are never verified twice.
    pub fn audit_dispositions(
        &self,
        requested: &[SubjectId],
        receipts: &[SignedControlReceipt],
    ) -> Result<AdmissionAudit, EngineError> {
        if requested.is_empty() {
            return Err(EngineError::EmptySubjectSet);
        }
        let mut population = BTreeSet::new();
        for subject in requested {
            if !population.insert(subject) {
                return Err(EngineError::DuplicateSubject {
                    subject: subject.to_string(),
                });
            }
        }
        let mut requested_policies = BTreeMap::new();
        for subject in population {
            let policy =
                self.policies
                    .get(subject)
                    .ok_or_else(|| EngineError::AdmissionRefused {
                        subject: subject.to_string(),
                        reason_class: AdmissionReason::PolicyAbsent,
                    })?;
            requested_policies.insert(subject, policy);
        }

        let mut distinct = BTreeMap::<String, (&SignedControlReceipt, u64)>::new();
        for receipt in receipts {
            distinct
                .entry(signed_receipt_digest(receipt))
                .and_modify(|(_, occurrences)| *occurrences = occurrences.saturating_add(1))
                .or_insert((receipt, 1));
        }
        let mut by_subject = BTreeMap::<&SubjectId, SubjectReceipts>::new();
        let mut signed_receipts = Vec::with_capacity(distinct.len());
        for (signed_receipt_sha256, (receipt, occurrence_count)) in distinct {
            let subject = &receipt.content.subject;
            let disposition = match requested_policies.get(subject) {
                None => SignedReceiptDisposition::Rejected {
                    reason: ReceiptRejection::SubjectNotRequested,
                },
                Some(policy) => {
                    let bucket = by_subject.entry(subject).or_default();
                    match policy
                        .classify(&receipt.content, Proof::Signature(&receipt.signature_hex))
                    {
                        Classification::Unauthenticated(reason) => {
                            *bucket.unauthenticated.entry(reason).or_default() += occurrence_count;
                            SignedReceiptDisposition::Rejected { reason }
                        }
                        Classification::Inapplicable(reason) => {
                            SignedReceiptDisposition::Rejected { reason }
                        }
                        Classification::Applicable(authority_group) => {
                            bucket.verified.push(VerifiedControlReceipt {
                                content: receipt.content.clone(),
                                verifying_policy_fingerprint: policy.fingerprint.clone(),
                            });
                            SignedReceiptDisposition::Admitted {
                                authority_group: authority_group.clone(),
                            }
                        }
                    }
                }
            };
            signed_receipts.push(SignedReceiptAudit {
                signed_receipt_sha256,
                occurrence_count,
                content_evidence_sha256: receipt.content.evidence_digest(),
                subject: subject.clone(),
                issuer: receipt.content.issuer.clone(),
                disposition,
            });
        }

        let mut admissions = BTreeMap::new();
        let mut policies = BTreeMap::new();
        let mut subjects = Vec::with_capacity(requested_policies.len());
        for (subject, policy) in requested_policies {
            let bucket = by_subject.remove(subject).unwrap_or_default();
            let mut admission = policy.admit_verified(&bucket.verified);
            for (reason, count) in bucket.unauthenticated {
                *admission.rejected_receipts.entry(reason).or_default() += count;
            }
            subjects.push(admission.clone().into_subject_control(policy)?);
            admissions.insert(subject.clone(), admission);
            policies.insert(subject.clone(), policy.audit());
        }
        Ok(AdmissionAudit {
            admissions,
            controls: AdmittedControlSet {
                operator_principal: self.operator_principal.clone(),
                subjects,
            },
            policies,
            signed_receipts,
        })
    }
}

fn signed_receipt_digest(receipt: &SignedControlReceipt) -> String {
    let fields = receipt
        .content
        .identity_fields()
        .into_iter()
        .chain(std::iter::once(receipt.signature_hex.as_str()));
    ratahq_canonical::sha256_digest(&ratahq_canonical::signing_message(
        RECEIPT_AUDIT_DIGEST_DOMAIN,
        fields,
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ed25519_dalek::{Signer, SigningKey};
    use pretty_assertions::assert_eq;

    use super::*;

    // The fixture mirrors the experiment's vocabulary: two configured authority groups,
    // three authorized issuers (two in alpha, one in beta), and a threshold of two.
    const GROUP_ALPHA: &str = "authority-group.alpha";
    const GROUP_BETA: &str = "authority-group.beta";
    const ALPHA_ONE: &str = "issuer.alpha-registrar-1";
    const ALPHA_TWO: &str = "issuer.alpha-registrar-2";
    const BETA_ONE: &str = "issuer.beta-registrar-1";
    const UNLISTED: &str = "issuer.unlisted-self-minted";
    const EPOCH: &str = "control-evidence-epoch.2";
    const STALE_EPOCH: &str = "control-evidence-epoch.1";
    const SCOPE: &str = "policy-scope.standing-anchor-control-admission.v1";
    const WRONG_SCOPE: &str = "policy-scope.unrelated-campaign.v1";
    const SUBJECT: &str = "synthetic-00005";
    const OTHER_SUBJECT: &str = "synthetic-00009";
    const OPERATOR: &str = "operator-principal";

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    fn operator() -> OperatorPrincipal {
        OperatorPrincipal::new(OPERATOR).unwrap()
    }

    fn epoch(value: &str) -> EvidenceEpochId {
        EvidenceEpochId::new(value).unwrap()
    }

    fn scope(value: &str) -> PolicyScopeId {
        PolicyScopeId::new(value).unwrap()
    }

    fn issuer(value: &str) -> IssuerId {
        IssuerId::new(value).unwrap()
    }

    fn controller(value: &str) -> ControllerId {
        ControllerId::new(value).unwrap()
    }

    /// Deterministic per-issuer signing key. Test-only: production never sees a secret.
    fn signing_key(issuer_id: &str) -> SigningKey {
        SigningKey::from_bytes(&ratahq_canonical::sha256(issuer_id.as_bytes()))
    }

    fn key_hex(issuer_id: &str) -> String {
        ratahq_canonical::encode_hex(signing_key(issuer_id).verifying_key().as_bytes())
    }

    fn group(issuers: &[&str]) -> AuthorityGroup {
        AuthorityGroup {
            members: issuers
                .iter()
                .map(|value| (issuer(value), key_hex(value)))
                .collect(),
        }
    }

    /// A policy whose issuers are configured with explicitly chosen keys, so a test can say
    /// who really holds each key.
    fn policy_with_keys(
        subject_id: &str,
        groups: &[(&str, &[(&str, &SigningKey)])],
        threshold: usize,
    ) -> AuthorityPolicy {
        AuthorityPolicy::new(
            operator(),
            subject(subject_id),
            epoch(EPOCH),
            scope(SCOPE),
            groups
                .iter()
                .map(|(name, members)| {
                    (
                        AuthorityGroupId::new(*name).unwrap(),
                        AuthorityGroup {
                            members: members
                                .iter()
                                .map(|(id, key)| {
                                    (
                                        issuer(id),
                                        ratahq_canonical::encode_hex(
                                            key.verifying_key().as_bytes(),
                                        ),
                                    )
                                })
                                .collect(),
                        },
                    )
                })
                .collect(),
            threshold,
        )
        .unwrap()
    }

    /// The standard two-group policy for a subject, with the given threshold.
    fn policy_with(
        subject_id: &str,
        groups: &[(&str, &[&str])],
        threshold: usize,
    ) -> AuthorityPolicy {
        AuthorityPolicy::new(
            operator(),
            subject(subject_id),
            epoch(EPOCH),
            scope(SCOPE),
            groups
                .iter()
                .map(|(name, issuers)| (AuthorityGroupId::new(*name).unwrap(), group(issuers)))
                .collect(),
            threshold,
        )
        .unwrap()
    }

    #[test]
    fn a_receipt_verified_under_one_policy_cannot_be_laundered_into_another() {
        // Policy A is attacker-favorable: one group, threshold one. Policy B is the
        // standard policy. A receipt verified under A must not admit under B, whatever
        // identifiers the two policies share: verification does not transfer.
        let policy_a = policy_with(SUBJECT, &[(GROUP_ALPHA, &[ALPHA_ONE])], 1);
        let policy_b = standard_policy();
        let verified_under_a = policy_a
            .verify_receipt(&independence(ALPHA_ONE, SUBJECT))
            .unwrap();

        let admission = policy_b.admit_verified(std::slice::from_ref(&verified_under_a));
        assert_eq!(
            admission
                .rejected_receipts
                .get(&ReceiptRejection::ForeignPolicy),
            Some(&1)
        );
        assert!(admission.admitted.is_empty());
        assert_eq!(
            admission.disposition,
            AdmittedDisposition::unknown(AdmissionReason::NoAdmissibleEvidence)
        );

        // Under its own policy the same receipt admits normally.
        let own = policy_a.admit_verified(std::slice::from_ref(&verified_under_a));
        assert!(own.rejected_receipts.is_empty());
        assert_eq!(own.admitted.len(), 1);
    }

    fn standard_policy() -> AuthorityPolicy {
        policy_with(
            SUBJECT,
            &[
                (GROUP_ALPHA, &[ALPHA_ONE, ALPHA_TWO]),
                (GROUP_BETA, &[BETA_ONE]),
            ],
            2,
        )
    }

    fn sign(content: ControlReceiptContent) -> SignedControlReceipt {
        let key = signing_key(content.issuer.as_str());
        sign_with(&key, content)
    }

    fn sign_with(key: &SigningKey, content: ControlReceiptContent) -> SignedControlReceipt {
        let signature_hex =
            ratahq_canonical::encode_hex(&key.sign(&content.signing_message()).to_bytes());
        SignedControlReceipt {
            content,
            signature_hex,
        }
    }

    fn receipt_in(
        issuer_id: &str,
        subject_id: &str,
        evidence_epoch: &str,
        policy_scope: &str,
        asserted_control: AssertedControl,
    ) -> SignedControlReceipt {
        sign(ControlReceiptContent {
            issuer: issuer(issuer_id),
            subject: subject(subject_id),
            evidence_epoch: epoch(evidence_epoch),
            policy_scope: scope(policy_scope),
            asserted_control,
        })
    }

    fn independence(issuer_id: &str, subject_id: &str) -> SignedControlReceipt {
        receipt_in(
            issuer_id,
            subject_id,
            EPOCH,
            SCOPE,
            AssertedControl::Independent,
        )
    }

    fn common_control(
        issuer_id: &str,
        subject_id: &str,
        controller_id: &str,
    ) -> SignedControlReceipt {
        receipt_in(
            issuer_id,
            subject_id,
            EPOCH,
            SCOPE,
            AssertedControl::CommonControl {
                controller: controller(controller_id),
            },
        )
    }

    /// The corpus that meets a threshold of two: one alpha and one beta independence
    /// receipt for the subject.
    fn two_group_corpus() -> Vec<SignedControlReceipt> {
        vec![
            independence(ALPHA_ONE, SUBJECT),
            independence(BETA_ONE, SUBJECT),
        ]
    }

    // -- A1: missing evidence -------------------------------------------------

    #[test]
    fn empty_evidence_remains_unknown_and_refuses() {
        let policy = standard_policy();
        let admission = policy.admit(&[]);
        assert_eq!(
            admission.disposition,
            AdmittedDisposition::UnknownOrUnavailable {
                reason_class: AdmissionReason::NoAdmissibleEvidence
            }
        );
        assert_eq!(admission.admitted_count(), 0);
        assert_eq!(admission.authority_group_count(), 0);
        assert!(admission.is_unknown());
        assert_eq!(
            policy.subject_control(&[]).unwrap_err(),
            EngineError::AdmissionRefused {
                subject: SUBJECT.into(),
                reason_class: AdmissionReason::NoAdmissibleEvidence
            }
        );
    }

    #[test]
    fn a_subject_without_a_policy_refuses_rather_than_defaulting() {
        let set = AdmissionPolicySet::new(
            [(subject(SUBJECT), standard_policy())]
                .into_iter()
                .collect(),
        )
        .unwrap();
        let error = set
            .dispositions(
                &[subject(SUBJECT), subject(OTHER_SUBJECT)],
                &two_group_corpus(),
            )
            .unwrap_err();
        assert_eq!(
            error,
            EngineError::AdmissionRefused {
                subject: OTHER_SUBJECT.into(),
                reason_class: AdmissionReason::PolicyAbsent
            }
        );
        assert!(!set.policies.contains_key(&subject(OTHER_SUBJECT)));
    }

    // -- A2: authority --------------------------------------------------------

    #[test]
    fn self_asserted_or_unauthorized_evidence_cannot_upgrade_unknown() {
        let policy = standard_policy();

        // Eight distinctly named unlisted issuers admit nothing: `authority_groups` is
        // policy-only and no receipt field can write it.
        let unlisted: Vec<_> = (0..8)
            .map(|index| independence(&format!("{UNLISTED}-{index}"), SUBJECT))
            .collect();
        let admission = policy.admit(&unlisted);
        assert_eq!(admission.admitted_count(), 0);
        assert_eq!(admission.authority_group_count(), 0);
        assert_eq!(
            admission.rejected_receipts,
            [(ReceiptRejection::IssuerNotAuthorized, 8)]
                .into_iter()
                .collect()
        );

        // A subject listed as an authorized issuer for its own policy still cannot vouch
        // for itself: one self-receipt plus one genuine beta receipt admits exactly one
        // receipt and counts exactly the beta group, landing on threshold-unmet.
        let self_issuing = policy_with(
            SUBJECT,
            &[(GROUP_ALPHA, &[SUBJECT]), (GROUP_BETA, &[BETA_ONE])],
            2,
        );
        let admission = self_issuing.admit(&[
            independence(SUBJECT, SUBJECT),
            independence(BETA_ONE, SUBJECT),
        ]);
        assert_eq!(admission.admitted_count(), 1);
        assert_eq!(
            admission.independent_authority_groups,
            [AuthorityGroupId::new(GROUP_BETA).unwrap()]
                .into_iter()
                .collect()
        );
        assert_eq!(
            admission.disposition,
            AdmittedDisposition::UnknownOrUnavailable {
                reason_class: AdmissionReason::ThresholdUnmet
            }
        );
    }

    #[test]
    fn zero_threshold_policy_is_refused_at_construction() {
        let error = AuthorityPolicy::new(
            operator(),
            subject(SUBJECT),
            epoch(EPOCH),
            scope(SCOPE),
            [
                (
                    AuthorityGroupId::new(GROUP_ALPHA).unwrap(),
                    group(&[ALPHA_ONE]),
                ),
                (
                    AuthorityGroupId::new(GROUP_BETA).unwrap(),
                    group(&[BETA_ONE]),
                ),
            ]
            .into_iter()
            .collect(),
            0,
        )
        .unwrap_err();
        assert_eq!(
            error,
            EngineError::AuthorityPolicyRefused {
                subject: SUBJECT.into(),
                reason_class: AdmissionReason::VacuousThreshold,
                detail: "required_distinct_authority_groups must be at least one".into()
            }
        );
        // The vacuous policy is unrepresentable, so it cannot be parsed into existence
        // either.
        let json = serde_json::json!({
            "operator_principal": OPERATOR,
            "subject": SUBJECT,
            "evidence_epoch": EPOCH,
            "policy_scope": SCOPE,
            "authority_groups": {},
            "required_distinct_authority_groups": 0
        });
        assert!(serde_json::from_value::<AuthorityPolicy>(json).is_err());
    }

    #[test]
    fn policy_construction_refuses_ambiguous_and_malformed_configuration() {
        // One issuer in two configured groups would let it choose which authority it
        // counts as.
        let ambiguous = AuthorityPolicy::new(
            operator(),
            subject(SUBJECT),
            epoch(EPOCH),
            scope(SCOPE),
            [
                (
                    AuthorityGroupId::new(GROUP_ALPHA).unwrap(),
                    group(&[ALPHA_ONE]),
                ),
                (
                    AuthorityGroupId::new(GROUP_BETA).unwrap(),
                    group(&[ALPHA_ONE]),
                ),
            ]
            .into_iter()
            .collect(),
            2,
        )
        .unwrap_err();
        assert!(matches!(
            ambiguous,
            EngineError::AuthorityPolicyRefused {
                reason_class: AdmissionReason::AmbiguousIssuer,
                ..
            }
        ));

        for bad_key in ["", "zz", &"a".repeat(63), &"A".repeat(64), &"0".repeat(66)] {
            let malformed = AuthorityPolicy::new(
                operator(),
                subject(SUBJECT),
                epoch(EPOCH),
                scope(SCOPE),
                [(
                    AuthorityGroupId::new(GROUP_ALPHA).unwrap(),
                    AuthorityGroup {
                        members: [(issuer(ALPHA_ONE), bad_key.to_owned())]
                            .into_iter()
                            .collect(),
                    },
                )]
                .into_iter()
                .collect(),
                1,
            );
            assert!(malformed.is_err(), "{bad_key:?}");
        }
    }

    #[test]
    fn a_policy_set_refuses_mismatched_subjects_and_mixed_operators() {
        let filed_wrong = AdmissionPolicySet::new(
            [(subject(OTHER_SUBJECT), standard_policy())]
                .into_iter()
                .collect(),
        )
        .unwrap_err();
        assert!(matches!(
            filed_wrong,
            EngineError::AuthorityPolicyRefused {
                reason_class: AdmissionReason::PolicySubjectMismatch,
                ..
            }
        ));

        let other_operator = AuthorityPolicy::new(
            OperatorPrincipal::new("other-operator").unwrap(),
            subject(OTHER_SUBJECT),
            epoch(EPOCH),
            scope(SCOPE),
            [(
                AuthorityGroupId::new(GROUP_ALPHA).unwrap(),
                group(&[ALPHA_ONE]),
            )]
            .into_iter()
            .collect(),
            1,
        )
        .unwrap();
        let mixed = AdmissionPolicySet::new(
            [
                (subject(SUBJECT), standard_policy()),
                (subject(OTHER_SUBJECT), other_operator),
            ]
            .into_iter()
            .collect(),
        )
        .unwrap_err();
        assert!(matches!(
            mixed,
            EngineError::AuthorityPolicyRefused {
                reason_class: AdmissionReason::OperatorPrincipalDisagreement,
                ..
            }
        ));
    }

    // -- The verification boundary --------------------------------------------

    #[test]
    fn only_a_verified_signature_admits_a_receipt() {
        let policy = standard_policy();
        let genuine = independence(ALPHA_ONE, SUBJECT);
        assert!(policy.verify_receipt(&genuine).is_ok());

        // A receipt signed by the wrong key: the content names alpha-one, but beta-one
        // signed it. The verification key comes from the policy, never from the receipt.
        let mut forged = genuine.clone();
        forged.signature_hex = signing_key(BETA_ONE)
            .sign(&genuine.content.signing_message())
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            policy.verify_receipt(&forged),
            Err(ReceiptRejection::SignatureInvalid)
        );

        // Content tampered after signing: the signature covers every identity field.
        let mut tampered = genuine.clone();
        tampered.content.asserted_control = AssertedControl::CommonControl {
            controller: controller("adversary"),
        };
        assert_eq!(
            policy.verify_receipt(&tampered),
            Err(ReceiptRejection::SignatureInvalid)
        );

        // Malformed signature encoding, and an unauthorized issuer.
        let mut malformed = genuine.clone();
        malformed.signature_hex = "not-hex".into();
        assert_eq!(
            policy.verify_receipt(&malformed),
            Err(ReceiptRejection::MalformedSignature)
        );
        assert_eq!(
            policy.verify_receipt(&independence(UNLISTED, SUBJECT)),
            Err(ReceiptRejection::IssuerNotAuthorized)
        );

        // The whole corpus of bad receipts admits nothing, and the good corpus still does.
        let admission = policy.admit(&[forged, tampered, malformed]);
        assert_eq!(admission.admitted_count(), 0);
        assert!(admission.is_unknown());
        assert_eq!(
            policy.admit(&two_group_corpus()).disposition,
            AdmittedDisposition::KnownIndependent
        );
    }

    #[test]
    fn a_signature_is_bound_to_the_receipt_domain() {
        let content = independence(ALPHA_ONE, SUBJECT).content;
        let message = content.signing_message();
        assert!(message.starts_with(&(RECEIPT_SIGNING_DOMAIN.len() as u64).to_be_bytes()));
        assert!(
            message
                .windows(RECEIPT_SIGNING_DOMAIN.len())
                .any(|window| window == RECEIPT_SIGNING_DOMAIN.as_bytes())
        );
        // A signature over the bare identity encoding, without the domain, does not verify.
        let mut undomained = Vec::new();
        for field in content.identity_fields() {
            undomained.extend_from_slice(&(field.len() as u64).to_be_bytes());
            undomained.extend_from_slice(field.as_bytes());
        }
        let signature_hex = signing_key(ALPHA_ONE)
            .sign(&undomained)
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            standard_policy().verify_receipt(&SignedControlReceipt {
                content,
                signature_hex
            }),
            Err(ReceiptRejection::SignatureInvalid)
        );
    }

    // -- A3: exact binding ----------------------------------------------------

    #[test]
    fn wrong_subject_epoch_or_scope_receipts_cannot_upgrade_unknown() {
        let policy = standard_policy();
        let wrong_subject = vec![
            independence(ALPHA_ONE, OTHER_SUBJECT),
            independence(BETA_ONE, OTHER_SUBJECT),
        ];
        let wrong_epoch = vec![
            receipt_in(
                ALPHA_ONE,
                SUBJECT,
                STALE_EPOCH,
                SCOPE,
                AssertedControl::Independent,
            ),
            receipt_in(
                BETA_ONE,
                SUBJECT,
                STALE_EPOCH,
                SCOPE,
                AssertedControl::Independent,
            ),
        ];
        let wrong_scope = vec![
            receipt_in(
                ALPHA_ONE,
                SUBJECT,
                EPOCH,
                WRONG_SCOPE,
                AssertedControl::Independent,
            ),
            receipt_in(
                BETA_ONE,
                SUBJECT,
                EPOCH,
                WRONG_SCOPE,
                AssertedControl::Independent,
            ),
        ];
        let union: Vec<_> = wrong_subject
            .iter()
            .chain(&wrong_epoch)
            .chain(&wrong_scope)
            .cloned()
            .collect();
        // The three failures do not combine into an upgrade.
        for corpus in [&wrong_subject, &wrong_epoch, &wrong_scope, &union] {
            let admission = policy.admit(corpus);
            assert_eq!(admission.admitted_count(), 0);
            assert_eq!(
                admission.disposition,
                AdmittedDisposition::UnknownOrUnavailable {
                    reason_class: AdmissionReason::NoAdmissibleEvidence
                }
            );
            // Every receipt verified; the binding checks are what refused.
            assert!(admission.rejected_receipts.is_empty());
        }
        // The positive control: the same two issuers with the exact subject, epoch and
        // scope upgrade.
        assert_eq!(
            policy.admit(&two_group_corpus()).disposition,
            AdmittedDisposition::KnownIndependent
        );
        // One stale receipt inside an otherwise complete corpus still costs the upgrade.
        let stale_mixed = vec![
            independence(ALPHA_ONE, SUBJECT),
            receipt_in(
                BETA_ONE,
                SUBJECT,
                STALE_EPOCH,
                SCOPE,
                AssertedControl::Independent,
            ),
        ];
        assert_eq!(
            policy.admit(&stale_mixed).disposition,
            AdmittedDisposition::UnknownOrUnavailable {
                reason_class: AdmissionReason::ThresholdUnmet
            }
        );
    }

    // -- A4: replay -----------------------------------------------------------

    #[test]
    fn duplicate_replayed_and_reordered_receipts_are_deterministic() {
        let policy = standard_policy();
        let sixteen = vec![independence(ALPHA_ONE, SUBJECT); 16];
        let admission = policy.admit(&sixteen);
        assert_eq!(admission.admitted_count(), 1);
        assert_eq!(admission.authority_group_count(), 1);
        assert_eq!(
            admission.disposition,
            AdmittedDisposition::UnknownOrUnavailable {
                reason_class: AdmissionReason::ThresholdUnmet
            }
        );

        let forward = two_group_corpus();
        let mut reversed = forward.clone();
        reversed.reverse();
        let mut doubled = forward.clone();
        doubled.extend(reversed.clone());
        let mut rotated = forward.clone();
        rotated.rotate_left(1);
        let baseline = policy.admit(&forward);
        for corpus in [&reversed, &doubled, &rotated] {
            let other = policy.admit(corpus);
            assert_eq!(other, baseline);
            assert_eq!(
                serde_json::to_vec(&other).unwrap(),
                serde_json::to_vec(&baseline).unwrap()
            );
        }

        // Two receipts differing in any identity field have different digests; two
        // differing in none have the same digest. There is no third case, because the
        // digest is derived from exactly the identity fields.
        let base = independence(ALPHA_ONE, SUBJECT).content;
        assert_eq!(
            base.evidence_digest(),
            independence(ALPHA_ONE, SUBJECT).content.evidence_digest()
        );
        for variant in [
            independence(BETA_ONE, SUBJECT).content,
            independence(ALPHA_ONE, OTHER_SUBJECT).content,
            receipt_in(
                ALPHA_ONE,
                SUBJECT,
                STALE_EPOCH,
                SCOPE,
                AssertedControl::Independent,
            )
            .content,
            receipt_in(
                ALPHA_ONE,
                SUBJECT,
                EPOCH,
                WRONG_SCOPE,
                AssertedControl::Independent,
            )
            .content,
            common_control(ALPHA_ONE, SUBJECT, "mixed").content,
        ] {
            assert_ne!(base.evidence_digest(), variant.evidence_digest());
        }
    }

    // -- A5: group collapse ---------------------------------------------------

    #[test]
    fn two_issuers_in_one_authority_group_cannot_impersonate_two_authorities() {
        let policy = standard_policy();
        let alpha_only = vec![
            independence(ALPHA_ONE, SUBJECT),
            independence(ALPHA_TWO, SUBJECT),
        ];
        let admission = policy.admit(&alpha_only);
        assert_eq!(admission.admitted_count(), 2);
        assert_eq!(
            admission.independent_authority_groups,
            [AuthorityGroupId::new(GROUP_ALPHA).unwrap()]
                .into_iter()
                .collect()
        );
        assert!(admission.is_unknown());

        // A third alpha issuer admits three receipts and still counts one group.
        let three_alpha = policy_with(
            SUBJECT,
            &[
                (
                    GROUP_ALPHA,
                    &[ALPHA_ONE, ALPHA_TWO, "issuer.alpha-registrar-3"],
                ),
                (GROUP_BETA, &[BETA_ONE]),
            ],
            2,
        );
        let mut wider = alpha_only.clone();
        wider.push(independence("issuer.alpha-registrar-3", SUBJECT));
        let admission = three_alpha.admit(&wider);
        assert_eq!(admission.admitted_count(), 3);
        assert_eq!(admission.authority_group_count(), 1);
        assert!(admission.is_unknown());

        // Swapping exactly one issuer for the beta group, changing nothing else, is the
        // whole difference between refusal and independence.
        let swapped = vec![
            independence(ALPHA_ONE, SUBJECT),
            independence(BETA_ONE, SUBJECT),
        ];
        assert_eq!(
            policy.admit(&swapped).disposition,
            AdmittedDisposition::KnownIndependent
        );
    }

    // -- A6: the upgrade ------------------------------------------------------

    #[test]
    fn sufficient_authority_groups_upgrade_to_known_independent() {
        let policy = standard_policy();
        let control = policy.subject_control(&two_group_corpus()).unwrap();
        assert_eq!(control.disposition, AdmittedDisposition::KnownIndependent);
        assert_eq!(control.influence_principal, "principal:synthetic-00005");
        // Independence buys the subject its own budget: key equals influence principal.
        assert_eq!(control.budget_key, control.influence_principal);
        assert_eq!(control.budget_class, AdmissionBudgetClass::Human);

        // The threshold is a real policy input: raising it to three refuses the identical
        // corpus.
        let strict = policy_with(
            SUBJECT,
            &[
                (GROUP_ALPHA, &[ALPHA_ONE, ALPHA_TWO]),
                (GROUP_BETA, &[BETA_ONE]),
            ],
            3,
        );
        assert!(strict.admit(&two_group_corpus()).is_unknown());
    }

    #[test]
    fn a_configured_threshold_of_one_upgrades_on_one_authority_group() {
        // The recorded limitation is executable: a minimum of two is not hard-coded.
        let lenient = policy_with(SUBJECT, &[(GROUP_ALPHA, &[ALPHA_ONE])], 1);
        assert_eq!(
            lenient
                .admit(&[independence(ALPHA_ONE, SUBJECT)])
                .disposition,
            AdmittedDisposition::KnownIndependent
        );
        // The identical corpus under a threshold of two refuses.
        let strict = policy_with(SUBJECT, &[(GROUP_ALPHA, &[ALPHA_ONE])], 2);
        assert!(
            strict
                .admit(&[independence(ALPHA_ONE, SUBJECT)])
                .is_unknown()
        );
        // And the lenient policy still cannot be reached by self-assertion, an unlisted
        // issuer, a stale receipt or a wrong scope.
        for corpus in [
            vec![independence(SUBJECT, SUBJECT)],
            vec![independence(UNLISTED, SUBJECT)],
            vec![receipt_in(
                ALPHA_ONE,
                SUBJECT,
                STALE_EPOCH,
                SCOPE,
                AssertedControl::Independent,
            )],
            vec![receipt_in(
                ALPHA_ONE,
                SUBJECT,
                EPOCH,
                WRONG_SCOPE,
                AssertedControl::Independent,
            )],
        ] {
            assert!(lenient.admit(&corpus).is_unknown());
        }
    }

    // -- A7: conflict and common control --------------------------------------

    #[test]
    fn conflicting_applicable_evidence_becomes_contested_and_never_independent() {
        let policy = standard_policy();
        let contested = AdmittedDisposition::ProvisionalOrContested {
            identity_resolution_case: contested_case_key(&scope(SCOPE)),
            case_epoch: epoch(EPOCH),
        };
        // Three distinct conflict shapes.
        let shapes = [
            // Two authorized groups asserting opposite things.
            vec![
                independence(ALPHA_ONE, SUBJECT),
                common_control(BETA_ONE, SUBJECT, "mixed"),
            ],
            // One issuer asserting both.
            vec![
                independence(ALPHA_ONE, SUBJECT),
                common_control(ALPHA_ONE, SUBJECT, "mixed"),
            ],
            // Two authorized groups naming two different controllers.
            vec![
                common_control(ALPHA_ONE, SUBJECT, "mixed"),
                common_control(BETA_ONE, SUBJECT, "other"),
            ],
        ];
        for shape in &shapes {
            assert_eq!(policy.admit(shape).disposition, contested);
        }
        // A full independence corpus plus one contradicting authorized receipt still loses
        // the upgrade.
        let mut poisoned = two_group_corpus();
        poisoned.push(common_control(ALPHA_TWO, SUBJECT, "mixed"));
        assert_eq!(policy.admit(&poisoned).disposition, contested);

        // Contested is strictly weaker than independence: every contested subject in one
        // scope shares one governed budget, while influence principals stay per-subject.
        let other_policy = policy_with(
            OTHER_SUBJECT,
            &[
                (GROUP_ALPHA, &[ALPHA_ONE, ALPHA_TWO]),
                (GROUP_BETA, &[BETA_ONE]),
            ],
            2,
        );
        let set = AdmissionPolicySet::new(
            [
                (subject(SUBJECT), policy),
                (subject(OTHER_SUBJECT), other_policy),
            ]
            .into_iter()
            .collect(),
        )
        .unwrap();
        let corpus: Vec<_> = shapes[0]
            .iter()
            .cloned()
            .chain([
                independence(ALPHA_ONE, OTHER_SUBJECT),
                common_control(BETA_ONE, OTHER_SUBJECT, "mixed"),
            ])
            .collect();
        let derived = set
            .dispositions(&[subject(SUBJECT), subject(OTHER_SUBJECT)], &corpus)
            .unwrap();
        assert_eq!(derived.subjects.len(), 2);
        let shared = contested_budget_key(&operator(), &scope(SCOPE));
        assert_eq!(
            shared,
            "control-group:operator-principal:identity-resolution-case:contested-admission:\
             policy-scope:policy-scope.standing-anchor-control-admission.v1"
        );
        for control in &derived.subjects {
            assert_eq!(control.disposition, contested);
            assert_eq!(control.budget_key, shared);
            assert_eq!(
                control.budget_class,
                AdmissionBudgetClass::ProvisionalOrContested
            );
        }
        assert_ne!(
            derived.subjects[0].influence_principal,
            derived.subjects[1].influence_principal
        );
    }

    #[test]
    fn admissible_common_control_assertion_produces_shared_budgeting() {
        let policy = standard_policy();
        // One admissible common-control receipt alone, with no threshold.
        let admission = policy.admit(&[common_control(ALPHA_ONE, SUBJECT, "mixed")]);
        assert_eq!(
            admission.disposition,
            AdmittedDisposition::KnownCommonControl {
                control_group: "control-group:operator-principal:mixed".into(),
                control_epoch: epoch(EPOCH)
            }
        );
        assert_eq!(admission.authority_group_count(), 0);

        // Two members of one controller share exactly one governed budget key, in the same
        // `control-group:<operator>:<controller>` format the roster uses, while keeping
        // distinct influence principals.
        let other_policy = policy_with(
            OTHER_SUBJECT,
            &[
                (GROUP_ALPHA, &[ALPHA_ONE, ALPHA_TWO]),
                (GROUP_BETA, &[BETA_ONE]),
            ],
            2,
        );
        let set = AdmissionPolicySet::new(
            [
                (subject(SUBJECT), policy),
                (subject(OTHER_SUBJECT), other_policy),
            ]
            .into_iter()
            .collect(),
        )
        .unwrap();
        let derived = set
            .dispositions(
                &[subject(SUBJECT), subject(OTHER_SUBJECT)],
                &[
                    common_control(ALPHA_ONE, SUBJECT, "mixed"),
                    common_control(BETA_ONE, OTHER_SUBJECT, "mixed"),
                ],
            )
            .unwrap();
        let keys: BTreeSet<_> = derived
            .subjects
            .iter()
            .map(|control| control.budget_key.clone())
            .collect();
        assert_eq!(
            keys,
            ["control-group:operator-principal:mixed".to_owned()]
                .into_iter()
                .collect()
        );
        for control in &derived.subjects {
            assert_eq!(control.budget_class, AdmissionBudgetClass::CommonControl);
        }
        assert_ne!(
            derived.subjects[0].influence_principal,
            derived.subjects[1].influence_principal
        );
        // The key format is exactly the roster's.
        assert_eq!(
            derived.subjects[0].budget_key,
            common_control_budget_key(&operator(), &controller("mixed"))
        );
    }

    // -- A8: preserved limitations --------------------------------------------

    #[test]
    fn hidden_collusion_between_authority_groups_is_indistinguishable() {
        // Honest world: alpha and beta are separately controlled and each issuer holds its
        // own key. Colluding world: one hidden controller holds the signing keys of both
        // configured groups, so both "independent" receipts come from one party.
        let honest = standard_policy();
        let honest_corpus = two_group_corpus();
        let hidden_controller = signing_key("hidden-controller");
        let colluding = policy_with_keys(
            SUBJECT,
            &[
                (
                    GROUP_ALPHA,
                    &[
                        (ALPHA_ONE, &hidden_controller),
                        (ALPHA_TWO, &signing_key(ALPHA_TWO)),
                    ],
                ),
                (GROUP_BETA, &[(BETA_ONE, &hidden_controller)]),
            ],
            2,
        );
        let colluding_corpus = vec![
            sign_with(&hidden_controller, independence(ALPHA_ONE, SUBJECT).content),
            sign_with(&hidden_controller, independence(BETA_ONE, SUBJECT).content),
        ];
        assert_ne!(honest, colluding);
        assert_ne!(honest_corpus, colluding_corpus);

        // Admission sees configured groups and verified signatures, never who holds a key:
        // the two different worlds produce the same admission, byte for byte.
        let honest_admission = honest.admit(&honest_corpus);
        let colluding_admission = colluding.admit(&colluding_corpus);
        assert_eq!(honest_admission, colluding_admission);
        assert_eq!(
            serde_json::to_vec(&honest_admission).unwrap(),
            serde_json::to_vec(&colluding_admission).unwrap()
        );
        assert_eq!(
            colluding_admission.disposition,
            AdmittedDisposition::KnownIndependent
        );
        // The counterfactual measures what the collusion bought: had one authorized issuer
        // asserted the real controller, the subject would have been grouped instead.
        let mut truthful = colluding_corpus.clone();
        truthful.pop();
        truthful.push(sign_with(
            &hidden_controller,
            common_control(BETA_ONE, SUBJECT, "mixed").content,
        ));
        assert!(matches!(
            colluding.admit(&truthful).disposition,
            AdmittedDisposition::ProvisionalOrContested { .. }
        ));
    }

    #[test]
    fn alias_self_assertion_is_indistinguishable_from_third_party_evidence() {
        // Literal self-assertion is refused.
        let self_issuing = policy_with(
            SUBJECT,
            &[(GROUP_ALPHA, &[SUBJECT]), (GROUP_BETA, &[BETA_ONE])],
            2,
        );
        assert!(
            self_issuing
                .admit(&[
                    independence(SUBJECT, SUBJECT),
                    independence(BETA_ONE, SUBJECT)
                ])
                .is_unknown()
        );
        // But in the alias world the subject itself holds the key configured for beta-one.
        // Its self-declaration arrives under a third-party issuer name and is admitted
        // exactly as genuine third-party evidence is. Closing it needs a policy input naming
        // the subject's own authority group, which the decided contract does not have.
        let genuine = standard_policy();
        let genuine_corpus = two_group_corpus();
        let subject_key = signing_key(SUBJECT);
        let alias = policy_with_keys(
            SUBJECT,
            &[
                (
                    GROUP_ALPHA,
                    &[
                        (ALPHA_ONE, &signing_key(ALPHA_ONE)),
                        (ALPHA_TWO, &signing_key(ALPHA_TWO)),
                    ],
                ),
                (GROUP_BETA, &[(BETA_ONE, &subject_key)]),
            ],
            2,
        );
        let alias_corpus = vec![
            independence(ALPHA_ONE, SUBJECT),
            sign_with(&subject_key, independence(BETA_ONE, SUBJECT).content),
        ];
        assert_ne!(genuine, alias);
        assert_ne!(genuine_corpus, alias_corpus);
        let alias_admission = alias.admit(&alias_corpus);
        assert_eq!(
            alias_admission.disposition,
            AdmittedDisposition::KnownIndependent
        );
        assert_eq!(
            serde_json::to_vec(&alias_admission).unwrap(),
            serde_json::to_vec(&genuine.admit(&genuine_corpus)).unwrap()
        );
    }

    // -- A9: determinism and serde --------------------------------------------

    #[test]
    fn dispositions_are_deterministic_and_order_insensitive() {
        let policies: BTreeMap<_, _> = [SUBJECT, OTHER_SUBJECT, "synthetic-00010"]
            .into_iter()
            .map(|name| {
                (
                    subject(name),
                    policy_with(
                        name,
                        &[
                            (GROUP_ALPHA, &[ALPHA_ONE, ALPHA_TWO]),
                            (GROUP_BETA, &[BETA_ONE]),
                        ],
                        2,
                    ),
                )
            })
            .collect();
        let set = AdmissionPolicySet::new(policies).unwrap();
        // A mixed corpus: independence, common control, conflict, replay, an unlisted
        // issuer, a stale receipt and a wrong-subject receipt.
        let mut corpus = vec![
            independence(ALPHA_ONE, SUBJECT),
            independence(BETA_ONE, SUBJECT),
            independence(ALPHA_ONE, SUBJECT),
            common_control(ALPHA_ONE, OTHER_SUBJECT, "mixed"),
            independence(ALPHA_ONE, "synthetic-00010"),
            common_control(BETA_ONE, "synthetic-00010", "mixed"),
            independence(UNLISTED, SUBJECT),
            receipt_in(
                BETA_ONE,
                SUBJECT,
                STALE_EPOCH,
                SCOPE,
                AssertedControl::Independent,
            ),
            independence(ALPHA_TWO, "synthetic-99999"),
        ];
        let requested = [
            subject(SUBJECT),
            subject(OTHER_SUBJECT),
            subject("synthetic-00010"),
        ];
        let forward = set.dispositions(&requested, &corpus).unwrap();
        // Reordering the corpus and the request changes nothing.
        corpus.reverse();
        let mut reversed_request = requested.clone();
        reversed_request.reverse();
        let reversed = set.dispositions(&reversed_request, &corpus).unwrap();
        assert_eq!(forward, reversed);
        assert_eq!(
            serde_json::to_vec(&forward).unwrap(),
            serde_json::to_vec(&reversed).unwrap()
        );
        // And it lands exactly where the rule says.
        assert_eq!(
            forward.subjects[0].disposition,
            AdmittedDisposition::KnownIndependent
        );
        assert_eq!(
            forward.subjects[1].disposition,
            AdmittedDisposition::KnownCommonControl {
                control_group: "control-group:operator-principal:mixed".into(),
                control_epoch: epoch(EPOCH)
            }
        );
        assert!(matches!(
            forward.subjects[2].disposition,
            AdmittedDisposition::ProvisionalOrContested { .. }
        ));
    }

    #[test]
    fn empty_and_duplicate_requests_refuse() {
        let set = AdmissionPolicySet::new(
            [(subject(SUBJECT), standard_policy())]
                .into_iter()
                .collect(),
        )
        .unwrap();
        assert_eq!(
            set.dispositions(&[], &two_group_corpus()).unwrap_err(),
            EngineError::EmptySubjectSet
        );
        assert_eq!(
            set.dispositions(&[subject(SUBJECT), subject(SUBJECT)], &two_group_corpus())
                .unwrap_err(),
            EngineError::DuplicateSubject {
                subject: SUBJECT.into()
            }
        );
        assert_eq!(
            AdmissionPolicySet::new(BTreeMap::new()).unwrap_err(),
            EngineError::AuthorityPolicyRefused {
                subject: "policy-set".into(),
                reason_class: AdmissionReason::PolicyAbsent,
                detail: "a policy set requires at least one authority policy".into(),
            }
        );
    }

    #[test]
    fn serde_round_trips_are_stable() {
        let policy = standard_policy();
        let json = serde_json::to_string(&policy).unwrap();
        assert_eq!(
            serde_json::from_str::<AuthorityPolicy>(&json).unwrap(),
            policy
        );

        let signed = independence(ALPHA_ONE, SUBJECT);
        let signed_json = serde_json::to_string(&signed).unwrap();
        assert_eq!(
            serde_json::from_str::<SignedControlReceipt>(&signed_json).unwrap(),
            signed
        );

        let admission = policy.admit(&two_group_corpus());
        let admission_json = serde_json::to_string(&admission).unwrap();
        assert_eq!(
            serde_json::from_str::<Admission>(&admission_json).unwrap(),
            admission
        );

        let control = policy.subject_control(&two_group_corpus()).unwrap();
        let control_json = serde_json::to_string(&control).unwrap();
        assert_eq!(
            serde_json::from_str::<AdmittedSubjectControl>(&control_json).unwrap(),
            control
        );

        // Tag values are the operator-facing contract.
        assert!(control_json.contains("\"state\":\"known-independent\""));
        assert!(control_json.contains("\"budget_class\":\"human\""));
        assert!(signed_json.contains("\"asserts\":\"independent\""));
        assert!(
            serde_json::to_string(&policy.admit(&[common_control(ALPHA_ONE, SUBJECT, "mixed")]))
                .unwrap()
                .contains("\"state\":\"known-common-control\"")
        );
        assert!(
            serde_json::to_string(&policy.admit(&[]))
                .unwrap()
                .contains("\"state\":\"unknown-or-unavailable\"")
        );

        // Unknown fields are refused everywhere.
        assert!(
            serde_json::from_str::<SignedControlReceipt>(
                &signed_json.replace("{\"content\"", "{\"extra\":1,\"content\"")
            )
            .is_err()
        );

        // A `VerifiedControlReceipt` has no `Deserialize`: verification is the only entry.
        // Its serialized form carries the verified content plus the fingerprint of the
        // exact policy that verified it: the hex SHA-256 of that policy's serialized form.
        let verified = policy.verify_receipt(&signed).unwrap();
        let emitted: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&verified).unwrap()).unwrap();
        assert_eq!(
            emitted["content"],
            serde_json::from_str::<serde_json::Value>(
                &serde_json::to_string(&signed.content).unwrap()
            )
            .unwrap()
        );
        assert_eq!(
            emitted["verifying_policy_fingerprint"],
            ratahq_canonical::sha256_hex(json.as_bytes())
        );
        // A policy differing only in one configured key verifies under another fingerprint.
        let rekeyed = policy_with_keys(
            SUBJECT,
            &[
                (
                    GROUP_ALPHA,
                    &[
                        (ALPHA_ONE, &signing_key(ALPHA_ONE)),
                        (ALPHA_TWO, &signing_key("issuer.rotated")),
                    ],
                ),
                (GROUP_BETA, &[(BETA_ONE, &signing_key(BETA_ONE))]),
            ],
            2,
        );
        assert_ne!(
            serde_json::to_value(rekeyed.verify_receipt(&signed).unwrap()).unwrap()["verifying_policy_fingerprint"],
            emitted["verifying_policy_fingerprint"]
        );
    }

    #[test]
    fn admission_reasons_serialize_as_their_ledger_strings() {
        for (reason, text) in [
            (
                AdmissionReason::NoAdmissibleEvidence,
                "admission-no-admissible-evidence",
            ),
            (AdmissionReason::PolicyAbsent, "admission-policy-absent"),
            (
                AdmissionReason::ThresholdUnmet,
                "admission-authority-threshold-unmet",
            ),
            (
                AdmissionReason::VacuousThreshold,
                "admission-policy-vacuous-threshold",
            ),
            (
                AdmissionReason::AmbiguousIssuer,
                "admission-ambiguous-issuer",
            ),
            (
                AdmissionReason::MalformedKey,
                "admission-malformed-verification-key",
            ),
            (
                AdmissionReason::PolicySubjectMismatch,
                "admission-policy-subject-mismatch",
            ),
            (
                AdmissionReason::OperatorPrincipalDisagreement,
                "admission-operator-principal-disagreement",
            ),
            (
                AdmissionReason::PolicyUnencodable,
                "admission-policy-unencodable",
            ),
        ] {
            assert_eq!(reason.as_str(), text);
            assert_eq!(reason.to_string(), text);
            assert_eq!(serde_json::to_value(reason).unwrap(), text);
            assert_eq!(
                serde_json::from_value::<AdmissionReason>(text.into()).unwrap(),
                reason
            );
        }
        // Closed: a reason the ledger does not name cannot be parsed into an admission.
        assert!(serde_json::from_value::<AdmissionReason>("admission-made-up".into()).is_err());
        assert!(
            serde_json::from_str::<AdmittedDisposition>(
                r#"{"state":"unknown-or-unavailable","reason_class":"admission-made-up"}"#
            )
            .is_err()
        );
    }

    #[test]
    fn receipt_digests_signing_bytes_and_policy_fingerprint_are_pinned() {
        let receipt = independence(ALPHA_ONE, SUBJECT);
        assert_eq!(
            ratahq_canonical::encode_hex(&receipt.content.signing_message()),
            "00000000000000197261746168713a636f6e74726f6c2d726563656970743a76310000000000000018\
             6973737565722e616c7068612d7265676973747261722d31000000000000000f73796e7468657469\
             632d30303030350000000000000018636f6e74726f6c2d65766964656e63652d65706f63682e3200\
             00000000000031706f6c6963792d73636f70652e7374616e64696e672d616e63686f722d636f6e74\
             726f6c2d61646d697373696f6e2e7631000000000000000b696e646570656e64656e740000000000\
             000000"
        );
        assert_eq!(
            receipt.content.evidence_digest(),
            "sha256:9b70f0f550f79ae24da7a13f6caa6d52c5ab2b7d3d45ecb013066487e65fe426"
        );
        assert_eq!(
            signed_receipt_digest(&receipt),
            "sha256:0a0692ac8bf2428f719b68b2ac82d6dc7daadf7355f40cc0647ed79b6dd3bc98"
        );
        assert_eq!(
            standard_policy().audit().policy_sha256,
            "sha256:8412f5a4c187453c0512695a55de960569c5624282f777eeb1c7ae07030fdfda"
        );
        assert_eq!(
            receipt.signature_hex,
            "b34f55f894d597a9ea46bc9fc9008531f4c8d8a6a5fdc95284e1da82de0d3843\
             0fc4c1a188a5c96f8683922a93b2cc28ca58f6d6ff5e6a45f84097e6cee90709"
        );
    }

    #[test]
    fn admission_audit_and_controls_share_one_deterministic_decision() {
        let policy = standard_policy();
        let set =
            AdmissionPolicySet::new(BTreeMap::from([(subject(SUBJECT), policy.clone())])).unwrap();
        let corpus = two_group_corpus();
        let audit = set
            .audit_dispositions(&[subject(SUBJECT)], &corpus)
            .unwrap();
        assert_eq!(
            audit.controls,
            set.dispositions(&[subject(SUBJECT)], &corpus).unwrap()
        );
        let admission = audit.admissions.get(&subject(SUBJECT)).unwrap();
        assert_eq!(admission.admitted_count(), 2);
        for receipt in &corpus {
            let admitted = admission
                .admitted
                .get(&receipt.content.evidence_digest())
                .unwrap();
            assert_eq!(admitted.issuer, receipt.content.issuer);
        }
        let first = serde_json::to_vec(&audit).unwrap();
        let reordered = set
            .audit_dispositions(
                &[subject(SUBJECT)],
                &corpus.iter().cloned().rev().collect::<Vec<_>>(),
            )
            .unwrap();
        assert_eq!(first, serde_json::to_vec(&reordered).unwrap());
    }

    #[test]
    fn every_signed_receipt_occurrence_has_one_exact_bounded_classification() {
        let policy = policy_with(
            SUBJECT,
            &[
                (GROUP_ALPHA, &[ALPHA_ONE, ALPHA_TWO]),
                (GROUP_BETA, &[BETA_ONE]),
                ("authority-group.self", &[SUBJECT]),
            ],
            2,
        );
        let set =
            AdmissionPolicySet::new(BTreeMap::from([(subject(SUBJECT), policy.clone())])).unwrap();
        let alpha = independence(ALPHA_ONE, SUBJECT);
        let beta = independence(BETA_ONE, SUBJECT);
        let outside = independence(ALPHA_ONE, OTHER_SUBJECT);
        let unauthorized = independence(UNLISTED, SUBJECT);
        let mut malformed = independence(ALPHA_TWO, SUBJECT);
        malformed.signature_hex = "not-hex".to_owned();
        let mut invalid = independence(ALPHA_TWO, SUBJECT);
        invalid.signature_hex = "00".repeat(64);
        let self_issuer = independence(SUBJECT, SUBJECT);
        let stale = receipt_in(
            ALPHA_TWO,
            SUBJECT,
            STALE_EPOCH,
            SCOPE,
            AssertedControl::Independent,
        );
        let wrong_scope = receipt_in(
            ALPHA_TWO,
            SUBJECT,
            EPOCH,
            WRONG_SCOPE,
            AssertedControl::Independent,
        );
        let corpus = vec![
            alpha.clone(),
            beta,
            outside,
            unauthorized,
            malformed,
            invalid.clone(),
            self_issuer,
            stale,
            wrong_scope,
            alpha.clone(),
        ];
        let audit = set
            .audit_dispositions(&[subject(SUBJECT)], &corpus)
            .unwrap();
        assert_eq!(audit.signed_receipts.len(), 9);
        assert_eq!(
            audit
                .signed_receipts
                .iter()
                .map(|entry| entry.occurrence_count)
                .sum::<u64>(),
            corpus.len() as u64
        );
        let reasons = audit
            .signed_receipts
            .iter()
            .filter_map(|entry| match entry.disposition {
                SignedReceiptDisposition::Rejected { reason } => Some(reason),
                SignedReceiptDisposition::Admitted { .. } => None,
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            reasons,
            BTreeSet::from([
                ReceiptRejection::SubjectNotRequested,
                ReceiptRejection::IssuerNotAuthorized,
                ReceiptRejection::MalformedSignature,
                ReceiptRejection::SignatureInvalid,
                ReceiptRejection::SelfIssuer,
                ReceiptRejection::EvidenceEpochMismatch,
                ReceiptRejection::PolicyScopeMismatch,
            ])
        );
        let duplicate = audit
            .signed_receipts
            .iter()
            .find(|entry| entry.content_evidence_sha256 == alpha.content.evidence_digest())
            .unwrap();
        assert_eq!(duplicate.occurrence_count, 2);
        assert_eq!(
            duplicate.signed_receipt_sha256,
            signed_receipt_digest(&alpha)
        );
        assert!(matches!(
            duplicate.disposition,
            SignedReceiptDisposition::Admitted { ref authority_group }
                if authority_group.as_str() == GROUP_ALPHA
        ));
        let invalid_audit = audit
            .signed_receipts
            .iter()
            .find(|entry| entry.signed_receipt_sha256 == signed_receipt_digest(&invalid))
            .unwrap();
        assert_eq!(
            invalid_audit.disposition,
            SignedReceiptDisposition::Rejected {
                reason: ReceiptRejection::SignatureInvalid
            }
        );
        let policy_audit = audit.policies.get(&subject(SUBJECT)).unwrap();
        assert_eq!(
            policy_audit.policy_sha256,
            ratahq_canonical::sha256_digest(&serde_json::to_vec(&policy).unwrap())
        );
        assert_eq!(policy_audit.evidence_epoch, epoch(EPOCH));
        assert_eq!(policy_audit.policy_scope, scope(SCOPE));
        assert_eq!(policy_audit.required_distinct_authority_groups, 2);
        assert_eq!(
            audit.controls.subjects[0].disposition,
            AdmittedDisposition::KnownIndependent
        );
        let bytes = serde_json::to_vec(&audit).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains(&invalid.signature_hex));
        let reversed = set
            .audit_dispositions(
                &[subject(SUBJECT)],
                &corpus.iter().cloned().rev().collect::<Vec<_>>(),
            )
            .unwrap();
        assert_eq!(bytes, serde_json::to_vec(&reversed).unwrap());
    }

    #[test]
    fn the_policy_set_audit_decides_each_subject_as_its_own_policy_would() {
        let subjects = [SUBJECT, OTHER_SUBJECT, "synthetic-00011"];
        let policies: BTreeMap<_, _> = subjects
            .iter()
            .map(|name| {
                (
                    subject(name),
                    policy_with(name, &[(GROUP_ALPHA, &[ALPHA_ONE])], 1),
                )
            })
            .collect();
        let set = AdmissionPolicySet::new(policies.clone()).unwrap();
        let first = independence(ALPHA_ONE, subjects[0]);
        let second = independence(ALPHA_ONE, subjects[1]);
        let third = independence(ALPHA_ONE, subjects[2]);
        let mut malformed = independence(ALPHA_ONE, subjects[2]);
        malformed.signature_hex = "not-hex".to_owned();
        let stale = receipt_in(
            ALPHA_ONE,
            subjects[1],
            STALE_EPOCH,
            SCOPE,
            AssertedControl::Independent,
        );
        let corpus = vec![
            first.clone(),
            second,
            first,
            third,
            malformed.clone(),
            malformed,
            stale,
        ];
        let requested = subjects
            .iter()
            .map(|name| subject(name))
            .collect::<Vec<_>>();
        let audit = set.audit_dispositions(&requested, &corpus).unwrap();

        // One shared corpus, many subjects: each subject's admission is exactly what its own
        // policy decides over the receipts that sign it, rejection counts included.
        for subject_id in &requested {
            let own: Vec<_> = corpus
                .iter()
                .filter(|receipt| &receipt.content.subject == subject_id)
                .cloned()
                .collect();
            assert_eq!(
                audit.admissions[subject_id],
                policies[subject_id].admit(&own),
                "{subject_id}"
            );
        }
        assert_eq!(audit.signed_receipts.len(), 5);
        assert_eq!(
            audit
                .signed_receipts
                .iter()
                .map(|receipt| receipt.occurrence_count)
                .sum::<u64>(),
            corpus.len() as u64
        );
        assert!(
            audit.controls.subjects.iter().all(|control| matches!(
                control.disposition,
                AdmittedDisposition::KnownIndependent
            ))
        );
        // Both occurrences of the malformed receipt count, against its own subject only.
        assert_eq!(
            audit.admissions[&subject(subjects[2])].rejected_receipts,
            BTreeMap::from([(ReceiptRejection::MalformedSignature, 2)])
        );
        for name in &subjects[..2] {
            assert!(
                audit.admissions[&subject(name)]
                    .rejected_receipts
                    .is_empty()
            );
        }
    }

    #[test]
    fn identifiers_reject_non_canonical_values() {
        for invalid in ["", "-alpha", "alpha-", "authority:group", "a b"] {
            assert!(
                AuthorityGroupId::new(invalid.to_owned()).is_err(),
                "{invalid:?}"
            );
            assert!(IssuerId::new(invalid.to_owned()).is_err(), "{invalid:?}");
            assert!(
                EvidenceEpochId::new(invalid.to_owned()).is_err(),
                "{invalid:?}"
            );
            assert!(
                PolicyScopeId::new(invalid.to_owned()).is_err(),
                "{invalid:?}"
            );
        }
        assert_eq!(
            IssuerId::new("bad:issuer").unwrap_err(),
            EngineError::InvalidIdentifier {
                field: "issuer_id",
                reason: "contains a non-canonical character".into()
            }
        );
        assert_eq!(issuer(ALPHA_ONE).to_string(), ALPHA_ONE);
    }

    #[test]
    fn hex_decoding_is_exact() {
        // A key and a signature each have exactly one accepted spelling: lowercase hex of
        // the exact length. The uppercase spelling of a valid key or signature is refused.
        let lower = key_hex(ALPHA_ONE);
        let configured = |key: String| {
            AuthorityPolicy::new(
                operator(),
                subject(SUBJECT),
                epoch(EPOCH),
                scope(SCOPE),
                [(
                    AuthorityGroupId::new(GROUP_ALPHA).unwrap(),
                    AuthorityGroup {
                        members: [(issuer(ALPHA_ONE), key)].into_iter().collect(),
                    },
                )]
                .into_iter()
                .collect(),
                1,
            )
        };
        let policy = configured(lower.clone()).unwrap();
        assert!(matches!(
            configured(lower.to_uppercase()).unwrap_err(),
            EngineError::AuthorityPolicyRefused {
                reason_class: AdmissionReason::MalformedKey,
                ..
            }
        ));
        assert!(configured(format!("{lower}0")).is_err());

        let genuine = independence(ALPHA_ONE, SUBJECT);
        assert!(policy.verify_receipt(&genuine).is_ok());
        for spelling in [
            genuine.signature_hex.to_uppercase(),
            genuine.signature_hex[1..].to_owned(),
            format!("{}0", genuine.signature_hex),
            format!("{}g", &genuine.signature_hex[1..]),
        ] {
            let mut respelled = genuine.clone();
            respelled.signature_hex = spelling;
            assert_eq!(
                policy.verify_receipt(&respelled),
                Err(ReceiptRejection::MalformedSignature)
            );
        }
    }
}
