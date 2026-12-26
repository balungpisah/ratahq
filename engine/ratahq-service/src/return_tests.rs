//! The return of an account through the service: the proposal, the notice, the objection, the
//! person's own sign-in, and what a restored backup makes of each. The scenarios in
//! [`durable`] run in memory and, by name from `postgres-gate.sh`, in PostgreSQL.

use pretty_assertions::assert_eq;
use ratahq_identity::{
    BindingTransition, LeaveDecision, MembershipState, PersonCheck, ReturnContact, ReturnGround,
    ReturnHold, StepUpAction,
    account_return::{RETURN_USE_SECONDS, RETURN_WAIT_SECONDS},
    domain::BindingId,
};

use super::*;
use crate::{
    consumer::{
        CompleteRecoveryCommand, CompromisePersonCommand, DecideReturnCommand,
        IdentityProposalView, IdentityReturnNotice, IdentityReturnView, ProposeReturnCommand,
        ReturnConfirmation,
    },
    persistence::subject::{IssuedSubjectSession, ReturnSignIn},
    removals::RemovalsSettled,
};

#[path = "return_history_tests.rs"]
mod history;
#[path = "return_restore_tests.rs"]
mod restore;

const HOUR: u64 = 60 * 60;
const YEAR: u64 = 365 * 24 * HOUR;
const THIRD: (&str, &str, u8) = (
    "client-adjudicator-three-write-path",
    "adjudicator-three-key",
    31,
);
/// The provider account alice comes back with.
const NEW: &str = "sub-alice-new";
/// Holds the membership declared in the second further application.
const DECLARED_PERSON: &str = "enr-00000000000000000000000000000001";

fn wall() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Where the service keeps its state, and how a backup of it is made.
trait Backend {
    type Store: ratahq_store::Store + Clone + 'static;
    async fn fresh(&self) -> Database<Self::Store>;
    async fn copy(&self, from: &Database<Self::Store>) -> Database<Self::Store>;
    /// Every row as text. Empty in memory, where the scenario reads the register's rows.
    async fn dump(&self, database: &Database<Self::Store>) -> String;
    /// Remove every database made so far.
    async fn clear(&self);
}

#[derive(Clone)]
struct Database<S> {
    store: S,
    /// Of PostgreSQL only.
    schema: String,
}

struct Memory;

impl Backend for Memory {
    type Store = InMemoryStore;

    async fn fresh(&self) -> Database<InMemoryStore> {
        Database {
            store: InMemoryStore::new(),
            schema: String::new(),
        }
    }

    async fn copy(&self, from: &Database<InMemoryStore>) -> Database<InMemoryStore> {
        Database {
            store: from.store.detached_copy_for_test(),
            schema: String::new(),
        }
    }

    async fn dump(&self, _: &Database<InMemoryStore>) -> String {
        String::new()
    }

    async fn clear(&self) {}
}

fn session_of(service: &PersistedService<impl ratahq_store::Store>) -> &IdentityRegister {
    service.service().identity()
}

/// Alice and bob signed up at the RataHQ level, alice holds a product's membership besides, and
/// three adjudicators. The clock is real and four days back, so that a wait fits before now.
struct World<'b, B: Backend> {
    backend: &'b B,
    database: Database<B::Store>,
    service: PersistedService<B::Store>,
    path: std::path::PathBuf,
    /// The others use this world's list.
    owns_list: bool,
    at: u64,
    first: String,
    second: String,
    third: String,
    product: ratahq_identity::MembershipId,
}

static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next() -> u64 {
    SEQUENCE.fetch_add(1, Ordering::Relaxed)
}

fn fresh_key() -> String {
    key(&format!("return-{}", next()))
}

