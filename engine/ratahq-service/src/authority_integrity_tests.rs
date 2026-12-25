//! Vectors pinned here were computed outside this implementation, with Python's `hmac` and
//! `hashlib` over the byte layouts of design section 4 / F3 (secret `00 01 … 1f`, operator
//! `operator-vector`).

#![allow(clippy::unwrap_used)]

use super::*;
use crate::custody::hmac_sha256;

const OPERATOR: &str = "operator-vector";

fn secret() -> [u8; 32] {
    std::array::from_fn(|index| index as u8)
}

fn keys() -> AuthorityIntegrityKeys {
    AuthorityIntegrityKeys::from_secret(&secret())
}

fn signer() -> StateBindingSigner {
    StateBindingSigner::from_custody_secret([9; 32])
}

fn verifying_key() -> StateBindingVerifyingKey {
    StateBindingVerifyingKey::from_configured_hex(&signer().verification_key_hex()).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    ratahq_canonical::encode_hex(bytes)
}

fn row(collection: &str, key: &str, tenant: Option<&str>, written: u64, value: &[u8]) -> EntityRow {
    EntityRow {
        collection: collection.to_owned(),
        entity_key: key.to_owned(),
        tenant_id: tenant.map(str::to_owned),
        schema_version: ENTITY_SCHEMA_VERSION,
        written_revision: SnapshotRevision(written),
        value_bytes: value.to_vec(),
        row_mac: [0; 32],
    }
}

/// The vectors were computed by hand for rows of schema version 1.
fn vector_row_one() -> EntityRow {
    EntityRow {
        schema_version: 1,
        ..row(
            "identity/person",
            "person-1",
            Some("tenant-a"),
            7,
            br#"{"v":1}"#,
        )
    }
}

