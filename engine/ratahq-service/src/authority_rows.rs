//! The authority-row shadow (R8 phase 3, `docs/plans/2026-11-10-authority-rows-design.md`
//! section 7): every commit collects its change set from the components it touched, advances
//! the integrity state ([`crate::authority_integrity`]) and seals a head beside the legacy
//! composite. Nothing here is persisted; the composite stays the only durable authority.
//!
//! The shadow follows the components' staging exactly: a staged advance rides with the staged
//! candidate and installs only where the candidate installs; a refusal, rollback or ambiguous
//! write drops it with the candidate.
//!
//! With `cfg(test)` or the `authority-shadow-oracle` feature the shadow also keeps the rows it
//! would have written ([`ShadowRows`]) and checks, after every installed commit, that the rows
//! load back through the four component loaders and [`verify_load`] to the live components and
//! the running integrity state. Release builds compile none of that.

use std::sync::Arc;

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::register::IdentityRegister;
use ratahq_store::SnapshotRevision;
use ratahq_tenancy::registry::ApplicationRegistry;

use crate::{
    authority_integrity::{
        AdvanceContext, AuthorityAdvance, AuthorityChanges, AuthorityHead, IntegrityState,
        WitnessIndex,
    },
    client_auth::{ClientAuthAuthority, ClientAuthHeadScalars},
    custody::ServiceCustody,
    error::ServiceError,
    owner_grants::OwnerGrantAuthority,
};

/// The pre-command components a change set is taken against.
pub(crate) struct ComponentBases<'a> {
    pub(crate) identity: &'a IdentityRegister,
    pub(crate) registry: &'a ApplicationRegistry,
    pub(crate) client_auth: &'a ClientAuthAuthority,
    pub(crate) owner_grants: &'a OwnerGrantAuthority,
}

impl<'a> ComponentBases<'a> {
    pub(crate) fn of(core: &'a crate::service::ReadCore) -> Self {
        Self {
            identity: core.identity(),
            registry: core.registry(),
            client_auth: core.client_authority(),
            owner_grants: core.owner_grants(),
        }
    }
}

/// One command's change set and the head scalars of the state it leaves.
#[derive(Debug)]
pub(crate) struct ShadowInput {
    pub(crate) changes: AuthorityChanges,
    pub(crate) scalars: ClientAuthHeadScalars,
}

/// The working copies a command touched; `None` for an untouched component.
pub(crate) struct WorkingComponents<'a> {
    pub(crate) identity: Option<&'a mut Arc<IdentityRegister>>,
    pub(crate) registry: Option<&'a mut Arc<ApplicationRegistry>>,
    pub(crate) client_auth: Option<&'a mut Arc<ClientAuthAuthority>>,
    pub(crate) owner_grants: Option<&'a mut Arc<OwnerGrantAuthority>>,
}

fn row_refusal(error: crate::client_auth::AuthorityRowRefused) -> ServiceError {
    ServiceError::PersistenceFailed {
        detail: format!("an authority row did not encode: {error}"),
    }
}

/// The touched rows of every working copy against its base, draining each copy's touched keys.
///
/// The bases are the components as they stood when the touched keys were last drained: every
/// installed component was either drained here or decoded fresh. A failure leaves the working
/// copies drained, so the caller discards them with the command.
pub(crate) fn take_changes(
    bases: &ComponentBases<'_>,
    working: WorkingComponents<'_>,
) -> Result<AuthorityChanges, ServiceError> {
    let mut changes = AuthorityChanges::default();
    if let Some(identity) = working.identity {
        Arc::make_mut(identity).take_changes(bases.identity, &mut |row| changes.rows.push(row))?;
    }
    if let Some(registry) = working.registry {
        Arc::make_mut(registry).take_changes(bases.registry, |row| changes.rows.push(row))?;
    }
    if let Some(client_auth) = working.client_auth {
        let (rows, tokens) = (&mut changes.rows, &mut changes.tokens);
        Arc::make_mut(client_auth)
            .take_changes(
                bases.client_auth,
                |row| rows.push(row),
                |token| tokens.push(token),
            )
            .map_err(row_refusal)?;
    }
    if let Some(owner_grants) = working.owner_grants {
        Arc::make_mut(owner_grants)
            .take_changes(bases.owner_grants, |row| changes.rows.push(row))
            .map_err(row_refusal)?;
    }
    Ok(changes)
}

