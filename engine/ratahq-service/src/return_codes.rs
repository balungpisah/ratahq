//! The two codes of an account's return ([`ratahq_identity::IdentityRegister::approve_return`]).
//!
//! The *request code* says which provider account the person wants to come back with. The person
//! gets it after a login with that account and gives it to each of the two adjudicators. It is
//! no secret and gives no access.
//!
//! The *objection code* stops one return. It is derived from the custody key when an adjudicator
//! looks at the open return, so that they can put it into the notice, and it is stored nowhere.
//! Whoever holds it can stop that return and nothing else.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_canonical::signing_message;
use ratahq_identity::{ReturnCommitment, domain::ReturnId};
use subtle::ConstantTimeEq;

use crate::custody::{SUBJECT_SESSION_HKDF_SALT, hkdf_sha256, hmac_sha256, zeroize_bytes};

/// How long the adjudicators accept a request code.
pub const RETURN_REQUEST_SECONDS: u64 = 7 * 24 * 60 * 60;

const REQUEST_INFO: &[u8] = b"ratahq:return-request-code-key:v1";
const OBJECTION_INFO: &[u8] = b"ratahq:return-objection-code-key:v1";
const REQUEST_DOMAIN: &str = "ratahq:return-request-code:v1";
const OBJECTION_DOMAIN: &str = "ratahq:return-objection-code:v1";
const REQUEST_PREFIX: &str = "rr1_";
const OBJECTION_PREFIX: &str = "ob1_";
const TAG_BYTES: usize = 16;

macro_rules! code {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Eq, PartialEq)]
        pub struct $name(String);

        impl $name {
            pub fn expose(&self) -> &str {
                &self.0
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&self.0)
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(concat!(stringify!($name), "(<redacted>)"))
            }
        }
    };
}

code!(
    /// What the person gives to each of the two adjudicators.
    ReturnRequestCode
);
code!(
    /// What the notice of a return carries: whoever has it can stop that return.
    ReturnObjectionCode
);

/// The keys of both codes, each derived from the history-cursor secret under its own label.
/// Rotating that secret ends every outstanding code of either kind.
pub(crate) struct ReturnCodeKeys {
    request: [u8; 32],
    objection: [u8; 32],
}

impl Drop for ReturnCodeKeys {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.request);
        zeroize_bytes(&mut self.objection);
    }
}

impl std::fmt::Debug for ReturnCodeKeys {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ReturnCodeKeys(<redacted>)")
    }
}

/// Why a request code was not accepted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RequestCodeRefusal {
    Invalid,
    Expired,
}

impl ReturnCodeKeys {
    pub(crate) fn derive(history_cursor_secret: &[u8; 32]) -> Self {
        let key = |info| hkdf_sha256(SUBJECT_SESSION_HKDF_SALT, history_cursor_secret, info);
        Self {
            request: key(REQUEST_INFO),
            objection: key(OBJECTION_INFO),
        }
    }

    /// The code for `commitment`, valid until `expires_at`.
    pub(crate) fn request_code(
        &self,
        commitment: &ReturnCommitment,
        expires_at: u64,
    ) -> ReturnRequestCode {
        let mut body = expires_at.to_be_bytes().to_vec();
        // Always hexadecimal: `ReturnCommitment` has no other form.
        body.extend(hex::decode(commitment.as_str()).unwrap_or_default());
        ReturnRequestCode(sealed(&self.request, REQUEST_DOMAIN, REQUEST_PREFIX, body))
    }

    /// The commitment a request code carries.
    pub(crate) fn read_request(
        &self,
        code: &str,
        now: u64,
    ) -> Result<ReturnCommitment, RequestCodeRefusal> {
        let body = opened::<40>(&self.request, REQUEST_DOMAIN, REQUEST_PREFIX, code)
            .ok_or(RequestCodeRefusal::Invalid)?;
        let (expires_at, commitment) = body
            .split_first_chunk::<8>()
            .ok_or(RequestCodeRefusal::Invalid)?;
        if now >= u64::from_be_bytes(*expires_at) {
            return Err(RequestCodeRefusal::Expired);
        }
        ReturnCommitment::parse(&ratahq_canonical::encode_hex(commitment))
            .ok_or(RequestCodeRefusal::Invalid)
    }

