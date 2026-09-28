# Backend methods required by the shell bridge

The bridge owns `engine/ratahq-shell` and calls these typed-client methods. The backend
owner may choose different internal names, but should provide equivalent public methods
on `AssertionBearer` and `ConsumerClient` so the shell never hand-builds token exchange
or authority headers.

## Caller assertion methods

```rust
impl AssertionBearer {
    pub fn get_consumer_history(
        &self, client_id: &str, assertion: &str, query: &Value,
    ) -> Result<Value, Error>;
    pub fn get_consumer_history_detail(
        &self, client_id: &str, assertion: &str, event_id: &str,
    ) -> Result<Value, Error>;
}
```

The methods must validate client identifiers, assertion syntax, opaque cursor length,
event identifier syntax, and limit bounds before exchange. They must exchange exactly
one supplied assertion and make exactly one upstream request. The request body/query
must not include the seed or the browser's status proof.

## Management methods

```rust
impl ConsumerClient {
    pub fn get_operator_history(&self, query: &str) -> Result<Value, Error>;
    pub fn get_operator_history_detail(&self, event_id: &str) -> Result<Value, Error>;
    pub fn get_operator_clients(&self) -> Result<Value, Error>;
    pub fn get_registration_request(&self, request_id: &str) -> Result<Value, Error>;
}
```

`get_registration_request` is the typed registration lookup and must remain distinct
from `get_management_operation`; the shell uses it when checking a filing/decision.
Management methods must use the existing cached bearer/retry policy and preserve the
upstream error's `Retry-After` value for a retryable response. If the current client
error type cannot carry that header, extend it additively without changing existing
callers.

## Public applicant status methods

The status challenge/proof endpoints are deliberately separate from workload token
exchange. The bridge uses a pinned unauthenticated HTTP client for these two paths;
the configured demo credential is not consulted. The API owns proof verification and
must never log proof/nonce values. The challenge request includes the derived
`verifying_key` so an archived registration can be resolved by application and key.
