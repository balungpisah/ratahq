//! Row, change-capture and per-membership-bound tests of the owner grants (R8 phase 2c).

#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use ratahq_state::RowChange;
use sha2::{Digest, Sha256};

use super::*;
use crate::client_auth::AuthorityRowRefused;

async fn rich_grants() -> OwnerGrantAuthority {
    crate::client_auth::rows_fixture::rich_service()
        .await
        .service()
        .core
        .owner_grants()
        .clone()
}

fn grant(subject: &str, grant_id: &str) -> StoredOwnerPresentationGrant {
    StoredOwnerPresentationGrant {
        grant_id: grant_id.to_owned(),
        tenant_id: "tenant".to_owned(),
        application_id: "application".to_owned(),
        subject: subject.to_owned(),
        purpose: crate::consumer::ContributionPurpose::LivingRecord,
        recipient: "recipient".to_owned(),
        period_start: 10,
        period_end: 20,
        registered_at_unix_seconds: 100,
        identity: StoredGrantIdentityBinding {
            membership_epoch: 1,
            binding_epoch: 1,
        },
    }
}

fn grant_id(index: usize) -> String {
    format!("grant-{index:017}")
}

/// R8 phase 2c leaves the sealed owner-grant bytes unchanged. Captured from this generator at
/// `e2db5cc`, with the ordered maps, before the collections became copy-on-write.
#[tokio::test]
async fn legacy_owner_grant_bytes_are_unchanged() {
    let grants = rich_grants().await;
    let mut sealed = Vec::new();
    grants.write_snapshot(&mut sealed).unwrap();
    assert_eq!(sealed.len(), 1_643);
    assert_eq!(grants.serialized_len(), 1_643);
    assert_eq!(
        hex::encode(Sha256::digest(&sealed)),
        "5f91f29c896c4b61332630fd6fd8b05251fabe4e3c016e8edd1913fb1aa36efc"
    );
    let restored = OwnerGrantAuthority::restore(serde_json::from_slice(&sealed).unwrap()).unwrap();
    assert_eq!(restored, grants);
}

#[tokio::test]
async fn owner_grant_rows_then_loader_equals_restore() {
    let grants = rich_grants().await;
    let rows = grants.row_map();
    assert_eq!(
        rows.keys()
            .map(|(collection, _)| *collection)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([GRANT_ROWS, CONSENT_REVISION_ROWS])
    );
    assert!(
        rows.values()
            .all(|row| row.tenant.as_deref() == Some("tenant-management"))
    );
    let mut loader = OwnerGrantLoader::new();
    for row in rows.values().rev() {
        loader.accept(row).unwrap();
    }
    let loaded = loader.finish().unwrap();
    assert_eq!(
        loaded,
        OwnerGrantAuthority::restore(grants.state.clone()).unwrap()
    );
    assert_eq!(loaded, grants);
    let mut probe = loaded.clone();
    let mut changes = 0;
    probe.take_changes(&loaded, |_| changes += 1).unwrap();
    assert_eq!(changes, 0);
}

#[tokio::test]
async fn the_owner_grant_loader_refuses_rows_no_live_state_could_produce() {
    let rows: Vec<RowChange> = rich_grants().await.row_map().into_values().collect();
    let load = |rows: Vec<RowChange>| {
        let mut loader = OwnerGrantLoader::new();
        for row in &rows {
            loader.accept(row)?;
        }
        loader.finish().map(|_| ())
    };
    assert_eq!(load(rows.clone()), Ok(()));
    let refused = |detail: &str, outcome: Result<(), AuthorityRowRefused>| {
        let refusal = outcome.unwrap_err();
        assert!(refusal.detail.contains(detail), "{detail}: {refusal}");
    };
    let first_grant = rows
        .iter()
        .position(|row| row.collection == GRANT_ROWS)
        .unwrap();
    let first_revision = rows
        .iter()
        .position(|row| row.collection == CONSENT_REVISION_ROWS)
        .unwrap();

    let mut unknown = rows.clone();
    unknown[first_grant].collection = "grants/unknown";
    refused("does not belong", load(unknown));

    let mut twice = rows.clone();
    twice.push(rows[first_revision].clone());
    refused("presented twice", load(twice));

    let mut undecodable = rows.clone();
    undecodable[first_revision].value = Some(b"{\"revision\":-1}".to_vec());
    refused("does not decode", load(undecodable));

    let mut deletion = rows.clone();
    deletion[first_grant].value = None;
    refused("is a deletion", load(deletion));

    let mut rekeyed = rows.clone();
    rekeyed[first_grant].key.push('x');
    refused("holds a grant keyed", load(rekeyed));

    let mut retenanted = rows.clone();
    retenanted[first_revision].tenant = Some("tenant-other".to_owned());
    refused("carries tenant", load(retenanted));

    let mut malformed = rows.clone();
    malformed[first_revision].key = "tenant-management".to_owned();
    refused("names no tenant", load(malformed));

    // A grant whose membership has no consent-revision row.
    let held: StoredOwnerPresentationGrant =
        serde_json::from_slice(rows[first_grant].value.as_deref().unwrap()).unwrap();
    let membership = owner_grant_membership_key(&held);
    let unconsented: Vec<RowChange> = rows
        .iter()
        .filter(|row| !(row.collection == CONSENT_REVISION_ROWS && row.key == membership))
        .cloned()
        .collect();
    refused(ClientAuthError::InvalidOperation.code(), load(unconsented));
}