fn vector_row_two() -> EntityRow {
    EntityRow {
        schema_version: 1,
        ..row("client/meta", "-", None, 5, br#"{"retention_policy":null}"#)
    }
}

fn scalars(clock: u64, length: u64, head: &str) -> ClientAuthHeadScalars {
    ClientAuthHeadScalars {
        clock_high_water_unix_seconds: clock,
        contribution_chain_length: length,
        contribution_chain_head_sha256: head.to_owned(),
    }
}

const VECTOR_CHAIN_HEAD: &str =
    "sha256:9414886b1ebf025db067a4cbd13a0903fbd9733a5372bba1b58bd72c1699b798";

#[test]
fn precomputed_pad_states_equal_the_plain_hmac() {
    let long_key = [0xaa_u8; 131];
    let block_key = [0x5c_u8; 64];
    for key in [
        b"".as_slice(),
        b"Jefe",
        &[0x0b; 20],
        &block_key,
        &long_key,
        &secret(),
    ] {
        let precomputed = PrecomputedHmac::new(key);
        for message in [b"".as_slice(), b"Hi There", &[0xdd; 50], &[0x01; 200]] {
            assert_eq!(precomputed.tag(message), hmac_sha256(key, message));
        }
    }
    assert_eq!(
        hex(&PrecomputedHmac::new(&[0x0b; 20]).tag(b"Hi There")),
        "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );
}

#[test]
fn sub_keys_match_the_hand_computed_vectors() {
    let secret = secret();
    for (info, expected) in [
        (
            ROW_KEY_INFO,
            "94b299587c20777192500a5220a2d387766c8862fa2f3236758e6ce179c0fcbe",
        ),
        (
            TERM_KEY_INFO,
            "ad255ab173fd7f301d713ff6adcf511c4b1d27e0ed7696262a31f0f7a546f6ca",
        ),
        (
            HEAD_KEY_INFO,
            "210ff151eea186b8b8196e3c83c08c24136120edf83372a140afa57b58f337cf",
        ),
        (
            TOKEN_KEY_INFO,
            "49830fbc547a6c48a4186a5fa3976d0ca5e6890b5bdd715616e561118da185ab",
        ),
        (
            WITNESS_KEY_INFO,
            "9204e6df393f36a4433523112a00a01f49fcab241cbd40075bf670595c8ee1fb",
        ),
    ] {
        assert_eq!(hex(&hmac_sha256(&secret, info)), expected);
    }
}

#[test]
fn the_row_message_has_the_hand_computed_layout() {
    let one = vector_row_one();
    assert_eq!(
        hex(&AuthorityIntegrityKeys::row_message(
            OPERATOR,
            &one.collection,
            &one.entity_key,
            one.tenant_id.as_deref(),
            one.schema_version,
            one.written_revision.0,
            &one.value_bytes,
        )
        .unwrap()),
        "000000000000001e7261746168713a617574686f726974793a656e746974792d726f773a7631000000000000000f6f70657261746f722d766563746f72000000000000000f6964656e746974792f706572736f6e0000000000000008706572736f6e2d3100000000000000090174656e616e742d6100000000000000020001000000000000000800000000000000070000000000000020afbf9d0f3560b0fd7795e81c42a0a79ee6b6fc67e064f77826aee642cad28d91"
    );
    let two = vector_row_two();
    assert_eq!(
        hex(&AuthorityIntegrityKeys::row_message(
            OPERATOR,
            &two.collection,
            &two.entity_key,
            None,
            two.schema_version,
            two.written_revision.0,
            &two.value_bytes,
        )
        .unwrap()),
        "000000000000001e7261746168713a617574686f726974793a656e746974792d726f773a7631000000000000000f6f70657261746f722d766563746f72000000000000000b636c69656e742f6d65746100000000000000012d000000000000000100000000000000000200010000000000000008000000000000000500000000000000208acafbe1d3e148c8338a2d0e8d9b0a58c90b492651e8ffae270dffbb09314e21"
    );
}

#[test]
fn row_tags_terms_and_the_sum_match_the_hand_computed_vectors() {
    let keys = keys();
    let tag_one = keys.row_mac(OPERATOR, &vector_row_one()).unwrap();
    let tag_two = keys.row_mac(OPERATOR, &vector_row_two()).unwrap();
    assert_eq!(
        hex(&tag_one),
        "b367610c3c232c31aedba16c702866c1ceef8435089a9e76befee7ed4ab8970f"
    );
    assert_eq!(
        hex(&tag_two),
        "bb82aa0fa927606c6c20fb2fb31a42ecb1bb234d1f6ef955ec765eece8f35aad"
    );
    let (term_one, term_two) = (keys.term(&tag_one), keys.term(&tag_two));
    assert_eq!(
        hex(&term_one),
        "e09fee788ccb56ee135ffe20ceae23287451cc03b40adfe78eee342b0009bb97"
    );
    assert_eq!(
        hex(&term_two),
        "19c60c5eb50c9a12dbb6526f916856948e105750ce1e5fe3fc3d8deaa01da62f"
    );
    let mut sum = SetSum::default();
    sum.add(&term_one);
    sum.add(&term_two);
    assert_eq!(
        hex(&sum.to_le_bytes()),
        "f965fbd641d8f000ef1551905f177abc0262235482293ecb8b2cc215a12661c7"
    );
    let mut difference = SetSum::default();
    difference.add(&term_one);
    difference.sub(&term_two);
    assert_eq!(
        hex(&difference.to_le_bytes()),
        "c7d9e11ad7bebcdb38a8abb13c46cd93e54075b3e5eb7f0492b0a7405feb1468"
    );
    sum.sub(&term_two);
    sum.sub(&term_one);
    assert_eq!(sum.to_le_bytes(), [0; 32]);
}

#[test]
fn the_head_tag_witness_slot_and_token_mac_match_the_hand_computed_vectors() {
    let keys = keys();
    let mut sum = SetSum::default();
    sum.add(&keys.term(&keys.row_mac(OPERATOR, &vector_row_one()).unwrap()));
    sum.add(&keys.term(&keys.row_mac(OPERATOR, &vector_row_two()).unwrap()));
    assert_eq!(
        hex(&keys.head_tag(
            OPERATOR,
            SnapshotRevision(7),
            2,
            &sum,
            &scalars(1999, 2, VECTOR_CHAIN_HEAD),
        )),
        "b243dd1d5f3119faccaee616e64d9c42ab1df68aac6802b68dab07c8b07d4f03"
    );
    assert_eq!(
        keys.witness_slot("identity/person", "person-1"),
        0x031da614bbcd29856261ef5e77847b2f
    );
    let value = br#"{"client_id":"client-vector","expires_at":1700000000}"#;
    let token = TokenRow {
        verifier: "ab".repeat(32),
        client_id: "client-vector".to_owned(),
        expires_at_unix_seconds: 1_700_000_000,
        issued_revision: SnapshotRevision(7),
        value_bytes: value.to_vec(),
        row_mac: [0; 32],
    };
    assert_eq!(
        hex(&keys.token_mac(OPERATOR, &token)),
        "9db5606d3d1cb30f66237461ced0bcfc7aea8e49c1814a9856da15907e4afcd0"
    );
}

#[test]
fn the_sum_carries_and_borrows_across_every_limb() {
    let mut sum = SetSum::default();
    sum.add(&[0xff; 32]);
    let mut one = [0_u8; 32];
    one[0] = 1;
    sum.add(&one);
    assert_eq!(sum.to_le_bytes(), [0; 32], "2^256 - 1 + 1 wraps to zero");
    sum.sub(&one);
    assert_eq!(
        sum.to_le_bytes(),
        [0xff; 32],
        "0 - 1 borrows through every limb"
    );
    let mut carry = [0_u8; 32];
    carry[7] = 0x80;
    let mut sum = SetSum::default();
    sum.add(&carry);
    sum.add(&carry);
    assert_eq!(sum.0, [0, 1, 0, 0], "a carry crosses into the next limb");
}

#[test]
fn a_present_but_empty_tenant_is_refused() {
    let keys = keys();
    assert!(
        keys.row_mac(OPERATOR, &row("x/y", "k", Some(""), 1, b"v"))
            .is_none()
    );
    let absent = keys
        .row_mac(OPERATOR, &row("x/y", "k", None, 1, b"v"))
        .unwrap();
    let present = keys
        .row_mac(OPERATOR, &row("x/y", "k", Some("\0"), 1, b"v"))
        .unwrap();
    assert_ne!(
        absent, present,
        "absent and present tenants never share bytes"
    );
    let refused = IntegrityState::default().advance(
        &WitnessIndex::default(),
        &AdvanceContext {
            keys: &keys,
            signer: &signer(),
            operator: OPERATOR,
            revision: SnapshotRevision(1),
            scalars: &scalars(0, 0, VECTOR_CHAIN_HEAD),
        },
        &AuthorityChanges::unknown_base(vec![RowChange {
            collection: "client/meta",
            key: "-".to_owned(),
            tenant: Some(String::new()),
            value: Some(b"{}".to_vec()),
        }]),
    );
    assert!(
        matches!(refused, Err(IntegrityError::EmptyTenant { .. })),
        "{refused:?}"
    );
}

#[test]
fn integrity_state_debug_never_shows_the_sum() {
    let keys = keys();
    let mut state = IntegrityState::default();
    state
        .sum
        .add(&keys.term(&keys.row_mac(OPERATOR, &vector_row_one()).unwrap()));
    state.entity_count = 1;
    let rendered = format!("{state:?} {state:#?}");
    let bytes = state.sum.to_le_bytes();
    let mut forbidden = vec![hex(&bytes), format!("{bytes:?}")];
    for limb in state.sum.0 {
        forbidden.push(limb.to_string());
        forbidden.push(format!("{limb:x}"));
        forbidden.push(format!("{limb:016x}"));
    }
    for window in bytes.windows(4) {
        forbidden.push(hex(window));
    }
    for needle in forbidden {
        assert!(!rendered.contains(&needle), "{rendered} shows {needle}");
    }
    assert!(rendered.contains("<redacted>"), "{rendered}");
}

fn context<'a>(
    keys: &'a AuthorityIntegrityKeys,
    signer: &'a StateBindingSigner,
    revision: u64,
    scalars: &'a ClientAuthHeadScalars,
) -> AdvanceContext<'a> {
    AdvanceContext {
        keys,
        signer,
        operator: OPERATOR,
        revision: SnapshotRevision(revision),
        scalars,
    }
}

