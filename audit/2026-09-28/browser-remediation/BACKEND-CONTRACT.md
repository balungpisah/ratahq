# Backend contract for the history and applicant status bridge

This file is the backend leaf's callable contract. Rust names below are the public
service/store DTOs; JSON uses `snake_case` and rejects unknown fields. Timestamps are
UTC Unix seconds. No endpoint returns seeds, assertions, access tokens, claim payloads,
or evidence payloads.

## Business history

`ratahq_store::BusinessHistoryEvent` is an append-only committed event:

```rust
pub struct BusinessHistoryEvent {
    pub event_id: String,                 // stable history identifier derived from the operation
    pub schema_version: u16,              // currently 1
    pub scope: HistoryScope,              // Workload { client_id, application_id, tenant_id }
    pub actor_client_id: String,
    pub kind: BusinessEventKind,          // ClaimSubmitted, LifecycleChanged,
                                         // ClientOnboarded, ClientRotated, ClientDisabled,
                                         // RegistrationFiled, RegistrationApproved,
                                         // RegistrationRefused
    pub target: HistoryTarget,            // typed target identifiers only
    pub operation_id: Option<String>,
    pub recorded_at_unix_seconds: u64,    // server clock, never client supplied
    pub result_state: String,
    pub summary: BusinessEventSummary,    // bounded typed fields, no raw payload; includes only
                                         // a safe idempotency key for lost-response reconciliation
    pub provenance: String,               // atomic-operation | sealed-state-backfill
    pub coverage_revision: u64,           // durable snapshot boundary covered by this row
    pub service_revision: u64,
}
```

`BusinessHistoryQuery` has `cursor`, `limit` (default 50, maximum 200), optional
`kind`, `state`, `from_unix_seconds`, `to_unix_seconds`, and an identifier search
string, plus the service-derived `retention_before_unix_seconds` cutoff. The page has
`events`, `next_cursor`, `upper_revision`, and the applied retention cutoff. A cursor is an
opaque base64url JSON value containing the service revision, event position, and effective
retention cutoff; it is accepted only with the same scope and filters. The first page captures
`upper_revision`; later pages never expose events above it. Both list and detail reads enforce
the current cutoff even when bounded physical cleanup lags.

The store's `put_service_snapshot_and_operation_with_history` publishes the snapshot,
operation, contribution records, and new history rows in one transaction. Exact
operation replays return the original result and append no event. History retention is
independent from operation replay retention and defaults to 365 days, configurable by
`RATAHQ_HISTORY_RETENTION_SECONDS` with a bounded maximum. The `OperationKey` remains the
lookup identity for replay. A newly staged opaque operation ID is a domain-separated digest of
the scoped key digest and the canonical semantic fingerprint. This preserves IDs in surviving
receipt replays while allowing a genuinely changed generation whose receipt has expired to keep
its retained event and registration archive distinct. Fingerprints that deliberately exclude
receipt time (typed claims and lifecycle events) therefore remain one semantic generation and
must use a fresh idempotency key for a new action. A history identity already present is refused
before the commit window, and the store repeats that guard for concurrent writers. Erasure rules
remain in force.

The cursor tag uses a domain-separated MAC key derived from the service's configured custody
secret. It is held by the owning service and supplied to every API adapter, so restart and
replica routing preserve cursors when the deployment uses the same custody material. Rotating
that secret intentionally invalidates outstanding cursors; the API returns the typed malformed
cursor refusal and the client must restart at the first page. A later page may naturally have a
newer retention cutoff as the server clock advances; the API accepts that forward movement while
rejecting a cutoff moving backwards. The cursor never uses a bearer token as its key and carries
no raw filter or identifier data outside its authenticated envelope.

On startup, supported durable adapters page surviving operation receipts and reconstruct only
committed business-action kinds into `sealed-state-backfill` rows. The restored snapshot revision
is the coverage boundary and the receipt's server-validated creation timestamp is the event time;
reads, unknown operation kinds, pruned receipts, and undecodable payloads remain outside the
coverage claim rather than being invented. Exact archive/history retries are compared field by
field; a differing durable row refuses startup.

## Applicant status proof

The public service routes are:

* `POST /api/v1/registration-status/challenge`
  * request: `{ "application_id": string, "key_id": string, "verifying_key": string }`
  * response: `{ "challenge_id": string, "nonce": string, "expires_at_unix_seconds": u64, "proof_audience": string, "proof_type": "ratahq-registration-status+jwt" }`
  * response is deliberately uniform for unknown, known, and mismatched applications.
