//! Signed evidence intake: `POST /api/v1/evidence/records` and `POST /api/v1/evidence/transitions`.
//!
//! The service re-serializes the `content` it receives — members in each schema object's
//! `properties` order, `contexts` sorted ascending without duplicates, absent optional members as
//! `null` — and refuses a signature over any other bytes (`api/production-consumer-v1/README.md`,
//! platform evidence intake, step 2). The member order lives in the tables below and nowhere else
//! in this crate; `tests::tables_follow_the_contract_schemas` and
//! `tests::every_positive_fixture_is_reproduced_byte_for_byte` hold them to the contract.

use std::cmp::Ordering;

use ed25519_dalek::Signer;
use serde::{Serialize, Serializer, ser::SerializeMap};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::{Credential, Error, validate::validate_idempotency_key};

/// A refusal of the caller's evidence input. It names the member path only, never a value:
/// free-text members (justifications) may carry private text.
fn input(message: impl Into<String>) -> Error {
    Error::InvalidEvidence(message.into())
}

enum Shape {
    /// A string or an unsigned 64-bit integer.
    Scalar,
    Object(&'static [Member]),
    /// An array of objects, signed in the order given.
    List(&'static [Member]),
    /// An array of objects that is a set: signed sorted ascending (member by member, strings
    /// bytewise and integers numerically, as the service's derived ordering compares them) and
    /// refused when two entries are equal.
    Set(&'static [Member]),
}

struct Member {
    name: &'static str,
    shape: Shape,
    optional: bool,
}

const fn required(name: &'static str, shape: Shape) -> Member {
    Member {
        name,
        shape,
        optional: false,
    }
}

const fn optional(name: &'static str, shape: Shape) -> Member {
    Member {
        name,
        shape,
        optional: true,
    }
}

const fn scalar(name: &'static str) -> Member {
    required(name, Shape::Scalar)
}

const CONTEXT_REF: &[Member] = &[
    scalar("context_id"),
    scalar("vocabulary_pack_id"),
    scalar("vocabulary_pack_version"),
];

const ENVELOPE: &[Member] = &[
    scalar("tenant_id"),
    scalar("application_id"),
    scalar("actor_handle"),
    scalar("idempotency_key"),
    scalar("key_epoch"),
    required("contexts", Shape::Set(CONTEXT_REF)),
    scalar("visibility"),
    scalar("portability"),
    scalar("occurred_at"),
    scalar("expires_at"),
];

const RECORD_REF: &[Member] = &[scalar("kind"), scalar("id")];

const SUCCESSOR: &[Member] = &[
    required("record", Shape::Object(RECORD_REF)),
    scalar("content_digest"),
];

const CORROBORATION: &[Member] = &[scalar("source_handle"), scalar("evidence_sha256")];

const fn envelope() -> Member {
    required("envelope", Shape::Object(ENVELOPE))
}

struct Wire {
    kind: &'static str,
    schema_version: &'static str,
    content: &'static [Member],
}

const RECORD_WIRES: [Wire; 7] = [
    Wire {
        kind: "event",
        schema_version: "ratahq-typed-interaction-event/1",
        content: &[
            scalar("event_id"),
            envelope(),
            scalar("subject_handle"),
            scalar("room_id"),
            scalar("event_type"),
            scalar("upstream_fact"),
        ],
    },
    Wire {
        kind: "assessment",
        schema_version: "ratahq-assessment/1",
        content: &[
            scalar("assessment_id"),
            envelope(),
            scalar("subject_handle"),
            scalar("meaning"),
            scalar("direction"),
            scalar("upstream_fact"),
        ],
    },
    Wire {
        kind: "outcome",
        schema_version: "ratahq-outcome/1",
        content: &[
            scalar("outcome_id"),
            envelope(),
            scalar("subject_handle"),
            scalar("outcome_type"),
            scalar("upstream_fact"),
            optional("assessed_record", Shape::Scalar),
        ],
    },
    Wire {
        kind: "resolution",
        schema_version: "ratahq-resolution/1",
        content: &[
            scalar("resolution_id"),
            envelope(),
            scalar("assessment_id"),
            scalar("outcome_id"),
            scalar("bearing"),
            scalar("finding_justification"),
        ],
    },
    Wire {
        kind: "boundary-action",
        schema_version: "ratahq-boundary-action/1",
        content: &[
            scalar("boundary_action_id"),
            envelope(),
            scalar("target_handle"),
            scalar("action"),
        ],
    },
    Wire {
        kind: "safety-report",
        schema_version: "ratahq-safety-report/1",
        content: &[
            scalar("safety_report_id"),
            envelope(),
            scalar("subject_handle"),
            scalar("justification"),
            required("corroborations", Shape::List(CORROBORATION)),
        ],
    },
    Wire {
        kind: "portable-claim",
        schema_version: "ratahq-portable-claim/1",
        content: &[
            scalar("portable_claim_id"),
            envelope(),
            scalar("subject_handle"),
            scalar("purpose"),
            scalar("meaning"),
            optional("registered_meaning_id", Shape::Scalar),
        ],
    },
];

const TRANSITION_WIRE: Wire = Wire {
    kind: "transition",
    schema_version: "ratahq-evidence-lifecycle-transition/1",
    content: &[
        scalar("transition_id"),
        scalar("actor_handle"),
        scalar("idempotency_key"),
        scalar("key_epoch"),
        required("target", Shape::Object(RECORD_REF)),
        scalar("kind"),
        scalar("predecessor_digest"),
        optional("justification", Shape::Scalar),
        optional("successor", Shape::Object(SUCCESSOR)),
        scalar("occurred_at"),
        scalar("expires_at"),
    ],
};

/// Members of a record request besides the signed wire; the service validates their values.
const RECORD_DECLARATIONS: [&str; 4] = [
    "provenance",
    "authority",
    "protected_references",
    "retention",
];
const TRANSITION_DECLARATIONS: [&str; 1] = ["provenance"];

fn record_wire(kind: &str) -> Result<&'static Wire, Error> {
    RECORD_WIRES
        .iter()
        .find(|wire| wire.kind == kind)
        .ok_or_else(|| input("`kind` is not one of the seven evidence record kinds"))
}

/// One canonical JSON value: objects keep the declared member order when serialized.
#[derive(Debug, PartialEq, Eq)]
enum Node {
    Null,
    Text(String),
    Unsigned(u64),
    Object(Vec<(&'static str, Node)>),
    Array(Vec<Node>),
}

impl Node {
    /// The ordering of the service's derived `Ord` over the same members.
    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Text(left), Self::Text(right)) => left.as_bytes().cmp(right.as_bytes()),
            (Self::Unsigned(left), Self::Unsigned(right)) => left.cmp(right),
            (Self::Object(left), Self::Object(right)) => left
                .iter()
                .zip(right)
                .map(|((_, left), (_, right))| left.compare(right))
                .find(|ordering| ordering.is_ne())
                .unwrap_or(Ordering::Equal),
            _ => self.rank().cmp(&other.rank()),
        }
    }

    /// Orders values of different kinds apart, so mistyped entries never count as duplicates.
    fn rank(&self) -> u8 {
        match self {
            Self::Null => 0,
            Self::Unsigned(_) => 1,
            Self::Text(_) => 2,
            Self::Array(_) => 3,
            Self::Object(_) => 4,
        }
    }
}

impl Serialize for Node {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Text(text) => serializer.serialize_str(text),
            Self::Unsigned(value) => serializer.serialize_u64(*value),
            Self::Array(items) => serializer.collect_seq(items),
            Self::Object(members) => {
                let mut map = serializer.serialize_map(Some(members.len()))?;
                for (name, value) in members {
                    map.serialize_entry(name, value)?;
                }
                map.end()
            }
        }
    }
}