/// Every row and token of the four components, as inserts: genesis and the start-up bootstrap.
pub(crate) fn full_changes(
    components: &ComponentBases<'_>,
) -> Result<AuthorityChanges, ServiceError> {
    let mut changes = AuthorityChanges::default();
    components
        .identity
        .rows(&mut |row| changes.rows.push(row))?;
    components.registry.rows(|row| changes.rows.push(row))?;
    let (rows, tokens) = (&mut changes.rows, &mut changes.tokens);
    components
        .client_auth
        .rows(|row| rows.push(row), |token| tokens.push(token))
        .map_err(row_refusal)?;
    components
        .owner_grants
        .rows(|row| changes.rows.push(row))
        .map_err(row_refusal)?;
    Ok(changes)
}

/// One staged commit's rows, head and integrity state; installs with its candidate.
#[derive(Debug)]
pub(crate) struct StagedAuthority {
    advance: AuthorityAdvance,
}

/// The writer's integrity state, witness index and last head, held beside the checkpoint.
pub(crate) struct AuthorityShadow {
    integrity: IntegrityState,
    witness: WitnessIndex,
    head: Option<AuthorityHead>,
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    rows: ShadowRows,
}

impl std::fmt::Debug for AuthorityShadow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthorityShadow")
            .field("integrity", &self.integrity)
            .field("witness", &self.witness)
            .field("revision", &self.head.as_ref().map(|head| head.revision))
            .finish_non_exhaustive()
    }
}

impl AuthorityShadow {
    /// The shadow of a store with no head: no rows, a zero sum.
    pub(crate) fn empty() -> Self {
        Self {
            integrity: IntegrityState::default(),
            witness: WitnessIndex::default(),
            head: None,
            #[cfg(any(test, feature = "authority-shadow-oracle"))]
            rows: ShadowRows::default(),
        }
    }

    /// The shadow of a state restored from the legacy composite at `revision`: every row
    /// written at that revision. Phase 5 loads these rows from the store instead.
    pub(crate) fn bootstrap(
        custody: &ServiceCustody,
        operator: &OperatorPrincipal,
        revision: SnapshotRevision,
        components: &ComponentBases<'_>,
    ) -> Result<Self, ServiceError> {
        let mut shadow = Self::empty();
        let changes = full_changes(components)?;
        let staged = shadow.stage(
            custody,
            operator,
            revision,
            &components.client_auth.head_scalars(),
            &changes,
        )?;
        shadow.install(staged);
        Ok(shadow)
    }

    /// Stage one commit at `revision`, the next after the shadow's head (any revision when
    /// there is no head yet: genesis or bootstrap).
    pub(crate) fn stage(
        &self,
        custody: &ServiceCustody,
        operator: &OperatorPrincipal,
        revision: SnapshotRevision,
        scalars: &ClientAuthHeadScalars,
        changes: &AuthorityChanges,
    ) -> Result<StagedAuthority, ServiceError> {
        if let Some(head) = &self.head
            && head.revision.0.checked_add(1) != Some(revision.0)
        {
            return Err(ServiceError::PersistenceFailed {
                detail: format!(
                    "the authority shadow is at revision {} and cannot stage revision {revision}",
                    head.revision
                ),
            });
        }
        let advance = self.integrity.advance(
            &self.witness,
            &AdvanceContext {
                keys: custody.authority_integrity(),
                signer: custody.state_binding_signer(),
                operator: operator.as_str(),
                revision,
                scalars,
            },
            changes,
        )?;
        Ok(StagedAuthority { advance })
    }

    /// Install a staged commit after its candidate installed.
    pub(crate) fn install(&mut self, staged: StagedAuthority) {
        let AuthorityAdvance {
            head,
            head_bytes,
            entity_writes,
            token_rows,
            token_deletes,
            integrity_after,
            witness_updates,
        } = staged.advance;
        #[cfg(any(test, feature = "authority-shadow-oracle"))]
        self.rows
            .apply(&head_bytes, &entity_writes, &token_rows, &token_deletes);
        #[cfg(not(any(test, feature = "authority-shadow-oracle")))]
        let _ = (head_bytes, entity_writes, token_rows, token_deletes);
        self.integrity = integrity_after;
        self.witness.apply(witness_updates);
        self.head = Some(head);
    }
}

#[cfg(any(test, feature = "authority-shadow-oracle"))]
use oracle::ShadowRows;

