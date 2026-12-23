//! The two passkey ceremonies of the RataHQ account: adding a passkey and using one.
//!
//! The cryptography and the WebAuthn checks (challenge, site address, signature, user
//! verification) are `webauthn-rs`, unmodified. This crate fixes what RataHQ accepts:
//!
//! - only the key types in [`ALLOWED_KEY_TYPES`], when a passkey is added and at every use;
//! - only the one site address the operator configured, never one taken from a request;
//! - only a person who was verified by their device (fingerprint, face or PIN);
//! - no attestation: RataHQ does not ask which device a person uses.
//!
//! It keeps no state. The caller holds a pending ceremony in memory and uses it once. The
//! results have no public constructor, so a [`NewPasskey`] or a [`PasskeyUse`] exists only
//! after its checks passed.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::Value;
use thiserror::Error;
use webauthn_rs::prelude::{
    COSEAlgorithm, Passkey, PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential, Url, Uuid, Webauthn, WebauthnBuilder, WebauthnError,
};

/// The one list of accepted key types. `webauthn-rs` 0.6 cannot verify Ed25519 signatures;
/// add `COSEAlgorithm::EDDSA` here once it can.
pub const ALLOWED_KEY_TYPES: &[COSEAlgorithm] = &[COSEAlgorithm::ES256];

/// The name a device shows for the site.
const SITE_NAME: &str = "RataHQ";

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum PasskeyError {
    #[error("the passkey site address must be an https origin with a host name")]
    SiteAddress,
    /// The answer does not complete this ceremony. Deliberately without the reason.
    #[error("the passkey answer was refused")]
    Refused,
    #[error("a stored passkey cannot be read")]
    Stored,
}

/// The configured site passkeys are bound to.
#[derive(Clone, Debug)]
pub struct PasskeySite(Webauthn);

/// A started addition. Held in memory only, and used once.
#[derive(Debug)]
pub struct PendingPasskey {
    state: PasskeyRegistration,
    user_handle: [u8; 16],
}

/// A started use. Held in memory only, and used once.
#[derive(Debug)]
pub struct PendingUse(PasskeyAuthentication);

/// The public half of a passkey as RataHQ stores it: `webauthn-rs`'s own record, as text.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct StoredPasskey(String);

/// A passkey whose addition was checked.
#[derive(Debug)]
pub struct NewPasskey {
    passkey: StoredPasskey,
    credential_id: String,
    user_handle: [u8; 16],
}

/// A checked use of one of the offered passkeys.
#[derive(Debug)]
pub struct PasskeyUse {
    passkey: StoredPasskey,
    credential_id: String,
}

/// What a completed use proved.
#[derive(Debug)]
pub enum UseOutcome {
    Verified(PasskeyUse),
    /// The signature was good, but the device's use counter did not go forward.
    CounterWentBack {
        credential_id: String,
    },
}

impl NewPasskey {
    pub fn passkey(&self) -> &StoredPasskey {
        &self.passkey
    }

    pub fn credential_id(&self) -> &str {
        &self.credential_id
    }

    pub fn user_handle(&self) -> [u8; 16] {
        self.user_handle
    }
}

impl PasskeyUse {
    /// The record to store in place of the previous one: its counter moved forward.
    pub fn passkey(&self) -> &StoredPasskey {
        &self.passkey
    }

    pub fn credential_id(&self) -> &str {
        &self.credential_id
    }
}

impl StoredPasskey {
    fn from_passkey(passkey: &Passkey) -> Result<Self, PasskeyError> {
        serde_json::to_string(passkey)
            .map(Self)
            .map_err(|_| PasskeyError::Stored)
    }

    fn parse(&self) -> Result<Passkey, PasskeyError> {
        let passkey: Passkey = serde_json::from_str(&self.0).map_err(|_| PasskeyError::Stored)?;
        require_allowed(&passkey).map_err(|_| PasskeyError::Stored)?;
        Ok(passkey)
    }

    /// The credential id, base64url. Refuses a record this crate would not have stored.
    pub fn credential_id(&self) -> Result<String, PasskeyError> {
        Ok(credential_id(&self.parse()?))
    }

    fn field(&self, name: &str) -> Option<Value> {
        let record: Value = serde_json::from_str(&self.0).ok()?;
        record.get("cred")?.get(name).cloned()
    }

    /// Whether the passkey is copied between the person's devices by their provider.
    pub fn is_synced(&self) -> bool {
        self.field("backup_state") == Some(Value::Bool(true))
    }