* `POST /api/v1/registration-status`
  * request: `{ "challenge_id": string, "proof": string }`
  * response: `{ "request_id": string, "application_id": string, "status": "pending"|"approved"|"refused"|"expired", "filed_at_unix_seconds": u64, "expires_at_unix_seconds": u64, "reason": string|null, "approved_client_id": string|null, "approved_workload_id": string|null, "tenant_id": string|null }`

These two public paths must also be present in the production OpenAPI route inventory so
the development Caddy edge contract can verify that its proof-only forwarding rule is
declared. They are unauthenticated at the HTTP layer; the second path authorizes only
the dedicated registration-status proof.

The proof is an EdDSA JWT with exact custom `typ`, exact dedicated audience, explicit
`alg=EdDSA`, `iss=sub=client_id`, `kid=key_id`, `challenge_id`, nonce digest, and a
short `iat`/`exp` window. The challenge is random, DB-backed, expires after 120 seconds,
and is atomically consumed once. The submitted key must match the original filed
verifying key. The client-facing `nonce_digest` claim is base64url-without-padding of
`SHA-256(decoded_nonce)`; the store may persist the equivalent tagged form
`sha256:<lowercase-hex>` and compares the decoded bytes. This proof authorizes status only
and cannot mint a workload token.

Both durable identity tables carry `operator_principal` as their partition key. An archive
also carries the applicant tenant when recoverable and `provenance` plus `coverage_revision`;
upgrade rows say `sealed-state-backfill` and identify exactly which sealed snapshot queue was
covered. Status lookup is always bound to the configured operator partition, never to a
caller-supplied coordinate. A request id or challenge id is therefore not globally trusted.

The filing history row is written before approval, but its workload scope uses the deterministic
`client-{application_id}` / application / filing-tenant coordinates that approval will install.
Approval is restricted to a manager in that filing tenant. This lets the eventual applicant
credential read both its filed and approved events without placing all filings in the shared demo
credential's scope.

## Operator inventory and history

The service layer exposes these methods for the HTTP/API leaf (the API layer supplies the
already-decoded request DTOs and bearer token):

```rust
PersistedService::consumer_business_history(
    &self, presented_token: &str, query: BusinessHistoryRequest, now: u64,
) -> Result<BusinessHistoryPageView, ServiceError>
PersistedService::consumer_business_history_detail(
    &self, presented_token: &str, event_id: &str, now: u64,
) -> Result<Option<ratahq_store::BusinessHistoryEvent>, ServiceError>
PersistedService::management_business_history(
    &self, presented_token: &str, query: BusinessHistoryRequest, now: u64,
) -> Result<BusinessHistoryPageView, ServiceError>
PersistedService::management_business_history_detail(
    &self, presented_token: &str, event_id: &str, now: u64,
) -> Result<Option<ratahq_store::BusinessHistoryEvent>, ServiceError>
PersistedService::management_client_inventory(
    &self, presented_token: &str, now: u64,
) -> Result<ClientInventoryView, ServiceError>

PersistedService::issue_registration_status_challenge(
    &self, application_id: &str, key_id: &str, verifying_key: [u8; 32], now: u64,
) -> Result<RegistrationStatusChallengeView, ServiceError>
PersistedService::check_registration_status(
    &self, challenge_id: &str, proof: &str, now: u64,
) -> Result<Option<RegistrationStatusView>, ServiceError>
```

`ratahq_service::BusinessHistoryRequest` contains only the filter fields
(`cursor`, `upper_revision`, `limit`, `kind`, `state`, `from_unix_seconds`,
`to_unix_seconds`, `identifier`). They do not contain a scope; the service derives it
from the authenticated workload or manager tenant. The service rejects a cursor whose
scope or filters do not match the current request.

The management service routes are:

* `GET /api/v1/management/clients` -> `{ "clients": [ { "client_id", "application_id", "tenant_id", "workload_id", "key_id", "client_epoch", "key_epoch", "grant_epoch", "enabled", "registration_status" } ], "observed_at_unix_seconds": u64 }`
* `GET /api/v1/management/history?...` -> the same page shape as consumer history,
  scoped to the authenticated operator tenant.
* `GET /api/v1/management/history/{event_id}` -> one authorized event detail.

Registration lookup is typed: `GET /api/v1/management/registration-requests/{id}`
returns the registration record and never routes through generic operation lookup.

## Compatibility

Existing operation, registration filing, decision, lifecycle, claim, passport, and token
routes remain wire compatible. Registration replay canonicalizes only the server-created
wrapper timestamp to the original stored timestamp before fingerprint comparison; all
semantic and authority fields remain compared. Existing stored fingerprints are not
rewritten. Additive schema migration and grants are required before enabling writes.
