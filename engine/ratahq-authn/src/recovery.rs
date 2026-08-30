//! Recovery: explicit states that establish only bounded control facts.
//!
//! Recovery is a distinct high-risk state machine, not a weaker alternate login with
//! superpowers. The states are explicit and the transitions are the only way to move
//! between them:
//!
//! ```text
//! opened -> factors-challenged -> quarantined -> control-restored
//!    \___________ refused (terminal) ___________/
//! ```
//!
//! Three properties are enforced by types and transitions, not by review:
//!
//! 1. **Recovery revokes.** [`RecoveryCeremony::quarantine`] takes `&mut SessionAuthority`
//!    and advances the subject binding's epoch in the revocation state that authority owns.
//!    There is no path from `factors-challenged` to `control-restored` that skips it, so a
//!    recovery cannot leave a pre-recovery session alive.
//! 2. **Recovery never upgrades assurance, and never bounds to a profile it cannot satisfy.**
//!    [`RecoveryCeremony::restore_control`] refuses any profile stronger than *both* the
//!    pre-recovery profile and the catalog's declared recovery ceiling. A weaker profile is
//!    permitted; a stronger one is a refusal, never a silent clamp, so the caller learns that
//!    what it asked for did not happen. It further refuses a profile whose declared factor
//!    class, permitted namespaces, or `requires_user_verification` the presented factors do
//!    not actually meet — a recovery that challenged no user-verifying factor cannot restore
//!    under a profile that requires user verification.
//! 3. **A recovered fact is distinguishable.** The fact carries
//!    [`AccountControlFact::BoundedRecoveryControlEstablished`](crate::fact::AccountControlFact)
//!    and a `bounded-recovery` origin, so no consumer can mistake it for an ordinary
//!    ceremony.
//!
//! Prohibited recovery factors are *unrepresentable*: [`RecoveryFactor`] has no arm for a
//! security question, biographical data, activity history, or a graph neighbour, so a
//! configuration cannot name one.
//!
//! # Recorded limitations — preserved, not solved
//!
//! - No recovery secret is generated, stored, or verified here. Keyed verifiers for
//!   single-use recovery codes belong behind the custody port, which is not implemented.
//! - Notification, contest paths, rate limiting, reviewer conflict-of-interest checks, and
//!   the freeze on membership/merge/export/disclosure during quarantine are contract
//!   requirements this wave does not implement. The quarantine state exists; the frozen
//!   operations it should gate live in modules that do not exist yet.
//! - This module cannot tell a genuine subject from a successful social-engineering
//!   attack. It bounds what a successful recovery yields; it does not decide who succeeded.
//!
//! # IN-PROCESS TRUST BOUNDARY
//!
//! **A caller that names a [`RecoveryFactor`] is asserting that the factor was challenged and
//! passed.** Nothing here verifies one except [`RecoveryFactor::AdditionalPasskey`]: naming it
//! requires consuming a [`VerifiedProviderAssertion`] for a passkey ceremony that matches the
//! subject binding, minted through [`RecoveryCeremony::challenge_verified`]. Other factors
//! are still asserted by naming alone. No recovery code is generated or checked against a
//! keyed verifier, no trusted contact is contacted, and no reviewer is identified. What this
//! module enforces is the *shape and bound* of a recovery: distinct factors, mandatory
//! revocation, a quarantine delay, a refusal to upgrade assurance, and a refusal to bind to a
//! profile whose requirements the named factors do not meet. Closing the boundary fully
//! requires a real verifier for each factor, owned outside this crate. It does not exist yet.
//!
//! Attempt identifiers are unique **per ceremony value, and therefore per process**: the
//! registry that refuses a reused identifier is a private field of [`RecoveryCeremony`], and
//! a second process holds a second registry.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    assurance::AssuranceCatalog,
    domain::{
        ApplicationId, AssuranceProfileId, CeremonyId, FactorClass, ProviderNamespaceId,
        RecoveryAttemptId, SessionEpoch, SubjectBinding, SubjectBindingHandle, TenantId,
        UnixSeconds,
    },
    error::{
        AuthnError, REASON_PROFILE_FACTOR_CLASS_MISMATCH, REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
        REASON_RECOVERY_ASSURANCE_UPGRADE, REASON_RECOVERY_ATTEMPT_ID_REUSE,
        REASON_RECOVERY_ATTEMPT_TERMINAL, REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
        REASON_RECOVERY_PASSKEY_ASSERTION_REQUIRED, REASON_RECOVERY_POLICY_ZERO_FACTORS,
        REASON_RECOVERY_QUARANTINE_ACTIVE, REASON_RECOVERY_QUARANTINE_OVERFLOW,
        REASON_RECOVERY_STATE_TRANSITION, REASON_RECOVERY_USER_VERIFICATION_UNSATISFIED,
        REASON_SESSION_BINDING_MISMATCH,
    },
    fact::AuthenticationFact,
    journal::{AuthnEventKind, AuthnJournal},
    provider::VerifiedProviderAssertion,
    session::{RevocationCause, SessionAuthority},
};

/// A policy-approved recovery factor.
///
/// The prohibited factors of the selected stack — security questions, biographical data,
/// community standing, activity history, graph neighbours, employment evidence — have no
/// arm here and therefore cannot be configured, challenged, or counted.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecoveryFactor {
    /// A pre-enrolled single-use recovery code, verified elsewhere against a keyed verifier.
    PreEnrolledRecoveryCode,
    /// A second, independently enrolled passkey.
    AdditionalPasskey,
    /// A verified organizational process.
    VerifiedOrganizationalProcess,
    /// A pre-enrolled trusted contact.
    TrustedContact,
    /// Delayed manual review by a reviewer who did not initiate the attempt.
    DelayedManualReview,
}

/// Independent recovery factors that were challenged and verified under policy.
///
/// No public constructor and no `Deserialize`. The only mint is
/// [`RecoveryCeremony::challenge_verified`], which requires a consumed
/// [`VerifiedProviderAssertion`] when [`RecoveryFactor::AdditionalPasskey`] is named.
#[derive(Debug, Eq, PartialEq)]
pub struct ChallengedRecoveryFactors {
    factors: BTreeSet<RecoveryFactor>,
}