fn upsert(collection: &'static str, key: &str, value: &[u8]) -> RowChange {
    RowChange {
        collection,
        key: key.to_owned(),
        tenant: None,
        value: Some(value.to_vec()),
    }
}

fn delete(collection: &'static str, key: &str) -> RowChange {
    RowChange {
        collection,
        key: key.to_owned(),
        tenant: None,
        value: None,
    }
}

fn inserted_row(advance: &AuthorityAdvance, index: usize) -> EntityRow {
    match &advance.entity_writes[index] {
        StagedEntityWrite::Insert(row) | StagedEntityWrite::Replace { row, .. } => row.clone(),
        StagedEntityWrite::Delete { .. } => panic!("expected an inserted or replaced row"),
    }
}

fn token(keys: &AuthorityIntegrityKeys, verifier: &str, client_id: &str) -> TokenRow {
    let mut token = TokenRow {
        verifier: verifier.to_owned(),
        client_id: client_id.to_owned(),
        expires_at_unix_seconds: 1_700_000_000,
        issued_revision: SnapshotRevision(1),
        value_bytes: format!("{{\"client_id\":\"{client_id}\",\"expires_at\":1700000000}}")
            .into_bytes(),
        row_mac: [0; AUTHORITY_ROW_MAC_BYTES],
    };
    token.row_mac = keys.token_mac(OPERATOR, &token);
    token
}

fn empty_head_advance() -> AuthorityAdvance {
    let keys = keys();
    let signer = signer();
    let scalars = scalars(0, 0, VECTOR_CHAIN_HEAD);
    IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 1, &scalars),
            &AuthorityChanges::default(),
        )
        .unwrap()
}

/// Apply staged writes to an ordered row map, as the store would.
fn apply(rows: &mut BTreeMap<EntityKey, EntityRow>, advance: &AuthorityAdvance) {
    for write in &advance.entity_writes {
        match write {
            StagedEntityWrite::Insert(row) => {
                assert!(rows.insert(row.key(), row.clone()).is_none())
            }
            StagedEntityWrite::Replace {
                row,
                expected_row_mac,
            } => assert_eq!(
                rows.insert(row.key(), row.clone()).unwrap().row_mac,
                *expected_row_mac
            ),
            StagedEntityWrite::Delete {
                key,
                expected_row_mac,
            } => assert_eq!(rows.remove(key).unwrap().row_mac, *expected_row_mac),
        }
    }
}