fn canonical_object(value: &Value, members: &'static [Member], path: &str) -> Result<Node, Error> {
    let object = value
        .as_object()
        .ok_or_else(|| input(format!("`{path}` must be an object")))?;
    let at = |name: &str| {
        if path.is_empty() {
            name.to_owned()
        } else {
            format!("{path}.{name}")
        }
    };
    if let Some(unknown) = object
        .keys()
        .find(|key| !members.iter().any(|member| member.name == key.as_str()))
    {
        return Err(input(format!("unknown member `{}`", at(unknown))));
    }
    let mut canonical = Vec::with_capacity(members.len());
    for member in members {
        let node = match object.get(member.name) {
            None | Some(Value::Null) if member.optional => Node::Null,
            None => return Err(input(format!("missing member `{}`", at(member.name)))),
            Some(Value::Null) => {
                return Err(input(format!("`{}` must not be null", at(member.name))));
            }
            Some(value) => canonical_value(value, &member.shape, &at(member.name))?,
        };
        canonical.push((member.name, node));
    }
    Ok(Node::Object(canonical))
}

fn canonical_value(value: &Value, shape: &Shape, path: &str) -> Result<Node, Error> {
    match shape {
        Shape::Scalar => match value {
            Value::String(text) => Ok(Node::Text(text.clone())),
            Value::Number(number) => number
                .as_u64()
                .map(Node::Unsigned)
                .ok_or_else(|| input(format!("`{path}` must be an unsigned 64-bit integer"))),
            _ => Err(input(format!(
                "`{path}` must be a string or an unsigned integer"
            ))),
        },
        Shape::Object(members) => canonical_object(value, members, path),
        Shape::List(members) | Shape::Set(members) => {
            let items = value
                .as_array()
                .ok_or_else(|| input(format!("`{path}` must be an array")))?;
            let mut nodes = items
                .iter()
                .enumerate()
                .map(|(index, item)| canonical_object(item, members, &format!("{path}[{index}]")))
                .collect::<Result<Vec<_>, _>>()?;
            if matches!(shape, Shape::Set(_)) {
                nodes.sort_by(Node::compare);
                if nodes
                    .windows(2)
                    .any(|pair| pair[0].compare(&pair[1]).is_eq())
                {
                    return Err(input(format!("`{path}` holds a duplicate entry")));
                }
            }
            Ok(Node::Array(nodes))
        }
    }
}