impl RecoveryFactor {
    /// Whether presenting this factor establishes *user verification* in the authenticator
    /// sense (not merely that some process occurred).
    ///
    /// Only a second, independently enrolled passkey performs a user-verifying ceremony.
    /// A recovery code, an out-of-band organizational process, a trusted contact, and a
    /// delayed manual review are all bounded control signals, but none of them is the
    /// authenticator reporting user verification — so recovery does not let them manufacture
    /// a [`AccountControlFact::UserVerificationObserved`](crate::fact::AccountControlFact).
    fn establishes_user_verification(self) -> bool {
        matches!(self, Self::AdditionalPasskey)
    }
}

/// The explicit recovery states.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "state", rename_all = "kebab-case")]
pub enum RecoveryState {
    /// The attempt exists and has challenged nothing yet.
    Opened,
    /// The required number of independent policy-approved factors were challenged.
    FactorsChallenged { factors: BTreeSet<RecoveryFactor> },
    /// The subject's sessions are revoked and the declared delay is running.
    Quarantined { until: UnixSeconds },
    /// Bounded control was restored at the named profile. Terminal.
    ControlRestored {
        established_profile: AssuranceProfileId,
    },
    /// The attempt failed. Terminal: a refused attempt never reopens or resumes.
    Refused { reason_class: String },
}

impl RecoveryState {
    fn tag(&self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::FactorsChallenged { .. } => "factors-challenged",
            Self::Quarantined { .. } => "quarantined",
            Self::ControlRestored { .. } => "control-restored",
            Self::Refused { .. } => "refused",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, Self::ControlRestored { .. } | Self::Refused { .. })
    }
}

/// Declared recovery configuration.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecoveryPolicy {
    /// How long quarantine holds before control can be restored. May be zero only if the
    /// operator declares it so; it is configuration, not a constant invented here.
    pub quarantine_delay_seconds: u64,
    /// How many distinct policy-approved factors must be challenged. A value of one is
    /// permitted by the type but is a policy choice the operator makes explicitly.
    pub required_independent_factors: usize,
    /// The provider namespace recovery-established facts are recorded under.
    pub recovery_namespace: ProviderNamespaceId,
}

/// One recovery attempt and its state.
///
/// Deliberately **not `Clone`**. A quarantined attempt is the value that authorizes minting a
/// recovery-origin authentication fact, so a copy of it would be a second, independent right
/// to restore control from one challenge. The same rule that makes an authentication fact
/// single-use makes the attempt that produces one unduplicable.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct RecoveryAttempt {
    attempt: RecoveryAttemptId,
    application: ApplicationId,
    tenant: TenantId,
    subject_binding: SubjectBindingHandle,
    /// The assurance the subject held before recovery. Restoration is bounded by it.
    pre_recovery_profile: AssuranceProfileId,
    /// The independent factors actually challenged. Retained across the quarantine
    /// transition so restoration derives the recovered fact's user-verification claim from
    /// what was presented, never from a constant.
    challenged_factors: BTreeSet<RecoveryFactor>,
    opened_at: UnixSeconds,
    state: RecoveryState,
}

impl RecoveryAttempt {
    pub fn attempt(&self) -> &RecoveryAttemptId {
        &self.attempt
    }

    pub fn state(&self) -> &RecoveryState {
        &self.state
    }

    pub fn subject_binding(&self) -> &SubjectBindingHandle {
        &self.subject_binding
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn pre_recovery_profile(&self) -> &AssuranceProfileId {
        &self.pre_recovery_profile
    }
}

/// The recovery state machine, bound to one declared policy and one assurance catalog.
///
/// Deliberately **not `Clone`**: it owns the registry of attempt identifiers it has already
/// opened, and a clone would be a second registry in which every spent identifier is free
/// again.
#[derive(Debug, Eq, PartialEq)]
pub struct RecoveryCeremony {
    policy: RecoveryPolicy,
    catalog: AssuranceCatalog,
    /// Every attempt identifier this ceremony has opened, with the instant it was opened.
    /// An identifier names one ceremony; presenting it again is refused.
    opened_attempts: BTreeMap<RecoveryAttemptId, UnixSeconds>,
}

impl RecoveryCeremony {
    /// Build a recovery ceremony, refusing a vacuous policy at construction.
    ///
    /// A policy that requires zero independent factors would let a recovery challenge
    /// nothing and still restore control, so it is refused here rather than at every attempt.
    pub fn new(policy: RecoveryPolicy, catalog: AssuranceCatalog) -> Result<Self, AuthnError> {
        if policy.required_independent_factors == 0 {
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_POLICY_ZERO_FACTORS,
                detail: "a recovery policy must require at least one independent factor".to_owned(),
            });
        }
        Ok(Self {
            policy,
            catalog,
            opened_attempts: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &RecoveryPolicy {
        &self.policy
    }

    /// The instant an attempt identifier was opened, if this ceremony has opened it.
    pub fn opened_at(&self, attempt: &RecoveryAttemptId) -> Option<UnixSeconds> {
        self.opened_attempts.get(attempt).copied()
    }

    /// Open an attempt. The pre-recovery profile must be a declared one: recovery is
    /// bounded relative to something real, never relative to an unknown name.
    ///
    /// # An attempt identifier is opened once
    ///
    /// The identifier is registered here and a repeat is refused. It is load-bearing rather
    /// than cosmetic: the identifier is what a recovery-origin authentication fact spends in
    /// the issuing authority's consumption ledger, what the journal attributes every recovery
    /// transition to, and what an operator investigating a recovery reads. With no registry,
    /// repeated `open` calls minted unlimited distinct attempts under one name, so the
    /// journal and the ledger both described "the attempt" ambiguously. Registration happens
    /// only once every other check has passed, so a refused open does not burn the identifier.
    ///
    /// Uniqueness holds for this ceremony value, and therefore for this process. See the
    /// module's *IN-PROCESS TRUST BOUNDARY* section.
    pub fn open(
        &mut self,
        attempt: RecoveryAttemptId,
        binding: &SubjectBinding,
        tenant: TenantId,
        pre_recovery_profile: AssuranceProfileId,
        authority: &mut SessionAuthority,
        now: UnixSeconds,
    ) -> Result<RecoveryAttempt, AuthnError> {
        let journal = authority.journal_mut();
        if let Some(opened_at) = self.opened_attempts.get(&attempt).copied() {
            journal.append(
                AuthnEventKind::RecoveryRefused,
                now,
                binding.application(),
                Some(binding.handle()),
                REASON_RECOVERY_ATTEMPT_ID_REUSE,
                [
                    ("recovery_attempt".to_owned(), attempt.to_string()),
                    ("already_opened_at".to_owned(), opened_at.to_string()),
                ]
                .into(),
            );
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_ATTEMPT_ID_REUSE,
                detail: format!(
                    "recovery attempt {attempt} was already opened at {opened_at}; an attempt \
                     identifier names one ceremony and is never reused"
                ),
            });
        }
        self.catalog.resolve(&pre_recovery_profile)?;
        self.opened_attempts.insert(attempt.clone(), now);
        let journal = authority.journal_mut();
        journal.append(
            AuthnEventKind::RecoveryOpened,
            now,
            binding.application(),
            Some(binding.handle()),
            "accepted",
            [
                ("recovery_attempt".to_owned(), attempt.to_string()),
                (
                    "pre_recovery_profile".to_owned(),
                    pre_recovery_profile.to_string(),
                ),
            ]
            .into(),
        );
        Ok(RecoveryAttempt {
            attempt,
            application: binding.application().clone(),
            tenant,
            subject_binding: binding.handle().clone(),
            pre_recovery_profile,
            challenged_factors: BTreeSet::new(),
            opened_at: now,
            state: RecoveryState::Opened,
        })
    }

