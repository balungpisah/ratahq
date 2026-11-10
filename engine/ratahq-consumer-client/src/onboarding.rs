//! Prepared onboarding: the fingerprinted request body that must be replayed byte-for-byte.

use std::{
    collections::{HashMap, VecDeque},
    path::Path,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    ConsumerClient, Error,
    credential::{read_local_file, write_new_private_json},
    endpoints, generate_idempotency_key,
    transport::now,
    validate::{validate_consumer_identifier, validate_idempotency_key},
};

const PREPARED_ONBOARDING_SCHEMA: &str = "ratahq-prepared-onboarding/1";

/// Most prepared onboarding requests one client remembers. Past this the oldest is forgotten;
/// a retry of a forgotten request needs its persisted [`PreparedOnboarding`] file.
const MAX_PREPARED_ONBOARDINGS: usize = 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreparedOnboardingRecord {
    schema: String,
    application_id: String,
    created_at_unix_seconds: u64,
    idempotency_key: String,
}

/// Durable onboarding attempt: the exact `created_at_unix_seconds` and
/// idempotency key the service fingerprints together with `application_id`.
///
/// The in-process [`ConsumerClient`] cache reuses this record for the same
/// application and key. That cache does not survive process restart. Persist
/// the record with [`PreparedOnboarding::save_new`] / [`Self::load_or_create`]
/// (the CLI writes `<credential>.onboard.<application-id>.json` by default)
/// and replay it with [`ConsumerClient::onboard_prepared`]. Deleting the file
/// and retrying in a later second with the same key changes the fingerprint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOnboarding {
    application_id: String,
    created_at_unix_seconds: u64,
    idempotency_key: String,
}