#[test]
fn advance_classifies_against_the_witness_and_tracks_the_recomputed_sum() {
    let (keys, signer, scalars) = (keys(), signer(), scalars(10, 0, VECTOR_CHAIN_HEAD));
    let mut state = IntegrityState::default();
    let mut witness = WitnessIndex::default();
    let mut rows = BTreeMap::new();
    let steps: [Vec<RowChange>; 4] = [
        vec![upsert("a/x", "1", b"one"), upsert("a/x", "2", b"two")],
        vec![
            upsert("a/x", "1", b"one-again"),
            upsert("b/y", "3", b"three"),
        ],
        vec![delete("a/x", "2"), upsert("a/x", "1", b"one")],
        vec![upsert("a/x", "2", b"two")],
    ];
    let expected_kinds = [
        vec!["insert", "insert"],
        vec!["replace", "insert"],
        vec!["delete", "replace"],
        vec!["insert"],
    ];
    for (index, (changes, kinds)) in steps.iter().zip(expected_kinds).enumerate() {
        let revision = index as u64 + 1;
        let advance = state
            .advance(
                &witness,
                &context(&keys, &signer, revision, &scalars),
                &AuthorityChanges::unknown_base(changes.clone()),
            )
            .unwrap();
        let found: Vec<&str> = advance
            .entity_writes
            .iter()
            .map(|write| match write {
                StagedEntityWrite::Insert(_) => "insert",
                StagedEntityWrite::Replace { .. } => "replace",
                StagedEntityWrite::Delete { .. } => "delete",
            })
            .collect();
        assert_eq!(found, kinds, "step {index}");
        apply(&mut rows, &advance);
        state = advance.integrity_after;
        witness.apply(advance.witness_updates);
        assert!(
            state == IntegrityState::recompute(&keys, OPERATOR, rows.values()).unwrap(),
            "step {index}: the running sum is the recomputed one"
        );
        assert_eq!(state.entity_count, rows.len() as u64);
        let verified = verify_load(
            &LoadContext {
                keys: &keys,
                verifying_key: &verifying_key(),
                operator: OPERATOR,
                stored_revision: SnapshotRevision(revision),
            },
            &advance.head_bytes,
            rows.values().cloned(),
            std::iter::empty(),
            |_| Ok(()),
            |_| Ok(()),
        )
        .unwrap();
        assert!(verified.integrity == state && verified.witness == witness);
    }
    // Same final rows, different history: the set digest depends only on the row versions.
    assert_eq!(rows.len(), 3);
}

#[test]
fn a_replace_subtracts_the_witnessed_term_not_a_reencoded_one() {
    let (keys, signer, scalars) = (keys(), signer(), scalars(0, 0, VECTOR_CHAIN_HEAD));
    let first = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 1, &scalars),
            &AuthorityChanges::unknown_base(vec![upsert("a/x", "1", b"one")]),
        )
        .unwrap();
    let mut witness = WitnessIndex::default();
    witness.apply(first.witness_updates);
    // A witness holding some other MAC for the slot moves the sum by that MAC's term: the
    // replace never re-derives the old row's MAC from anything but the witness.
    let mut forged = witness.clone();
    let slot = keys.witness_slot("a/x", "1");
    forged.slots.insert(slot, [0x42; 32]);
    let change = AuthorityChanges::unknown_base(vec![upsert("a/x", "1", b"two")]);
    let honest = first
        .integrity_after
        .advance(&witness, &context(&keys, &signer, 2, &scalars), &change)
        .unwrap();
    let drifted = first
        .integrity_after
        .advance(&forged, &context(&keys, &signer, 2, &scalars), &change)
        .unwrap();
    let StagedEntityWrite::Replace {
        expected_row_mac, ..
    } = &drifted.entity_writes[0]
    else {
        panic!("a witnessed key is replaced");
    };
    assert_eq!(*expected_row_mac, [0x42; 32]);
    assert!(honest.integrity_after != drifted.integrity_after);
}

#[test]
fn advance_refuses_an_unwitnessed_delete_and_a_key_written_twice() {
    let (keys, signer, scalars) = (keys(), signer(), scalars(0, 0, VECTOR_CHAIN_HEAD));
    let state = IntegrityState::default();
    let missing = state.advance(
        &WitnessIndex::default(),
        &context(&keys, &signer, 1, &scalars),
        &AuthorityChanges::unknown_base(vec![delete("a/x", "1")]),
    );
    assert!(
        matches!(missing, Err(IntegrityError::DeleteWithoutWitness { .. })),
        "{missing:?}"
    );
    let twice = state.advance(
        &WitnessIndex::default(),
        &context(&keys, &signer, 1, &scalars),
        &AuthorityChanges::unknown_base(vec![
            upsert("a/x", "1", b"one"),
            upsert("a/x", "1", b"two"),
        ]),
    );
    assert!(
        matches!(twice, Err(IntegrityError::DuplicateChange { .. })),
        "{twice:?}"
    );
}

fn head_json(edit: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>)) -> Vec<u8> {
    let (keys, signer, scalars) = (keys(), signer(), scalars(5, 1, VECTOR_CHAIN_HEAD));
    let advance = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 3, &scalars),
            &AuthorityChanges::default(),
        )
        .unwrap();
    let mut object: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&advance.head_bytes).unwrap();
    edit(&mut object);
    serde_json::to_vec(&object).unwrap()
}

#[test]
fn the_head_is_parsed_strictly() {
    let exact = head_json(|_| {});
    assert!(AuthorityHead::parse(&exact).is_ok());
    let text = String::from_utf8(exact.clone()).unwrap();
    let duplicated = text.replacen("\"revision\":3,", "\"revision\":3,\"revision\":3,", 1);
    assert_ne!(duplicated, text);
    for (label, bytes, expected) in [
        (
            "unknown key",
            head_json(|head| {
                head.insert("nonce".to_owned(), serde_json::Value::from(1));
            }),
            "malformed",
        ),
        ("duplicate key", duplicated.into_bytes(), "malformed"),
        (
            "missing key",
            head_json(|head| {
                head.remove("entity_count");
            }),
            "malformed",
        ),
        (
            "negative revision",
            head_json(|head| {
                head.insert("revision".to_owned(), serde_json::Value::from(-3));
            }),
            "malformed",
        ),
        (
            "uppercase tag",
            head_json(|head| {
                let upper = head["head_tag_hex"].as_str().unwrap().to_uppercase();
                head.insert("head_tag_hex".to_owned(), serde_json::Value::from(upper));
            }),
            "malformed",
        ),
        (
            "future format",
            head_json(|head| {
                head.insert("format_version".to_owned(), serde_json::Value::from(12));
            }),
            "unsupported",
        ),
    ] {
        let refused = AuthorityHead::parse(&bytes);
        let matched = matches!(
            (expected, &refused),
            ("malformed", Err(IntegrityError::HeadMalformed { .. }))
                | (
                    "unsupported",
                    Err(IntegrityError::HeadFormatUnsupported { found: 12 })
                )
        );
        assert!(matched, "{label}: {refused:?}");
    }
}