    /// Challenge the policy-required independent factors.
    ///
    /// `challenged` must be minted by [`Self::challenge_verified`]; naming
    /// [`RecoveryFactor::AdditionalPasskey`] without a consumed provider assertion is not
    /// expressible through that path.
    pub fn challenge_factors(
        &self,
        attempt: &mut RecoveryAttempt,
        challenged: ChallengedRecoveryFactors,
        authority: &mut SessionAuthority,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        let factors = challenged.factors;
        let journal = authority.journal_mut();
        self.require_state(attempt, "opened", now, journal)?;
        // The policy floor is at least one (refused at construction otherwise), so an empty
        // factor set can never satisfy it. The set is a `BTreeSet` of distinct variants, so
        // its cardinality is exactly the count of *independent* factors — there is no way to
        // pad the count with a repeated factor.
        if factors.len() < self.policy.required_independent_factors {
            return Err(self.refuse_transition(
                attempt,
                REASON_RECOVERY_STATE_TRANSITION,
                format!(
                    "{} independent factors challenged, policy requires {}",
                    factors.len(),
                    self.policy.required_independent_factors
                ),
                now,
                journal,
            ));
        }
        attempt.challenged_factors = factors.clone();
        let challenged: Vec<String> = factors.iter().map(|factor| format!("{factor:?}")).collect();
        attempt.state = RecoveryState::FactorsChallenged { factors };
        // Finding 4: the accepted opened -> factors-challenged transition used to append
        // nothing, so the crate's "every accepted or refused recovery transition appends
        // exactly one entry" claim was false for the one transition that decides what the
        // recovered fact may assert. It journals now, naming the factors it counted.
        journal.append(
            AuthnEventKind::RecoveryFactorsChallenged,
            now,
            &attempt.application,
            Some(&attempt.subject_binding),
            "accepted",
            [
                ("recovery_attempt".to_owned(), attempt.attempt.to_string()),
                ("challenged_factors".to_owned(), challenged.join(",")),
                (
                    "independent_factor_count".to_owned(),
                    attempt.challenged_factors.len().to_string(),
                ),
                (
                    "user_verification_established".to_owned(),
                    attempt
                        .challenged_factors
                        .iter()
                        .any(|factor| factor.establishes_user_verification())
                        .to_string(),
                ),
            ]
            .into(),
        );
        Ok(())
    }