#[cfg(any(test, feature = "authority-shadow-oracle"))]
mod oracle {
    //! The test hook. Every assertion here is a panic: a divergence is a defect in change
    //! capture, a row codec or the digest, never an operational condition.

    use std::collections::BTreeMap;

    use ratahq_identity::domain::HandleDerivationKey;
    use ratahq_state::RowChange;
    use ratahq_store::{EntityKey, EntityRow, SnapshotRevision, TokenRow};
    use sha2::{Digest, Sha256};

    use super::{AuthorityShadow, ComponentBases};
    use crate::{
        authority_integrity::{
            IntegrityError, IntegrityState, LoadContext, StagedEntityWrite, VerifiedAuthority,
            verify_load,
        },
        client_auth::{self, ClientAuthAuthority, ClientAuthLoader, TokenRowChange},
        custody::ServiceCustody,
        owner_grants::{self, OwnerGrantAuthority, OwnerGrantLoader},
    };

    /// Above this many entity rows the full load-back runs every [`FULL_LOAD_STRIDE`]th
    /// revision instead of every commit.
    /// The same cadence as the phase 2 row oracles.
    const FULL_LOAD_EVERY_COMMIT_UP_TO: usize = 512;
    const FULL_LOAD_STRIDE: u64 = 64;
    /// Above this many entity rows the incremental-against-recomputed sum check runs every
    /// [`RECOMPUTE_STRIDE`]th revision.
    const RECOMPUTE_EVERY_COMMIT_UP_TO: usize = 4_096;
    const RECOMPUTE_STRIDE: u64 = 16;
    /// The refusal fingerprint digests every row up to this many entity rows.
    const DIGEST_ROWS_UP_TO: usize = 512;

    /// The rows the shadow would have written: the stand-in for `authority_entities`,
    /// `authority_tokens` and the head row.
    #[derive(Clone, Debug, Default)]
    pub(crate) struct ShadowRows {
        entities: BTreeMap<EntityKey, EntityRow>,
        tokens: BTreeMap<String, TokenRow>,
        head_bytes: Option<Vec<u8>>,
        generation: u64,
    }

    impl ShadowRows {
        /// Apply one commit with the store contract's exactness: an insert creates its row, a
        /// replace or delete finds exactly the row whose MAC it expects (design section 3 and
        /// section 12, adopted recommendation 3), a token insert creates its row.
        pub(super) fn apply(
            &mut self,
            head_bytes: &[u8],
            entity_writes: &[StagedEntityWrite],
            token_rows: &[TokenRow],
            token_deletes: &[String],
        ) {
            self.check_store_contract(head_bytes, entity_writes, token_rows);
            for write in entity_writes {
                match write {
                    StagedEntityWrite::Insert(row) => {
                        let previous = self.entities.insert(row.key(), row.clone());
                        assert!(
                            previous.is_none(),
                            "authority shadow: insert of {}/{} found a stored row",
                            row.collection,
                            row.entity_key
                        );
                    }
                    StagedEntityWrite::Replace {
                        row,
                        expected_row_mac,
                    } => {
                        let previous = self.entities.insert(row.key(), row.clone());
                        assert!(
                            previous.is_some_and(|previous| previous.row_mac == *expected_row_mac),
                            "authority shadow: replace of {}/{} found no row with the expected MAC",
                            row.collection,
                            row.entity_key
                        );
                    }
                    StagedEntityWrite::Delete {
                        key,
                        expected_row_mac,
                    } => {
                        let previous = self.entities.remove(key);
                        assert!(
                            previous.is_some_and(|previous| previous.row_mac == *expected_row_mac),
                            "authority shadow: delete of {}/{} found no row with the expected MAC",
                            key.collection,
                            key.entity_key
                        );
                    }
                }
            }
            for verifier in token_deletes {
                assert!(
                    self.tokens.remove(verifier).is_some(),
                    "authority shadow: a token delete found no token row"
                );
            }
            for token in token_rows {
                let previous = self.tokens.insert(token.verifier.clone(), token.clone());
                assert!(
                    previous.is_none(),
                    "authority shadow: a token insert found a stored token row"
                );
            }
            self.head_bytes = Some(head_bytes.to_vec());
            self.generation += 1;
        }