#[test]
fn the_head_is_deterministic_and_bound_to_operator_signature_and_revision() {
    let (keys, signer, scalars) = (keys(), signer(), scalars(5, 1, VECTOR_CHAIN_HEAD));
    let stage = || {
        IntegrityState::default()
            .advance(
                &WitnessIndex::default(),
                &context(&keys, &signer, 3, &scalars),
                &AuthorityChanges::default(),
            )
            .unwrap()
            .head_bytes
    };
    let bytes = stage();
    assert_eq!(bytes, stage(), "the head carries no nonce");
    let verifying_key = verifying_key();
    let load = |operator: &str, revision: u64, key: &StateBindingVerifyingKey| {
        verify_head(
            &LoadContext {
                keys: &keys,
                verifying_key: key,
                operator,
                stored_revision: SnapshotRevision(revision),
            },
            &bytes,
        )
    };
    assert!(load(OPERATOR, 3, &verifying_key).is_ok());
    assert_eq!(
        load("operator-other", 3, &verifying_key),
        Err(IntegrityError::HeadOperatorMismatch)
    );
    assert_eq!(
        load(OPERATOR, 4, &verifying_key),
        Err(IntegrityError::StaleHead { head: 3, store: 4 })
    );
    let foreign = StateBindingVerifyingKey::from_configured_hex(
        &StateBindingSigner::from_custody_secret([8; 32]).verification_key_hex(),
    )
    .unwrap();
    assert_eq!(
        load(OPERATOR, 3, &foreign),
        Err(IntegrityError::HeadSignatureInvalid)
    );
}

#[test]
fn every_info_label_and_domain_is_distinct_from_every_other() {
    let labels: Vec<&[u8]> = vec![
        ROW_KEY_INFO,
        TERM_KEY_INFO,
        HEAD_KEY_INFO,
        TOKEN_KEY_INFO,
        WITNESS_KEY_INFO,
        ENTITY_ROW_DOMAIN.as_bytes(),
        SET_TERM_DOMAIN.as_bytes(),
        HEAD_TAG_DOMAIN.as_bytes(),
        HEAD_SIGNATURE_DOMAIN.as_bytes(),
        TOKEN_ROW_DOMAIN.as_bytes(),
        WITNESS_INDEX_DOMAIN.as_bytes(),
        HEAD_FORMAT_FIELD,
        // The custody derivations that already exist.
        crate::custody::SUBJECT_SESSION_HKDF_INFO,
        crate::custody::SUBJECT_SESSION_HKDF_SALT,
        crate::custody::HISTORY_CURSOR_MAC_DOMAIN,
        crate::custody::SUBJECT_SESSION_VERIFIER_LABEL,
        crate::custody::SUBJECT_SESSION_CSRF_LABEL,
        crate::custody::SUBJECT_BINDING_REF_LABEL,
        crate::custody::EVIDENCE_HKDF_SALT,
        crate::custody::EVIDENCE_ATTESTATION_INFO,
        crate::custody::EVIDENCE_GOVERNOR_SEED_INFO,
        b"ratahq-identity/handle-key-commitment/v1",
    ];
    for (index, label) in labels.iter().enumerate() {
        for other in labels.iter().skip(index + 1) {
            assert_ne!(label, other);
        }
    }
}

#[test]
fn verify_load_refuses_rows_out_of_order() {
    let keys = keys();
    let signer = signer();
    let scalars = scalars(0, 0, VECTOR_CHAIN_HEAD);
    let advance = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 1, &scalars),
            &AuthorityChanges::unknown_base(vec![
                upsert("a/x", "one", b"one"),
                upsert("b/x", "two", b"two"),
            ]),
        )
        .unwrap();
    let mut rows = vec![inserted_row(&advance, 0), inserted_row(&advance, 1)];
    rows.reverse();
    let verifying_key = verifying_key();
    let refused = verify_load(
        &LoadContext {
            keys: &keys,
            verifying_key: &verifying_key,
            operator: OPERATOR,
            stored_revision: SnapshotRevision(1),
        },
        &advance.head_bytes,
        rows,
        std::iter::empty(),
        |_| Ok(()),
        |_| Ok(()),
    );
    assert!(matches!(
        refused,
        Err(IntegrityError::RowsOutOfOrder { ref collection, .. }) if collection == "a/x"
    ));
}