fn canonical_bytes(wire: &Wire, content: &Value) -> Result<Vec<u8>, Error> {
    let node = canonical_object(content, wire.content, "content")?;
    serde_json::to_vec(&node).map_err(|_| input("`content` could not be serialized"))
}

/// The canonical signed bytes of one record's `content` for record `kind` (`event`,
/// `assessment`, `outcome`, `resolution`, `boundary-action`, `safety-report`, `portable-claim`).
/// Member order in `content` does not matter; unknown and missing members are refused.
pub fn canonical_evidence_record_content(kind: &str, content: &Value) -> Result<Vec<u8>, Error> {
    canonical_bytes(record_wire(kind)?, content)
}

/// The canonical signed bytes of one lifecycle transition's `content`.
pub fn canonical_evidence_transition_content(content: &Value) -> Result<Vec<u8>, Error> {
    canonical_bytes(&TRANSITION_WIRE, content)
}

/// The Ed25519 signature of `content` under the credential's key — the key the client registered
/// for workload assertions — as 128 lowercase hex characters.
pub fn sign_evidence_content(credential: &Credential, content: &[u8]) -> Result<String, Error> {
    Ok(lower_hex(
        &credential.signing_key()?.sign(content).to_bytes(),
    ))
}

fn lower_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            use std::fmt::Write;
            let _ = write!(out, "{byte:02x}");
            out
        })
}

fn sha256_digest(bytes: &[u8]) -> String {
    format!("sha256:{}", lower_hex(&Sha256::digest(bytes)))
}

fn signature_bytes(hex: &str) -> Option<Vec<u8>> {
    if hex.len() != 128
        || !hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).ok())
        .collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EvidenceRoute {
    Record,
    Transition,
}

/// One signed evidence request, ready to send: the exact request body and the delivery key the
/// `Idempotency-Key` header must carry (the content's own signed `idempotency_key`).
#[derive(Clone, Debug)]
pub struct SignedEvidence {
    route: EvidenceRoute,
    idempotency_key: String,
    body: Value,
}

fn closed_object<'a>(
    value: &'a Value,
    allowed: &[&str],
    path: &str,
) -> Result<&'a Map<String, Value>, Error> {
    let object = value.as_object().ok_or_else(|| {
        input(if path.is_empty() {
            "the evidence request must be a JSON object".to_owned()
        } else {
            format!("`{path}` must be an object")
        })
    })?;
    let at = |name: &str| {
        if path.is_empty() {
            name.to_owned()
        } else {
            format!("{path}.{name}")
        }
    };
    if let Some(unknown) = object.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(input(format!("unknown member `{}`", at(unknown))));
    }
    if let Some(missing) = allowed.iter().find(|name| !object.contains_key(**name)) {
        return Err(input(format!("missing member `{}`", at(missing))));
    }
    Ok(object)
}

fn delivery_key(route: EvidenceRoute, canonical: &Value) -> Result<String, Error> {
    let (key, path) = match route {
        EvidenceRoute::Record => (
            &canonical["envelope"]["idempotency_key"],
            "content.envelope.idempotency_key",
        ),
        EvidenceRoute::Transition => (&canonical["idempotency_key"], "content.idempotency_key"),
    };
    let key = key
        .as_str()
        .ok_or_else(|| input(format!("`{path}` must be a string")))?;
    validate_idempotency_key(key).map_err(|_| {
        input(format!(
            "`{path}` must be 22 to 128 URL-safe characters (it is the Idempotency-Key)"
        ))
    })?;
    Ok(key.to_owned())
}

/// The canonical bytes, their digest, and the canonical content as a value for the body.
fn seal(wire: &Wire, content: &Value) -> Result<(Vec<u8>, String, Value), Error> {
    let bytes = canonical_bytes(wire, content)?;
    let digest = sha256_digest(&bytes);
    let canonical =
        serde_json::from_slice(&bytes).map_err(|_| input("`content` could not be serialized"))?;
    Ok((bytes, digest, canonical))
}

fn wire_value(
    wire: &Wire,
    canonical: Value,
    content_digest: String,
    signature_hex: &str,
) -> Result<Value, Error> {
    let signature = signature_bytes(signature_hex)
        .ok_or_else(|| input("`signature_hex` must be 128 lowercase hex characters"))?;
    Ok(json!({
        "schema_version": wire.schema_version,
        "content": canonical,
        "signature_sha256": sha256_digest(&signature),
        "content_digest": content_digest,
    }))
}