        /// The store's own input gate over the commit this would be (design section 3): row
        /// shapes, one write per key, written and issued revisions equal to the commit's. The
        /// first apply is genesis or the start-up bootstrap, a whole-state export the per-commit
        /// bounds do not describe, so it is held to the row shapes only.
        fn check_store_contract(
            &self,
            head_bytes: &[u8],
            entity_writes: &[StagedEntityWrite],
            token_rows: &[TokenRow],
        ) {
            let writes: Vec<_> = entity_writes
                .iter()
                .map(StagedEntityWrite::as_store_write)
                .collect();
            let head = ratahq_store::SealedServiceSnapshot {
                snapshot_bytes: head_bytes.to_vec(),
            };
            let revision = match crate::authority_integrity::AuthorityHead::parse(head_bytes) {
                Ok(head) => head.revision,
                Err(error) => panic!("authority shadow: a staged head does not parse: {error}"),
            };
            let expected =
                (self.generation > 0).then(|| SnapshotRevision(revision.0.saturating_sub(1)));
            let commit = ratahq_store::AuthorityCommit {
                head: &head,
                expected,
                entities: &writes,
                token_inserts: token_rows,
                expire_tokens_through_unix_seconds: None,
                operation: None,
            };
            let checked = if self.generation > 0 {
                ratahq_store::check_authority_commit(&commit)
            } else {
                writes
                    .iter()
                    .try_for_each(|write| match write {
                        ratahq_store::EntityWrite::Insert(row) => {
                            ratahq_store::check_entity_row(row)
                        }
                        _ => Err(ratahq_store::StoreError::RecordRefused {
                            reason: "a first commit writes inserts only".to_owned(),
                        }),
                    })
                    .and_then(|()| {
                        token_rows
                            .iter()
                            .try_for_each(ratahq_store::check_token_row)
                    })
            };
            if let Err(error) =
                checked.and_then(|()| ratahq_store::check_authority_revisions(&commit, revision))
            {
                panic!("authority shadow: the store contract refuses revision {revision}: {error}");
            }
        }
    }

    /// A copy of the shadow's rows, in store page order.
    #[cfg(test)]
    #[derive(Clone, Debug)]
    pub(crate) struct ShadowSnapshot {
        pub(crate) head_bytes: Vec<u8>,
        pub(crate) entities: Vec<EntityRow>,
        pub(crate) tokens: Vec<TokenRow>,
    }

    /// What must not move when a command refuses: O(1) parts always, a digest of every row
    /// while the shadow is small.
    #[derive(Debug, Eq, PartialEq)]
    pub(crate) struct ShadowFingerprint {
        generation: u64,
        entities: usize,
        tokens: usize,
        witness: usize,
        head_bytes: Option<Vec<u8>>,
        integrity: IntegrityState,
        rows_digest: Option<[u8; 32]>,
    }

    /// The four loaders, fed by collection prefix, exactly as a start-up load will feed them.
    pub(crate) struct ComponentLoaders {
        identity: ratahq_identity::RegisterLoader,
        registry: ratahq_tenancy::registry::RegistryLoader,
        client_auth: Option<ClientAuthLoader>,
        owner_grants: OwnerGrantLoader,
    }

