//! The workload credential and the private local files the client reads and writes.

use std::{
    fmt,
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};

use crate::{Error, generate_idempotency_key, validate::validate_consumer_identifier};

/// Largest credential or prepared-onboarding file the client reads. Both are a few hundred
/// bytes; the cap only stops a wrong path (a device, a runaway file) from being read without
/// end.
pub const MAX_LOCAL_FILE_BYTES: u64 = 64 * 1024;

/// Lifetime of a signed client assertion; the contract allows at most 300 s.
const ASSERTION_LIFETIME_SECONDS: u64 = 120;

/// A workload credential, including its private Ed25519 seed.
///
/// `Serialize` produces the private credential file format — seed included — and exists
/// only to write that file (see [`Credential::save_new`]; the API bootstrap writes the same
/// format). Never serialize a `Credential` into logs or responses: use [`Credential::public`].
/// `Debug` redacts the seed.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credential {
    client_id: String,
    key_id: String,
    seed: String,
}

impl fmt::Debug for Credential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credential")
            .field("client_id", &self.client_id)
            .field("key_id", &self.key_id)
            .field("seed", &"[REDACTED]")
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PublicCredential {
    pub client_id: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
}

#[derive(Serialize)]
struct Header<'a> {
    alg: &'static str,
    kid: &'a str,
    typ: &'static str,
}
#[derive(Serialize)]
struct Claims<'a> {
    iss: &'a str,
    sub: &'a str,
    aud: &'a str,
    iat: u64,
    exp: u64,
    jti: String,
}

impl Credential {
    pub fn generate(
        client_id: impl Into<String>,
        key_id: impl Into<String>,
    ) -> Result<Self, Error> {
        let client_id = client_id.into();
        let key_id = key_id.into();
        validate_consumer_identifier(&client_id).map_err(|_| Error::InvalidCredential)?;
        validate_consumer_identifier(&key_id).map_err(|_| Error::InvalidCredential)?;
        let mut seed = [0_u8; 32];
        getrandom::fill(&mut seed).map_err(|_| Error::Random)?;
        Ok(Self {
            client_id,
            key_id,
            seed: URL_SAFE_NO_PAD.encode(seed),
        })
    }

    pub(crate) fn client_id(&self) -> &str {
        &self.client_id
    }

    pub(crate) fn signing_key(&self) -> Result<SigningKey, Error> {
        validate_consumer_identifier(&self.client_id).map_err(|_| Error::InvalidCredential)?;
        validate_consumer_identifier(&self.key_id).map_err(|_| Error::InvalidCredential)?;
        let bytes = URL_SAFE_NO_PAD
            .decode(&self.seed)
            .map_err(|_| Error::InvalidCredential)?;
        let seed: [u8; 32] = bytes.try_into().map_err(|_| Error::InvalidCredential)?;
        Ok(SigningKey::from_bytes(&seed))
    }

    pub fn public(&self) -> Result<PublicCredential, Error> {
        Ok(PublicCredential {
            client_id: self.client_id.clone(),
            key_id: self.key_id.clone(),
            verifying_key: self.signing_key()?.verifying_key().to_bytes(),
        })
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let file = std::fs::File::open(path)?;
        refuse_shared_file(&file)?;
        let bytes = read_local_file(file, Error::Io)?;
        let value: Self = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidCredential)?;
        value.signing_key()?;
        Ok(value)
    }

    pub fn save_new(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        self.signing_key()?;
        let data = serde_json::to_vec_pretty(self).map_err(|_| Error::InvalidCredential)?;
        write_new_private_json(path.as_ref(), &data, Error::InvalidCredential, Error::Io)
    }

    pub fn signed_assertion(&self, audience: &str, now: u64) -> Result<String, Error> {
        let header = Header {
            alg: "EdDSA",
            kid: &self.key_id,
            typ: "JWT",
        };
        let claims = Claims {
            iss: &self.client_id,
            sub: &self.client_id,
            aud: audience,
            iat: now,
            exp: now + ASSERTION_LIFETIME_SECONDS,
            jti: generate_idempotency_key()?,
        };
        let h = URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(&header).map_err(|_| Error::InvalidCredential)?);
        let c = URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(&claims).map_err(|_| Error::InvalidCredential)?);
        let signing_input = format!("{h}.{c}");
        let signature = self.signing_key()?.sign(signing_input.as_bytes());
        Ok(format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        ))
    }
}