impl SignedEvidence {
    /// Sign an evidence record request. `unsigned` is
    /// `{kind, content, provenance, authority, protected_references, retention}`: the record
    /// kind, its content in any member order, and the declarations the service validates.
    pub fn sign_record(credential: &Credential, unsigned: &Value) -> Result<Self, Error> {
        let mut allowed = vec!["kind", "content"];
        allowed.extend(RECORD_DECLARATIONS);
        let object = closed_object(unsigned, &allowed, "")?;
        let kind = object["kind"]
            .as_str()
            .ok_or_else(|| input("`kind` must be a string"))?;
        let wire = record_wire(kind)?;
        let (bytes, digest, canonical) = seal(wire, &object["content"])?;
        let idempotency_key = delivery_key(EvidenceRoute::Record, &canonical)?;
        let signature_hex = sign_evidence_content(credential, &bytes)?;
        let mut body = Map::new();
        body.insert(
            "record".into(),
            json!({"kind": kind, "wire": wire_value(wire, canonical, digest, &signature_hex)?}),
        );
        body.insert("signature_hex".into(), Value::String(signature_hex));
        for name in RECORD_DECLARATIONS {
            body.insert(name.into(), object[name].clone());
        }
        Ok(Self {
            route: EvidenceRoute::Record,
            idempotency_key,
            body: Value::Object(body),
        })
    }

    /// Sign an evidence lifecycle transition request. `unsigned` is `{content, provenance}`.
    pub fn sign_transition(credential: &Credential, unsigned: &Value) -> Result<Self, Error> {
        let mut allowed = vec!["content"];
        allowed.extend(TRANSITION_DECLARATIONS);
        let object = closed_object(unsigned, &allowed, "")?;
        let (bytes, digest, canonical) = seal(&TRANSITION_WIRE, &object["content"])?;
        let idempotency_key = delivery_key(EvidenceRoute::Transition, &canonical)?;
        let signature_hex = sign_evidence_content(credential, &bytes)?;
        let mut body = Map::new();
        body.insert(
            "transition".into(),
            wire_value(&TRANSITION_WIRE, canonical, digest, &signature_hex)?,
        );
        body.insert("signature_hex".into(), Value::String(signature_hex));
        for name in TRANSITION_DECLARATIONS {
            body.insert(name.into(), object[name].clone());
        }
        Ok(Self {
            route: EvidenceRoute::Transition,
            idempotency_key,
            body: Value::Object(body),
        })
    }

    /// Accept a record request signed elsewhere (for example where the seed never leaves a
    /// browser). Its content must re-serialize to the bytes its `content_digest` names and its
    /// `signature_sha256` must be the digest of `signature_hex`; the signature itself is the
    /// service's to verify against the registered key.
    pub fn from_signed_record(body: &Value) -> Result<Self, Error> {
        let mut allowed = vec!["record", "signature_hex"];
        allowed.extend(RECORD_DECLARATIONS);
        let object = closed_object(body, &allowed, "")?;
        let record = closed_object(&object["record"], &["kind", "wire"], "record")?;
        let kind = record["kind"]
            .as_str()
            .ok_or_else(|| input("`record.kind` must be a string"))?;
        Self::from_signed(
            EvidenceRoute::Record,
            record_wire(kind)?,
            &record["wire"],
            "record.wire",
            object,
            body,
        )
    }

    /// Accept a transition request signed elsewhere, checked as [`Self::from_signed_record`].
    pub fn from_signed_transition(body: &Value) -> Result<Self, Error> {
        let mut allowed = vec!["transition", "signature_hex"];
        allowed.extend(TRANSITION_DECLARATIONS);
        let object = closed_object(body, &allowed, "")?;
        Self::from_signed(
            EvidenceRoute::Transition,
            &TRANSITION_WIRE,
            &object["transition"],
            "transition",
            object,
            body,
        )
    }

    fn from_signed(
        route: EvidenceRoute,
        wire: &Wire,
        signed_wire: &Value,
        path: &str,
        object: &Map<String, Value>,
        body: &Value,
    ) -> Result<Self, Error> {
        let signed_wire = closed_object(
            signed_wire,
            &[
                "schema_version",
                "content",
                "signature_sha256",
                "content_digest",
            ],
            path,
        )?;
        if signed_wire["schema_version"].as_str() != Some(wire.schema_version) {
            return Err(input(format!(
                "`{path}.schema_version` must be {}",
                wire.schema_version
            )));
        }
        let signature_hex = object["signature_hex"]
            .as_str()
            .ok_or_else(|| input("`signature_hex` must be a string"))?;
        let (_, digest, canonical) = seal(wire, &signed_wire["content"])?;
        let expected = wire_value(wire, canonical.clone(), digest, signature_hex)?;
        if signed_wire["content_digest"] != expected["content_digest"] {
            return Err(input(format!(
                "`{path}.content_digest` is not the digest of the canonical content bytes"
            )));
        }
        if signed_wire["signature_sha256"] != expected["signature_sha256"] {
            return Err(input(format!(
                "`{path}.signature_sha256` is not the digest of `signature_hex`"
            )));
        }
        Ok(Self {
            route,
            idempotency_key: delivery_key(route, &canonical)?,
            body: body.clone(),
        })
    }