    /// Mint [`ChallengedRecoveryFactors`] after verifying what each named factor requires.
    ///
    /// When `AdditionalPasskey` is named, `passkey_assertion` must be a consumed
    /// [`VerifiedProviderAssertion`] for a passkey ceremony whose application matches
    /// `binding`. Sibling code without an admitted assertion cannot name that factor honestly.
    pub fn challenge_verified(
        &self,
        factors: BTreeSet<RecoveryFactor>,
        passkey_assertion: Option<VerifiedProviderAssertion>,
        binding: &SubjectBinding,
    ) -> Result<ChallengedRecoveryFactors, AuthnError> {
        let needs_passkey = factors.contains(&RecoveryFactor::AdditionalPasskey);
        if needs_passkey {
            let Some(verified) = passkey_assertion else {
                return Err(AuthnError::RecoveryRefused {
                    reason_class: REASON_RECOVERY_PASSKEY_ASSERTION_REQUIRED,
                    detail: "AdditionalPasskey requires a consumed provider assertion".to_owned(),
                });
            };
            let assertion = verified.assertion();
            if assertion.factor_class != FactorClass::Passkey {
                return Err(AuthnError::RecoveryRefused {
                    reason_class: REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
                    detail: format!(
                        "AdditionalPasskey requires a passkey ceremony but assertion exercised {}",
                        assertion.factor_class
                    ),
                });
            }
            if binding.application() != &assertion.application
                || binding.application() != &assertion.audience
            {
                return Err(AuthnError::RecoveryRefused {
                    reason_class: REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
                    detail: "provider assertion application does not match the subject binding"
                        .to_owned(),
                });
            }
        } else if passkey_assertion.is_some() {
            return Err(AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
                detail: "a provider assertion was presented but AdditionalPasskey was not named"
                    .to_owned(),
            });
        }
        Ok(ChallengedRecoveryFactors { factors })
    }

    /// Enter quarantine. This is where recovery revokes: the subject binding's session
    /// epoch advances, so every session issued before this instant is displaced.
    ///
    /// The `&mut SessionAuthority` in the signature is the enforcement: quarantine is the
    /// only route to restoration, and quarantine cannot be performed without the authority
    /// whose live revocation state it advances.
    pub fn quarantine(
        &self,
        attempt: &mut RecoveryAttempt,
        authority: &mut SessionAuthority,
        now: UnixSeconds,
    ) -> Result<SessionEpoch, AuthnError> {
        self.require_state(attempt, "factors-challenged", now, authority.journal_mut())?;
        // Compute the release instant with checked arithmetic *before* any side effect. On
        // overflow recovery fails closed — it never collapses the delay to `now`, which
        // would let a quarantine with a real delay be released immediately.
        let Some(until) = now.checked_add_seconds(self.policy.quarantine_delay_seconds) else {
            return Err(self.refuse_transition(
                attempt,
                REASON_RECOVERY_QUARANTINE_OVERFLOW,
                format!(
                    "quarantine delay {} added to {now} overflows; refusing rather than \
                     collapsing the delay",
                    self.policy.quarantine_delay_seconds
                ),
                now,
                authority.journal_mut(),
            ));
        };
        let epoch = authority.revoke_binding_family(
            &attempt.application,
            &attempt.subject_binding,
            RevocationCause::RecoveryQuarantine,
            now,
        );
        attempt.state = RecoveryState::Quarantined { until };
        authority.journal_mut().append(
            AuthnEventKind::RecoveryQuarantined,
            now,
            &attempt.application,
            Some(&attempt.subject_binding),
            "accepted",
            [
                ("recovery_attempt".to_owned(), attempt.attempt.to_string()),
                ("quarantine_until".to_owned(), until.to_string()),
                ("revoked_at_epoch".to_owned(), epoch.to_string()),
            ]
            .into(),
        );
        Ok(epoch)
    }

    /// Restore bounded control, producing an authentication fact that says exactly that.
    ///
    /// The requested profile must be no stronger than the pre-recovery profile **and** no
    /// stronger than the catalog's declared recovery ceiling. A stronger request refuses;
    /// it is never quietly clamped to the ceiling, because a caller that asked for more
    /// than it may have needs to learn that, not to be given something else.
    ///
    /// Rank is not the only bound. Recovery also refuses a profile it *cannot satisfy*: one
    /// whose factor class is not the recovery credential, whose permitted namespaces exclude
    /// the policy's recovery namespace, or — the hole this check closes — one that requires
    /// user verification when none of the presented independent factors performed a
    /// user-verifying ceremony. Restoring under an unmet requirement and letting issuance
    /// mint the session anyway is precisely the "recorded at mint time" failure this crate
    /// refuses everywhere else.
    ///
    /// The live [`RevocationState`] is required because the recovered fact records the epoch
    /// in force *now*, not the one quarantine advanced to: if the family was revoked again
    /// between quarantine and restoration, the fact must carry the later epoch or be
    /// displaced by it.
    pub fn restore_control(
        &self,
        attempt: &mut RecoveryAttempt,
        binding: &SubjectBinding,
        requested_profile: AssuranceProfileId,
        ceremony: CeremonyId,
        authority: &mut SessionAuthority,
        now: UnixSeconds,
    ) -> Result<AuthenticationFact, AuthnError> {
        self.require_state(attempt, "quarantined", now, authority.journal_mut())?;
        if binding.handle() != &attempt.subject_binding
            || binding.application() != &attempt.application
        {
            return Err(self.refuse_transition(
                attempt,
                REASON_SESSION_BINDING_MISMATCH,
                "the supplied binding is not the attempt's subject binding".to_owned(),
                now,
                authority.journal_mut(),
            ));
        }
        if let RecoveryState::Quarantined { until } = attempt.state
            && now < until
        {
            return Err(self.refuse_transition(
                attempt,
                REASON_RECOVERY_QUARANTINE_ACTIVE,
                format!("quarantine holds until {until}, presented at {now}"),
                now,
                authority.journal_mut(),
            ));
        }

        let ceiling = self.catalog.recovery_assurance_ceiling().clone();
        let stronger_than_ceiling = !self.catalog.satisfies(&ceiling, &requested_profile)?;
        let stronger_than_before = !self
            .catalog
            .satisfies(&attempt.pre_recovery_profile, &requested_profile)?;
        if stronger_than_ceiling || stronger_than_before {
            return Err(self.refuse_transition(
                attempt,
                REASON_RECOVERY_ASSURANCE_UPGRADE,
                format!(
                    "requested {requested_profile}; bounded by ceiling {ceiling} and \
                     pre-recovery profile {}",
                    attempt.pre_recovery_profile
                ),
                now,
                authority.journal_mut(),
            ));
        }

        // The recovered fact's user-verification claim is derived from the factors actually
        // challenged, never manufactured: recovery asserts user verification only if a
        // presented factor established it. The catalog fingerprint binds the fact to the
        // catalog whose recovery ceiling bounded it, so it cannot be issued elsewhere.
        let user_verification_established = attempt
            .challenged_factors
            .iter()
            .any(|factor| factor.establishes_user_verification());

        // Finding 2: recovery must not bind itself to a profile whose declared requirements
        // it cannot meet. Deriving `user_verification_established = false` and then restoring
        // under a profile that requires user verification produced a fact that session
        // issuance would have honoured without ever comparing the two.
        let profile = self.catalog.resolve(&requested_profile)?;
        if profile.requires_user_verification && !user_verification_established {
            return Err(self.refuse_transition(
                attempt,
                REASON_RECOVERY_USER_VERIFICATION_UNSATISFIED,
                format!(
                    "profile {requested_profile} requires user verification and no presented \
                     factor performed a user-verifying ceremony"
                ),
                now,
                authority.journal_mut(),
            ));
        }
        if profile.factor_class != FactorClass::RecoveryCredential {
            return Err(self.refuse_transition(
                attempt,
                REASON_PROFILE_FACTOR_CLASS_MISMATCH,
                format!(
                    "profile {requested_profile} declares {} but recovery establishes only the \
                     recovery credential class",
                    profile.factor_class
                ),
                now,
                authority.journal_mut(),
            ));
        }
        if !profile
            .permitted_provider_namespaces
            .contains(&self.policy.recovery_namespace)
        {
            return Err(self.refuse_transition(
                attempt,
                REASON_PROFILE_NAMESPACE_NOT_PERMITTED,
                format!(
                    "profile {requested_profile} does not permit the recovery namespace {}",
                    self.policy.recovery_namespace
                ),
                now,
                authority.journal_mut(),
            ));
        }

        // The epoch is read live, so a family revoked again after quarantine is not papered
        // over by an epoch quarantine happened to advance to earlier.
        let binding_epoch = authority
            .revocations()
            .effective_epoch(&attempt.application, &attempt.subject_binding);
        let fact = AuthenticationFact::from_bounded_recovery(
            binding,
            attempt.tenant.clone(),
            requested_profile.clone(),
            self.policy.recovery_namespace.clone(),
            ceremony,
            attempt.attempt.clone(),
            now,
            user_verification_established,
            self.catalog.fingerprint(),
            binding_epoch,
        );
        attempt.state = RecoveryState::ControlRestored {
            established_profile: requested_profile.clone(),
        };
        authority.journal_mut().append(
            AuthnEventKind::RecoveryControlRestored,
            now,
            &attempt.application,
            Some(&attempt.subject_binding),
            "accepted",
            [
                ("recovery_attempt".to_owned(), attempt.attempt.to_string()),
                (
                    "established_profile".to_owned(),
                    requested_profile.to_string(),
                ),
                (
                    "pre_recovery_profile".to_owned(),
                    attempt.pre_recovery_profile.to_string(),
                ),
                ("authentication_fact_digest".to_owned(), fact.digest()),
            ]
            .into(),
        );
        Ok(fact)
    }

    fn require_state(
        &self,
        attempt: &RecoveryAttempt,
        expected: &'static str,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> Result<(), AuthnError> {
        if attempt.state.tag() == expected {
            return Ok(());
        }
        let reason_class = if attempt.state.is_terminal() {
            REASON_RECOVERY_ATTEMPT_TERMINAL
        } else {
            REASON_RECOVERY_STATE_TRANSITION
        };
        journal.append(
            AuthnEventKind::RecoveryRefused,
            now,
            &attempt.application,
            Some(&attempt.subject_binding),
            reason_class,
            [
                ("recovery_attempt".to_owned(), attempt.attempt.to_string()),
                ("state".to_owned(), attempt.state.tag().to_owned()),
                ("expected_state".to_owned(), expected.to_owned()),
            ]
            .into(),
        );
        Err(AuthnError::RecoveryRefused {
            reason_class,
            detail: format!(
                "attempt {} is {}, not {expected}",
                attempt.attempt,
                attempt.state.tag()
            ),
        })
    }

    fn refuse_transition(
        &self,
        attempt: &RecoveryAttempt,
        reason_class: &'static str,
        detail: String,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> AuthnError {
        journal.append(
            AuthnEventKind::RecoveryRefused,
            now,
            &attempt.application,
            Some(&attempt.subject_binding),
            reason_class,
            [
                ("recovery_attempt".to_owned(), attempt.attempt.to_string()),
                ("detail".to_owned(), detail.clone()),
            ]
            .into(),
        );
        AuthnError::RecoveryRefused {
            reason_class,
            detail,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;
    use crate::{
        assurance::fixture::{
            NAMESPACE_RECOVERY, PROFILE_PASSKEY, PROFILE_PROVIDER, PROFILE_RECOVERY,
            PROFILE_RECOVERY_PRESENCE, catalog, namespace, profile_id,
        },
        fact::fixture::{binding, fact_from},
        provider::fixture::{accept_assertion, assertion, route, tenant},
        session::{
            IssuedSession, SessionId,
            fixture::{KEY_ID, authority_for, session_id, signer},
        },
    };

    const OPEN_AT: UnixSeconds = UnixSeconds::new(5_000);

    fn ceremony(delay: u64, required: usize) -> RecoveryCeremony {
        RecoveryCeremony::new(
            RecoveryPolicy {
                quarantine_delay_seconds: delay,
                required_independent_factors: required,
                recovery_namespace: namespace(NAMESPACE_RECOVERY),
            },
            catalog(),
        )
        .unwrap()
    }

    fn attempt_id(value: &str) -> RecoveryAttemptId {
        RecoveryAttemptId::new(value).unwrap()
    }

    /// Two independent factors, neither of which performs a user-verifying ceremony.
    fn factors() -> BTreeSet<RecoveryFactor> {
        BTreeSet::from([
            RecoveryFactor::PreEnrolledRecoveryCode,
            RecoveryFactor::DelayedManualReview,
        ])
    }

    /// Two independent factors, one of which is a second passkey and so does establish user
    /// verification. Only these can restore under a profile that requires it.
    fn user_verifying_factors() -> BTreeSet<RecoveryFactor> {
        BTreeSet::from([
            RecoveryFactor::AdditionalPasskey,
            RecoveryFactor::PreEnrolledRecoveryCode,
        ])
    }

    /// One recovery ceremony and one authority. Every piece of live state — revocation,
    /// sessions, the consumption ledger, the journal — belongs to the authority; the registry
    /// of opened attempt identifiers belongs to the ceremony.
    struct World {
        ceremony: RecoveryCeremony,
        authority: crate::session::SessionAuthority,
        signer: crate::session::SessionSigner,
    }

    fn world(delay: u64, required: usize) -> World {
        let signer = signer("primary", KEY_ID);
        World {
            ceremony: ceremony(delay, required),
            authority: authority_for(&signer),
            signer,
        }
    }

    fn issue(world: &mut World, byte: u8) -> IssuedSession {
        let fact = fact_from(&world.authority, &format!("ceremony.{byte:04x}"));
        world
            .authority
            .issue(
                &world.signer,
                &fact,
                session_id(byte),
                UnixSeconds::new(1_010),
            )
            .unwrap()
    }

    fn opened(world: &mut World, pre: &str) -> RecoveryAttempt {
        open_attempt(world, "recovery.0001", pre).unwrap()
    }

    fn open_attempt(
        world: &mut World,
        attempt: &str,
        pre: &str,
    ) -> Result<RecoveryAttempt, AuthnError> {
        world.ceremony.open(
            attempt_id(attempt),
            &binding(),
            tenant(),
            profile_id(pre),
            &mut world.authority,
            OPEN_AT,
        )
    }

    fn recovery_passkey_assertion() -> crate::provider::VerifiedProviderAssertion {
        let route = route();
        let mut passkey = assertion();
        passkey.ceremony = CeremonyId::new("recovery.passkey.001").unwrap();
        passkey.authenticated_at = OPEN_AT;
        passkey.assertion_expiry = UnixSeconds::new(OPEN_AT.as_u64() + 300);
        accept_assertion(&route, &passkey, OPEN_AT)
    }

    fn challenged(world: &World, factors: BTreeSet<RecoveryFactor>) -> ChallengedRecoveryFactors {
        let passkey = if factors.contains(&RecoveryFactor::AdditionalPasskey) {
            Some(recovery_passkey_assertion())
        } else {
            None
        };
        world
            .ceremony
            .challenge_verified(factors, passkey, &binding())
            .unwrap()
    }

    /// challenge + quarantine: the two transitions every restoration test needs behind it.
    fn quarantine(
        world: &mut World,
        attempt: &mut RecoveryAttempt,
        factors: BTreeSet<RecoveryFactor>,
    ) {
        let challenged = challenged(world, factors);
        world
            .ceremony
            .challenge_factors(attempt, challenged, &mut world.authority, OPEN_AT)
            .unwrap();
        world
            .ceremony
            .quarantine(attempt, &mut world.authority, OPEN_AT)
            .unwrap();
    }

    fn restore(
        world: &mut World,
        attempt: &mut RecoveryAttempt,
        profile: &str,
        ceremony_name: &str,
        at: UnixSeconds,
    ) -> Result<AuthenticationFact, AuthnError> {
        world.ceremony.restore_control(
            attempt,
            &binding(),
            profile_id(profile),
            CeremonyId::new(ceremony_name).unwrap(),
            &mut world.authority,
            at,
        )
    }

    #[test]
    fn recovery_revokes_every_existing_session_of_the_subject() {
        let mut world = world(0, 2);
        let first = issue(&mut world, 0x01);
        let second = issue(&mut world, 0x02);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(&mut world, &mut attempt, factors());

        for issued in [&first, &second] {
            assert_eq!(
                world
                    .authority
                    .verify(&issued.session_id, UnixSeconds::new(5_100))
                    .unwrap_err(),
                crate::session::SessionRejection::EpochDisplaced,
                "a pre-recovery session must not survive quarantine"
            );
        }
    }

    #[test]
    fn recovery_cannot_upgrade_assurance_and_says_so_rather_than_clamping() {
        let mut world = world(0, 2);
        let mut attempt = opened(&mut world, PROFILE_RECOVERY);
        quarantine(&mut world, &mut attempt, user_verifying_factors());

        // Both stronger profiles are refused: the ceiling bounds the strongest, and the
        // pre-recovery profile bounds it again.
        for stronger in [PROFILE_PASSKEY, PROFILE_PROVIDER] {
            let error = restore(
                &mut world,
                &mut attempt,
                stronger,
                "ceremony.recovery-1",
                OPEN_AT,
            )
            .unwrap_err();
            assert!(
                matches!(
                    error,
                    AuthnError::RecoveryRefused {
                        reason_class: REASON_RECOVERY_ASSURANCE_UPGRADE,
                        ..
                    }
                ),
                "{stronger} must refuse, got {error:?}"
            );
            // The attempt is unchanged: a refusal does not advance the state machine.
            assert_eq!(attempt.state().tag(), "quarantined");
        }

        // The bounded profile is permitted, and the fact says it came from recovery.
        let restored = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-1",
            OPEN_AT,
        )
        .unwrap();
        assert!(restored.is_recovery_established());
        assert_eq!(restored.assurance_profile().as_str(), PROFILE_RECOVERY);
    }

    #[test]
    fn a_recovery_bounded_by_a_stronger_pre_recovery_profile_still_stops_at_the_ceiling() {
        let mut world = world(0, 1);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(
            &mut world,
            &mut attempt,
            BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
        );
        // The subject held the strongest profile before, but the ceiling still binds.
        assert!(matches!(
            restore(
                &mut world,
                &mut attempt,
                PROFILE_PASSKEY,
                "ceremony.recovery-2",
                OPEN_AT
            )
            .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_ASSURANCE_UPGRADE,
                ..
            }
        ));
    }

    #[test]
    fn recovery_refuses_a_profile_whose_user_verification_requirement_it_cannot_satisfy() {
        // Regression (blocker 2): restore_control derived user_verification_established =
        // false and then bound the attempt to the shipped recovery profile, whose
        // requires_user_verification is true. Neither restoration nor issuance compared the
        // two, so a recovery that verified no user at all produced a session under a profile
        // that demands user verification. Recovery must refuse instead.
        let mut world = world(0, 2);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(&mut world, &mut attempt, factors());

        let error = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-uv-refused",
            OPEN_AT,
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                AuthnError::RecoveryRefused {
                    reason_class: REASON_RECOVERY_USER_VERIFICATION_UNSATISFIED,
                    ..
                }
            ),
            "got {error:?}"
        );
        assert_eq!(
            attempt.state().tag(),
            "quarantined",
            "a refusal does not advance or terminate the attempt"
        );
        let entry = world.authority.journal().events().last().unwrap();
        assert_eq!(entry.kind, AuthnEventKind::RecoveryRefused);
        assert_eq!(entry.outcome, REASON_RECOVERY_USER_VERIFICATION_UNSATISFIED);

        // The presence-only profile declares no such requirement, so the same attempt lands
        // there honestly rather than being credited with verification it never performed.
        let restored = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY_PRESENCE,
            "ceremony.recovery-uv-refused",
            OPEN_AT,
        )
        .unwrap();
        assert!(
            !restored
                .control_facts()
                .contains(&crate::fact::AccountControlFact::UserVerificationObserved)
        );

        // And a user-verifying recovery does reach the requiring profile.
        let mut second = self::world(0, 2);
        let mut attempt = opened(&mut second, PROFILE_PASSKEY);
        quarantine(&mut second, &mut attempt, user_verifying_factors());
        assert!(
            restore(
                &mut second,
                &mut attempt,
                PROFILE_RECOVERY,
                "ceremony.recovery-uv-met",
                OPEN_AT
            )
            .is_ok()
        );
    }

    #[test]
    fn the_recovery_state_machine_permits_only_its_declared_transitions() {
        let mut world = world(600, 2);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);

        // Quarantine before challenging refuses.
        assert!(matches!(
            world
                .ceremony
                .quarantine(&mut attempt, &mut world.authority, OPEN_AT)
                .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_STATE_TRANSITION,
                ..
            }
        ));

        // Too few independent factors refuses.
        assert!(matches!(
            world
                .ceremony
                .challenge_factors(
                    &mut attempt,
                    world
                        .ceremony
                        .challenge_verified(
                            BTreeSet::from([RecoveryFactor::PreEnrolledRecoveryCode]),
                            None,
                            &binding(),
                        )
                        .unwrap(),
                    &mut world.authority,
                    OPEN_AT,
                )
                .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_STATE_TRANSITION,
                ..
            }
        ));

        quarantine(&mut world, &mut attempt, user_verifying_factors());

        // Restoration before the quarantine delay elapses refuses.
        assert!(matches!(
            restore(
                &mut world,
                &mut attempt,
                PROFILE_RECOVERY,
                "ceremony.recovery-3",
                UnixSeconds::new(5_100)
            )
            .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_QUARANTINE_ACTIVE,
                ..
            }
        ));

        restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-3",
            UnixSeconds::new(5_600),
        )
        .unwrap();

        // A terminal attempt never resumes or reruns.
        let challenged_again = world
            .ceremony
            .challenge_factors(
                &mut attempt,
                world
                    .ceremony
                    .challenge_verified(factors(), None, &binding())
                    .unwrap(),
                &mut world.authority,
                UnixSeconds::new(5_700),
            )
            .unwrap_err();
        let restored_again = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-4",
            UnixSeconds::new(5_700),
        )
        .unwrap_err();
        for reused in [challenged_again, restored_again] {
            assert!(matches!(
                reused,
                AuthnError::RecoveryRefused {
                    reason_class: REASON_RECOVERY_ATTEMPT_TERMINAL,
                    ..
                }
            ));
        }
    }

    #[test]
    fn recovery_refuses_a_binding_that_is_not_the_attempts_own() {
        let mut world = world(0, 1);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(
            &mut world,
            &mut attempt,
            BTreeSet::from([RecoveryFactor::TrustedContact]),
        );
        let someone_else = SubjectBinding::new(
            ratahq_engine::SubjectId::new("another-human").unwrap(),
            attempt.application().clone(),
        );
        assert!(matches!(
            world
                .ceremony
                .restore_control(
                    &mut attempt,
                    &someone_else,
                    profile_id(PROFILE_RECOVERY),
                    CeremonyId::new("ceremony.recovery-5").unwrap(),
                    &mut world.authority,
                    OPEN_AT,
                )
                .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_SESSION_BINDING_MISMATCH,
                ..
            }
        ));
    }

    #[test]
    fn a_recovery_attempt_identifier_is_opened_once_and_a_repeat_refuses() {
        // Regression (third adversarial review): `RecoveryAttemptId` had no uniqueness
        // registry, so repeated `open` calls minted unlimited distinct attempts under one
        // identifier — the identifier a recovery-origin fact spends in the consumption ledger
        // and that every recovery journal entry is attributed to.
        let mut world = world(0, 1);
        let first = open_attempt(&mut world, "recovery.0001", PROFILE_PASSKEY).unwrap();
        assert_eq!(first.attempt(), &attempt_id("recovery.0001"));
        assert_eq!(
            world.ceremony.opened_at(&attempt_id("recovery.0001")),
            Some(OPEN_AT)
        );

        let error = open_attempt(&mut world, "recovery.0001", PROFILE_PASSKEY).unwrap_err();
        assert!(
            matches!(
                error,
                AuthnError::RecoveryRefused {
                    reason_class: REASON_RECOVERY_ATTEMPT_ID_REUSE,
                    ..
                }
            ),
            "got {error:?}"
        );
        let entry = world.authority.journal().events().last().unwrap();
        assert_eq!(entry.kind, AuthnEventKind::RecoveryRefused);
        assert_eq!(entry.outcome, REASON_RECOVERY_ATTEMPT_ID_REUSE);
        assert_eq!(
            entry.detail.get("recovery_attempt").unwrap(),
            "recovery.0001"
        );

        // The refusal is the identifier and nothing coarser: a different identifier opens.
        assert!(open_attempt(&mut world, "recovery.0002", PROFILE_PASSKEY).is_ok());

        // A refused open does not burn the identifier it refused for another reason: an
        // undeclared pre-recovery profile leaves the identifier still openable.
        let mut second = self::world(0, 1);
        assert!(open_attempt(&mut second, "recovery.0003", "assurance.undeclared.v1").is_err());
        assert_eq!(
            second.ceremony.opened_at(&attempt_id("recovery.0003")),
            None
        );
        assert!(open_attempt(&mut second, "recovery.0003", PROFILE_PASSKEY).is_ok());
    }

    #[test]
    fn a_recovery_policy_that_requires_zero_factors_is_refused_at_construction() {
        // Regression (finding 1): a zero-factor policy would let recovery challenge nothing
        // and still restore control. It is refused at construction, so the vacuous ceremony
        // is unrepresentable rather than refused per attempt.
        let error = RecoveryCeremony::new(
            RecoveryPolicy {
                quarantine_delay_seconds: 0,
                required_independent_factors: 0,
                recovery_namespace: namespace(NAMESPACE_RECOVERY),
            },
            catalog(),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_POLICY_ZERO_FACTORS,
                ..
            }
        ));
    }

    #[test]
    fn a_recovery_never_manufactures_user_verification_the_factors_did_not_establish() {
        // Regression (finding 1): with only non-user-verifying factors, the restored fact
        // must not carry UserVerificationObserved. It can only land on a profile that does
        // not require it, which is the presence-bounded one.
        let mut world = world(0, 2);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(&mut world, &mut attempt, factors());
        let restored = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY_PRESENCE,
            "ceremony.recovery-uv",
            OPEN_AT,
        )
        .unwrap();
        assert!(
            !restored
                .control_facts()
                .contains(&crate::fact::AccountControlFact::UserVerificationObserved),
            "no presented factor established user verification, so recovery must not assert it"
        );

        // A recovery that DID present a user-verifying factor (a second passkey) records it.
        let mut world = self::world(0, 1);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(
            &mut world,
            &mut attempt,
            BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
        );
        let restored = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-uv2",
            OPEN_AT,
        )
        .unwrap();
        assert!(
            restored
                .control_facts()
                .contains(&crate::fact::AccountControlFact::UserVerificationObserved),
            "a second passkey establishes user verification, so recovery records it"
        );
    }

    #[test]
    fn additional_passkey_without_a_consumed_assertion_cannot_be_challenged() {
        let world = world(0, 1);
        let error = world
            .ceremony
            .challenge_verified(
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                None,
                &binding(),
            )
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ASSERTION_REQUIRED,
                ..
            }
        ));
    }

    #[test]
    fn a_quarantine_delay_overflow_fails_closed_rather_than_collapsing_the_delay() {
        // Regression (finding 3): now = u64::MAX - 5 with a delay of 10 overflows. The old
        // code collapsed `until` to `now`, defeating the delay; it must fail closed instead,
        // and it must not advance the attempt out of factors-challenged.
        let mut world = world(10, 1);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        let challenged = world
            .ceremony
            .challenge_verified(
                BTreeSet::from([RecoveryFactor::TrustedContact]),
                None,
                &binding(),
            )
            .unwrap();
        world
            .ceremony
            .challenge_factors(
                &mut attempt,
                challenged,
                &mut world.authority,
                UnixSeconds::new(u64::MAX - 5),
            )
            .unwrap();
        let error = world
            .ceremony
            .quarantine(
                &mut attempt,
                &mut world.authority,
                UnixSeconds::new(u64::MAX - 5),
            )
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_QUARANTINE_OVERFLOW,
                ..
            }
        ));
        assert_eq!(
            attempt.state().tag(),
            "factors-challenged",
            "a failed-closed quarantine leaves the attempt where it was"
        );
    }

    #[test]
    fn opening_a_recovery_under_an_undeclared_profile_refuses() {
        let mut world = world(0, 1);
        assert!(matches!(
            world
                .ceremony
                .open(
                    attempt_id("recovery.0009"),
                    &binding(),
                    tenant(),
                    profile_id("assurance.undeclared.v1"),
                    &mut world.authority,
                    OPEN_AT,
                )
                .unwrap_err(),
            AuthnError::AuthenticationFactRefused {
                reason_class: crate::error::REASON_ASSURANCE_PROFILE_UNKNOWN,
                ..
            }
        ));
    }

    #[test]
    fn every_recovery_transition_is_journaled_and_states_round_trip() {
        let mut world = world(0, 2);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(&mut world, &mut attempt, user_verifying_factors());
        restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-6",
            OPEN_AT,
        )
        .unwrap();
        assert_eq!(
            world.authority.journal().kinds(),
            vec![
                AuthnEventKind::RecoveryOpened,
                // Regression (finding 4): the accepted opened -> factors-challenged
                // transition appended nothing, so the "every accepted or refused recovery
                // transition appends exactly one entry" claim was false. It is here now.
                AuthnEventKind::RecoveryFactorsChallenged,
                AuthnEventKind::SessionFamilyRevoked,
                AuthnEventKind::RecoveryQuarantined,
                AuthnEventKind::RecoveryControlRestored,
            ]
        );
        let challenged = world
            .authority
            .journal()
            .events()
            .iter()
            .find(|event| event.kind == AuthnEventKind::RecoveryFactorsChallenged)
            .unwrap();
        assert_eq!(challenged.outcome, "accepted");
        assert_eq!(
            challenged.detail.get("independent_factor_count").unwrap(),
            "2"
        );
        assert_eq!(
            challenged
                .detail
                .get("user_verification_established")
                .unwrap(),
            "true"
        );
        assert_eq!(
            challenged.subject_binding.as_ref(),
            Some(binding().handle()),
            "a challenged-factors entry is attributed to the attempt's subject binding"
        );

        let encoded = serde_json::to_string(attempt.state()).unwrap();
        let decoded: RecoveryState = serde_json::from_str(&encoded).unwrap();
        assert_eq!(attempt.state(), &decoded);
        assert!(
            serde_json::from_str::<RecoveryState>(&encoded.replace('{', "{\"extra\":1,")).is_err()
        );
        // A prohibited factor has no representation to deserialize into.
        assert!(serde_json::from_str::<RecoveryFactor>("\"security-question\"").is_err());
    }

    #[test]
    fn a_session_issued_after_recovery_carries_the_new_epoch_and_the_bounded_profile() {
        let mut world = world(0, 2);
        let pre_recovery = issue(&mut world, 0x11);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(&mut world, &mut attempt, user_verifying_factors());
        let restored = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-7",
            OPEN_AT,
        )
        .unwrap();

        let issued = world
            .authority
            .issue(
                &world.signer,
                &restored,
                SessionId::from_csprng_bytes([0x77; 32]),
                OPEN_AT,
            )
            .unwrap();
        assert_eq!(issued.claim.session_epoch, SessionEpoch::new(1));
        assert_eq!(issued.claim.assurance_profile.as_str(), PROFILE_RECOVERY);
        // The recovery session's lifetime is the bounded profile's, not the strong one's.
        assert_eq!(
            issued.claim.absolute_expiry,
            UnixSeconds::new(5_000 + 600),
            "the recovered session inherits the bounded profile's lifetime"
        );
        assert!(
            world
                .authority
                .verify(&issued.session_id, UnixSeconds::new(5_100))
                .is_ok()
        );
        // And the pre-recovery session is still displaced.
        assert!(
            world
                .authority
                .verify(&pre_recovery.session_id, UnixSeconds::new(5_100))
                .is_err()
        );
    }

    #[test]
    fn a_recovered_fact_records_the_epoch_live_at_restoration_not_the_one_quarantine_set() {
        // Regression (blocker 1, recovery arm): if the family is revoked again between
        // quarantine and restoration — a second compromise report during the delay — a fact
        // stamped with quarantine's epoch would be issuable under a family that has since
        // moved on. The epoch is therefore read live at restoration.
        let mut world = world(0, 2);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(&mut world, &mut attempt, user_verifying_factors());
        assert_eq!(
            world
                .authority
                .revocations()
                .effective_epoch(binding().application(), binding().handle()),
            SessionEpoch::new(1)
        );

        // A second, independent revocation of the same family lands during quarantine.
        world.authority.record_compromise(
            binding().application(),
            binding().handle(),
            None,
            OPEN_AT,
        );
        let restored = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-8",
            OPEN_AT,
        )
        .unwrap();
        assert_eq!(
            restored.binding_epoch(),
            SessionEpoch::new(2),
            "the recovered fact carries the epoch in force at restoration"
        );
        assert!(
            world
                .authority
                .issue(&world.signer, &restored, session_id(0x78), OPEN_AT)
                .is_ok()
        );
    }
}