#[test]
fn verify_load_refuses_unsupported_schema_version_before_mac() {
    let keys = keys();
    let signer = signer();
    let scalars = scalars(0, 0, VECTOR_CHAIN_HEAD);
    let advance = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 1, &scalars),
            &AuthorityChanges::unknown_base(vec![upsert("a/x", "one", b"one")]),
        )
        .unwrap();
    let verifying_key = verifying_key();
    // Another form is never read, neither a later one nor an earlier one. 3 is the form of either
    // the closed access or the linked accounts without the other.
    for other in [ENTITY_SCHEMA_VERSION + 1, 3, 2, 1] {
        let mut row = inserted_row(&advance, 0);
        row.schema_version = other;
        let refused = verify_load(
            &LoadContext {
                keys: &keys,
                verifying_key: &verifying_key,
                operator: OPERATOR,
                stored_revision: SnapshotRevision(1),
            },
            &advance.head_bytes,
            vec![row],
            std::iter::empty(),
            |_| Ok(()),
            |_| Ok(()),
        )
        .unwrap_err();
        assert!(matches!(
            refused,
            IntegrityError::UnsupportedSchemaVersion { version, .. } if version == other
        ));
        assert!(
            refused
                .to_string()
                .contains("make the database and the removals list anew together"),
            "{refused}"
        );
    }
}

#[test]
fn verify_load_refuses_malformed_entity_shape_before_mac() {
    let keys = keys();
    let signer = signer();
    let scalars = scalars(0, 0, VECTOR_CHAIN_HEAD);
    let advance = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 1, &scalars),
            &AuthorityChanges::unknown_base(vec![upsert("a/x", "one", b"one")]),
        )
        .unwrap();
    let mut row = inserted_row(&advance, 0);
    row.value_bytes.clear();
    let verifying_key = verifying_key();
    let refused = verify_load(
        &LoadContext {
            keys: &keys,
            verifying_key: &verifying_key,
            operator: OPERATOR,
            stored_revision: SnapshotRevision(1),
        },
        &advance.head_bytes,
        vec![row],
        std::iter::empty(),
        |_| Ok(()),
        |_| Ok(()),
    );
    assert!(matches!(
        refused,
        Err(IntegrityError::RowShapeInvalid { .. })
    ));
}

#[test]
fn component_loader_refuses_an_unknown_collection() {
    let keys = keys();
    let signer = signer();
    let scalars = scalars(0, 0, VECTOR_CHAIN_HEAD);
    let advance = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 1, &scalars),
            &AuthorityChanges::unknown_base(vec![upsert("unknown/component", "one", b"one")]),
        )
        .unwrap();
    let row = inserted_row(&advance, 0);
    let verifying_key = verifying_key();
    let refused = crate::authority_rows::load_rows(
        &LoadContext {
            keys: &keys,
            verifying_key: &verifying_key,
            operator: OPERATOR,
            stored_revision: SnapshotRevision(1),
        },
        ratahq_identity::domain::HandleDerivationKey::new("authority-integrity-test-key").unwrap(),
        &advance.head_bytes,
        vec![row],
        std::iter::empty(),
        |_| {},
        |_| {},
    );
    assert!(matches!(
        refused,
        Err(IntegrityError::UnknownCollection { ref collection })
            if collection == "unknown/component"
    ));
}

#[test]
fn verify_load_refuses_malformed_token_shape() {
    let keys = keys();
    let advance = empty_head_advance();
    let mut malformed = token(&keys, &"ab".repeat(32), "client-one");
    malformed.verifier = "not-a-verifier".to_owned();
    let verifying_key = verifying_key();
    let refused = verify_load(
        &LoadContext {
            keys: &keys,
            verifying_key: &verifying_key,
            operator: OPERATOR,
            stored_revision: SnapshotRevision(1),
        },
        &advance.head_bytes,
        std::iter::empty(),
        vec![malformed],
        |_| Ok(()),
        |_| Ok(()),
    );
    assert!(matches!(
        refused,
        Err(IntegrityError::TokenShapeInvalid { .. })
    ));
}

#[test]
fn verify_load_refuses_tokens_out_of_order_and_duplicates() {
    let keys = keys();
    let advance = empty_head_advance();
    let first = token(&keys, &"11".repeat(32), "client-one");
    let second = token(&keys, &"22".repeat(32), "client-two");
    let verifying_key = verifying_key();
    let context = LoadContext {
        keys: &keys,
        verifying_key: &verifying_key,
        operator: OPERATOR,
        stored_revision: SnapshotRevision(1),
    };
    let reversed = verify_load(
        &context,
        &advance.head_bytes,
        std::iter::empty(),
        vec![second.clone(), first.clone()],
        |_| Ok(()),
        |_| Ok(()),
    );
    assert!(matches!(
        reversed,
        Err(IntegrityError::TokensOutOfOrder { ref client_id }) if client_id == "client-one"
    ));
    let duplicate = verify_load(
        &context,
        &advance.head_bytes,
        std::iter::empty(),
        vec![first.clone(), first],
        |_| Ok(()),
        |_| Ok(()),
    );
    assert!(matches!(
        duplicate,
        Err(IntegrityError::TokensOutOfOrder { ref client_id }) if client_id == "client-one"
    ));
}