    pub fn body(&self) -> &Value {
        &self.body
    }

    pub fn idempotency_key(&self) -> &str {
        &self.idempotency_key
    }

    pub(crate) fn route(&self) -> EvidenceRoute {
        self.route
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use serde::{
        Deserialize, Deserializer,
        de::{MapAccess, SeqAccess, Visitor},
    };
    use std::path::{Path, PathBuf};

    /// The illustrative client key the contract fixtures are signed with: seed `[12; 32]`.
    pub(crate) fn fixture_credential() -> Credential {
        serde_json::from_value(json!({
            "client_id": "application-example",
            "key_id": "key-example",
            "seed": URL_SAFE_NO_PAD.encode([12_u8; 32]),
        }))
        .unwrap()
    }

    fn contract() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../api/production-consumer-v1")
    }

    /// JSON that keeps object members in document order, so a test can read member order from the
    /// contract files (the workspace `serde_json` sorts `Value` objects).
    #[derive(Clone, Debug, PartialEq)]
    enum Ordered {
        Null,
        Bool(bool),
        Unsigned(u64),
        Signed(i64),
        Float(f64),
        Text(String),
        Array(Vec<Ordered>),
        Object(Vec<(String, Ordered)>),
    }

    impl Ordered {
        fn get(&self, name: &str) -> &Ordered {
            match self {
                Self::Object(members) => members
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value)
                    .unwrap_or_else(|| panic!("no member {name}")),
                _ => panic!("not an object looking up {name}"),
            }
        }

        fn has(&self, name: &str) -> bool {
            matches!(self, Self::Object(members) if members.iter().any(|(key, _)| key == name))
        }

        fn keys(&self) -> Vec<&str> {
            match self {
                Self::Object(members) => members.iter().map(|(key, _)| key.as_str()).collect(),
                _ => panic!("not an object"),
            }
        }