    /// The code that stops `return_id`, or `None` for an id this service did not make.
    pub(crate) fn objection_code(&self, return_id: &ReturnId) -> Option<ReturnObjectionCode> {
        let body = hex::decode(return_id.as_str())
            .ok()
            .filter(|body| body.len() == 32)?;
        Some(ReturnObjectionCode(sealed(
            &self.objection,
            OBJECTION_DOMAIN,
            OBJECTION_PREFIX,
            body,
        )))
    }

    /// The return an objection code stops.
    pub(crate) fn read_objection(&self, code: &str) -> Option<ReturnId> {
        let body = opened::<32>(&self.objection, OBJECTION_DOMAIN, OBJECTION_PREFIX, code)?;
        ReturnId::new(ratahq_canonical::encode_hex(&body)).ok()
    }
}

fn tag(key: &[u8; 32], domain: &str, body: &[u8]) -> [u8; 32] {
    hmac_sha256(key, &signing_message(domain, [body]))
}

fn sealed(key: &[u8; 32], domain: &str, prefix: &str, mut body: Vec<u8>) -> String {
    let tag = tag(key, domain, &body);
    body.extend(&tag[..TAG_BYTES]);
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(body))
}

fn opened<const N: usize>(
    key: &[u8; 32],
    domain: &str,
    prefix: &str,
    code: &str,
) -> Option<[u8; N]> {
    let encoded = code.strip_prefix(prefix).filter(|code| code.len() < 128)?;
    let bytes = URL_SAFE_NO_PAD.decode(encoded).ok()?;
    let (body, presented) = bytes.split_first_chunk::<N>()?;
    bool::from(tag(key, domain, body)[..TAG_BYTES].ct_eq(presented)).then_some(*body)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn keys() -> ReturnCodeKeys {
        ReturnCodeKeys::derive(&[7; 32])
    }

    fn commitment() -> ReturnCommitment {
        ReturnCommitment::parse(&"ab".repeat(32)).unwrap()
    }

    #[test]
    fn a_request_code_carries_its_commitment_until_it_expires() {
        let code = keys().request_code(&commitment(), 100);
        assert_eq!(keys().read_request(code.expose(), 99), Ok(commitment()));
        assert_eq!(
            keys().read_request(code.expose(), 100),
            Err(RequestCodeRefusal::Expired)
        );
        for wrong in changed(code.expose()) {
            assert_eq!(
                keys().read_request(&wrong, 0),
                Err(RequestCodeRefusal::Invalid),
                "{wrong}"
            );
        }
    }

    #[test]
    fn an_objection_code_names_its_own_return_only() {
        let id = |byte: &str| ReturnId::new(byte.repeat(32)).unwrap();
        let code = keys().objection_code(&id("0c")).unwrap();
        assert_eq!(keys().read_objection(code.expose()), Some(id("0c")));
        assert_ne!(keys().objection_code(&id("0d")).unwrap(), code);
        for wrong in changed(code.expose()) {
            assert_eq!(keys().read_objection(&wrong), None, "{wrong}");
        }
        let foreign = ReturnCodeKeys::derive(&[8; 32]);
        assert_eq!(foreign.read_objection(code.expose()), None);
    }

    /// The code cut, extended, under the other prefix, and with each character changed.
    fn changed(code: &str) -> Vec<String> {
        let mut wrong = vec![
            String::new(),
            code[..code.len() - 1].to_owned(),
            format!("{code}A"),
            code.replace("rr1_", "ob1_x").replace("ob1_", "rr1_"),
            "ob1_".to_owned(),
            "rr1_".to_owned(),
        ];
        for index in 0..code.len() {
            let mut changed = code.as_bytes().to_vec();
            changed[index] = if changed[index] == b'A' { b'B' } else { b'A' };
            wrong.push(String::from_utf8(changed).unwrap());
        }
        wrong
    }

    #[test]
    fn no_code_and_no_key_shows_itself() {
        let id = ReturnId::new("0c".repeat(32)).unwrap();
        let shown = format!(
            "{:?} {:?} {:?}",
            keys(),
            keys().objection_code(&id).unwrap(),
            keys().request_code(&commitment(), 100)
        );
        assert_eq!(shown.matches("<redacted>").count(), 3);
        assert!(!shown.contains("1_"), "{shown}");
    }
}