#[test]
fn witness_collision_refusal_is_named_and_redacted() {
    let mut witness = WitnessIndex::default();
    assert!(
        witness
            .insert_unique(7, [0x41; 32], "identity/person", "person-1")
            .is_ok()
    );
    let refused = witness
        .insert_unique(7, [0x42; 32], "identity/person", "person-2")
        .unwrap_err();
    assert_eq!(witness.slots.get(&7), Some(&[0x41; 32]));
    assert_eq!(refused.check(), "witness-collision");
    let rendered = refused.to_string();
    assert!(rendered.contains("identity/person/person-2"));
    assert!(!rendered.contains("sum"));
}

#[test]
fn witness_updates_and_authority_changes_debug_are_redacted_to_counts() {
    let updates = WitnessUpdates(vec![(7, Some([0x42; 32]))]);
    assert_eq!(format!("{updates:?}"), "WitnessUpdates { updates: 1 }");
    let changes = AuthorityChanges::unknown_base(vec![upsert("a/x", "one", b"secret")]);
    let rendered = format!("{changes:?}");
    assert!(rendered.contains("rows: 1"));
    assert!(rendered.contains("tokens: 0"));
    assert!(!rendered.contains("secret"));
    assert!(!rendered.contains("one"));

    let advance = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys(), &signer(), 1, &scalars(0, 0, VECTOR_CHAIN_HEAD)),
            &changes,
        )
        .unwrap();
    let rendered = format!("{advance:?}");
    assert!(rendered.contains("entity_writes: 1"));
    assert!(!rendered.contains("secret"));
    assert!(!rendered.contains("identity/person"));
}

#[test]
fn head_signature_message_matches_an_external_vector() {
    let keys = keys();
    let signer = signer();
    let scalars = scalars(1999, 2, VECTOR_CHAIN_HEAD);
    let advance = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 7, &scalars),
            &AuthorityChanges::default(),
        )
        .unwrap();
    let head = AuthorityHead::parse(&advance.head_bytes).unwrap();
    assert_eq!(
        hex(&signature_message(
            OPERATOR,
            head.revision,
            head.entity_count,
            &head.head_tag,
            &head.scalars,
        )),
        "00000000000000207261746168713a736572766963653a617574686f726974792d686561643a7631000000000000000f6f70657261746f722d766563746f720000000000000009666f726d61743a31310000000000000008000000000000000700000000000000080000000000000000000000000000002025587a9432f51f779ba1ed2a1b88ff6d578edb873d41cc80f0fabaa3422a9cfd000000000000000800000000000007cf0000000000000008000000000000000200000000000000477368613235363a39343134383836623165626630323564623036376134636264313361303930336662643937333361353337326262613162353862643732633136393962373938"
    );
}

#[test]
fn witness_presence_must_agree_with_the_captured_base_in_both_directions() {
    let keys = keys();
    let signer = signer();
    let scalars = scalars(0, 0, VECTOR_CHAIN_HEAD);
    let present_without_witness = AuthorityChanges {
        rows: vec![CapturedRow {
            change: upsert("a/x", "one", b"one"),
            base: BasePresence::Present,
        }],
        tokens: Vec::new(),
    };
    let refused = IntegrityState::default().advance(
        &WitnessIndex::default(),
        &context(&keys, &signer, 1, &scalars),
        &present_without_witness,
    );
    assert!(matches!(
        refused,
        Err(IntegrityError::WitnessDisagreesWithBase {
            base_held: true,
            ..
        })
    ));

    let first = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 1, &scalars),
            &AuthorityChanges::unknown_base(vec![upsert("a/x", "one", b"one")]),
        )
        .unwrap();
    let mut witness = WitnessIndex::default();
    witness.apply(first.witness_updates);
    let absent_with_witness = AuthorityChanges {
        rows: vec![CapturedRow {
            change: upsert("a/x", "one", b"two"),
            base: BasePresence::Absent,
        }],
        tokens: Vec::new(),
    };
    let refused = first.integrity_after.advance(
        &witness,
        &context(&keys, &signer, 2, &scalars),
        &absent_with_witness,
    );
    assert!(matches!(
        refused,
        Err(IntegrityError::WitnessDisagreesWithBase {
            base_held: false,
            ..
        })
    ));
}

#[test]
fn an_ephemeral_advance_cannot_be_converted_to_durable_rows() {
    let keys = AuthorityIntegrityKeys::process_local().unwrap();
    let signer = signer();
    let scalars = scalars(0, 0, VECTOR_CHAIN_HEAD);
    let advance = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&keys, &signer, 1, &scalars),
            &AuthorityChanges::unknown_base(vec![upsert("a/x", "one", b"one")]),
        )
        .unwrap();
    assert!(matches!(
        advance.durable_writes(&keys),
        Err(IntegrityError::EphemeralKey)
    ));
    // The configured keys convert the same change set: only the process-local key refuses.
    let durable = IntegrityState::default()
        .advance(
            &WitnessIndex::default(),
            &context(&self::keys(), &signer, 1, &scalars),
            &AuthorityChanges::unknown_base(vec![upsert("a/x", "one", b"one")]),
        )
        .unwrap();
    assert!(durable.durable_writes(&self::keys()).is_ok());
}

