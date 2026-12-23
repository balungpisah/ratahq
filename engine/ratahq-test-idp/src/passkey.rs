//! A software passkey: what a person's device answers when a page adds or uses a passkey.
//!
//! It builds the WebAuthn answers by hand from the options the service sent, so the tests do
//! not share code with the library that checks them. Every field defaults to a well-behaved
//! device; the public fields are the negative cases.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::Signer as _;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const USER_PRESENT: u8 = 0x01;
const USER_VERIFIED: u8 = 0x04;
const BACKUP_ELIGIBLE: u8 = 0x08;
const BACKED_UP: u8 = 0x10;
const KEY_INCLUDED: u8 = 0x40;

#[derive(Clone)]
enum Key {
    Es256(Box<SigningKey>),
    Ed25519(Box<ed25519_dalek::SigningKey>),
    /// A public RSA key only: adding a passkey without attestation needs no signature.
    Rs256,
}

/// One passkey on one device.
#[derive(Clone)]
pub struct SoftwarePasskey {
    key: Key,
    credential_id: [u8; 16],
    /// The site address the browser reports.
    pub origin: String,
    /// The use counter of the next answer; `None` is a device that always reports zero.
    pub counter: Option<u32>,
    /// Whether the device checked the person's fingerprint, face or PIN.
    pub user_verified: bool,
    /// Whether the passkey is copied between the person's devices.
    pub synced: bool,
}

impl SoftwarePasskey {
    /// An ES256 passkey that always reports a zero counter. `seed` fixes its key and id.
    ///
    /// # Panics
    /// When `seed` is zero: that is not a P-256 private key.
    #[allow(clippy::expect_used)]
    pub fn new(origin: &str, seed: u8) -> Self {
        let key = SigningKey::from_slice(&[seed; 32]).expect("a non-zero seed");
        Self::with_key(origin, seed, Key::Es256(Box::new(key)))
    }

    /// A device that uses Ed25519 whatever the page asked for.
    pub fn new_ed25519(origin: &str, seed: u8) -> Self {
        let key = ed25519_dalek::SigningKey::from_bytes(&[seed; 32]);
        Self::with_key(origin, seed, Key::Ed25519(Box::new(key)))
    }

    /// A device that offers an RSA key whatever the page asked for. It can be added, not used.
    pub fn new_rs256(origin: &str, seed: u8) -> Self {
        Self::with_key(origin, seed, Key::Rs256)
    }

    fn with_key(origin: &str, seed: u8, key: Key) -> Self {
        Self {
            key,
            credential_id: [seed; 16],
            origin: origin.to_owned(),
            counter: None,
            user_verified: true,
            synced: false,
        }
    }

    /// The credential id as the page sends it.
    pub fn credential_id(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.credential_id)
    }

    /// Answer `navigator.credentials.create(options)`.
    pub fn create(&mut self, options: &Value) -> Value {
        let options = &options["publicKey"];
        let client_data = self.client_data("webauthn.create", options);
        let mut auth_data = self.auth_data(
            options["rp"]["id"].as_str().unwrap_or_default(),
            KEY_INCLUDED,
        );
        auth_data.extend_from_slice(&[0; 16]);
        auth_data.extend_from_slice(&[0, 16]);
        auth_data.extend_from_slice(&self.credential_id);
        auth_data.extend_from_slice(&self.cose_key());
        // {"fmt": "none", "attStmt": {}, "authData": <bytes>}
        let mut attestation = vec![0xa3];
        attestation.extend_from_slice(b"\x63fmt\x64none\x67attStmt\xa0\x68authData");
        attestation.push(0x59);
        attestation.extend_from_slice(&(auth_data.len() as u16).to_be_bytes());
        attestation.extend_from_slice(&auth_data);
        self.answer(json!({
            "attestationObject": URL_SAFE_NO_PAD.encode(attestation),
            "clientDataJSON": URL_SAFE_NO_PAD.encode(client_data),
        }))
    }

    /// Answer `navigator.credentials.get(options)`.
    pub fn get(&mut self, options: &Value) -> Value {
        let options = &options["publicKey"];
        let client_data = self.client_data("webauthn.get", options);
        let auth_data = self.auth_data(options["rpId"].as_str().unwrap_or_default(), 0);
        let mut signed = auth_data.clone();
        signed.extend_from_slice(&Sha256::digest(&client_data));
        let signature = match &self.key {
            Key::Es256(key) => {
                let signature: Signature = p256::ecdsa::signature::Signer::sign(&**key, &signed);
                signature.to_der().as_bytes().to_vec()
            }
            Key::Ed25519(key) => key.sign(&signed).to_bytes().to_vec(),
            Key::Rs256 => Vec::new(),
        };
        self.answer(json!({
            "authenticatorData": URL_SAFE_NO_PAD.encode(auth_data),
            "clientDataJSON": URL_SAFE_NO_PAD.encode(client_data),
            "signature": URL_SAFE_NO_PAD.encode(signature),
        }))
    }

    fn answer(&self, response: Value) -> Value {
        json!({
            "id": self.credential_id(),
            "rawId": self.credential_id(),
            "type": "public-key",
            "response": response,
        })
    }

    fn client_data(&self, kind: &str, options: &Value) -> Vec<u8> {
        json!({
            "type": kind,
            "challenge": options["challenge"],
            "origin": self.origin,
            "crossOrigin": false,
        })
        .to_string()
        .into_bytes()
    }

    fn auth_data(&mut self, site: &str, mut flags: u8) -> Vec<u8> {
        flags |= USER_PRESENT;
        if self.user_verified {
            flags |= USER_VERIFIED;
        }
        if self.synced {
            flags |= BACKUP_ELIGIBLE | BACKED_UP;
        }
        let counter = self.counter.unwrap_or(0);
        self.counter = self.counter.map(|counter| counter + 1);
        let mut data = Sha256::digest(site.as_bytes()).to_vec();
        data.push(flags);
        data.extend_from_slice(&counter.to_be_bytes());
        data
    }

    fn cose_key(&self) -> Vec<u8> {
        match &self.key {
            Key::Es256(key) => {
                let point = key.verifying_key().to_sec1_point(false);
                let point = point.as_bytes();
                // {1: 2 (EC2), 3: -7 (ES256), -1: 1 (P-256), -2: x, -3: y}
                let mut cose = vec![0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x58, 0x20];
                cose.extend_from_slice(&point[1..33]);
                cose.extend_from_slice(&[0x22, 0x58, 0x20]);
                cose.extend_from_slice(&point[33..65]);
                cose
            }
            Key::Ed25519(key) => {
                // {1: 1 (OKP), 3: -8 (EdDSA), -1: 6 (Ed25519), -2: x}
                let mut cose = vec![0xa4, 0x01, 0x01, 0x03, 0x27, 0x20, 0x06, 0x21, 0x58, 0x20];
                cose.extend_from_slice(key.verifying_key().as_bytes());
                cose
            }
            Key::Rs256 => {
                // {1: 3 (RSA), 3: -257 (RS256), -1: n (2048 bits), -2: e (65537)}
                let mut cose = vec![
                    0xa4, 0x01, 0x03, 0x03, 0x39, 0x01, 0x00, 0x20, 0x59, 0x01, 0x00,
                ];
                cose.extend_from_slice(&[0xc5; 256]);
                cose.extend_from_slice(&[0x21, 0x43, 0x01, 0x00, 0x01]);
                cose
            }
        }
    }
}