async fn token_at<S: ratahq_store::Store>(
    service: &mut PersistedService<S>,
    (client, kid, seed): (&str, &str, u8),
    at: u64,
) -> String {
    use ed25519_dalek::Signer as _;
    let sequence = next();
    let input = format!(
        "{}.{}",
        base64url(format!(r#"{{"alg":"EdDSA","kid":"{kid}","typ":"JWT"}}"#).as_bytes()),
        base64url(
            format!(
                r#"{{"iss":"{client}","sub":"{client}","aud":"https://api.ratahq.test/v1/token","iat":{at},"exp":{},"jti":"return-jti-{sequence}"}}"#,
                at + 120
            )
            .as_bytes()
        )
    );
    let signature = signing_key(seed).sign(input.as_bytes());
    let mut entropy = [0xA7; 32];
    entropy[..8].copy_from_slice(&sequence.to_be_bytes());
    service
        .exchange_client_assertion(
            crate::client_auth::ClientAssertionRequest {
                client_id: client,
                client_assertion_type: crate::client_auth::CLIENT_ASSERTION_TYPE,
                client_assertion: &format!("{input}.{}", base64url(&signature.to_bytes())),
            },
            crate::client_auth::TokenEntropy::from_csprng(entropy).unwrap(),
            at,
        )
        .await
        .unwrap()
        .access_token
}

fn id_token_at(sub: &str, at: u64) -> String {
    use ed25519_dalek::Signer as _;
    let input = format!(
        "{}.{}",
        base64url(br#"{"alg":"EdDSA","kid":"login-key","typ":"JWT"}"#),
        base64url(
            serde_json::json!({
                "iss": "https://issuer.example",
                "aud": "client-1",
                "sub": sub,
                "iat": at - 5,
                "exp": at + 300,
                "auth_time": at - 10,
                "nonce": LOGIN_NONCE,
            })
            .to_string()
            .as_bytes()
        )
    );
    let signature = signing_key(LOGIN_SEED).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

fn through(id_token: &str) -> ReturnSignIn<'_> {
    ReturnSignIn {
        application: CONSUMER_APPLICATION,
        route: LOGIN_ROUTE,
        id_token,
        nonce: LOGIN_NONCE,
    }
}

fn subject(who: &str) -> SubjectId {
    SubjectId::new(who).unwrap()
}

impl<'b, B: Backend> World<'b, B> {
    async fn new(backend: &'b B) -> Self {
        let database = backend.fresh().await;
        let adjudicators = [FIRST, SECOND, THIRD].map(|who| {
            let mut authority = adjudicator(who);
            authority.grant.expires_at = wall() + YEAR;
            authority
        });
        let mut service = seeded_with(database.store.clone(), adjudicators.to_vec()).await;
        let early = token(&mut service, FIRST).await;
        signed_up_with(&mut service, &early, true).await;
        let product = service
            .commit(|owner| {
                sign_up(owner, "carol", "sub-carol")?;
                claim(owner, "sub-alice", DECLARED[0], NOW)
            })
            .await
            .unwrap();
        let path = std::env::temp_dir().join(format!("returns-{}-{}", std::process::id(), next()));
        service.create_removals(&path).unwrap();
        service.settle_removals(&path).await.unwrap();
        let mut world = Self {
            backend,
            database,
            service,
            path,
            owns_list: true,
            at: wall() - 100 * HOUR,
            first: String::new(),
            second: String::new(),
            third: String::new(),
            product,
        };
        world.tokens().await;
        world
    }

    /// The adjudicators sign in again.
    async fn tokens(&mut self) {
        self.first = token_at(&mut self.service, FIRST, self.at).await;
        self.second = token_at(&mut self.service, SECOND, self.at).await;
        self.third = token_at(&mut self.service, THIRD, self.at).await;
    }

    async fn pass(&mut self, seconds: u64) {
        self.at += seconds;
        self.tokens().await;
    }

    fn identity(&self) -> &IdentityRegister {
        session_of(&self.service)
    }

    async fn backup(&self) -> Database<B::Store> {
        self.backend.copy(&self.database).await
    }

    async fn restart(&mut self) -> RemovalsSettled {
        self.start_without_list().await;
        self.service.settle_removals(&self.path).await.unwrap()
    }

    /// Nothing is appended to the list from here on, as if the process died before each append.
    async fn start_without_list(&mut self) {
        self.service = PersistedService::start(config(), self.database.store.clone())
            .await
            .unwrap();
    }

    /// Go on with a copy of `backup`, as after a restore, and start it twice: the second start
    /// finds nothing to do. Listed cancellations are published at the real time, so the clock
    /// goes on from there.
    async fn restore(&mut self, backup: &Database<B::Store>) -> RemovalsSettled {
        self.database = self.backend.copy(backup).await;
        let settled = self.restart().await;
        let state = self.service.state_fingerprint_for_test().unwrap();
        let again = self.restart().await;
        assert_eq!(
            again,
            RemovalsSettled {
                listed: settled.listed,
                splits_pending: settled.splits_pending,
                not_present: again.not_present,
                ..Default::default()
            }
        );
        assert!(self.service.state_fingerprint_for_test().unwrap() == state);
        self.at = self.at.max(wall() + 1);
        self.tokens().await;
        settled
    }

    /// A second process with the same database, at the same revision.
    async fn twin(&self) -> World<'b, B> {
        let mut service = PersistedService::start(config(), self.database.store.clone())
            .await
            .unwrap();
        service.settle_removals(&self.path).await.unwrap();
        World {
            backend: self.backend,
            database: self.database.clone(),
            service,
            path: self.path.clone(),
            owns_list: false,
            at: self.at,
            first: self.first.clone(),
            second: self.second.clone(),
            third: self.third.clone(),
            product: self.product.clone(),
        }
    }

    // What the adjudicators do.

    async fn compromise(&mut self, who: &str, token: &str) -> Result<(), ServiceError> {
        let command = CompromisePersonCommand {
            idempotency_key: fresh_key(),
            created_at_unix_seconds: self.at,
            subject: who.to_owned(),
            reason_class: "control-review".to_owned(),
            operator_principal: String::new(),
        };
        self.service
            .compromise_identity_person(token, command, self.at)
            .await
            .map(|_| ())
    }

    /// Alice's only sign-in is ended by somebody who is no adjudicator here.
    async fn end_sign_in(&mut self) {
        self.service
            .commit(|owner| {
                let cap = owner.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
                let sign_in = sign_in_of(owner.identity(), "sub-alice", NOW);
                Ok(owner.touch_identity().transition_binding(
                    &cap,
                    &sign_in,
                    BindingTransition::Revoke,
                    "control-review",
                )?)
            })
            .await
            .unwrap();
    }

    fn proposal(&self, who: &str, request_code: &str) -> ProposeReturnCommand {
        ProposeReturnCommand {
            idempotency_key: fresh_key(),
            created_at_unix_seconds: self.at,
            subject: who.to_owned(),
            request_code: request_code.to_owned(),
            memberships: Vec::new(),
            superseded: Vec::new(),
            lifted: BTreeMap::new(),
            contact: ReturnContact::ApplicationRecord,
            person_check: Some(PersonCheck::KnownInPerson),
            overrules: None,
            reason_class: "account-return".to_owned(),
            operator_principal: String::new(),
        }
    }

    async fn file(
        &mut self,
        command: ProposeReturnCommand,
    ) -> Result<IdentityProposalView, ServiceError> {
        self.service
            .propose_identity_return(&self.first, command, self.at)
            .await
            .map(|filed| filed.result.0.proposal)
    }

    fn approval(&self, filed: &IdentityProposalView, request_code: &str) -> DecideProposalCommand {
        DecideProposalCommand {
            created_at_unix_seconds: self.at,
            expected_payload_digest: Some(filed.payload_digest.clone()),
            confirmation: Some(ReturnConfirmation {
                request_code: request_code.to_owned(),
                person_check: Some(PersonCheck::VideoWithDocument),
            }),
            ..decide(
                &format!("approve-{}", next()),
                "return",
                &filed.proposal_id,
                ProposalDecision::Approve,
            )
        }
    }

    async fn approve(
        &mut self,
        token: &str,
        command: DecideProposalCommand,
    ) -> Result<IdentityProposalView, ServiceError> {
        self.service
            .approve_identity_proposal(token, command, self.at)
            .await
            .map(|approved| approved.result.0.proposal)
    }

    /// An approved return of `who`, for whom [`NEW`] signs in.
    async fn approved(&mut self, command: ProposeReturnCommand) -> String {
        let code = command.request_code.clone();
        let filed = self.file(command).await.unwrap();
        let approval = self.approval(&filed, &code);
        let second = self.second.clone();
        self.approve(&second, approval).await.unwrap();
        filed.proposal_id
    }

    /// Alice is compromised and her return approved.
    async fn notice_due(&mut self) -> String {
        let first = self.first.clone();
        self.compromise("alice", &first).await.unwrap();
        let command = self.proposal("alice", &self.request_code(NEW));
        self.approved(command).await
    }

    async fn waiting(&mut self) -> String {
        let id = self.notice_due().await;
        self.tell(&id).await;
        id
    }

    async fn ready(&mut self) -> String {
        let id = self.waiting().await;
        self.pass(RETURN_WAIT_SECONDS).await;
        id
    }

    /// The notice is made and recorded.
    async fn tell(&mut self, id: &str) {
        self.objection_code(id).await;
        self.notice(id).await.unwrap();
    }

    fn step(&self, id: &str, reason_class: &str) -> DecideReturnCommand {
        DecideReturnCommand {
            idempotency_key: fresh_key(),
            created_at_unix_seconds: self.at,
            return_id: id.to_owned(),
            reason_class: reason_class.to_owned(),
            operator_principal: String::new(),
        }
    }

    async fn notice(&mut self, id: &str) -> Result<IdentityReturnView, ServiceError> {
        let command = self.step(id, "person-told");
        self.service
            .record_identity_return_notice(&self.first, command, self.at)
            .await?;
        Ok(self.view(id))
    }

    async fn stop(&mut self, id: &str) -> Result<IdentityReturnView, ServiceError> {
        let command = self.step(id, "account-return-doubted");
        self.service
            .stop_identity_return(&self.third, command, self.at)
            .await?;
        Ok(self.view(id))
    }

    fn view(&self, id: &str) -> IdentityReturnView {
        self.service
            .read_authority()
            .identity_return(&self.first, id, self.at)
            .unwrap()
    }

    fn state(&self, id: &str) -> String {
        self.view(id).state
    }

    /// The adjudicator who approved makes the notice.
    async fn objection_code(&mut self, id: &str) -> String {
        let third = self.third.clone();
        let made = self.make_notice(&third, id).await.unwrap();
        made.objection_code.expose().to_owned()
    }

    async fn make_notice(
        &mut self,
        token: &str,
        id: &str,
    ) -> Result<IdentityReturnNotice, ServiceError> {
        let command = self.step(id, "notice-made");
        self.service
            .make_identity_return_notice(token, command, self.at)
            .await
    }

    /// Carol is merged into alice with her sign-in, by mistake.
    async fn merge_carol(&mut self) -> ratahq_identity::MergeRecord {
        self.merge("carol", "sub-carol", "alice", "case-9c1").await
    }

    /// `duplicate`, who signs in as `sub`, is merged into `continuing`.
    async fn merge(
        &mut self,
        duplicate: &str,
        sub: &str,
        continuing: &str,
        case: &str,
    ) -> ratahq_identity::MergeRecord {
        let open = OpenResolutionCaseCommand {
            idempotency_key: fresh_key(),
            created_at_unix_seconds: self.at,
            subject: duplicate.to_owned(),
            case: case.to_owned(),
            decision: DuplicateRiskDecision::SuspectedDuplicate,
            reason_class: "duplicate-signal".to_owned(),
            operator_principal: String::new(),
        };
        // Bob's case is open since the start.
        if case != "case-7m1" {
            self.service
                .open_identity_resolution_case(&self.first, open, self.at)
                .await
                .unwrap();
        }
        let merge = ProposeMergeCommand {
            idempotency_key: fresh_key(),
            created_at_unix_seconds: self.at,
            case: case.to_owned(),
            continuing: continuing.to_owned(),
            duplicate: duplicate.to_owned(),
            rebind: vec![sign_in_of(self.identity(), sub, self.at).to_string()],
            ..propose_merge("merge-carol")
        };
        let merge = self
            .service
            .propose_identity_merge(&self.first, merge, self.at)
            .await
            .unwrap()
            .result
            .0
            .proposal
            .proposal_id;
        self.approve_other("merge", &merge)
            .await
            .merge_record
            .unwrap()
    }

    async fn approve_other(
        &mut self,
        kind: &str,
        proposal: &str,
    ) -> crate::consumer::IdentityProposalResult {
        let approval = DecideProposalCommand {
            created_at_unix_seconds: self.at,
            ..decide(
                &format!("approve-{}", next()),
                kind,
                proposal,
                ProposalDecision::Approve,
            )
        };
        self.service
            .approve_identity_proposal(&self.second, approval, self.at)
            .await
            .unwrap()
            .result
            .0
    }

    async fn file_split_carol(
        &mut self,
        record: &ratahq_identity::MergeRecord,
    ) -> Result<IdentityProposalView, ServiceError> {
        self.file_split(record, |subject| SplitAssignment::AssignTo { subject })
            .await
    }

    /// A split of whoever was merged that says `of_merged` about everything of theirs.
    async fn file_split(
        &mut self,
        record: &ratahq_identity::MergeRecord,
        of_merged: impl Fn(SubjectId) -> SplitAssignment,
    ) -> Result<IdentityProposalView, ServiceError> {
        let case = format!("{}-split", record.case.as_str());
        self.file_split_as(record, &case, of_merged).await
    }

    async fn file_split_as(
        &mut self,
        record: &ratahq_identity::MergeRecord,
        case: &str,
        of_merged: impl Fn(SubjectId) -> SplitAssignment,
    ) -> Result<IdentityProposalView, ServiceError> {
        let split = ProposeSplitCommand {
            idempotency_key: fresh_key(),
            created_at_unix_seconds: self.at,
            case: case.to_owned(),
            merge_case: record.case.as_str().to_owned(),
            assignments: record
                .memberships
                .iter()
                .map(|row| {
                    let subject = row.origin_subject.clone();
                    let assignment = if subject == record.continuing {
                        SplitAssignment::RemainsWith { subject }
                    } else {
                        of_merged(subject)
                    };
                    (row.origin_membership.to_string(), assignment)
                })
                .collect(),
            reason_class: "erroneous-merge".to_owned(),
            operator_principal: String::new(),
        };
        self.service
            .propose_identity_split(&self.first, split, self.at)
            .await
            .map(|filed| filed.result.0.proposal)
    }

    async fn split_off(&mut self, record: &ratahq_identity::MergeRecord) {
        let split = self.file_split_carol(record).await.unwrap().proposal_id;
        self.approve_other("split", &split).await;
    }

    /// Nobody can tell what was carol's, so nobody gives her an account back.
    async fn split_carol_as_ambiguous(&mut self, record: &ratahq_identity::MergeRecord) {
        let split = self
            .file_split(record, |_| SplitAssignment::Ambiguous)
            .await
            .unwrap()
            .proposal_id;
        self.approve_other("split", &split).await;
    }

    // What the person does.

    /// Whoever leaves RataHQ leaves every linked account too.
    fn leaves_all(&self, who: &str) -> Vec<crate::LinkedAccountDecision> {
        let open = self.identity().accounts_to_decide(&subject(who));
        open.into_iter()
            .map(|row| crate::LinkedAccountDecision {
                membership_handle: row.handle.as_str().to_owned(),
                decision: ratahq_identity::LinkedAccountChoice::Leave,
                consequence: None,
            })
            .collect()
    }

    /// `who` leaves the application for good, or every one where they have an account.
    async fn leaves_for_good(
        &mut self,
        who: &str,
        only: Option<&ratahq_identity::domain::ApplicationId>,
    ) {
        for held in self.identity().returnable_memberships(&subject(who)) {
            let account = self.identity().membership(&held.membership).unwrap();
            let application = account.application.clone();
            if only.is_some_and(|only| only != &application) {
                continue;
            }
            let leaving = self
                .service
                .commit(|owner| {
                    let own = owner.identity().test_subject_capability(
                        &subject(who),
                        Some(&application),
                        ratahq_identity::SubjectSessionClass::Ordinary,
                    )?;
                    owner.subject_leave_application(own)
                })
                .await
                .unwrap();
            self.service
                .commit(|owner| owner.subject_close_departure(&leaving))
                .await
                .unwrap();
            let left = leaving.membership().unwrap();
            self.service.list_departure(left).await.unwrap();
        }
    }

    /// Whoever signs in with `old` adds `new` and signs in with that. Then they remove `old`.
    async fn changes_sign_in(&mut self, old: &str, new: Option<&str>) {
        let at = self.at;
        let confirmed = |owner: &mut RataHqService, sub: &str, action| {
            let identity = owner.touch_identity();
            let session = identity.login_session_capability(login_at(identity, sub, at), at)?;
            let again = login_at(identity, sub, at);
            Ok::<_, ServiceError>(identity.step_up(session, again, action, at - 20, at)?)
        };
        self.service
            .commit(|owner| {
                let sign_in = sign_in_of(owner.identity(), old, at);
                if let Some(new) = new {
                    let cap = confirmed(owner, old, StepUpAction::Link)?;
                    let login = login_at(owner.identity(), new, at);
                    let who = cap.subject().clone();
                    owner
                        .touch_identity()
                        .link_binding_from_login(&cap, &who, login, at)?;
                }
                let cap = confirmed(owner, new.unwrap_or(old), StepUpAction::Unlink)?;
                Ok(owner.touch_identity().unlink_binding(&cap, &sign_in)?)
            })
            .await
            .unwrap();
        assert!(!self.signs_in(old));
    }

    fn request_code(&self, sub: &str) -> String {
        self.service
            .read_authority()
            .return_request_code(through(&id_token_at(sub, self.at)), self.at)
            .unwrap()
            .expose()
            .to_owned()
    }

    async fn object(&mut self, code: &str) -> Result<(), ServiceError> {
        self.service.object_to_return(code, self.at).await
    }

    async fn complete(&mut self, sub: &str) -> Result<IssuedSubjectSession, ServiceError> {
        self.service
            .complete_account_return(through(&id_token_at(sub, self.at)), self.at - 20, self.at)
            .await
            .map(Option::unwrap)
    }

    async fn login(&mut self, sub: &str) -> Result<IssuedSubjectSession, ServiceError> {
        self.service
            .complete_subject_login(
                CONSUMER_APPLICATION,
                LOGIN_ROUTE,
                &id_token_at(sub, self.at),
                LOGIN_NONCE,
                None,
                self.at,
            )
            .await
    }

    async fn confirm(
        &mut self,
        sub: &str,
        session: IssuedSubjectSession,
        action: StepUpAction,
    ) -> IssuedSubjectSession {
        let started = self
            .service
            .begin_subject_step_up(&session.handle, &session.csrf_token, action, self.at)
            .await
            .unwrap();
        self.service
            .complete_subject_step_up(
                &started.session_verifier,
                LOGIN_ROUTE,
                &id_token_at(sub, self.at),
                LOGIN_NONCE,
                action,
                self.at - 20,
                self.at,
            )
            .await
            .unwrap()
    }

    /// New recovery codes from a session that carries the confirmation for them.
    async fn enrol_codes(
        &mut self,
        session: &IssuedSubjectSession,
    ) -> Result<(Vec<String>, IssuedSubjectSession), ServiceError> {
        self.service
            .enroll_subject_recovery_codes(
                &session.handle,
                &session.csrf_token,
                &fresh_key(),
                self.at,
            )
            .await
            .map(|(_, codes, session)| (codes.unwrap(), session.unwrap()))
    }

    fn control(&self, who: &str) -> ratahq_identity::ControlState {
        self.identity().person(&subject(who)).unwrap().control()
    }

    fn count(&self, kind: impl Fn(&IdentityEventKind) -> bool) -> usize {
        self.identity()
            .events()
            .iter()
            .filter(|event| kind(&event.kind))
            .count()
    }

    /// Whether the sign-in gives an ordinary session, not only one that reads.
    fn signs_in(&self, sub: &str) -> bool {
        let identity = self.identity();
        identity
            .login_session_capability(login_at(identity, sub, self.at), self.at)
            .is_ok_and(|cap| cap.class() == ratahq_identity::SubjectSessionClass::Ordinary)
    }
}

impl<B: Backend> Drop for World<'_, B> {
    fn drop(&mut self) {
        if self.owns_list {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn login_at(
    identity: &IdentityRegister,
    sub: &str,
    at: u64,
) -> ratahq_identity::VerifiedProviderLogin {
    identity
        .verify_provider_login(
            &consumer_application(),
            &ratahq_identity::domain::ProviderRouteId::new(LOGIN_ROUTE).unwrap(),
            &id_token_at(sub, at),
            &ratahq_identity::LoginExpectation {
                nonce: LOGIN_NONCE,
                now_unix_seconds: at,
                max_age_seconds: None,
            },
        )
        .unwrap()
}

fn sign_in_of(identity: &IdentityRegister, sub: &str, at: u64) -> BindingId {
    identity
        .login_session_capability(login_at(identity, sub, at), at)
        .unwrap()
        .binding()
        .unwrap()
        .clone()
}

/// The one answer that a person gets, whatever the reason was.
fn is_generic<T: std::fmt::Debug>(result: Result<T, ServiceError>) {
    let crate::error::ServiceError::ConsumerRefused { code, detail } = result.unwrap_err() else {
        panic!("not a refusal");
    };
    assert_eq!(
        (code, detail.as_str()),
        ("invalid-token", "the sign-in could not be completed")
    );
}

/// An adjudicator learns why.
fn is_refused<T: std::fmt::Debug>(result: Result<T, ServiceError>, code: &str, detail: &str) {
    let crate::error::ServiceError::ConsumerRefused {
        code: actual,
        detail: said,
    } = result.unwrap_err()
    else {
        panic!("not a refusal");
    };
    assert_eq!(actual, code, "{said}");
    assert!(said.contains(detail), "{said}");
}

const REFUSED: &str = "identity-transition-refused";
const NOT_ELIGIBLE: &str = "identity-return-not-eligible";
const CLOSED: &str = "identity-return-closed";
const MISMATCH: &str = "identity-return-request-code-mismatch";

#[tokio::test]
async fn two_adjudicators_and_the_person_return_a_compromised_account() {
    let mut world = World::new(&Memory).await;
    let first = world.first.clone();
    world.compromise("alice", &first).await.unwrap();
    let code = world.request_code(NEW);
    // Reading the person before filing.
    let candidate = world
        .service
        .read_authority()
        .identity_return_candidate(&first, "alice", world.at)
        .unwrap();
    assert_eq!(candidate.account.ground, Some(ReturnGround::Compromised));
    assert!(!candidate.account.needs_both_checks);
    let kinds: Vec<_> = candidate
        .account
        .returnable
        .iter()
        .map(|returnable| (returnable.ratahq_account, &returnable.membership))
        .collect();
    assert_eq!(kinds.len(), 2);
    assert!(kinds.contains(&(false, &world.product)));
    assert!(kinds.iter().any(|(ratahq_account, _)| *ratahq_account));
    // Alice linked the product's account, so nobody opens it unless it comes back.
    assert!(
        candidate
            .account
            .returnable
            .iter()
            .all(|one| one.linked != one.ratahq_account)
    );

    let command = ProposeReturnCommand {
        memberships: vec![world.product.to_string()],
        person_check: None,
        ..world.proposal("alice", &code)
    };
    let filed = world.file(command).await.unwrap();
    // The approver sees what there is to return, and that the code comes from the person.
    assert_eq!(
        (filed.kind.as_str(), filed.case.as_deref()),
        ("return", None)
    );
    assert_eq!(filed.account, Some(candidate.account));
    let shown = serde_json::to_string(&filed).unwrap();
    let commitment = world
        .identity()
        .return_commitment(&login_at(world.identity(), NEW, world.at), world.at)
        .unwrap();
    assert!(!shown.contains(commitment.as_str()) && !shown.contains(&code));

    let approval = world.approval(&filed, &code);
    let second = world.second.clone();
    let approved = world.approve(&second, approval).await.unwrap();
    assert_eq!(approved.state, "approved");
    let id = approved.proposal_id;
    assert_eq!(world.state(&id), "notice-due");
    // An open return is no proposal any more, and there is one return at a time.
    is_generic(world.complete(NEW).await);
    world.objection_code(&id).await;
    let noticed = world.notice(&id).await.unwrap();
    assert_eq!(noticed.state, "waiting");
    let open = noticed.open.unwrap();
    assert_eq!(
        open.wait_until_unix_seconds,
        Some(world.at + RETURN_WAIT_SECONDS)
    );
    assert_eq!(open.approved_by_client_id, SECOND.0);
    is_refused(world.notice(&id).await, REFUSED, "already recorded");

    world.pass(RETURN_WAIT_SECONDS - 1).await;
    is_generic(world.complete(NEW).await);
    world.pass(1).await;
    assert_eq!(world.state(&id), "ready");
    for other in ["sub-somebody", "sub-alice", "sub-bob"] {
        is_generic(world.complete(other).await);
    }
    let session = world.complete(NEW).await.unwrap();
    assert_eq!(world.state(&id), "ended");
    assert_eq!(world.view(&id).open, None);
    assert!(world.signs_in(NEW) && !world.signs_in("sub-alice"));
    assert_eq!(
        world.identity().membership(&world.product).unwrap().state,
        MembershipState::Active
    );
    // The new session can create recovery codes at once.
    let (codes, _) = world.enrol_codes(&session).await.unwrap();
    assert_eq!(codes.len(), 10);
    is_generic(world.complete(NEW).await);
}

#[tokio::test]
async fn a_return_needs_a_ratahq_level_and_fresh_sign_in() {
    let mut world = World::new(&Memory).await;
    world.ready().await;
    let token = id_token_at(NEW, world.at);
    let product = ReturnSignIn {
        route: INVITED_ROUTE,
        ..through(&token)
    };
    is_generic(
        world
            .service
            .read_authority()
            .return_request_code(product, world.at),
    );
    is_generic(
        world
            .service
            .complete_account_return(product, world.at - 20, world.at)
            .await,
    );
    // It authenticated before this transaction began.
    is_generic(
        world
            .service
            .complete_account_return(through(&token), world.at + 60, world.at)
            .await,
    );
    // Somebody's own account names nobody else's.
    is_generic(
        world
            .service
            .read_authority()
            .return_request_code(through(&id_token_at("sub-bob", world.at)), world.at),
    );
    world.complete(NEW).await.unwrap();
}

#[tokio::test]
async fn a_return_is_filed_only_with_what_an_approval_needs() {
    let mut world = World::new(&Memory).await;
    let code = world.request_code(NEW);
    let eligible = world.proposal("alice", &code);
    is_refused(
        world.file(eligible).await,
        NOT_ELIGIBLE,
        "cannot be returned",
    );
    let first = world.first.clone();
    world.compromise("alice", &first).await.unwrap();
    let good = world.proposal("alice", &code);
    let altered = format!("{}A", &code[..code.len() - 1]);
    let altered = if altered == code {
        format!("{}B", &code[..code.len() - 1])
    } else {
        altered
    };
    for (command, detail) in [
        (
            ProposeReturnCommand {
                request_code: altered,
                ..good.clone()
            },
            "not valid",
        ),
        (
            ProposeReturnCommand {
                contact: ReturnContact::NoneOnRecord,
                person_check: None,
                ..good.clone()
            },
            "how they checked",
        ),
        (
            ProposeReturnCommand {
                superseded: vec![world.product.to_string()],
                ..good.clone()
            },
            "exactly the memberships",
        ),
        (
            ProposeReturnCommand {
                memberships: vec!["mem-000000999999".to_owned()],
                ..good.clone()
            },
            "not one of this person's",
        ),
        (
            ProposeReturnCommand {
                lifted: BTreeMap::from([(
                    world.product.to_string(),
                    BTreeSet::from([ReturnHold::Suspended]),
                )]),
                memberships: vec![world.product.to_string()],
                ..good.clone()
            },
            "a hold to lift is not there",
        ),
        (
            ProposeReturnCommand {
                overrules: Some("ab".repeat(32)),
                ..good.clone()
            },
            "not the last one",
        ),
    ] {
        let code = if detail == "not valid" {
            MISMATCH
        } else {
            REFUSED
        };
        is_refused(world.file(command).await, code, detail);
    }
    is_refused(
        world
            .file(ProposeReturnCommand {
                subject: "nobody-here".to_owned(),
                ..good.clone()
            })
            .await,
        "identity-subject-unknown",
        "",
    );
    // One proposal for one person.
    world.file(good.clone()).await.unwrap();
    is_refused(
        world
            .file(ProposeReturnCommand {
                idempotency_key: fresh_key(),
                ..good
            })
            .await,
        REFUSED,
        "already names this person",
    );
    // A code serves for a week.
    world
        .pass(crate::return_codes::RETURN_REQUEST_SECONDS)
        .await;
    let late = world.proposal("alice", &code);
    is_refused(world.file(late).await, MISMATCH, "expired");
}

#[tokio::test]
async fn a_return_is_approved_only_by_somebody_else_with_the_same_code_from_the_person() {
    let mut world = World::new(&Memory).await;
    let first = world.first.clone();
    let (second, third) = (world.second.clone(), world.third.clone());
    // The third adjudicator recorded the compromise.
    world.compromise("alice", &third).await.unwrap();
    let code = world.request_code(NEW);
    let filed = world.proposal("alice", &code);
    let filed = world.file(filed).await.unwrap();
    let good = world.approval(&filed, &code);
    let events = world.identity().events().len();
    is_refused(
        world.approve(&first, good.clone()).await,
        "identity-proposal-self-approval",
        "",
    );
    is_refused(
        world.approve(&third, good.clone()).await,
        "identity-recovery-adjudicator-conflict",
        "recorded the compromise",
    );
    for (command, code, detail) in [
        (
            DecideProposalCommand {
                expected_payload_digest: None,
                ..good.clone()
            },
            "malformed-request",
            "digest",
        ),
        (
            DecideProposalCommand {
                expected_payload_digest: Some(format!("sha256:{}", "0".repeat(64))),
                ..good.clone()
            },
            "identity-proposal-digest-mismatch",
            "",
        ),
        (
            DecideProposalCommand {
                confirmation: None,
                ..good.clone()
            },
            MISMATCH,
            "request code",
        ),
        (
            DecideProposalCommand {
                confirmation: Some(ReturnConfirmation {
                    request_code: world.request_code("sub-somebody"),
                    person_check: None,
                }),
                ..good.clone()
            },
            MISMATCH,
            "same request",
        ),
        (
            DecideProposalCommand {
                kind: "merge".to_owned(),
                confirmation: None,
                ..good.clone()
            },
            "identity-proposal-unknown",
            "",
        ),
    ] {
        let command = DecideProposalCommand {
            idempotency_key: fresh_key(),
            ..command
        };
        is_refused(world.approve(&second, command).await, code, detail);
    }
    // A code is no part of any other decision.
    let refusal = DecideProposalCommand {
        decision: ProposalDecision::Refuse,
        ..good.clone()
    };
    is_refused(
        world
            .service
            .refuse_identity_proposal(&second, refusal, world.at)
            .await,
        "malformed-request",
        "request code",
    );
    assert_eq!(world.identity().events().len(), events);
    world.approve(&second, good).await.unwrap();
    assert_eq!(
        world.count(|kind| matches!(kind, IdentityEventKind::DualControlApproved { .. })),
        1
    );
}

#[tokio::test]
async fn a_revoked_proposer_backs_no_return() {
    let mut world = World::new(&Memory).await;
    let first = world.first.clone();
    world.compromise("alice", &first).await.unwrap();
    let code = world.request_code(NEW);
    let filed = world.proposal("alice", &code);
    let filed = world.file(filed).await.unwrap();
    let remaining = [SECOND, THIRD].map(|who| {
        let mut authority = adjudicator(who);
        authority.grant.expires_at = wall() + 2 * YEAR;
        authority
    });
    world
        .service
        .commit(|owner| owner.reconcile_adjudication_authorities(remaining.to_vec()))
        .await
        .unwrap();
    let approval = world.approval(&filed, &code);
    let second = token_at(&mut world.service, SECOND, world.at).await;
    is_refused(
        world.approve(&second, approval).await,
        "identity-proposal-closed",
        "revoked",
    );
}

/// The code alone stops the return of a compromised person, none of whose sign-ins works. It
/// serves for its own return only, once, and never gives access.
#[tokio::test]
async fn an_objection_by_code_works_in_every_open_state_and_only_there() {
    for state in ["notice-due", "waiting", "ready", "expired"] {
        let mut world = World::new(&Memory).await;
        let id = world.notice_due().await;
        if state != "notice-due" {
            world.tell(&id).await;
        }
        if matches!(state, "ready" | "expired") {
            world.pass(RETURN_WAIT_SECONDS).await;
        }
        if state == "expired" {
            world.pass(RETURN_USE_SECONDS).await;
        }
        assert_eq!(world.state(&id), state);
        assert!(!world.signs_in("sub-alice"));
        let code = world.objection_code(&id).await;
        let revision = world.service.state_fingerprint_for_test().unwrap();
        for wrong in [
            "",
            "ob1_",
            &code[..code.len() - 1],
            &world.request_code(NEW),
        ] {
            is_generic(world.object(wrong).await);
        }
        // Rightly made, for a return that never was.
        let foreign = world
            .service
            .service()
            .core
            .custody()
            .return_codes()
            .objection_code(&ratahq_identity::domain::ReturnId::new("ab".repeat(32)).unwrap())
            .unwrap();
        is_generic(world.object(foreign.expose()).await);
        assert!(world.service.state_fingerprint_for_test().unwrap() == revision);

        world.object(&code).await.unwrap();
        assert_eq!(world.state(&id), "stopped");
        assert_eq!(
            world.control("alice"),
            ratahq_identity::ControlState::Compromised
        );
        assert!(!world.signs_in("sub-alice"));
        is_generic(world.object(&code).await);
        is_generic(world.complete(NEW).await);
    }
}

#[tokio::test]
async fn an_objection_code_of_an_earlier_return_does_not_stop_the_next() {
    let mut world = World::new(&Memory).await;
    let id = world.waiting().await;
    let old = world.objection_code(&id).await;
    world.object(&old).await.unwrap();
    let again = world.proposal("alice", &world.request_code(NEW));
    is_refused(
        world.file(again.clone()).await,
        "identity-return-cooldown",
        "less than 30 days",
    );
    let next = world
        .approved(ProposeReturnCommand {
            idempotency_key: fresh_key(),
            overrules: Some(id.clone()),
            ..again
        })
        .await;
    is_generic(world.object(&old).await);
    assert_eq!(
        (world.state(&id), world.state(&next)),
        ("ended".to_owned(), "notice-due".to_owned())
    );
    assert_eq!(world.view(&next).open.unwrap().overrules, Some(id));
    assert_ne!(world.objection_code(&next).await, old);
    // After its completion there is nothing to object to either.
    world.notice(&next).await.unwrap();
    let code = world.objection_code(&next).await;
    world.pass(RETURN_WAIT_SECONDS).await;
    world.complete(NEW).await.unwrap();
    is_generic(world.object(&code).await);
    assert!(world.signs_in(NEW));
}

/// Every way to stop a return, by a sign-in that works and by one adjudicator.
#[tokio::test]
async fn a_working_sign_in_and_any_adjudicator_stop_a_return() {
    let mut world = World::new(&Memory).await;
    let id = world.waiting().await;
    assert_eq!(world.stop(&id).await.unwrap().state, "stopped");
    is_refused(world.stop(&id).await, CLOSED, "no such return is open");
    is_refused(world.notice(&id).await, CLOSED, "no such return is open");
    is_generic(world.complete(NEW).await);
}

/// The person hears the one answer. Both adjudicators see why.
#[tokio::test]
async fn a_sign_in_taken_since_the_approval_shows_only_to_the_adjudicators() {
    let mut world = World::new(&Memory).await;
    let id = world.waiting().await;
    assert!(!world.view(&id).open.unwrap().sign_in_taken);
    world
        .service
        .commit(|owner| {
            let cap = owner.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
            let sign_in = owner
                .identity()
                .events()
                .iter()
                .find_map(|event| {
                    event
                        .subject
                        .as_ref()
                        .filter(|who| who.as_str() == "alice")
                        .and(event.binding.clone())
                })
                .unwrap();
            Ok(owner.touch_identity().transition_binding(
                &cap,
                &sign_in,
                BindingTransition::Revoke,
                "control-review",
            )?)
        })
        .await
        .unwrap();
    world.pass(RETURN_WAIT_SECONDS).await;
    is_generic(world.complete(NEW).await);
    let view = world.view(&id);
    assert_eq!(view.state, "ready");
    assert!(view.open.unwrap().sign_in_taken);
}

/// A provider account signs in one person, so a return that names one in use could never be
/// completed. It is refused when it is filed and when it is approved.
#[tokio::test]
async fn a_return_names_no_provider_account_that_signs_somebody_in() {
    const IN_USE: &str = "somebody else uses the provider account that was named";
    let mut world = World::new(&Memory).await;
    let first = world.first.clone();
    world.compromise("carol", &first).await.unwrap();
    let code = world.request_code(NEW);
    let command = world.proposal("carol", &code);
    let filed = world.file(command.clone()).await.unwrap();
    world.ready().await;
    let third = world.third.clone();
    // While alice's return is open, carol's does not wait for the same login.
    let approval = world.approval(&filed, &code);
    is_refused(
        world.approve(&third, approval).await,
        REFUSED,
        "a recovery or a return is open for this person",
    );
    world.complete(NEW).await.unwrap();
    let approval = world.approval(&filed, &code);
    is_refused(world.approve(&third, approval).await, REFUSED, IN_USE);
    let again = ProposeReturnCommand {
        idempotency_key: fresh_key(),
        ..command
    };
    is_refused(world.file(again).await, REFUSED, IN_USE);
}

/// Somebody signs up with the provider account a return waits for. The person hears the one
/// answer, and both adjudicators see why.
#[tokio::test]
async fn a_provider_account_that_came_into_use_shows_only_to_the_adjudicators() {
    let mut world = World::new(&Memory).await;
    let id = world.ready().await;
    assert!(!world.view(&id).open.unwrap().sign_in_taken);
    world
        .service
        .commit(|owner| sign_up(owner, "dora", NEW))
        .await
        .unwrap();
    is_generic(world.complete(NEW).await);
    assert!(world.view(&id).open.unwrap().sign_in_taken);
}

/// An adjudicator who looks at a return learns no code from it. The one who makes the notice is
/// shown it, and everybody sees afterwards who that was and when, even once the return is over.
#[tokio::test]
async fn whoever_is_shown_an_objection_code_is_on_record() {
    let mut world = World::new(&Memory).await;
    let id = world.notice_due().await;
    let third = world.third.clone();
    // Until somebody was shown the code the person cannot have it, so the wait does not start.
    is_refused(
        world.notice(&id).await,
        "identity-return-notice-required",
        "the notice of this return is not made yet",
    );
    let made = |world: &World<Memory>| {
        world
            .identity()
            .events()
            .iter()
            .filter_map(|event| match &event.kind {
                IdentityEventKind::ReturnNoticeMade { return_id, at } => {
                    assert_eq!(return_id.as_str(), id);
                    Some((event.actor.actor_ref.to_string(), *at))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(made(&world), []);
    let one = world.make_notice(&third, &id).await.unwrap();
    let start = world.at;
    world.pass(60).await;
    let (first_again, third_again) = (world.first.clone(), world.third.clone());
    let two = world.make_notice(&first_again, &id).await.unwrap();
    let again = world.make_notice(&third_again, &id).await.unwrap();
    assert_eq!(one.objection_code.expose(), two.objection_code.expose());
    assert_eq!(one.objection_code.expose(), again.objection_code.expose());
    let (first, third) = (FIRST.0.to_owned(), THIRD.0.to_owned());
    assert_eq!(
        made(&world),
        [
            (third.clone(), start),
            (first.clone(), world.at),
            (third.clone(), world.at)
        ]
    );
    let shown_to = BTreeMap::from([(first, world.at), (third, world.at)]);
    assert_eq!(world.view(&id).open.unwrap().code_shown_to, shown_to);
    let view = serde_json::to_string(&world.view(&id)).unwrap();
    assert!(!view.contains("ob1_"), "{view}");

    world.notice(&id).await.unwrap();
    world.object(one.objection_code.expose()).await.unwrap();
    // Nobody knows whether it was the person: the adjudicators had the code too.
    let stopped = world.view(&id).stopped.unwrap();
    assert_eq!(
        serde_json::to_value(stopped.by).unwrap(),
        "somebody-with-objection-code"
    );
    assert_eq!(
        stopped
            .code_shown_to
            .iter()
            .map(|(who, at)| (who.to_string(), *at))
            .collect::<BTreeMap<_, _>>(),
        shown_to
    );
    let events = world.identity().events();
    let over = events
        .iter()
        .find(|event| matches!(event.kind, IdentityEventKind::ReturnStopped { .. }))
        .unwrap();
    assert!(over.actor.actor_ref.as_str().starts_with("objection-code-"));
    assert_eq!(over.actor.role, IdentityActorRole::ObjectionCodeHolder);
    is_refused(
        world.make_notice(&first_again, &id).await,
        CLOSED,
        "no such return is open",
    );
}

/// The objection code shows in the answer to the one who makes the notice and nowhere else, not
/// even in that answer's debug output. The list does not name the person. For the database, see
/// [`restore`].
#[tokio::test]
async fn no_code_is_in_an_event_the_list_or_debug_output() {
    let mut world = World::new(&Memory).await;
    let id = world.waiting().await;
    let third = world.third.clone();
    let made = world.make_notice(&third, &id).await.unwrap();
    let code = made.objection_code.expose().to_owned();
    let request = world.request_code(NEW);
    let view = format!("{made:?}");
    world.object(&code).await.unwrap();
    let events =
        serde_json::to_string(&world.identity().events().iter().collect::<Vec<_>>()).unwrap();
    let list = std::fs::read_to_string(&world.path).unwrap();
    for kept in [&events, &list, &view] {
        assert!(!kept.contains(&code) && !kept.contains(&request));
        assert!(!kept.contains("ob1_") && !kept.contains("rr1_"));
    }
    assert!(!list.contains("alice"));
}

/// An open leave of the RataHQ account is named and cancelled, and stays cancelled in an older
/// copy. About a product's the person decides, and an older copy keeps that too.
#[tokio::test]
async fn a_leave_that_a_returned_person_cancels_or_finishes_stays_so_after_a_restore() {
    for decision in [LeaveDecision::Cancel, LeaveDecision::Finish] {
        let mut world = World::new(&Memory).await;
        let account = world
            .identity()
            .pair_reserving_membership(&subject("alice"), &consumer_application())
            .unwrap()
            .membership_id
            .clone();
        // The product's leave has no route of its own here, so it is begun by its handle.
        let product = world.product.clone();
        for left in [&account, &product] {
            world
                .service
                .commit(|owner| {
                    owner.reapply_departure(left, ratahq_identity::DepartureStage::Left)
                })
                .await
                .unwrap();
            world.service.list_departure(left).await.unwrap();
        }
        let leaving = world.backup().await;
        let first = world.first.clone();
        world.compromise("alice", &first).await.unwrap();
        let bare = world.proposal("alice", &world.request_code(NEW));
        is_refused(world.file(bare.clone()).await, REFUSED, "open leave");
        let id = world
            .approved(ProposeReturnCommand {
                idempotency_key: fresh_key(),
                memberships: vec![product.to_string()],
                lifted: BTreeMap::from([(
                    account.to_string(),
                    BTreeSet::from([ReturnHold::Leaving]),
                )]),
                ..bare
            })
            .await;
        world.tell(&id).await;
        world.pass(RETURN_WAIT_SECONDS).await;
        let session = world.complete(NEW).await.unwrap();
        let state = |world: &World<Memory>, id| world.identity().membership(id).unwrap().state;
        assert_eq!(state(&world, &account), MembershipState::Active);
        assert_eq!(state(&world, &product), MembershipState::Leaving);

        let handle = world
            .identity()
            .membership(&product)
            .unwrap()
            .handle
            .clone();
        let decide = |session: &IssuedSubjectSession| {
            (
                session.handle.clone(),
                session.csrf_token.clone(),
                fresh_key(),
            )
        };
        // Not without a confirmation of a leave.
        let (session_handle, csrf, operation) = decide(&session);
        assert!(
            world
                .service
                .subject_decide_open_leave(
                    &session_handle,
                    &csrf,
                    &operation,
                    handle.as_str(),
                    decision,
                    world.at,
                )
                .await
                .is_err()
        );
        let session = world.confirm(NEW, session, StepUpAction::Leave).await;
        let (session_handle, csrf, operation) = decide(&session);
        let (after, successor) = world
            .service
            .subject_decide_open_leave(
                &session_handle,
                &csrf,
                &operation,
                handle.as_str(),
                decision,
                world.at,
            )
            .await
            .unwrap();
        let expected = match decision {
            LeaveDecision::Cancel => MembershipState::Active,
            LeaveDecision::Finish => MembershipState::Terminated,
        };
        assert_eq!(after.result.membership_state, expected);
        assert_eq!(state(&world, &product), expected);
        // A repeated request gets the stored answer, and one that decides otherwise none.
        let successor = successor.unwrap();
        let other = match decision {
            LeaveDecision::Cancel => LeaveDecision::Finish,
            LeaveDecision::Finish => LeaveDecision::Cancel,
        };
        for asked in [decision, other] {
            let again = world
                .service
                .subject_decide_open_leave(
                    &successor.handle,
                    &successor.csrf_token,
                    &operation,
                    handle.as_str(),
                    asked,
                    world.at,
                )
                .await;
            if asked == decision {
                let (again, session) = again.unwrap();
                assert_eq!(again.result_bytes, after.result_bytes);
                assert!(session.is_none());
            } else {
                assert!(matches!(
                    again,
                    Err(ServiceError::ConsumerRefused {
                        code: "idempotency-conflict",
                        ..
                    })
                ));
            }
        }
        world.has_decided(&account, &product, decision).await;
        world.restart().await;
        assert_eq!(state(&world, &product), expected);

        // The older copy still has both leaves open, and the sign-in from before.
        world.restore(&leaving).await;
        assert_ne!(state(&world, &account), MembershipState::Leaving);
        assert_ne!(state(&world, &product), MembershipState::Leaving);
        assert_eq!(
            state(&world, &product) == MembershipState::Terminated,
            decision == LeaveDecision::Finish
        );
        assert!(!world.signs_in("sub-alice"));
    }
}

/// What the approvers of a merge and of a split see about a completed return.
#[tokio::test]
async fn merge_and_split_proposals_show_a_completed_return() {
    let mut world = World::new(&Memory).await;
    let old = sign_in_of(world.identity(), "sub-alice", NOW);
    world.ready().await;
    world.complete(NEW).await.unwrap();
    // Bob's case is open since the start. He is merged into alice, whose old sign-in is named.
    let merge = ProposeMergeCommand {
        idempotency_key: fresh_key(),
        created_at_unix_seconds: world.at,
        rebind: vec![old.to_string()],
        ..propose_merge("merge-returned")
    };
    let filed = world
        .service
        .propose_identity_merge(&world.first, merge, world.at)
        .await
        .unwrap()
        .result
        .0
        .proposal;
    assert_eq!(filed.sign_ins_left_out, BTreeSet::from([old]));

    // Carol is merged into alice, who then loses her account and gets it back.
    let mut world = World::new(&Memory).await;
    let record = world.merge_carol().await;
    world.ready().await;
    world.complete(NEW).await.unwrap();
    let filed = world.file_split_carol(&record).await.unwrap();
    assert_eq!(
        filed.returned_since_merge,
        BTreeSet::from([subject("alice")])
    );
}

/// Carol is merged into alice by mistake, whose own accounts an adjudicator had ended. Alice comes
/// back to the one that is carol's, and removes its only sign-in. The split gives it back to
/// carol, and two adjudicators bring alice back to a new one.
#[tokio::test]
async fn whoever_a_split_leaves_without_an_account_comes_back_by_a_return() {
    const LATER: &str = "sub-alice-later";
    let mut world = World::new(&Memory).await;
    world
        .service
        .commit(|owner| {
            let cap = owner.operator_for_test(IdentityActorRole::IdentityAdjudicator)?;
            let own = owner.identity().returnable_memberships(&subject("alice"));
            for held in own {
                owner.touch_identity().transition_membership(
                    &cap,
                    &held.membership,
                    ratahq_identity::MembershipTransition::Supersede,
                    "control-review",
                )?;
            }
            Ok(())
        })
        .await
        .unwrap();
    let record = world.merge_carol().await;
    let superseded = world.identity().superseded_alone(&subject("alice"));
    let first = world.first.clone();
    world.compromise("alice", &first).await.unwrap();
    let command = ProposeReturnCommand {
        superseded: superseded.iter().map(ToString::to_string).collect(),
        ..world.proposal("alice", &world.request_code(NEW))
    };
    let id = world.approved(command).await;
    world.tell(&id).await;
    world.pass(RETURN_WAIT_SECONDS).await;
    world.complete(NEW).await.unwrap();
    world.changes_sign_in(NEW, None).await;

    world.split_off(&record).await;
    world.restart().await;
    world.tokens().await;
    let accounts = |world: &World<'_, Memory>| {
        let held = world.identity().returnable_memberships(&subject("alice"));
        held.len()
    };
    assert_eq!(accounts(&world), 0);
    let command = world.proposal("alice", &world.request_code(LATER));
    let id = world.approved(command).await;
    world.tell(&id).await;
    world.pass(RETURN_WAIT_SECONDS).await;
    world.complete(LATER).await.unwrap();
    assert!(world.signs_in(LATER) && !world.signs_in(NEW) && !world.signs_in("sub-alice"));
    assert_eq!(accounts(&world), 1);
    world.restart().await;
    assert!(world.signs_in(LATER));
}