#[test]
fn receipt_and_history_sub_keys_are_distinct_from_all_other_sub_keys() {
    const PROBE: &[u8] = b"ratahq:authority-integrity-test:seven-sub-keys";
    let keys = keys();
    let mut tags = keys.sub_key_tags_for_test(PROBE).to_vec();
    tags.extend_from_slice(&keys.receipt_and_history_key_tags_for_test(PROBE));
    assert_eq!(tags.len(), 7);
    for (index, tag) in tags.iter().enumerate() {
        for other in tags.iter().skip(index + 1) {
            assert_ne!(tag, other, "two authority integrity sub-keys coincide");
        }
    }
}

#[test]
fn receipt_mac_authenticates_all_fields_and_fails_closed_when_absent_or_tampered() {
    let keys = keys();
    let mut record = ratahq_store::OperationRecord {
        key: ratahq_store::OperationKey {
            client_id: "client-1".to_owned(),
            application_id: "app-1".to_owned(),
            tenant_id: "tenant-1".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "consumer-submission".to_owned(),
            idempotency_key: "idem-key-0123456789012345678901".to_owned(),
        },
        operation_id: "op-1".to_owned(),
        semantic_fingerprint_sha256: format!("sha256:{}", "a".repeat(64)),
        created_at_unix_seconds: 1_700_000_000,
        result_bytes: br#"{"ok":true}"#.to_vec(),
        receipt_mac: None,
    };

    assert!(matches!(
        keys.verify_receipt_mac(OPERATOR, &record),
        Err(IntegrityError::ReceiptMacMissing { .. })
    ));

    record.receipt_mac = Some(keys.receipt_mac(OPERATOR, &record));
    assert!(keys.verify_receipt_mac(OPERATOR, &record).is_ok());

    // Wrong operator must fail closed.
    assert!(matches!(
        keys.verify_receipt_mac("other-operator", &record),
        Err(IntegrityError::ReceiptMacInvalid { .. })
    ));

    // Tampering with result_bytes must fail closed.
    let mut tampered = record.clone();
    tampered.result_bytes = br#"{"ok":false}"#.to_vec();
    assert!(matches!(
        keys.verify_receipt_mac(OPERATOR, &tampered),
        Err(IntegrityError::ReceiptMacInvalid { .. })
    ));

    // Tampering with created_at_unix_seconds must fail closed.
    let mut tampered_time = record.clone();
    tampered_time.created_at_unix_seconds += 1;
    assert!(matches!(
        keys.verify_receipt_mac(OPERATOR, &tampered_time),
        Err(IntegrityError::ReceiptMacInvalid { .. })
    ));

    // Tampering with the key must fail closed.
    let mut tampered_key = record.clone();
    tampered_key.key.tenant_id = "tenant-2".to_owned();
    assert!(matches!(
        keys.verify_receipt_mac(OPERATOR, &tampered_key),
        Err(IntegrityError::ReceiptMacInvalid { .. })
    ));
}

#[test]
fn history_mac_survives_position_assignment_and_fails_closed_when_absent_or_tampered() {
    let keys = keys();
    let mut event = ratahq_store::BusinessHistoryEvent {
        event_id: "history-op-1".to_owned(),
        schema_version: 1,
        scope: ratahq_store::HistoryScope::Workload {
            client_id: "client-1".to_owned(),
            application_id: "app-1".to_owned(),
            tenant_id: "tenant-1".to_owned(),
        },
        actor_client_id: "client-1".to_owned(),
        kind: ratahq_store::BusinessEventKind::ClaimSubmitted,
        target: ratahq_store::HistoryTarget {
            resource_type: "claim".to_owned(),
            resource_id: "claim-1".to_owned(),
            secondary_id: None,
        },
        operation_id: Some("op-1".to_owned()),
        recorded_at_unix_seconds: 1_700_000_000,
        result_state: "committed".to_owned(),
        summary: ratahq_store::BusinessEventSummary::default(),
        provenance: "atomic-operation".to_owned(),
        coverage_revision: 5,
        service_revision: 5,
        event_position: 0,
        history_mac: None,
    };

    assert!(matches!(
        keys.verify_history_mac(OPERATOR, &event),
        Err(IntegrityError::HistoryMacMissing { .. })
    ));

    event.history_mac = Some(keys.history_mac(OPERATOR, &event).unwrap());
    assert!(keys.verify_history_mac(OPERATOR, &event).is_ok());

    // Store assigns event_position during commit; MAC must still verify.
    event.event_position = 42;
    assert!(keys.verify_history_mac(OPERATOR, &event).is_ok());

    // Wrong operator must fail closed.
    assert!(matches!(
        keys.verify_history_mac("other-operator", &event),
        Err(IntegrityError::HistoryMacInvalid { .. })
    ));

    // Tampering with service_revision must fail closed.
    let mut tampered_rev = event.clone();
    tampered_rev.service_revision = 4;
    assert!(matches!(
        keys.verify_history_mac(OPERATOR, &tampered_rev),
        Err(IntegrityError::HistoryMacInvalid { .. })
    ));

    // Tampering with result_state must fail closed.
    let mut tampered_state = event.clone();
    tampered_state.result_state = "withdrawn".to_owned();
    assert!(matches!(
        keys.verify_history_mac(OPERATOR, &tampered_state),
        Err(IntegrityError::HistoryMacInvalid { .. })
    ));
}