impl PreparedOnboarding {
    pub fn prepare(application_id: &str, idempotency: Option<&str>) -> Result<Self, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        let idempotency_key = match idempotency {
            Some(value) => {
                validate_idempotency_key(value)?;
                value.to_owned()
            }
            None => generate_idempotency_key()?,
        };
        Ok(Self {
            application_id: application_id.to_owned(),
            created_at_unix_seconds: now()?,
            idempotency_key,
        })
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let file = std::fs::File::open(path).map_err(Error::PreparedOnboardingIo)?;
        let bytes = read_local_file(file, Error::PreparedOnboardingIo)?;
        let record: PreparedOnboardingRecord =
            serde_json::from_slice(&bytes).map_err(|_| Error::InvalidPreparedOnboarding)?;
        if record.schema != PREPARED_ONBOARDING_SCHEMA {
            return Err(Error::InvalidPreparedOnboarding);
        }
        let prepared = Self {
            application_id: record.application_id,
            created_at_unix_seconds: record.created_at_unix_seconds,
            idempotency_key: record.idempotency_key,
        };
        prepared.validate()?;
        Ok(prepared)
    }

    pub fn save_new(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        self.validate()?;
        let record = PreparedOnboardingRecord {
            schema: PREPARED_ONBOARDING_SCHEMA.to_owned(),
            application_id: self.application_id.clone(),
            created_at_unix_seconds: self.created_at_unix_seconds,
            idempotency_key: self.idempotency_key.clone(),
        };
        let data =
            serde_json::to_vec_pretty(&record).map_err(|_| Error::InvalidPreparedOnboarding)?;
        write_new_private_json(
            path.as_ref(),
            &data,
            Error::InvalidPreparedOnboarding,
            Error::PreparedOnboardingIo,
        )
    }

    /// Load an existing prepared request, or create and persist one.
    ///
    /// If two processes race on the same path, the loser loads the winner's
    /// bytes so both send the fingerprint already hashed by the service.
    pub fn load_or_create(
        path: impl AsRef<Path>,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Self, Error> {
        let path = path.as_ref();
        if path.exists() {
            return Self::load_matching(path, application_id, idempotency);
        }
        let prepared = Self::prepare(application_id, idempotency)?;
        match prepared.save_new(path) {
            Ok(()) => Ok(prepared),
            Err(Error::AlreadyExists) => Self::load_matching(path, application_id, idempotency),
            Err(error) => Err(error),
        }
    }

    fn load_matching(
        path: &Path,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Self, Error> {
        let prepared = Self::load(path)?;
        if prepared.application_id != application_id {
            return Err(Error::PreparedOnboardingMismatch);
        }
        if let Some(key) = idempotency
            && prepared.idempotency_key != key
        {
            return Err(Error::PreparedOnboardingMismatch);
        }
        Ok(prepared)
    }

    fn validate(&self) -> Result<(), Error> {
        validate_consumer_identifier(&self.application_id)
            .map_err(|_| Error::InvalidPreparedOnboarding)?;
        validate_idempotency_key(&self.idempotency_key)
            .map_err(|_| Error::InvalidPreparedOnboarding)?;
        Ok(())
    }

    pub fn application_id(&self) -> &str {
        &self.application_id
    }

    pub fn created_at_unix_seconds(&self) -> u64 {
        self.created_at_unix_seconds
    }

    pub fn idempotency_key(&self) -> &str {
        &self.idempotency_key
    }

    pub fn http_body(&self) -> Value {
        json!({
            "created_at_unix_seconds": self.created_at_unix_seconds,
            "application_id": self.application_id,
        })
    }

    pub fn http_body_bytes(&self) -> Result<Vec<u8>, Error> {
        serde_json::to_vec(&self.http_body()).map_err(|_| Error::InvalidPreparedOnboarding)
    }

    fn cache_key(&self) -> (String, String) {
        (self.application_id.clone(), self.idempotency_key.clone())
    }
}

/// Prepared requests keyed by (application id, idempotency key), oldest forgotten first.
#[derive(Default)]
pub(crate) struct PreparedCache {
    entries: HashMap<(String, String), PreparedOnboarding>,
    order: VecDeque<(String, String)>,
}

impl PreparedCache {
    fn get(&self, key: &(String, String)) -> Option<&PreparedOnboarding> {
        self.entries.get(key)
    }

    fn insert(&mut self, prepared: &PreparedOnboarding) {
        let key = prepared.cache_key();
        if let Some(existing) = self.entries.get_mut(&key) {
            existing.clone_from(prepared);
            return;
        }
        if self.entries.len() >= MAX_PREPARED_ONBOARDINGS
            && let Some(oldest) = self.order.pop_front()
        {
            self.entries.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, prepared.clone());
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

impl ConsumerClient {
    /// Onboard `application_id`.
    ///
    /// When `idempotency` is `Some`, this client reuses the first prepared
    /// request (timestamp + key) for that pair for the lifetime of `self`.
    /// Retries after a lost response therefore keep the fingerprint the
    /// service hashes. The in-memory cache does not survive process restart;
    /// persist [`PreparedOnboarding`] and call [`Self::onboard_prepared`].
    pub async fn onboard(
        &self,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.onboard_prepared(&self.reuse_or_prepare_onboarding(application_id, idempotency)?)
            .await
    }

    pub async fn onboard_prepared(&self, prepared: &PreparedOnboarding) -> Result<Value, Error> {
        prepared.validate()?;
        self.prepared_cache().insert(prepared);
        let url = endpoints::management_applications_url(&self.origin)?;
        self.post_url(
            &url,
            &prepared.http_body(),
            Some(prepared.idempotency_key()),
            None,
            None,
        )
        .await
    }

    fn reuse_or_prepare_onboarding(
        &self,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<PreparedOnboarding, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        let Some(key) = idempotency else {
            return PreparedOnboarding::prepare(application_id, None);
        };
        validate_idempotency_key(key)?;
        let mut cache = self.prepared_cache();
        if let Some(existing) = cache.get(&(application_id.to_owned(), key.to_owned())) {
            return Ok(existing.clone());
        }
        let prepared = PreparedOnboarding::prepare(application_id, Some(key))?;
        cache.insert(&prepared);
        Ok(prepared)
    }

    fn prepared_cache(&self) -> std::sync::MutexGuard<'_, PreparedCache> {
        self.prepared_onboarding
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prepared(index: usize) -> PreparedOnboarding {
        PreparedOnboarding {
            application_id: format!("application-{index}"),
            created_at_unix_seconds: 1,
            idempotency_key: "abcdefghijklmnopqrstuvwxyz123456".to_owned(),
        }
    }

    #[test]
    fn prepared_cache_is_bounded_and_forgets_the_oldest_first() {
        let mut cache = PreparedCache::default();
        for index in 0..MAX_PREPARED_ONBOARDINGS + 10 {
            cache.insert(&prepared(index));
        }
        assert_eq!(cache.len(), MAX_PREPARED_ONBOARDINGS);
        assert!(cache.get(&prepared(9).cache_key()).is_none());
        assert!(cache.get(&prepared(10).cache_key()).is_some());
        let newest = prepared(MAX_PREPARED_ONBOARDINGS + 9);
        assert_eq!(cache.get(&newest.cache_key()), Some(&newest));
        // A replayed persisted request replaces the remembered one without moving it.
        let mut replayed = prepared(10);
        replayed.created_at_unix_seconds = 2;
        cache.insert(&replayed);
        assert_eq!(cache.get(&replayed.cache_key()), Some(&replayed));
        cache.insert(&prepared(MAX_PREPARED_ONBOARDINGS + 10));
        assert!(cache.get(&replayed.cache_key()).is_none());
    }
}