    /// The `&'static` collection name of a stored row, and whether a loader owns it.
    fn known_collection(collection: &str) -> Option<&'static str> {
        use ratahq_tenancy::registry as tenancy;
        let tenancy_collections = [
            tenancy::META_ROWS,
            tenancy::TENANT_ROWS,
            tenancy::APPLICATION_ROWS,
            tenancy::LIFECYCLE_ROWS,
            tenancy::LIFECYCLE_TRANSITION_ROWS,
            tenancy::CREDENTIAL_EPOCH_ROWS,
            tenancy::TOMBSTONE_ROWS,
            tenancy::ATTEMPT_ROWS,
            tenancy::SINGLETON_ROWS,
        ];
        let client_collections = [
            client_auth::META_ROWS,
            client_auth::REGISTRATION_ROWS,
            client_auth::GRANT_ROWS,
            client_auth::APPLICATION_AUTHORITY_ROWS,
            client_auth::ONBOARDING_PACKAGE_ROWS,
            client_auth::CONSUMED_ONBOARDING_PACKAGE_ROWS,
            client_auth::REGISTRATION_APPROVED_ROWS,
            client_auth::ADJUDICATION_CLIENT_ROWS,
            client_auth::RETIRED_ADJUDICATOR_KEY_ROWS,
            client_auth::REGISTRATION_REQUEST_ROWS,
            client_auth::IDENTITY_PROPOSAL_ROWS,
            client_auth::ASSERTION_REPLAY_ROWS,
        ];
        let grant_collections = [
            owner_grants::GRANT_ROWS,
            owner_grants::CONSENT_REVISION_ROWS,
        ];
        ratahq_identity::IDENTITY_COLLECTIONS
            .into_iter()
            .chain(tenancy_collections)
            .chain(client_collections)
            .chain(grant_collections)
            .find(|known| *known == collection)
    }

    fn loader_refusal(row: &EntityRow, detail: String) -> IntegrityError {
        IntegrityError::RowRefusedByLoader {
            collection: row.collection.clone(),
            key: row.entity_key.clone(),
            detail,
        }
    }

    impl ComponentLoaders {
        /// The handle key comes from configuration (lead decision 5); the client authority's
        /// scalars come from the verified head, so its loader is built once the head verifies.
        pub(crate) fn new(handle_key: HandleDerivationKey) -> Self {
            Self {
                identity: ratahq_identity::RegisterLoader::new(handle_key),
                registry: ratahq_tenancy::registry::RegistryLoader::new(),
                client_auth: None,
                owner_grants: OwnerGrantLoader::new(),
            }
        }

        fn client_auth(
            &mut self,
            head: &client_auth::ClientAuthHeadScalars,
        ) -> &mut ClientAuthLoader {
            self.client_auth
                .get_or_insert_with(|| ClientAuthLoader::new(head.clone()))
        }

        pub(crate) fn accept(
            &mut self,
            head: &client_auth::ClientAuthHeadScalars,
            row: &EntityRow,
        ) -> Result<(), IntegrityError> {
            let Some(collection) = known_collection(&row.collection) else {
                return Err(IntegrityError::UnknownCollection {
                    collection: row.collection.clone(),
                });
            };
            let change = RowChange {
                collection,
                key: row.entity_key.clone(),
                tenant: row.tenant_id.clone(),
                value: Some(row.value_bytes.clone()),
            };
            let (prefix, _) = collection.split_once('/').unwrap_or((collection, ""));
            match prefix {
                "identity" => self
                    .identity
                    .accept(change)
                    .map_err(|error| loader_refusal(row, error.to_string())),
                "tenancy" => self
                    .registry
                    .accept(&change)
                    .map_err(|error| loader_refusal(row, error.to_string())),
                "client" => self
                    .client_auth(head)
                    .accept(&change)
                    .map_err(|error| loader_refusal(row, error.to_string())),
                _ => self
                    .owner_grants
                    .accept(&change)
                    .map_err(|error| loader_refusal(row, error.to_string())),
            }
        }

        pub(crate) fn accept_token(
            &mut self,
            head: &client_auth::ClientAuthHeadScalars,
            token: &TokenRow,
        ) -> Result<(), IntegrityError> {
            self.client_auth(head)
                .accept_token(&TokenRowChange {
                    verifier: token.verifier.clone(),
                    client_id: token.client_id.clone(),
                    expires_at_unix_seconds: token.expires_at_unix_seconds,
                    value: Some(token.value_bytes.clone()),
                })
                .map_err(|error| IntegrityError::TokenRefusedByLoader {
                    client_id: token.client_id.clone(),
                    detail: error.to_string(),
                })
        }

        pub(crate) fn finish(
            mut self,
            head: &client_auth::ClientAuthHeadScalars,
        ) -> Result<LoadedComponents, String> {
            self.client_auth(head);
            Ok(LoadedComponents {
                identity: self
                    .identity
                    .finish()
                    .map_err(|error| format!("identity rows do not load: {error}"))?,
                registry: self
                    .registry
                    .finish()
                    .map_err(|error| format!("registry rows do not load: {error}"))?,
                client_auth: self
                    .client_auth
                    .take()
                    .ok_or("no client authority loader")?
                    .finish()
                    .map_err(|error| format!("client authority rows do not load: {error}"))?,
                owner_grants: self
                    .owner_grants
                    .finish()
                    .map_err(|error| format!("owner grant rows do not load: {error}"))?,
            })
        }
    }

    pub(crate) struct LoadedComponents {
        pub(crate) identity: ratahq_identity::register::IdentityRegister,
        pub(crate) registry: ratahq_tenancy::registry::ApplicationRegistry,
        pub(crate) client_auth: ClientAuthAuthority,
        pub(crate) owner_grants: OwnerGrantAuthority,
    }

    /// Verify a snapshot and load it through the four loaders: the start-up path of design
    /// section 5, steps 2–5, over in-memory rows.
    #[cfg(test)]
    pub(crate) fn load_snapshot(
        context: &LoadContext<'_>,
        handle_key: HandleDerivationKey,
        snapshot: &ShadowSnapshot,
    ) -> Result<(VerifiedAuthority, LoadedComponents), IntegrityError> {
        load_rows(
            context,
            handle_key,
            &snapshot.head_bytes,
            &snapshot.entities,
            &snapshot.tokens,
        )
    }

    fn load_rows<'a>(
        context: &LoadContext<'_>,
        handle_key: HandleDerivationKey,
        head_bytes: &[u8],
        entities: impl IntoIterator<Item = &'a EntityRow>,
        tokens: impl IntoIterator<Item = &'a TokenRow> + Clone,
    ) -> Result<(VerifiedAuthority, LoadedComponents), IntegrityError> {
        let head = crate::authority_integrity::AuthorityHead::parse(head_bytes)?;
        let scalars = head.scalars.clone();
        let mut loaders = ComponentLoaders::new(handle_key);
        let verified = verify_load(
            context,
            head_bytes,
            entities,
            tokens.clone(),
            |row| loaders.accept(&scalars, row),
            |_| Ok(()),
        )?;
        // Tokens reach their loader after verify_load has checked every one of them.
        for token in tokens {
            loaders.accept_token(&scalars, token)?;
        }
        let loaded =
            loaders
                .finish(&scalars)
                .map_err(|detail| IntegrityError::RowRefusedByLoader {
                    collection: "*".to_owned(),
                    key: "*".to_owned(),
                    detail,
                })?;
        Ok((verified, loaded))
    }

    fn first_difference(label: &str, live: &str, loaded: &str) -> String {
        let line = live
            .split(", ")
            .zip(loaded.split(", "))
            .find(|(left, right)| left != right);
        match line {
            Some((left, right)) => format!("{label}: live has `{left}` where rows load `{right}`"),
            None => format!(
                "{label}: lengths differ ({} against {})",
                live.len(),
                loaded.len()
            ),
        }
    }

    impl AuthorityShadow {
        #[cfg(test)]
        pub(crate) fn snapshot(&self) -> ShadowSnapshot {
            ShadowSnapshot {
                head_bytes: self.rows.head_bytes.clone().unwrap_or_default(),
                entities: self.rows.entities.values().cloned().collect(),
                tokens: self.rows.tokens.values().cloned().collect(),
            }
        }

        pub(crate) fn fingerprint(&self) -> ShadowFingerprint {
            let rows_digest = (self.rows.entities.len() <= DIGEST_ROWS_UP_TO).then(|| {
                let mut digest = Sha256::new();
                for row in self.rows.entities.values() {
                    digest.update(ratahq_canonical::length_prefixed([
                        row.collection.as_bytes(),
                        row.entity_key.as_bytes(),
                        row.tenant_id.as_deref().unwrap_or("\0").as_bytes(),
                        &row.schema_version.to_be_bytes(),
                        &row.written_revision.0.to_be_bytes(),
                        &row.value_bytes,
                        &row.row_mac,
                    ]));
                }
                for token in self.rows.tokens.values() {
                    digest.update(ratahq_canonical::length_prefixed([
                        token.verifier.as_bytes(),
                        token.client_id.as_bytes(),
                        &token.expires_at_unix_seconds.to_be_bytes(),
                        &token.issued_revision.0.to_be_bytes(),
                        &token.value_bytes,
                        &token.row_mac,
                    ]));
                }
                digest.finalize().into()
            });
            ShadowFingerprint {
                generation: self.rows.generation,
                entities: self.rows.entities.len(),
                tokens: self.rows.tokens.len(),
                witness: self.witness.len(),
                head_bytes: self.rows.head_bytes.clone(),
                integrity: self.integrity.clone(),
                rows_digest,
            }
        }

        /// The phase 3 proof, after every installed commit:
        ///
        /// - (c) the head parses strictly and verifies (operator, signature, revision), always;
        /// - (b) the sum recomputed from every row's fields equals the running sum — every
        ///   commit up to [`RECOMPUTE_EVERY_COMMIT_UP_TO`] rows, then every
        ///   [`RECOMPUTE_STRIDE`]th revision;
        /// - (a) the rows load through [`verify_load`] and the four component loaders to
        ///   components equal to the live ones, with the running integrity state and witness
        ///   index — every commit up to [`FULL_LOAD_EVERY_COMMIT_UP_TO`] rows, then every
        ///   [`FULL_LOAD_STRIDE`]th revision.
        pub(crate) fn assert_matches_live(
            &self,
            custody: &ServiceCustody,
            operator: &str,
            handle_key: &HandleDerivationKey,
            live: &ComponentBases<'_>,
            revision: SnapshotRevision,
            legacy_restore_refuses: impl FnOnce() -> bool,
        ) {
            let Some(head) = &self.head else {
                panic!("authority shadow: no head after a commit at revision {revision}");
            };
            assert_eq!(
                head.revision, revision,
                "authority shadow: head revision differs from the durable revision"
            );
            let keys = custody.authority_integrity();
            let verifying_key = match custody.state_binding_verifying_key() {
                Ok(key) => key,
                Err(error) => panic!("authority shadow: no verifying key: {error}"),
            };
            let context = LoadContext {
                keys,
                verifying_key: &verifying_key,
                operator,
                stored_revision: revision,
            };
            let head_bytes = self.rows.head_bytes.clone().unwrap_or_default();
            match crate::authority_integrity::verify_head(&context, &head_bytes) {
                Ok(parsed) => assert!(
                    parsed == *head,
                    "authority shadow: the stored head bytes are not the running head"
                ),
                Err(error) => panic!("authority shadow: head refused at {revision}: {error}"),
            }
            let size = self.rows.entities.len();
            if size <= RECOMPUTE_EVERY_COMMIT_UP_TO || revision.0.is_multiple_of(RECOMPUTE_STRIDE) {
                match IntegrityState::recompute(keys, operator, self.rows.entities.values()) {
                    Ok(recomputed) => assert!(
                        recomputed == self.integrity,
                        "authority shadow: the running sum differs from the sum recomputed \
                         over {size} rows at revision {revision}"
                    ),
                    Err(error) => panic!("authority shadow: recompute refused: {error}"),
                }
            }
            if size > FULL_LOAD_EVERY_COMMIT_UP_TO && !revision.0.is_multiple_of(FULL_LOAD_STRIDE) {
                return;
            }
            let loaded = load_rows(
                &context,
                handle_key.clone(),
                &head_bytes,
                self.rows.entities.values(),
                self.rows.tokens.values(),
            );
            let (verified, loaded) = match loaded {
                Ok(loaded) => loaded,
                // A component loader runs the sealed restore's own checks. A live state those
                // checks refuse (reached through a test seam that bypasses a command's
                // guards) refuses the legacy restart too; agreement in refusal is the
                // property, as in the phase 2 row oracles.
                Err(IntegrityError::RowRefusedByLoader { .. }) if legacy_restore_refuses() => {
                    return;
                }
                Err(error) => {
                    panic!("authority shadow: rows refused at revision {revision}: {error}")
                }
            };
            assert!(
                verified.integrity == self.integrity,
                "authority shadow: the loaded integrity state differs from the running one"
            );
            assert!(
                verified.witness == self.witness,
                "authority shadow: the loaded witness index differs from the running one"
            );
            assert!(
                verified.head == *head,
                "authority shadow: the loaded head differs from the running head"
            );
            if loaded.identity != *live.identity {
                panic!(
                    "authority shadow at revision {revision}: {}",
                    first_difference(
                        "identity",
                        &format!("{:?}", live.identity),
                        &format!("{:?}", loaded.identity)
                    )
                );
            }
            let (live_registry, loaded_registry) = (
                format!("{:?}", live.registry),
                format!("{:?}", loaded.registry),
            );
            if live_registry != loaded_registry {
                panic!(
                    "authority shadow at revision {revision}: {}",
                    first_difference("registry", &live_registry, &loaded_registry)
                );
            }
            if loaded.client_auth != *live.client_auth {
                panic!(
                    "authority shadow at revision {revision}: {}",
                    first_difference(
                        "client authority",
                        &format!("{:?}", live.client_auth),
                        &format!("{:?}", loaded.client_auth)
                    )
                );
            }
            if loaded.owner_grants != *live.owner_grants {
                panic!(
                    "authority shadow at revision {revision}: {}",
                    first_difference(
                        "owner grants",
                        &format!("{:?}", live.owner_grants),
                        &format!("{:?}", loaded.owner_grants)
                    )
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "authority_rows_tests.rs"]
mod tests;