        fn strings(&self) -> Vec<&str> {
            match self {
                Self::Array(items) => items
                    .iter()
                    .map(|item| match item {
                        Self::Text(text) => text.as_str(),
                        _ => panic!("not a string"),
                    })
                    .collect(),
                _ => panic!("not an array"),
            }
        }
    }

    impl<'de> Deserialize<'de> for Ordered {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct OrderedVisitor;
            impl<'de> Visitor<'de> for OrderedVisitor {
                type Value = Ordered;
                fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                    formatter.write_str("JSON")
                }
                fn visit_unit<E>(self) -> Result<Ordered, E> {
                    Ok(Ordered::Null)
                }
                fn visit_bool<E>(self, value: bool) -> Result<Ordered, E> {
                    Ok(Ordered::Bool(value))
                }
                fn visit_u64<E>(self, value: u64) -> Result<Ordered, E> {
                    Ok(Ordered::Unsigned(value))
                }
                fn visit_i64<E>(self, value: i64) -> Result<Ordered, E> {
                    Ok(Ordered::Signed(value))
                }
                fn visit_f64<E>(self, value: f64) -> Result<Ordered, E> {
                    Ok(Ordered::Float(value))
                }
                fn visit_str<E>(self, value: &str) -> Result<Ordered, E> {
                    Ok(Ordered::Text(value.to_owned()))
                }
                fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Ordered, A::Error> {
                    let mut items = Vec::new();
                    while let Some(item) = seq.next_element()? {
                        items.push(item);
                    }
                    Ok(Ordered::Array(items))
                }
                fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
                    let mut members = Vec::new();
                    while let Some(entry) = map.next_entry()? {
                        members.push(entry);
                    }
                    Ok(Ordered::Object(members))
                }
            }
            deserializer.deserialize_any(OrderedVisitor)
        }
    }

    impl Serialize for Ordered {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            match self {
                Self::Null => serializer.serialize_unit(),
                Self::Bool(value) => serializer.serialize_bool(*value),
                Self::Unsigned(value) => serializer.serialize_u64(*value),
                Self::Signed(value) => serializer.serialize_i64(*value),
                Self::Float(value) => serializer.serialize_f64(*value),
                Self::Text(value) => serializer.serialize_str(value),
                Self::Array(items) => serializer.collect_seq(items),
                Self::Object(members) => {
                    let mut map = serializer.serialize_map(Some(members.len()))?;
                    for (key, value) in members {
                        map.serialize_entry(key, value)?;
                    }
                    map.end()
                }
            }
        }
    }

    fn read_ordered(path: &Path) -> Ordered {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    fn schema(name: &str) -> Ordered {
        read_ordered(&contract().join("schemas").join(name))
    }

    /// `properties` order and optionality of one schema object against one member table.
    fn assert_members(schema_object: &Ordered, members: &[Member], at: &str) {
        let declared = schema_object.get("properties").keys();
        let names: Vec<&str> = members.iter().map(|member| member.name).collect();
        assert_eq!(names, declared, "{at}: member order");
        let required = schema_object.get("required").strings();
        for member in members {
            assert_eq!(
                member.optional,
                !required.contains(&member.name),
                "{at}.{}: optionality",
                member.name
            );
        }
    }

    #[test]
    fn tables_follow_the_contract_schemas() {
        let files = [
            ("event", "evidence-typed-interaction-event.schema.json"),
            ("assessment", "evidence-assessment.schema.json"),
            ("outcome", "evidence-outcome.schema.json"),
            ("resolution", "evidence-resolution.schema.json"),
            ("boundary-action", "evidence-boundary-action.schema.json"),
            ("safety-report", "evidence-safety-report.schema.json"),
            ("portable-claim", "evidence-portable-claim.schema.json"),
        ];
        let common = schema("evidence-common.schema.json");
        let kinds = common.get("$defs").get("recordKind").get("enum").strings();
        assert_eq!(
            kinds,
            RECORD_WIRES
                .iter()
                .map(|wire| wire.kind)
                .collect::<Vec<_>>()
        );
        let defs = common.get("$defs");
        assert_members(defs.get("envelope"), ENVELOPE, "envelope");
        assert_members(defs.get("contextRef"), CONTEXT_REF, "contextRef");
        assert_members(defs.get("recordRef"), RECORD_REF, "recordRef");
        let mut wires: Vec<(&Wire, &str)> = files
            .iter()
            .map(|(kind, file)| (record_wire(kind).unwrap(), *file))
            .collect();
        wires.push((
            &TRANSITION_WIRE,
            "evidence-lifecycle-transition.schema.json",
        ));
        for (wire, file) in wires {
            let document = schema(file);
            let properties = document.get("properties");
            match properties.get("schema_version").get("const") {
                Ordered::Text(version) => assert_eq!(version, wire.schema_version, "{file}"),
                other => panic!("{file}: schema_version {other:?}"),
            }
            assert_members(properties.get("content"), wire.content, file);
            let content = properties.get("content").get("properties");
            for member in wire.content {
                let declared = content.get(member.name);
                let at = format!("{file}: {}", member.name);
                match (&member.shape, member.name) {
                    (Shape::Scalar, _) => assert!(
                        !declared.has("properties") && !declared.has("items"),
                        "{at} is structured"
                    ),
                    (Shape::Object(members), "envelope") => {
                        assert_eq!(members.len(), ENVELOPE.len(), "{at}");
                        assert_ref(declared, "envelope", &at);
                    }
                    (Shape::Object(members), "target") => {
                        assert_eq!(members.len(), RECORD_REF.len(), "{at}");
                        assert_ref(declared, "recordRef", &at);
                    }
                    (Shape::Object(members), "successor") => {
                        let Ordered::Array(choices) = declared.get("oneOf") else {
                            panic!("{at} is a oneOf");
                        };
                        assert_members(&choices[0], members, &at);
                        assert_ref(choices[0].get("properties").get("record"), "recordRef", &at);
                    }
                    (Shape::List(members), _) => {
                        assert_members(declared.get("items"), members, &at);
                    }
                    _ => panic!("{at}: no schema check"),
                }
            }
        }
        assert_ref(
            defs.get("envelope")
                .get("properties")
                .get("contexts")
                .get("items"),
            "contextRef",
            "envelope.contexts",
        );
        for member in ENVELOPE {
            let declared = defs.get("envelope").get("properties").get(member.name);
            match member.shape {
                Shape::Set(members) => assert_eq!(members.len(), CONTEXT_REF.len()),
                Shape::Scalar => assert!(!declared.has("items"), "envelope.{}", member.name),
                _ => panic!("envelope.{}: no schema check", member.name),
            }
        }
    }

    fn assert_ref(declared: &Ordered, definition: &str, at: &str) {
        match declared.get("$ref") {
            Ordered::Text(target) => assert!(
                target.ends_with(&format!("evidence-common#/$defs/{definition}")),
                "{at}: {target}"
            ),
            other => panic!("{at}: {other:?}"),
        }
    }

    fn fixture_files(prefix: &str) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = ["positive", "boundary"]
            .iter()
            .flat_map(|class| {
                std::fs::read_dir(contract().join("fixtures").join(class))
                    .unwrap()
                    .map(|entry| entry.unwrap().path())
            })
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(prefix))
            })
            .collect();
        files.sort();
        files
    }

    fn fixture(path: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    }

    /// The unsigned input a platform supplies for a signed fixture request.
    pub(crate) fn unsigned_record(signed: &Value) -> Value {
        let mut unsigned = json!({
            "kind": signed["record"]["kind"],
            "content": signed["record"]["wire"]["content"],
        });
        for name in RECORD_DECLARATIONS {
            unsigned[name] = signed[name].clone();
        }
        unsigned
    }

    pub(crate) fn unsigned_transition(signed: &Value) -> Value {
        json!({
            "content": signed["transition"]["content"],
            "provenance": signed["provenance"],
        })
    }

    fn verify(content: &[u8], signature_hex: &str) {
        let key = fixture_credential().signing_key().unwrap().verifying_key();
        let signature =
            ed25519_dalek::Signature::from_slice(&signature_bytes(signature_hex).unwrap()).unwrap();
        key.verify_strict(content, &signature).unwrap();
    }

    /// The platform handle is just a handle to the client: a record and a transition naming it
    /// as the actor sign and canonicalise like any other (design §4).
    #[test]
    fn the_platform_handle_signs_as_an_actor_like_any_handle() {
        let credential = fixture_credential();
        let signed = fixture(&contract().join("fixtures/positive/evidence-record-request.json"));
        let envelope = &signed["record"]["wire"]["content"]["envelope"];
        let platform = crate::platform_handle(
            envelope["tenant_id"].as_str().unwrap(),
            envelope["application_id"].as_str().unwrap(),
        );
        let mut unsigned = unsigned_record(&signed);
        unsigned["content"]["envelope"]["actor_handle"] = json!(platform);
        let produced = SignedEvidence::sign_record(&credential, &unsigned).unwrap();
        assert_eq!(
            produced.body()["record"]["wire"]["content"]["envelope"]["actor_handle"],
            json!(platform)
        );
        let bytes = canonical_evidence_record_content(
            unsigned["kind"].as_str().unwrap(),
            &produced.body()["record"]["wire"]["content"],
        )
        .unwrap();
        verify(&bytes, produced.body()["signature_hex"].as_str().unwrap());

        let signed =
            fixture(&contract().join("fixtures/positive/evidence-transition-request.json"));
        let mut unsigned = unsigned_transition(&signed);
        unsigned["content"]["actor_handle"] = json!(platform);
        let produced = SignedEvidence::sign_transition(&credential, &unsigned).unwrap();
        assert_eq!(
            produced.body()["transition"]["content"]["actor_handle"],
            json!(platform)
        );
    }

    /// Every positive (and boundary) evidence request fixture: the client's canonical bytes are
    /// exactly the fixture content's bytes in document order, the fixture's signature verifies
    /// over them under the fixture key, and signing the unsigned input reproduces the whole
    /// fixture request.
    #[test]
    fn every_positive_fixture_is_reproduced_byte_for_byte() {
        let credential = fixture_credential();
        let mut kinds = Vec::new();
        let records = fixture_files("evidence-record-request");
        assert!(records.len() >= 8, "{records:?}");
        for path in &records {
            let signed = fixture(path);
            let ordered = read_ordered(path);
            let wire = ordered.get("record").get("wire");
            let expected = serde_json::to_vec(wire.get("content")).unwrap();
            let kind = signed["record"]["kind"].as_str().unwrap();
            kinds.push(kind.to_owned());
            let bytes =
                canonical_evidence_record_content(kind, &signed["record"]["wire"]["content"])
                    .unwrap();
            assert_eq!(
                String::from_utf8(bytes.clone()).unwrap(),
                String::from_utf8(expected).unwrap(),
                "{path:?}"
            );
            assert_eq!(
                sha256_digest(&bytes),
                signed["record"]["wire"]["content_digest"],
                "{path:?}"
            );
            verify(&bytes, signed["signature_hex"].as_str().unwrap());
            let produced = SignedEvidence::sign_record(&credential, &unsigned_record(&signed))
                .unwrap_or_else(|error| panic!("{path:?}: {error}"));
            assert_eq!(produced.body(), &signed, "{path:?}");
            assert_eq!(
                produced.idempotency_key(),
                signed["record"]["wire"]["content"]["envelope"]["idempotency_key"]
            );
            let parsed = SignedEvidence::from_signed_record(&signed).unwrap();
            assert_eq!(parsed.idempotency_key(), produced.idempotency_key());
        }
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), RECORD_WIRES.len(), "{kinds:?}");

        let transitions = fixture_files("evidence-transition-request");
        assert!(transitions.len() >= 2, "{transitions:?}");
        for path in &transitions {
            let signed = fixture(path);
            let expected =
                serde_json::to_vec(read_ordered(path).get("transition").get("content")).unwrap();
            let bytes =
                canonical_evidence_transition_content(&signed["transition"]["content"]).unwrap();
            assert_eq!(bytes, expected, "{path:?}");
            assert_eq!(
                sha256_digest(&bytes),
                signed["transition"]["content_digest"],
                "{path:?}"
            );
            verify(&bytes, signed["signature_hex"].as_str().unwrap());
            let produced =
                SignedEvidence::sign_transition(&credential, &unsigned_transition(&signed))
                    .unwrap();
            assert_eq!(produced.body(), &signed, "{path:?}");
            assert_eq!(
                produced.idempotency_key(),
                signed["transition"]["content"]["idempotency_key"]
            );
            SignedEvidence::from_signed_transition(&signed).unwrap();
        }
    }

    #[test]
    fn set_order_and_absent_optionals_do_not_change_the_signed_bytes() {
        let four = fixture(
            &contract().join("fixtures/boundary/evidence-record-request-four-contexts.json"),
        );
        let content = &four["record"]["wire"]["content"];
        let mut shuffled = content.clone();
        let contexts = shuffled["envelope"]["contexts"].as_array_mut().unwrap();
        contexts.reverse();
        contexts.swap(0, 1);
        assert_eq!(
            canonical_evidence_record_content("assessment", &shuffled).unwrap(),
            canonical_evidence_record_content("assessment", content).unwrap()
        );
        let mut duplicated = content.clone();
        let first = duplicated["envelope"]["contexts"][0].clone();
        duplicated["envelope"]["contexts"]
            .as_array_mut()
            .unwrap()
            .push(first);
        assert!(matches!(
            canonical_evidence_record_content("assessment", &duplicated),
            Err(Error::InvalidEvidence(message)) if message.contains("content.envelope.contexts")
        ));

        // Strings are escaped only where JSON requires it, exactly as the service's serializer
        // writes them; `sdk/elixir` pins the same expected bytes.
        let mut text = content.clone();
        text["upstream_fact"] = json!("a\"b\\c\n\t\u{8}\u{c}\r\u{1}\u{1f}\u{7f}/é\u{2028}");
        let bytes = canonical_evidence_record_content("assessment", &text).unwrap();
        assert!(String::from_utf8(bytes).unwrap().contains(
            "\"upstream_fact\":\"a\\\"b\\\\c\\n\\t\\b\\f\\r\\u0001\\u001f\u{7f}/é\u{2028}\"}"
        ));

        // Entries that differ only in a member's JSON type are not duplicates; the service
        // refuses the mistyped one.
        let mut mistyped = content.clone();
        mistyped["envelope"]["contexts"] = json!([
            {"context_id": "c", "vocabulary_pack_id": "p", "vocabulary_pack_version": 1},
            {"context_id": "c", "vocabulary_pack_id": "p", "vocabulary_pack_version": "1"},
        ]);
        assert!(canonical_evidence_record_content("assessment", &mistyped).is_ok());

        // Versions compare numerically, as the service's ordering does: 9 sorts before 10.
        let mut versions = content.clone();
        versions["envelope"]["contexts"] = json!([
            {"context_id": "c", "vocabulary_pack_id": "p", "vocabulary_pack_version": 10},
            {"context_id": "c", "vocabulary_pack_id": "p", "vocabulary_pack_version": 9},
        ]);
        let bytes = canonical_evidence_record_content("assessment", &versions).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(
            text.find(r#""vocabulary_pack_version":9"#).unwrap()
                < text.find(r#""vocabulary_pack_version":10"#).unwrap(),
            "{text}"
        );

        let withdrawal =
            fixture(&contract().join("fixtures/positive/evidence-transition-request.json"));
        let mut omitted = withdrawal["transition"]["content"].clone();
        let object = omitted.as_object_mut().unwrap();
        object.remove("justification");
        object.remove("successor");
        assert_eq!(
            canonical_evidence_transition_content(&omitted).unwrap(),
            canonical_evidence_transition_content(&withdrawal["transition"]["content"]).unwrap()
        );
    }

    #[test]
    fn signatures_are_lowercase_hex_of_the_registered_key() {
        let signature = sign_evidence_content(&fixture_credential(), b"{}").unwrap();
        assert_eq!(signature.len(), 128);
        assert!(
            signature
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        verify(b"{}", &signature);
    }

    #[test]
    fn requests_signed_elsewhere_are_refused_when_they_would_not_verify() {
        let signed = fixture(&contract().join("fixtures/positive/evidence-record-request.json"));
        let mut tampered = signed.clone();
        tampered["record"]["wire"]["content"]["direction"] = json!("adverse");
        assert!(matches!(
            SignedEvidence::from_signed_record(&tampered),
            Err(Error::InvalidEvidence(message)) if message.contains("content_digest")
        ));
        let mut resigned = signed.clone();
        resigned["signature_hex"] = json!("0".repeat(128));
        assert!(matches!(
            SignedEvidence::from_signed_record(&resigned),
            Err(Error::InvalidEvidence(message)) if message.contains("signature_sha256")
        ));
        for name in [
            "evidence-record-request-unknown-field.json",
            "evidence-record-request-unknown-kind.json",
            "evidence-record-request-short-signature.json",
        ] {
            let negative = fixture(&contract().join("fixtures/negative").join(name));
            assert!(
                matches!(
                    SignedEvidence::from_signed_record(&negative),
                    Err(Error::InvalidEvidence(_))
                ),
                "{name}"
            );
        }
        for name in [
            "evidence-transition-request-body-idempotency-key.json",
            "evidence-transition-request-target-extra-field.json",
        ] {
            let negative = fixture(&contract().join("fixtures/negative").join(name));
            assert!(
                matches!(
                    SignedEvidence::from_signed_transition(&negative),
                    Err(Error::InvalidEvidence(_))
                ),
                "{name}"
            );
        }
    }
}