/// Read at most `limit` bytes; `Ok(None)` when the source holds more.
pub fn read_bounded(reader: impl Read, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

pub(crate) fn read_local_file(
    file: std::fs::File,
    io_error: fn(std::io::Error) -> Error,
) -> Result<Vec<u8>, Error> {
    read_bounded(file, MAX_LOCAL_FILE_BYTES)
        .map_err(io_error)?
        .ok_or(Error::LocalFileTooLarge {
            limit: MAX_LOCAL_FILE_BYTES,
        })
}

/// A secret file's documented contract is mode 0600: on unix, refuse a file granting any group
/// or other permission (as ssh does for private keys). Checked on the opened file, so the mode
/// belongs to the bytes actually read.
#[cfg(unix)]
pub fn refuse_shared_file(file: &std::fs::File) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    let mode = file.metadata()?.permissions().mode() & 0o777;
    if mode & 0o077 != 0 {
        return Err(Error::CredentialPermissions { mode });
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn refuse_shared_file(_file: &std::fs::File) -> Result<(), Error> {
    Ok(())
}

/// Write `data` (plus a newline) to `path` only if nothing is there, mode 0600 on unix: write a
/// private temporary file, then hard-link it into place so a concurrent writer can never see
/// or replace a partial file.
pub(crate) fn write_new_private_json(
    path: &Path,
    data: &[u8],
    invalid_path: Error,
    io_error: fn(std::io::Error) -> Error,
) -> Result<(), Error> {
    if path.exists() {
        return Err(Error::AlreadyExists);
    }
    let parent = path
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path.file_name().ok_or(invalid_path)?.to_string_lossy();
    let temporary = parent.join(format!(".{name}.{}.tmp", generate_idempotency_key()?));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary).map_err(io_error)?;
    if let Err(error) = file
        .write_all(data)
        .and_then(|_| file.write_all(b"\n"))
        .and_then(|_| file.sync_all())
    {
        let _ = std::fs::remove_file(&temporary);
        return Err(io_error(error));
    }
    drop(file);
    if let Err(error) = std::fs::hard_link(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return if error.kind() == std::io::ErrorKind::AlreadyExists {
            Err(Error::AlreadyExists)
        } else {
            Err(io_error(error))
        };
    }
    std::fs::remove_file(&temporary).map_err(io_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::validate_idempotency_key;
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    use serde_json::{Value, json};

    #[test]
    fn jwt_has_exact_vocabulary_and_valid_signature() {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        let jwt = credential
            .signed_assertion("https://rata.test/api/v1/token", 100)
            .unwrap();
        let parts: Vec<_> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);
        let header: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        let claims: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        assert_eq!(header, json!({"alg":"EdDSA","kid":"key-one","typ":"JWT"}));
        assert_eq!(claims.as_object().unwrap().len(), 6);
        assert_eq!(claims["iss"], "client-one");
        assert_eq!(claims["sub"], "client-one");
        assert_eq!(claims["iat"], 100);
        assert_eq!(claims["exp"], 220);
        let public = credential.public().unwrap();
        let key = VerifyingKey::from_bytes(&public.verifying_key).unwrap();
        let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(parts[2]).unwrap()).unwrap();
        key.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &signature)
            .unwrap();
        validate_consumer_identifier(claims["jti"].as_str().unwrap()).unwrap();
        validate_idempotency_key(claims["jti"].as_str().unwrap()).unwrap();
    }

    #[test]
    fn generated_jtis_always_match_the_server_identifier_grammar() {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        for _ in 0..256 {
            let jwt = credential
                .signed_assertion("https://rata.test/api/v1/token", 100)
                .unwrap();
            let claims: Value = serde_json::from_slice(
                &URL_SAFE_NO_PAD
                    .decode(jwt.split('.').nth(1).unwrap())
                    .unwrap(),
            )
            .unwrap();
            let jti = claims["jti"].as_str().unwrap();
            validate_consumer_identifier(jti).unwrap();
            validate_idempotency_key(jti).unwrap();
        }
    }

    /// Finding 9: the seed is a private key; on unix a credential file granting any group or
    /// other permission is refused rather than loaded.
    #[cfg(unix)]
    #[test]
    fn credential_file_shared_with_group_or_others_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let credential = Credential::generate("client-mode", "key-mode").unwrap();
        let path = std::env::temp_dir().join(format!(
            "ratahq-credential-mode-{}.json",
            generate_idempotency_key().unwrap()
        ));
        credential.save_new(&path).unwrap();
        for mode in [0o640, 0o644, 0o604, 0o620, 0o660, 0o666] {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            let error = Credential::load(&path).unwrap_err();
            assert!(
                matches!(error, Error::CredentialPermissions { mode: found } if found == mode),
                "{mode:o} {error:?}"
            );
            assert!(error.to_string().contains("0600"), "{error}");
        }
        for mode in [0o600, 0o400] {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            Credential::load(&path).unwrap();
        }
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn credential_file_is_private_strict_and_never_overwritten() {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        let path = std::env::temp_dir().join(format!(
            "ratahq-credential-{}.json",
            generate_idempotency_key().unwrap()
        ));
        credential.save_new(&path).unwrap();
        assert!(matches!(
            credential.save_new(&path),
            Err(Error::AlreadyExists)
        ));
        assert!(!format!("{credential:?}").contains(&credential.seed));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let mut value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        value["extra"] = json!(true);
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(matches!(
            Credential::load(&path),
            Err(Error::InvalidCredential)
        ));
        std::fs::remove_file(path).unwrap();
    }
}
