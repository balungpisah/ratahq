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
//! passed.** Nothing here verifies one except [`RecoveryFactor::AdditionalPasskey`]: challenging
//! it consumes a [`VerifiedProviderAssertion`] whose credential was independently pre-enrolled
//! to the attempt's exact subject/application/current epoch pair by [`SessionAuthority`].
//! The provider ceremony is consumed in the authority's sealed state before the attempt
//! advances. Other factors are still asserted by naming alone. No recovery code is generated
//! or checked against a keyed verifier, no trusted contact is contacted, and no reviewer is
//! identified. What this module enforces is the *shape and bound* of a recovery: distinct
//! factors, mandatory revocation, a quarantine delay, a refusal to upgrade assurance, and a
//! refusal to bind to a profile whose named factors do not meet its requirements. Closing the
//! boundary fully requires a real verifier for each remaining factor, owned outside this crate.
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
        REASON_RECOVERY_PASSKEY_ASSERTION_REQUIRED, REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE,
        REASON_RECOVERY_PASSKEY_EXPIRED, REASON_RECOVERY_PASSKEY_ROUTE_UNREGISTERED,
        REASON_RECOVERY_POLICY_ZERO_FACTORS, REASON_RECOVERY_QUARANTINE_ACTIVE,
        REASON_RECOVERY_QUARANTINE_OVERFLOW, REASON_RECOVERY_STATE_TRANSITION,
        REASON_RECOVERY_USER_VERIFICATION_UNSATISFIED, REASON_SESSION_BINDING_MISMATCH,
        REASON_SESSION_EPOCH_EXHAUSTED,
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
    challenged_user_verification: bool,
    challenged_assertion_expiry: Option<UnixSeconds>,
    challenged_route_fingerprint: Option<String>,
    challenged_application_epoch: Option<SessionEpoch>,
    challenged_binding_epoch: Option<SessionEpoch>,
    quarantine_binding_epoch: Option<SessionEpoch>,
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
            challenged_user_verification: false,
            challenged_assertion_expiry: None,
            challenged_route_fingerprint: None,
            challenged_application_epoch: None,
            challenged_binding_epoch: None,
            quarantine_binding_epoch: None,
            opened_at: now,
            state: RecoveryState::Opened,
        })
    }

    /// Challenge the policy-required independent factors.
    ///
    /// `AdditionalPasskey` requires an admitted provider assertion whose credential was
    /// independently enrolled to this attempt's exact subject/application under the
    /// authority's current epoch pair. Enrollment is never accepted as challenge input.
    /// The authority consumes the provider ceremony in the same accepted transition, so
    /// re-admitting the signed assertion cannot fund another attempt.
    pub fn challenge_factors(
        &self,
        attempt: &mut RecoveryAttempt,
        factors: BTreeSet<RecoveryFactor>,
        passkey_assertion: Option<VerifiedProviderAssertion>,
        authority: &mut SessionAuthority,
        now: UnixSeconds,
    ) -> Result<(), AuthnError> {
        self.require_state(attempt, "opened", now, authority.journal_mut())?;
        // The policy floor is at least one (refused at construction otherwise), so an empty
        // factor set can never satisfy it. The set is a `BTreeSet` of distinct variants, so
        // its cardinality is exactly the count of independent factor classes.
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
                authority.journal_mut(),
            ));
        }

        let needs_passkey = factors.contains(&RecoveryFactor::AdditionalPasskey);
        let mut user_verification = false;
        let mut assertion_expiry = None;
        let mut route_fingerprint = None;
        let mut challenged_application_epoch = None;
        let mut challenged_binding_epoch = None;
        if needs_passkey {
            let Some(verified) = passkey_assertion else {
                return Err(self.refuse_transition(
                    attempt,
                    REASON_RECOVERY_PASSKEY_ASSERTION_REQUIRED,
                    "AdditionalPasskey requires an admitted provider assertion".to_owned(),
                    now,
                    authority.journal_mut(),
                ));
            };
            if verified.require_verified_by_external_verifier().is_err() {
                return Err(self.refuse_transition(
                    attempt,
                    REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
                    "AdditionalPasskey requires a dedicated externally-verified ceremony"
                        .to_owned(),
                    now,
                    authority.journal_mut(),
                ));
            }
            let assertion = verified.assertion();
            if assertion.factor_class != FactorClass::Passkey {
                return Err(self.refuse_transition(
                    attempt,
                    REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
                    format!(
                        "AdditionalPasskey requires a passkey ceremony but assertion exercised {}",
                        assertion.factor_class
                    ),
                    now,
                    authority.journal_mut(),
                ));
            }
            if assertion.application != attempt.application
                || assertion.audience != attempt.application
                || assertion.tenant != attempt.tenant
            {
                return Err(self.refuse_transition(
                    attempt,
                    REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
                    "provider assertion application, audience, or tenant does not match the \
                     recovery attempt"
                        .to_owned(),
                    now,
                    authority.journal_mut(),
                ));
            }
            if now >= assertion.assertion_expiry {
                return Err(self.refuse_transition(
                    attempt,
                    REASON_RECOVERY_PASSKEY_EXPIRED,
                    format!(
                        "passkey assertion expired at {} presented at {now}",
                        assertion.assertion_expiry
                    ),
                    now,
                    authority.journal_mut(),
                ));
            }
            if !authority
                .routes()
                .contains_fingerprint(verified.route_fingerprint())
            {
                return Err(self.refuse_transition(
                    attempt,
                    REASON_RECOVERY_PASSKEY_ROUTE_UNREGISTERED,
                    format!(
                        "passkey route {} is no longer registered",
                        verified.route_fingerprint()
                    ),
                    now,
                    authority.journal_mut(),
                ));
            }
            let epochs = authority.consume_recovery_passkey_challenge(
                &verified,
                &attempt.application,
                &attempt.subject_binding,
                now,
            );
            let (application_epoch, binding_epoch) = match epochs {
                Ok(epochs) => epochs,
                Err(AuthnError::RecoveryRefused {
                    reason_class,
                    detail,
                }) => {
                    return Err(self.refuse_transition(
                        attempt,
                        reason_class,
                        detail,
                        now,
                        authority.journal_mut(),
                    ));
                }
                Err(error) => return Err(error),
            };
            user_verification = assertion.user_verification;
            assertion_expiry = Some(assertion.assertion_expiry);
            route_fingerprint = Some(verified.route_fingerprint().to_owned());
            challenged_application_epoch = Some(application_epoch);
            challenged_binding_epoch = Some(binding_epoch);
        } else if passkey_assertion.is_some() {
            return Err(self.refuse_transition(
                attempt,
                REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
                "a provider assertion was presented but AdditionalPasskey was not named".to_owned(),
                now,
                authority.journal_mut(),
            ));
        }

        attempt.challenged_factors = factors.clone();
        attempt.challenged_user_verification = user_verification;
        attempt.challenged_assertion_expiry = assertion_expiry;
        attempt.challenged_route_fingerprint = route_fingerprint;
        attempt.challenged_application_epoch = challenged_application_epoch;
        attempt.challenged_binding_epoch = challenged_binding_epoch;
        let challenged: Vec<String> = factors.iter().map(|factor| format!("{factor:?}")).collect();
        attempt.state = RecoveryState::FactorsChallenged { factors };
        authority.journal_mut().append(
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
                    attempt.challenged_user_verification.to_string(),
                ),
            ]
            .into(),
        );
        Ok(())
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
        if let (Some(application_epoch), Some(binding_epoch)) = (
            attempt.challenged_application_epoch,
            attempt.challenged_binding_epoch,
        ) {
            let live_application_epoch = authority
                .revocations()
                .application_family_epoch(&attempt.application);
            let live_binding_epoch = authority
                .revocations()
                .binding_family_epoch(&attempt.subject_binding);
            if application_epoch != live_application_epoch
                || binding_epoch != live_binding_epoch
                || authority.revocations().pair_displaces(
                    &attempt.application,
                    &attempt.subject_binding,
                    application_epoch,
                    binding_epoch,
                )
            {
                return Err(self.refuse_transition(
                    attempt,
                    REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE,
                    format!(
                        "challenged passkey epoch pair ({application_epoch}, {binding_epoch}) \
                         is not the live pair ({live_application_epoch}, {live_binding_epoch})"
                    ),
                    now,
                    authority.journal_mut(),
                ));
            }
        }
        let before = authority
            .revocations()
            .binding_family_epoch(&attempt.subject_binding);
        let epoch = authority.revoke_binding_family(
            &attempt.application,
            &attempt.subject_binding,
            RevocationCause::RecoveryQuarantine,
            now,
        );
        if epoch == before {
            return Err(self.refuse_transition(
                attempt,
                REASON_SESSION_EPOCH_EXHAUSTED,
                format!(
                    "binding family is exhausted at epoch {before}; quarantine refuses rather \
                     than saturating a successful cut"
                ),
                now,
                authority.journal_mut(),
            ));
        }
        if attempt.challenged_binding_epoch.is_some() {
            attempt.quarantine_binding_epoch = Some(epoch);
        }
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
    /// A passkey-backed attempt remains bound to the exact epoch pair at challenge and to the
    /// one binding-family cut performed by its own quarantine. Any independent application or
    /// binding cut makes the retained ownership proof stale instead of silently rebasing it.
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
        if let (Some(application_epoch), Some(quarantine_binding_epoch)) = (
            attempt.challenged_application_epoch,
            attempt.quarantine_binding_epoch,
        ) {
            let live_application_epoch = authority
                .revocations()
                .application_family_epoch(&attempt.application);
            let live_binding_epoch = authority
                .revocations()
                .binding_family_epoch(&attempt.subject_binding);
            if application_epoch != live_application_epoch
                || quarantine_binding_epoch != live_binding_epoch
                || authority.revocations().pair_displaces(
                    &attempt.application,
                    &attempt.subject_binding,
                    application_epoch,
                    quarantine_binding_epoch,
                )
            {
                return Err(self.refuse_transition(
                    attempt,
                    REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE,
                    format!(
                        "passkey recovery expected post-quarantine epoch pair \
                         ({application_epoch}, {quarantine_binding_epoch}) but the live pair is \
                         ({live_application_epoch}, {live_binding_epoch})"
                    ),
                    now,
                    authority.journal_mut(),
                ));
            }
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

        let user_verification_established = attempt.challenged_user_verification;
        if let Some(expiry) = attempt.challenged_assertion_expiry
            && now >= expiry
        {
            return Err(self.refuse_transition(
                attempt,
                REASON_RECOVERY_PASSKEY_EXPIRED,
                format!("retained passkey proof expired at {expiry}, presented at {now}"),
                now,
                authority.journal_mut(),
            ));
        }
        if let Some(fingerprint) = attempt.challenged_route_fingerprint.clone()
            && !authority.routes().contains_fingerprint(&fingerprint)
        {
            return Err(self.refuse_transition(
                attempt,
                REASON_RECOVERY_PASSKEY_ROUTE_UNREGISTERED,
                format!("passkey route {fingerprint} is no longer registered"),
                now,
                authority.journal_mut(),
            ));
        }

        // Finding 2: recovery must not bind itself to a profile whose declared requirements
        // it cannot meet. Presence-only never satisfies a UV-required profile, even when
        // AdditionalPasskey was named.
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
        let application_epoch = authority
            .revocations()
            .application_family_epoch(&attempt.application);
        let binding_epoch = authority
            .revocations()
            .binding_family_epoch(&attempt.subject_binding);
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
            application_epoch,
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
        let mut authority = authority_for(&signer);
        let passkey = assertion();
        authority
            .enroll_recovery_passkey(
                &binding(),
                passkey.provider_namespace,
                passkey.issuer,
                passkey.credential_handle,
                UnixSeconds::new(1_000),
            )
            .unwrap();
        World {
            ceremony: ceremony(delay, required),
            authority,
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

    fn recovery_passkey_document(
        ceremony: &str,
        credential: &str,
    ) -> crate::provider::ProviderAssertion {
        let mut passkey = assertion();
        passkey.ceremony = CeremonyId::new(ceremony).unwrap();
        passkey.credential_handle = crate::domain::CredentialHandle::new(credential).unwrap();
        passkey.authenticated_at = OPEN_AT;
        passkey.assertion_expiry = UnixSeconds::new(OPEN_AT.as_u64() + 10_000);
        passkey
    }

    fn admit_recovery_passkey(
        passkey: &crate::provider::ProviderAssertion,
        at: UnixSeconds,
    ) -> crate::provider::VerifiedProviderAssertion {
        accept_assertion(&route(), passkey, at)
    }

    fn recovery_passkey_assertion() -> crate::provider::VerifiedProviderAssertion {
        admit_recovery_passkey(
            &recovery_passkey_document("recovery.passkey.001", "credential.aaa-001"),
            OPEN_AT,
        )
    }

    fn challenge(
        world: &mut World,
        attempt: &mut RecoveryAttempt,
        factors: BTreeSet<RecoveryFactor>,
    ) -> Result<(), AuthnError> {
        let passkey = if factors.contains(&RecoveryFactor::AdditionalPasskey) {
            Some(recovery_passkey_assertion())
        } else {
            None
        };
        world
            .ceremony
            .challenge_factors(attempt, factors, passkey, &mut world.authority, OPEN_AT)
    }

    /// challenge + quarantine: the two transitions every restoration test needs behind it.
    fn quarantine(
        world: &mut World,
        attempt: &mut RecoveryAttempt,
        factors: BTreeSet<RecoveryFactor>,
    ) {
        challenge(world, attempt, factors).unwrap();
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
                    BTreeSet::from([RecoveryFactor::PreEnrolledRecoveryCode]),
                    None,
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
                factors(),
                None,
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
    fn additional_passkey_without_an_admitted_assertion_cannot_be_challenged() {
        let mut world = world(0, 1);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        let error = world
            .ceremony
            .challenge_factors(
                &mut attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                None,
                &mut world.authority,
                OPEN_AT,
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
        world
            .ceremony
            .challenge_factors(
                &mut attempt,
                BTreeSet::from([RecoveryFactor::TrustedContact]),
                None,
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
                AuthnEventKind::RecoveryPasskeyEnrolled,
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
        assert_eq!(issued.claim.binding_epoch, SessionEpoch::new(1));
        assert_eq!(issued.claim.application_epoch, SessionEpoch::GENESIS);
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
    fn a_passkey_recovery_refuses_an_independent_epoch_cut_during_quarantine() {
        let mut world = world(0, 2);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(&mut world, &mut attempt, user_verifying_factors());
        assert_eq!(
            world
                .authority
                .revocations()
                .binding_family_epoch(binding().handle()),
            SessionEpoch::new(1)
        );

        // The passkey proved ownership at genesis and recovery's own quarantine accounts for
        // exactly one cut. A second cut is independent invalidation, not an epoch to rebase onto.
        world.authority.record_compromise(
            binding().application(),
            binding().handle(),
            None,
            OPEN_AT,
        );
        let error = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-8",
            OPEN_AT,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE,
                ..
            }
        ));
        assert!(world.authority.store().is_empty());
        assert_eq!(attempt.state().tag(), "quarantined");
    }

    fn presence_passkey_assertion() -> crate::provider::VerifiedProviderAssertion {
        let route = crate::provider::fixture::presence_route();
        let mut passkey = assertion();
        passkey.ceremony = CeremonyId::new("recovery.passkey.presence").unwrap();
        passkey.authenticated_at = OPEN_AT;
        passkey.assertion_expiry = UnixSeconds::new(OPEN_AT.as_u64() + 10_000);
        passkey.user_verification = false;
        crate::provider::fixture::accept_assertion(&route, &passkey, OPEN_AT)
    }

    #[test]
    fn remediation_sec_03_presence_only_passkey_never_satisfies_uv_required_profile() {
        let mut world = world(0, 1);
        world
            .authority
            .register_route(crate::provider::fixture::presence_route());
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        world
            .ceremony
            .challenge_factors(
                &mut attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(presence_passkey_assertion()),
                &mut world.authority,
                OPEN_AT,
            )
            .unwrap();
        world
            .ceremony
            .quarantine(&mut attempt, &mut world.authority, OPEN_AT)
            .unwrap();
        let error = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "ceremony.recovery-presence-uv",
            OPEN_AT,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_USER_VERIFICATION_UNSATISFIED,
                ..
            }
        ));
        let restored = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY_PRESENCE,
            "ceremony.recovery-presence-uv",
            OPEN_AT,
        )
        .unwrap();
        assert!(
            !restored
                .control_facts()
                .contains(&crate::fact::AccountControlFact::UserVerificationObserved)
        );
    }

    #[test]
    fn remediation_sec_03_uv_proven_passkey_may_restore_uv_profile() {
        let mut world = world(0, 1);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        quarantine(
            &mut world,
            &mut attempt,
            BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
        );
        assert!(
            restore(
                &mut world,
                &mut attempt,
                PROFILE_RECOVERY,
                "ceremony.recovery-uv-ok",
                OPEN_AT,
            )
            .is_ok()
        );
        assert!(
            matches!(
                restore(
                    &mut world,
                    &mut attempt,
                    PROFILE_RECOVERY,
                    "ceremony.recovery-uv-reuse",
                    OPEN_AT,
                )
                .unwrap_err(),
                AuthnError::RecoveryRefused {
                    reason_class: REASON_RECOVERY_ATTEMPT_TERMINAL,
                    ..
                }
            ),
            "a spent recovery proof cannot be promoted again at restore-control"
        );
    }

    #[test]
    fn remediation_sec_03_rejects_foreign_unknown_and_stale_recovery_passkeys() {
        // A credential enrolled to another subject in the same application cannot be
        // relabelled as the recovering subject by choosing that subject's attempt.
        let mut foreign_world = world(0, 1);
        let other = SubjectBinding::new(
            ratahq_engine::SubjectId::new("another-human").unwrap(),
            binding().application().clone(),
        );
        let foreign_document =
            recovery_passkey_document("recovery.passkey.foreign", "credential.foreign");
        foreign_world
            .authority
            .enroll_recovery_passkey(
                &other,
                foreign_document.provider_namespace.clone(),
                foreign_document.issuer.clone(),
                foreign_document.credential_handle.clone(),
                UnixSeconds::new(OPEN_AT.as_u64() - 1),
            )
            .unwrap();
        let mut foreign_attempt = opened(&mut foreign_world, PROFILE_PASSKEY);
        let error = foreign_world
            .ceremony
            .challenge_factors(
                &mut foreign_attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(admit_recovery_passkey(&foreign_document, OPEN_AT)),
                &mut foreign_world.authority,
                OPEN_AT,
            )
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: crate::error::REASON_RECOVERY_PASSKEY_OWNER_MISMATCH,
                ..
            }
        ));
        assert_eq!(foreign_attempt.state().tag(), "opened");
        let mut rightful_attempt = foreign_world
            .ceremony
            .open(
                attempt_id("recovery.foreign-owner"),
                &other,
                tenant(),
                profile_id(PROFILE_PASSKEY),
                &mut foreign_world.authority,
                OPEN_AT,
            )
            .unwrap();
        foreign_world
            .ceremony
            .challenge_factors(
                &mut rightful_attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(admit_recovery_passkey(&foreign_document, OPEN_AT)),
                &mut foreign_world.authority,
                OPEN_AT,
            )
            .unwrap();
        assert_eq!(
            foreign_world
                .authority
                .revocations()
                .binding_family_epoch(binding().handle()),
            SessionEpoch::GENESIS
        );

        // Merely possessing a valid provider assertion for an unknown credential establishes
        // no recovery ownership.
        let mut unknown_world = world(0, 1);
        let mut unknown_attempt = opened(&mut unknown_world, PROFILE_PASSKEY);
        let unknown_document =
            recovery_passkey_document("recovery.passkey.unknown", "credential.unknown");
        let error = unknown_world
            .ceremony
            .challenge_factors(
                &mut unknown_attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(admit_recovery_passkey(&unknown_document, OPEN_AT)),
                &mut unknown_world.authority,
                OPEN_AT,
            )
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: crate::error::REASON_RECOVERY_PASSKEY_NOT_ENROLLED,
                ..
            }
        ));
        assert_eq!(unknown_attempt.state().tag(), "opened");

        // Even a credential genuinely enrolled to the same subject in another application
        // cannot cross the attempt's application boundary.
        let mut application_world = world(0, 1);
        let foreign_application = ApplicationId::new("foreign-application").unwrap();
        let foreign_application_binding = SubjectBinding::new(
            ratahq_engine::SubjectId::new("canonical-subject-0001").unwrap(),
            foreign_application.clone(),
        );
        let mut foreign_route_wire: crate::provider::ProviderRouteWire = route().into();
        foreign_route_wire.application = foreign_application.clone();
        foreign_route_wire.audience = foreign_application.clone();
        let foreign_route = crate::provider::ProviderRoute::new(foreign_route_wire).unwrap();
        application_world
            .authority
            .register_route(foreign_route.clone());
        let mut foreign_application_document =
            recovery_passkey_document("recovery.passkey.foreign-app", "credential.foreign-app");
        foreign_application_document.application = foreign_application.clone();
        foreign_application_document.audience = foreign_application;
        application_world
            .authority
            .enroll_recovery_passkey(
                &foreign_application_binding,
                foreign_application_document.provider_namespace.clone(),
                foreign_application_document.issuer.clone(),
                foreign_application_document.credential_handle.clone(),
                UnixSeconds::new(OPEN_AT.as_u64() - 1),
            )
            .unwrap();
        let mut application_attempt = opened(&mut application_world, PROFILE_PASSKEY);
        let error = application_world
            .ceremony
            .challenge_factors(
                &mut application_attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(accept_assertion(
                    &foreign_route,
                    &foreign_application_document,
                    OPEN_AT,
                )),
                &mut application_world.authority,
                OPEN_AT,
            )
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ASSERTION_MISMATCH,
                ..
            }
        ));
        assert_eq!(application_attempt.state().tag(), "opened");

        // Enrollment belongs to an exact authority epoch pair. A cut before challenge
        // invalidates it without allowing the caller to restamp the current epoch.
        let mut stale_world = world(0, 1);
        stale_world.authority.record_compromise(
            binding().application(),
            binding().handle(),
            None,
            UnixSeconds::new(OPEN_AT.as_u64() - 1),
        );
        let mut stale_attempt = opened(&mut stale_world, PROFILE_PASSKEY);
        let error = stale_world
            .ceremony
            .challenge_factors(
                &mut stale_attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(recovery_passkey_assertion()),
                &mut stale_world.authority,
                OPEN_AT,
            )
            .unwrap_err();
        assert!(matches!(
            error,
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ENROLLMENT_STALE,
                ..
            }
        ));
        assert_eq!(stale_attempt.state().tag(), "opened");
    }

    #[test]
    fn remediation_sec_03_consumes_a_provider_ceremony_across_attempts_and_restore() {
        let mut world = world(0, 1);
        let document = recovery_passkey_document("recovery.passkey.replayed", "credential.aaa-001");
        let mut first = open_attempt(&mut world, "recovery.replay.1", PROFILE_PASSKEY).unwrap();
        world
            .ceremony
            .challenge_factors(
                &mut first,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(admit_recovery_passkey(&document, OPEN_AT)),
                &mut world.authority,
                OPEN_AT,
            )
            .unwrap();

        let mut second = open_attempt(&mut world, "recovery.replay.2", PROFILE_PASSKEY).unwrap();
        let replay = world
            .ceremony
            .challenge_factors(
                &mut second,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(admit_recovery_passkey(&document, OPEN_AT)),
                &mut world.authority,
                OPEN_AT,
            )
            .unwrap_err();
        assert!(matches!(
            replay,
            AuthnError::RecoveryRefused {
                reason_class: crate::error::REASON_RECOVERY_PASSKEY_CEREMONY_REPLAYED,
                ..
            }
        ));

        let snapshot_signer =
            crate::authority_snapshot::AuthoritySnapshotSigner::from_custody_secret([0x39; 32]);
        let verifying =
            crate::authority_snapshot::AuthoritySnapshotVerifyingKey::from_configured_hex(
                &snapshot_signer.verification_key_hex(),
            )
            .unwrap();
        let sealed = world.authority.seal(&snapshot_signer).unwrap();
        world.authority =
            crate::session::SessionAuthority::restore_sealed(&sealed, &verifying).unwrap();
        world.ceremony = ceremony(0, 1);

        let mut third = open_attempt(&mut world, "recovery.replay.3", PROFILE_PASSKEY).unwrap();
        let replay_after_restore = world
            .ceremony
            .challenge_factors(
                &mut third,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(admit_recovery_passkey(&document, OPEN_AT)),
                &mut world.authority,
                OPEN_AT,
            )
            .unwrap_err();
        assert!(matches!(
            replay_after_restore,
            AuthnError::RecoveryRefused {
                reason_class: crate::error::REASON_RECOVERY_PASSKEY_CEREMONY_REPLAYED,
                ..
            }
        ));
        assert_eq!(second.state().tag(), "opened");
        assert_eq!(third.state().tag(), "opened");
    }

    #[test]
    fn remediation_sec_03_legitimate_owner_recovery_restores_and_issues_exactly_once() {
        let mut world = world(0, 1);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        challenge(
            &mut world,
            &mut attempt,
            BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
        )
        .unwrap();

        // Restart after challenge: both trusted enrollment and ceremony consumption are
        // sealed, while the valid in-flight attempt can still complete.
        let snapshot_signer =
            crate::authority_snapshot::AuthoritySnapshotSigner::from_custody_secret([0x3a; 32]);
        let verifying =
            crate::authority_snapshot::AuthoritySnapshotVerifyingKey::from_configured_hex(
                &snapshot_signer.verification_key_hex(),
            )
            .unwrap();
        let sealed = world.authority.seal(&snapshot_signer).unwrap();
        world.authority =
            crate::session::SessionAuthority::restore_sealed(&sealed, &verifying).unwrap();

        world
            .ceremony
            .quarantine(&mut attempt, &mut world.authority, OPEN_AT)
            .unwrap();
        let restored = restore(
            &mut world,
            &mut attempt,
            PROFILE_RECOVERY,
            "recovery.passkey.001",
            OPEN_AT,
        )
        .unwrap();
        let issued = world
            .authority
            .issue(&world.signer, &restored, session_id(0x79), OPEN_AT)
            .unwrap();

        // Restart after issuance preserves the first session and the fact spend.
        let sealed = world.authority.seal(&snapshot_signer).unwrap();
        world.authority =
            crate::session::SessionAuthority::restore_sealed(&sealed, &verifying).unwrap();
        assert!(world.authority.verify(&issued.session_id, OPEN_AT).is_ok());
        let replay = world
            .authority
            .issue(&world.signer, &restored, session_id(0x7a), OPEN_AT)
            .unwrap_err();
        assert!(matches!(
            replay,
            AuthnError::SessionIssueRefused {
                reason_class: crate::error::REASON_SESSION_FACT_REPLAYED,
                ..
            }
        ));
        assert_eq!(world.authority.store().len(), 1);
    }

    #[test]
    fn remediation_sec_03_expired_and_withdrawn_passkey_proofs_refuse_at_restore() {
        let mut expired_world = world(0, 1);
        let mut expired_attempt = opened(&mut expired_world, PROFILE_PASSKEY);
        let mut expired_document =
            recovery_passkey_document("recovery.passkey.expired", "credential.aaa-001");
        expired_document.assertion_expiry = UnixSeconds::new(OPEN_AT.as_u64() + 1);
        expired_world
            .ceremony
            .challenge_factors(
                &mut expired_attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                Some(admit_recovery_passkey(&expired_document, OPEN_AT)),
                &mut expired_world.authority,
                OPEN_AT,
            )
            .unwrap();
        expired_world
            .ceremony
            .quarantine(&mut expired_attempt, &mut expired_world.authority, OPEN_AT)
            .unwrap();
        assert!(matches!(
            restore(
                &mut expired_world,
                &mut expired_attempt,
                PROFILE_RECOVERY,
                "ceremony.recovery-expired",
                UnixSeconds::new(OPEN_AT.as_u64() + 2),
            )
            .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_EXPIRED,
                ..
            }
        ));

        let mut withdrawn_world = world(0, 1);
        let mut withdrawn_attempt = opened(&mut withdrawn_world, PROFILE_PASSKEY);
        quarantine(
            &mut withdrawn_world,
            &mut withdrawn_attempt,
            BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
        );
        let fingerprint = route().fingerprint();
        assert!(withdrawn_world.authority.withdraw_route(&fingerprint));
        assert!(matches!(
            restore(
                &mut withdrawn_world,
                &mut withdrawn_attempt,
                PROFILE_RECOVERY,
                "ceremony.recovery-withdrawn",
                OPEN_AT,
            )
            .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_PASSKEY_ROUTE_UNREGISTERED,
                ..
            }
        ));
    }
}
