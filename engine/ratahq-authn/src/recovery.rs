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
//! 1. **Recovery revokes.** [`RecoveryCeremony::quarantine`] takes `&mut RevocationState`
//!    and advances the subject binding's epoch. There is no path from `factors-challenged`
//!    to `control-restored` that skips it, so a recovery cannot leave a pre-recovery
//!    session alive.
//! 2. **Recovery never upgrades assurance.** [`RecoveryCeremony::restore_control`] refuses
//!    any profile stronger than *both* the pre-recovery profile and the catalog's declared
//!    recovery ceiling. A weaker profile is permitted; a stronger one is a refusal, never a
//!    silent clamp, so the caller learns that what it asked for did not happen.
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

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{
    assurance::AssuranceCatalog,
    domain::{
        ApplicationId, AssuranceProfileId, CeremonyId, ProviderNamespaceId, RecoveryAttemptId,
        SessionEpoch, SubjectBinding, SubjectBindingHandle, TenantId, UnixSeconds,
    },
    error::{
        AuthnError, REASON_RECOVERY_ASSURANCE_UPGRADE, REASON_RECOVERY_ATTEMPT_TERMINAL,
        REASON_RECOVERY_POLICY_ZERO_FACTORS, REASON_RECOVERY_QUARANTINE_ACTIVE,
        REASON_RECOVERY_QUARANTINE_OVERFLOW, REASON_RECOVERY_STATE_TRANSITION,
        REASON_SESSION_BINDING_MISMATCH,
    },
    fact::AuthenticationFact,
    journal::{AuthnEventKind, AuthnJournal},
    session::{RevocationCause, RevocationState, SessionAuthority},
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
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecoveryCeremony {
    policy: RecoveryPolicy,
    catalog: AssuranceCatalog,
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
        Ok(Self { policy, catalog })
    }

    pub fn policy(&self) -> &RecoveryPolicy {
        &self.policy
    }

    /// Open an attempt. The pre-recovery profile must be a declared one: recovery is
    /// bounded relative to something real, never relative to an unknown name.
    pub fn open(
        &self,
        attempt: RecoveryAttemptId,
        binding: &SubjectBinding,
        tenant: TenantId,
        pre_recovery_profile: AssuranceProfileId,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> Result<RecoveryAttempt, AuthnError> {
        self.catalog.resolve(&pre_recovery_profile)?;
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
    pub fn challenge_factors(
        &self,
        attempt: &mut RecoveryAttempt,
        factors: BTreeSet<RecoveryFactor>,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> Result<(), AuthnError> {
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
        attempt.state = RecoveryState::FactorsChallenged { factors };
        Ok(())
    }

    /// Enter quarantine. This is where recovery revokes: the subject binding's session
    /// epoch advances, so every session issued before this instant is displaced.
    ///
    /// The `&mut RevocationState` in the signature is the enforcement: quarantine is the
    /// only route to restoration, and quarantine cannot be performed without the live
    /// revocation state it advances.
    pub fn quarantine(
        &self,
        attempt: &mut RecoveryAttempt,
        authority: &SessionAuthority,
        revocations: &mut RevocationState,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> Result<SessionEpoch, AuthnError> {
        self.require_state(attempt, "factors-challenged", now, journal)?;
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
                journal,
            ));
        };
        let epoch = authority.revoke_binding_family(
            &attempt.application,
            &attempt.subject_binding,
            RevocationCause::RecoveryQuarantine,
            revocations,
            now,
            journal,
        );
        attempt.state = RecoveryState::Quarantined { until };
        journal.append(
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
    pub fn restore_control(
        &self,
        attempt: &mut RecoveryAttempt,
        binding: &SubjectBinding,
        requested_profile: AssuranceProfileId,
        ceremony: CeremonyId,
        now: UnixSeconds,
        journal: &mut AuthnJournal,
    ) -> Result<AuthenticationFact, AuthnError> {
        self.require_state(attempt, "quarantined", now, journal)?;
        if binding.handle() != &attempt.subject_binding
            || binding.application() != &attempt.application
        {
            return Err(self.refuse_transition(
                attempt,
                REASON_SESSION_BINDING_MISMATCH,
                "the supplied binding is not the attempt's subject binding".to_owned(),
                now,
                journal,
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
                journal,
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
                journal,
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
        );
        attempt.state = RecoveryState::ControlRestored {
            established_profile: requested_profile.clone(),
        };
        journal.append(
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
            NAMESPACE_RECOVERY, PROFILE_PASSKEY, PROFILE_PROVIDER, PROFILE_RECOVERY, catalog,
            namespace, profile_id,
        },
        fact::fixture::{binding, fact},
        provider::fixture::tenant,
        session::{
            SessionId, SessionStore,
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

    fn factors() -> BTreeSet<RecoveryFactor> {
        BTreeSet::from([
            RecoveryFactor::PreEnrolledRecoveryCode,
            RecoveryFactor::DelayedManualReview,
        ])
    }

    struct World {
        ceremony: RecoveryCeremony,
        authority: crate::session::SessionAuthority,
        signer: crate::session::SessionSigner,
        store: SessionStore,
        revocations: RevocationState,
        journal: AuthnJournal,
    }

    fn world(delay: u64, required: usize) -> World {
        let signer = signer("primary", KEY_ID);
        World {
            ceremony: ceremony(delay, required),
            authority: authority_for(&signer),
            signer,
            store: SessionStore::new(),
            revocations: RevocationState::new(),
            journal: AuthnJournal::new(),
        }
    }

    fn issue(world: &mut World, byte: u8) -> crate::session::IssuedSession {
        world
            .authority
            .issue(
                &world.signer,
                &fact(),
                session_id(byte),
                &mut world.store,
                &world.revocations,
                UnixSeconds::new(1_010),
                &mut world.journal,
            )
            .unwrap()
    }

    fn opened(world: &mut World, pre: &str) -> RecoveryAttempt {
        world
            .ceremony
            .open(
                attempt_id("recovery.0001"),
                &binding(),
                tenant(),
                profile_id(pre),
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap()
    }

    #[test]
    fn recovery_revokes_every_existing_session_of_the_subject() {
        let mut world = world(0, 2);
        let first = issue(&mut world, 0x01);
        let second = issue(&mut world, 0x02);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        world
            .ceremony
            .challenge_factors(&mut attempt, factors(), OPEN_AT, &mut world.journal)
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();

        for issued in [&first, &second] {
            assert_eq!(
                world
                    .authority
                    .verify(
                        &issued.session_id,
                        &mut world.store,
                        &world.revocations,
                        UnixSeconds::new(5_100),
                        &mut world.journal
                    )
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
        world
            .ceremony
            .challenge_factors(&mut attempt, factors(), OPEN_AT, &mut world.journal)
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();

        // Both stronger profiles are refused: the ceiling bounds the strongest, and the
        // pre-recovery profile bounds it again.
        for stronger in [PROFILE_PASSKEY, PROFILE_PROVIDER] {
            let error = world
                .ceremony
                .restore_control(
                    &mut attempt,
                    &binding(),
                    profile_id(stronger),
                    CeremonyId::new("ceremony.recovery-1").unwrap(),
                    OPEN_AT,
                    &mut world.journal,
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
        let restored = world
            .ceremony
            .restore_control(
                &mut attempt,
                &binding(),
                profile_id(PROFILE_RECOVERY),
                CeremonyId::new("ceremony.recovery-1").unwrap(),
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        assert!(restored.is_recovery_established());
        assert_eq!(restored.assurance_profile().as_str(), PROFILE_RECOVERY);
    }

    #[test]
    fn a_recovery_bounded_by_a_stronger_pre_recovery_profile_still_stops_at_the_ceiling() {
        let mut world = world(0, 1);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        world
            .ceremony
            .challenge_factors(
                &mut attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        // The subject held the strongest profile before, but the ceiling still binds.
        assert!(matches!(
            world
                .ceremony
                .restore_control(
                    &mut attempt,
                    &binding(),
                    profile_id(PROFILE_PASSKEY),
                    CeremonyId::new("ceremony.recovery-2").unwrap(),
                    OPEN_AT,
                    &mut world.journal,
                )
                .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_ASSURANCE_UPGRADE,
                ..
            }
        ));
    }

    #[test]
    fn the_recovery_state_machine_permits_only_its_declared_transitions() {
        let mut world = world(600, 2);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);

        // Quarantine before challenging refuses.
        assert!(matches!(
            world
                .ceremony
                .quarantine(
                    &mut attempt,
                    &world.authority,
                    &mut world.revocations,
                    OPEN_AT,
                    &mut world.journal
                )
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
                    OPEN_AT,
                    &mut world.journal
                )
                .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_STATE_TRANSITION,
                ..
            }
        ));

        world
            .ceremony
            .challenge_factors(&mut attempt, factors(), OPEN_AT, &mut world.journal)
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();

        // Restoration before the quarantine delay elapses refuses.
        assert!(matches!(
            world
                .ceremony
                .restore_control(
                    &mut attempt,
                    &binding(),
                    profile_id(PROFILE_RECOVERY),
                    CeremonyId::new("ceremony.recovery-3").unwrap(),
                    UnixSeconds::new(5_100),
                    &mut world.journal,
                )
                .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_RECOVERY_QUARANTINE_ACTIVE,
                ..
            }
        ));

        world
            .ceremony
            .restore_control(
                &mut attempt,
                &binding(),
                profile_id(PROFILE_RECOVERY),
                CeremonyId::new("ceremony.recovery-3").unwrap(),
                UnixSeconds::new(5_600),
                &mut world.journal,
            )
            .unwrap();

        // A terminal attempt never resumes or reruns.
        for reused in [
            world
                .ceremony
                .challenge_factors(
                    &mut attempt,
                    factors(),
                    UnixSeconds::new(5_700),
                    &mut world.journal,
                )
                .unwrap_err(),
            world
                .ceremony
                .restore_control(
                    &mut attempt,
                    &binding(),
                    profile_id(PROFILE_RECOVERY),
                    CeremonyId::new("ceremony.recovery-4").unwrap(),
                    UnixSeconds::new(5_700),
                    &mut world.journal,
                )
                .unwrap_err(),
        ] {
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
        world
            .ceremony
            .challenge_factors(
                &mut attempt,
                BTreeSet::from([RecoveryFactor::TrustedContact]),
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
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
                    OPEN_AT,
                    &mut world.journal,
                )
                .unwrap_err(),
            AuthnError::RecoveryRefused {
                reason_class: REASON_SESSION_BINDING_MISMATCH,
                ..
            }
        ));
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
        // must not carry UserVerificationObserved, and the recovered session must still be
        // issuable and bounded.
        let mut world = world(0, 2);
        let mut attempt = opened(&mut world, PROFILE_PASSKEY);
        world
            .ceremony
            .challenge_factors(
                &mut attempt,
                BTreeSet::from([
                    RecoveryFactor::PreEnrolledRecoveryCode,
                    RecoveryFactor::DelayedManualReview,
                ]),
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        let restored = world
            .ceremony
            .restore_control(
                &mut attempt,
                &binding(),
                profile_id(PROFILE_RECOVERY),
                CeremonyId::new("ceremony.recovery-uv").unwrap(),
                OPEN_AT,
                &mut world.journal,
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
        world
            .ceremony
            .challenge_factors(
                &mut attempt,
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        let restored = world
            .ceremony
            .restore_control(
                &mut attempt,
                &binding(),
                profile_id(PROFILE_RECOVERY),
                CeremonyId::new("ceremony.recovery-uv2").unwrap(),
                OPEN_AT,
                &mut world.journal,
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
                BTreeSet::from([RecoveryFactor::AdditionalPasskey]),
                UnixSeconds::new(u64::MAX - 5),
                &mut world.journal,
            )
            .unwrap();
        let error = world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                UnixSeconds::new(u64::MAX - 5),
                &mut world.journal,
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
                    OPEN_AT,
                    &mut world.journal,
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
        world
            .ceremony
            .challenge_factors(&mut attempt, factors(), OPEN_AT, &mut world.journal)
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        world
            .ceremony
            .restore_control(
                &mut attempt,
                &binding(),
                profile_id(PROFILE_RECOVERY),
                CeremonyId::new("ceremony.recovery-6").unwrap(),
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        assert_eq!(
            world.journal.kinds(),
            vec![
                AuthnEventKind::RecoveryOpened,
                AuthnEventKind::SessionFamilyRevoked,
                AuthnEventKind::RecoveryQuarantined,
                AuthnEventKind::RecoveryControlRestored,
            ]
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
        world
            .ceremony
            .challenge_factors(&mut attempt, factors(), OPEN_AT, &mut world.journal)
            .unwrap();
        world
            .ceremony
            .quarantine(
                &mut attempt,
                &world.authority,
                &mut world.revocations,
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();
        let restored = world
            .ceremony
            .restore_control(
                &mut attempt,
                &binding(),
                profile_id(PROFILE_RECOVERY),
                CeremonyId::new("ceremony.recovery-7").unwrap(),
                OPEN_AT,
                &mut world.journal,
            )
            .unwrap();

        let issued = world
            .authority
            .issue(
                &world.signer,
                &restored,
                SessionId::from_csprng_bytes([0x77; 32]),
                &mut world.store,
                &world.revocations,
                OPEN_AT,
                &mut world.journal,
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
                .verify(
                    &issued.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(5_100),
                    &mut world.journal
                )
                .is_ok()
        );
        // And the pre-recovery session is still displaced.
        assert!(
            world
                .authority
                .verify(
                    &pre_recovery.session_id,
                    &mut world.store,
                    &world.revocations,
                    UnixSeconds::new(5_100),
                    &mut world.journal
                )
                .is_err()
        );
    }
}