    /// The device's use counter at its last use; zero for a device that keeps none.
    pub fn use_counter(&self) -> Option<u64> {
        self.field("counter")?.as_u64()
    }
}

fn credential_id(passkey: &Passkey) -> String {
    URL_SAFE_NO_PAD.encode(passkey.cred_id().as_slice())
}

fn require_allowed(passkey: &Passkey) -> Result<(), PasskeyError> {
    if ALLOWED_KEY_TYPES.contains(passkey.cred_algorithm()) {
        Ok(())
    } else {
        Err(PasskeyError::Refused)
    }
}

impl PasskeySite {
    /// `origin` is the operator's configured site address, for example `https://me.example`.
    pub fn new(origin: &str) -> Result<Self, PasskeyError> {
        let url = Url::parse(origin).map_err(|_| PasskeyError::SiteAddress)?;
        let host = url.domain().ok_or(PasskeyError::SiteAddress)?.to_owned();
        if url.scheme() != "https" || url.origin().ascii_serialization() != origin {
            return Err(PasskeyError::SiteAddress);
        }
        WebauthnBuilder::new(&host, &url)
            .and_then(|builder| builder.rp_name(SITE_NAME).build())
            .map(Self)
            .map_err(|_| PasskeyError::SiteAddress)
    }

    /// Start adding a passkey. `user_handle` is the person's random handle, `label` what the
    /// device shows beside it, and `existing` keeps a device from being added twice.
    /// Returns the options for `navigator.credentials.create()`.
    pub fn start_adding(
        &self,
        user_handle: [u8; 16],
        label: &str,
        existing: &[StoredPasskey],
    ) -> Result<(Value, PendingPasskey), PasskeyError> {
        let existing = existing
            .iter()
            .map(|stored| stored.parse().map(|passkey| passkey.cred_id().clone()))
            .collect::<Result<Vec<_>, _>>()?;
        let (mut options, state) = self
            .0
            .start_passkey_registration(Uuid::from_bytes(user_handle), label, label, Some(existing))
            .map_err(|_| PasskeyError::Refused)?;
        options.public_key.pub_key_cred_params.retain(|offered| {
            ALLOWED_KEY_TYPES
                .iter()
                .any(|allowed| *allowed as i64 == offered.alg)
        });
        let options = serde_json::to_value(&options).map_err(|_| PasskeyError::Refused)?;
        Ok((options, PendingPasskey { state, user_handle }))
    }

    /// Check the device's answer to [`Self::start_adding`].
    pub fn finish_adding(
        &self,
        pending: PendingPasskey,
        answer: &Value,
    ) -> Result<NewPasskey, PasskeyError> {
        let answer: RegisterPublicKeyCredential =
            serde_json::from_value(answer.clone()).map_err(|_| PasskeyError::Refused)?;
        let passkey = self
            .0
            .finish_passkey_registration(&answer, &pending.state)
            .map_err(|_| PasskeyError::Refused)?;
        // A device may ignore the offered list, so the key itself is checked.
        require_allowed(&passkey)?;
        Ok(NewPasskey {
            passkey: StoredPasskey::from_passkey(&passkey)?,
            credential_id: credential_id(&passkey),
            user_handle: pending.user_handle,
        })
    }

    /// Start using one of `offered`. Returns the options for `navigator.credentials.get()`.
    pub fn start_use(
        &self,
        offered: &[StoredPasskey],
    ) -> Result<(Value, PendingUse), PasskeyError> {
        if offered.is_empty() {
            return Err(PasskeyError::Refused);
        }
        let offered = offered
            .iter()
            .map(StoredPasskey::parse)
            .collect::<Result<Vec<_>, _>>()?;
        let (options, state) = self
            .0
            .start_passkey_authentication(&offered)
            .map_err(|_| PasskeyError::Refused)?;
        let options = serde_json::to_value(&options).map_err(|_| PasskeyError::Refused)?;
        Ok((options, PendingUse(state)))
    }