#[test]
fn one_membership_cannot_exceed_its_grant_bound_and_others_are_unaffected() {
    let mut authority = OwnerGrantAuthority::new();
    for index in 0..MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP {
        authority
            .insert_owner_presentation_grant(grant("crowded", &grant_id(index)), index as u64)
            .unwrap();
    }
    let full = MAX_LIVE_OWNER_GRANTS_PER_MEMBERSHIP as u64;
    let before = authority.clone();
    assert_eq!(
        authority.insert_owner_presentation_grant(grant("crowded", &grant_id(999)), full),
        Err(ClientAuthError::OwnerGrantCapacity)
    );
    assert_eq!(authority, before);
    // A stale expected revision still names staleness first.
    assert_eq!(
        authority.insert_owner_presentation_grant(grant("crowded", &grant_id(999)), 0),
        Err(ClientAuthError::OwnerGrantStale)
    );
    // An exact replay of a held grant, and its supersession and narrowing, are not new grants.
    assert_eq!(
        authority.insert_owner_presentation_grant(grant("crowded", &grant_id(0)), 0),
        Ok(full)
    );
    let mut replacement = grant("crowded", &grant_id(0));
    replacement.recipient = "replacement".to_owned();
    assert_eq!(
        authority.supersede_owner_presentation_grant(replacement, full),
        Ok(full + 1)
    );
    // Another membership in the same application is unaffected.
    authority
        .insert_owner_presentation_grant(grant("quiet", &grant_id(500)), 0)
        .unwrap();
    // Withdrawing one frees a slot.
    authority
        .withdraw_owner_presentation_grant(
            "tenant",
            "application",
            &grant_id(1),
            "crowded",
            full + 1,
        )
        .unwrap();
    authority
        .insert_owner_presentation_grant(grant("crowded", &grant_id(999)), full + 2)
        .unwrap();
    // Restore refuses a membership over its bound, which admission cannot produce.
    let mut state = authority.state.clone();
    let extra = grant("crowded", &grant_id(1_000));
    state.grants.insert(owner_grant_key(&extra), extra);
    assert_eq!(
        OwnerGrantAuthority::restore(state),
        Err(ClientAuthError::InvalidOperation)
    );
}

fn apply(
    model: &mut BTreeMap<(&'static str, String), RowChange>,
    live: &mut OwnerGrantAuthority,
    base: &OwnerGrantAuthority,
) {
    live.take_changes(base, |row| {
        let key = (row.collection, row.key.clone());
        if row.value.is_some() {
            model.insert(key, row);
        } else {
            assert!(
                model.remove(&key).is_some(),
                "deleted an absent row {key:?}"
            );
        }
    })
    .unwrap();
}

/// Base rows plus every change set equal the new rows, over long random command sequences,
/// and reclaiming one membership leaves every other membership's grants in place.
#[test]
fn owner_grant_rows_track_random_commands() {
    let mut live = OwnerGrantAuthority::new();
    let mut model = live.row_map();
    let mut base = live.clone();
    let mut seed = 0xD1B5_4A32_D192_ED03_u64;
    let mut next = move |bound: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % bound
    };
    let subjects = ["member-a", "member-b", "member-c", "member-d"];
    let mut refused = 0_usize;
    for step in 0..600_usize {
        let subject = subjects[next(subjects.len() as u64) as usize];
        let revision = live.owner_grant_consent_revision("tenant", "application", subject);
        let id = grant_id(next(12) as usize);
        let outcome = match next(10) {
            0..=3 => live
                .insert_owner_presentation_grant(grant(subject, &id), revision)
                .map(|_| ()),
            4 => live
                .withdraw_owner_presentation_grant("tenant", "application", &id, subject, revision)
                .map(|_| ()),
            5 => {
                let mut replacement = grant(subject, &id);
                replacement.recipient = format!("recipient-{step}");
                live.supersede_owner_presentation_grant(replacement, revision)
                    .map(|_| ())
            }
            6 => live
                .narrow_owner_presentation_grant(
                    "tenant",
                    "application",
                    &id,
                    subject,
                    (11, 19),
                    revision,
                )
                .map(|_| ()),
            7 => live
                .insert_owner_presentation_grant(grant(subject, &id), revision + 1)
                .map(|_| ()),
            _ => {
                let others: Vec<(String, StoredOwnerPresentationGrant)> = live
                    .state
                    .grants
                    .sorted_iter()
                    .filter(|(_, held)| held.subject != subject)
                    .map(|(key, held)| (key.clone(), held.clone()))
                    .collect();
                let reclaimed =
                    live.reclaim_owner_grants_for_membership("tenant", "application", subject);
                for (key, held) in others {
                    assert_eq!(live.state.grants.get(&key), Some(&held));
                }
                reclaimed.map(|_| ())
            }
        };
        refused += usize::from(outcome.is_err());
        apply(&mut model, &mut live, &base);
        assert!(model == live.row_map(), "rows drifted at step {step}");
        base = live.clone();
    }
    assert!(refused > 0 && refused < 500, "{refused} refusals");
}