    /// Check the device's answer to [`Self::start_use`]. `current` are the person's passkeys
    /// as stored now: one removed since the start is refused, and the counter is compared
    /// with its latest stored value, not the one at the start.
    pub fn finish_use(
        &self,
        pending: PendingUse,
        answer: &Value,
        current: &[StoredPasskey],
    ) -> Result<UseOutcome, PasskeyError> {
        let answer: PublicKeyCredential =
            serde_json::from_value(answer.clone()).map_err(|_| PasskeyError::Refused)?;
        let mut stored = None;
        for candidate in current {
            let passkey = candidate.parse()?;
            if passkey.cred_id().as_slice() == answer.raw_id.as_slice() {
                stored = Some((candidate, passkey));
            }
        }
        let (record, mut passkey) = stored.ok_or(PasskeyError::Refused)?;
        let credential_id = credential_id(&passkey);
        let result = match self.0.finish_passkey_authentication(&answer, &pending.0) {
            Ok(result) => result,
            // Reported only after the signature and every other check passed.
            Err(WebauthnError::CredentialPossibleCompromise) => {
                return Ok(UseOutcome::CounterWentBack { credential_id });
            }
            Err(_) => return Err(PasskeyError::Refused),
        };
        if !result.user_verified() {
            return Err(PasskeyError::Refused);
        }
        let last = record.use_counter().ok_or(PasskeyError::Stored)?;
        let counter = u64::from(result.counter());
        if (counter > 0 || last > 0) && counter <= last {
            return Ok(UseOutcome::CounterWentBack { credential_id });
        }
        passkey.update_credential(&result);
        Ok(UseOutcome::Verified(PasskeyUse {
            passkey: StoredPasskey::from_passkey(&passkey)?,
            credential_id,
        }))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ratahq_test_idp::passkey::SoftwarePasskey;

    use super::*;

    const ORIGIN: &str = "https://me.example";
    const PERSON: [u8; 16] = [7; 16];

    fn site() -> PasskeySite {
        PasskeySite::new(ORIGIN).unwrap()
    }

    fn add(device: &mut SoftwarePasskey) -> Result<NewPasskey, PasskeyError> {
        let (options, pending) = site().start_adding(PERSON, "RataHQ account", &[]).unwrap();
        site().finish_adding(pending, &device.create(&options))
    }

    fn use_with(
        device: &mut SoftwarePasskey,
        stored: &StoredPasskey,
    ) -> Result<UseOutcome, PasskeyError> {
        let current = std::slice::from_ref(stored);
        let (options, pending) = site().start_use(current).unwrap();
        site().finish_use(pending, &device.get(&options), current)
    }

    fn verified(outcome: UseOutcome) -> StoredPasskey {
        match outcome {
            UseOutcome::Verified(used) => used.passkey().clone(),
            UseOutcome::CounterWentBack { .. } => panic!("the counter went back"),
        }
    }

    #[test]
    fn a_passkey_is_added_and_used() {
        let mut device = SoftwarePasskey::new(ORIGIN, 1);
        let added = add(&mut device).unwrap();
        assert_eq!(added.credential_id(), device.credential_id());
        assert_eq!(added.user_handle(), PERSON);
        assert_eq!(
            added.passkey().credential_id().unwrap(),
            device.credential_id()
        );
        assert!(!added.passkey().is_synced());
        verified(use_with(&mut device, added.passkey()).unwrap());

        let mut synced = SoftwarePasskey::new(ORIGIN, 2);
        synced.synced = true;
        assert!(add(&mut synced).unwrap().passkey().is_synced());
    }

    #[test]
    fn only_es256_is_offered_and_accepted() {
        let (options, _) = site().start_adding(PERSON, "RataHQ account", &[]).unwrap();
        let offered: Vec<i64> = options["publicKey"]["pubKeyCredParams"]
            .as_array()
            .unwrap()
            .iter()
            .map(|offer| offer["alg"].as_i64().unwrap())
            .collect();
        assert_eq!(offered, [-7]);
        assert_eq!(
            add(&mut SoftwarePasskey::new_ed25519(ORIGIN, 3)).unwrap_err(),
            PasskeyError::Refused
        );

        // The library itself takes this RSA key; only the list above refuses it, when the
        // passkey is added and again when a stored one is read.
        let mut rsa = SoftwarePasskey::new_rs256(ORIGIN, 4);
        let (options, pending) = site().start_adding(PERSON, "RataHQ account", &[]).unwrap();
        let answer: RegisterPublicKeyCredential =
            serde_json::from_value(rsa.create(&options)).unwrap();
        let taken = site()
            .0
            .finish_passkey_registration(&answer, &pending.state)
            .unwrap();
        assert_eq!(add(&mut rsa).unwrap_err(), PasskeyError::Refused);
        let stored = StoredPasskey::from_passkey(&taken).unwrap();
        assert_eq!(stored.credential_id(), Err(PasskeyError::Stored));
        assert_eq!(
            site().start_use(&[stored]).unwrap_err(),
            PasskeyError::Stored
        );
    }

    #[test]
    fn the_person_and_the_site_are_checked() {
        let mut unverified = SoftwarePasskey::new(ORIGIN, 1);
        unverified.user_verified = false;
        assert_eq!(add(&mut unverified).unwrap_err(), PasskeyError::Refused);
        let mut elsewhere = SoftwarePasskey::new("https://me.example.org", 1);
        assert_eq!(add(&mut elsewhere).unwrap_err(), PasskeyError::Refused);

        let mut device = SoftwarePasskey::new(ORIGIN, 1);
        let stored = add(&mut device).unwrap().passkey().clone();
        for change in [
            (|device| device.user_verified = false) as fn(&mut SoftwarePasskey),
            |device| device.origin = "https://me.example.org".to_owned(),
        ] {
            let mut changed = device.clone();
            change(&mut changed);
            assert_eq!(
                use_with(&mut changed, &stored).unwrap_err(),
                PasskeyError::Refused
            );
        }
        // Another device's signature under this passkey's id.
        let mut other = SoftwarePasskey::new(ORIGIN, 9);
        let (options, pending) = site().start_use(std::slice::from_ref(&stored)).unwrap();
        let mut answer = other.get(&options);
        answer["id"] = device.credential_id().into();
        answer["rawId"] = device.credential_id().into();
        assert_eq!(
            site()
                .finish_use(pending, &answer, std::slice::from_ref(&stored))
                .unwrap_err(),
            PasskeyError::Refused
        );
    }

    #[test]
    fn an_answer_completes_only_its_own_ceremony_and_a_passkey_still_stored() {
        let mut device = SoftwarePasskey::new(ORIGIN, 1);
        let stored = add(&mut device).unwrap().passkey().clone();
        let current = std::slice::from_ref(&stored);
        let (first, _) = site().start_use(current).unwrap();
        let (_, second) = site().start_use(current).unwrap();
        assert_eq!(
            site()
                .finish_use(second, &device.get(&first), current)
                .unwrap_err(),
            PasskeyError::Refused
        );
        let (options, pending) = site().start_use(current).unwrap();
        assert_eq!(
            site()
                .finish_use(pending, &device.get(&options), &[])
                .unwrap_err(),
            PasskeyError::Refused
        );
        assert_eq!(site().start_use(&[]).unwrap_err(), PasskeyError::Refused);
    }

    #[test]
    fn a_counter_must_go_forward_unless_the_device_keeps_none() {
        let mut device = SoftwarePasskey::new(ORIGIN, 1);
        device.counter = Some(5);
        let stored = add(&mut device).unwrap().passkey().clone();
        assert_eq!(stored.use_counter(), Some(5));
        let used = verified(use_with(&mut device, &stored).unwrap());
        assert_eq!(used.use_counter(), Some(6));
        for counter in [Some(6), Some(2), None] {
            device.counter = counter;
            assert!(matches!(
                use_with(&mut device, &used).unwrap(),
                UseOutcome::CounterWentBack { credential_id }
                    if credential_id == device.credential_id()
            ));
        }
        // The counter is compared with the record stored now, not the one at the start.
        let (options, pending) = site().start_use(std::slice::from_ref(&stored)).unwrap();
        device.counter = Some(6);
        assert!(matches!(
            site()
                .finish_use(pending, &device.get(&options), &[used])
                .unwrap(),
            UseOutcome::CounterWentBack { .. }
        ));

        let mut zero = SoftwarePasskey::new(ORIGIN, 2);
        let mut stored = add(&mut zero).unwrap().passkey().clone();
        for _ in 0..3 {
            stored = verified(use_with(&mut zero, &stored).unwrap());
            assert_eq!(stored.use_counter(), Some(0));
        }
    }

    #[test]
    fn the_site_address_is_an_https_origin_and_a_damaged_record_is_refused() {
        for bad in [
            "",
            "me.example",
            "http://me.example",
            "https://me.example/",
            "https://me.example/me",
            "https://203.0.113.7",
        ] {
            assert_eq!(
                PasskeySite::new(bad).unwrap_err(),
                PasskeyError::SiteAddress,
                "{bad}"
            );
        }
        let damaged: StoredPasskey = serde_json::from_str(r#""{}""#).unwrap();
        assert_eq!(damaged.credential_id(), Err(PasskeyError::Stored));
        assert!(site().start_use(&[damaged]).is_err());
    }
}
