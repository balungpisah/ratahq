# Browser bridge contract

This file freezes the JSON shape used by the public join, consumer, operator, and
workbench documents. It is deliberately expressed in browser terms; the bridge may
translate it to the versioned API's typed request without exposing API credentials or
secrets to the page. Unknown response fields are retained by the clients when they are
safe to display or download.

All endpoints return `application/json` on success and the existing
`application/problem+json` shell problem on failure. A successful response carries a
`request_id` only where the upstream envelope provides one. A `Retry-After` header is
returned for retryable `429` responses; pages must display its value in seconds.

## Consumer history

`POST /consumer/history` requires the same signed browser assertion as the existing
consumer actions. The BFF validates the assertion shape, exchanges it once, and makes
one upstream read. The page sends:

```json
{
  "client_id": "client-example",
  "client_assertion": "<short-lived assertion>",
  "cursor": null,
  "limit": 50,
  "from_unix_seconds": 0,
  "to_unix_seconds": 4102444800,
  "kind": null,
  "state": null,
  "query": null
}
```

`limit` defaults to 50 and is bounded to 200. `cursor` is opaque and must be sent
unchanged when following a page. A successful response is:

```json
{
  "events": [
    {
      "event_id": "evt_…",
      "schema_version": 1,
      "scope": {
        "kind": "workload",
        "client_id": "client-example",
        "application_id": "app-example",
        "tenant_id": "tenant-example"
      },
      "actor_client_id": "client-example",
      "kind": "claim-submitted",
      "target": {"resource_type": "claim", "resource_id": "claim-example", "secondary_id": null},
      "operation_id": "op_…",
      "recorded_at_unix_seconds": 1735689600,
      "result_state": "active",
      "summary": {"label": "claim-example", "state": "active", "idempotency_key": "idem_…"},
      "service_revision": 42,
      "event_position": 17
    }
  ],
  "next_cursor": null,
  "upper_revision": 42,
  "has_more": false
}
```

The consumer service scopes rows to the authenticated client and its approved
application/workload. The browser must treat `summary` as typed display data and must
never expect claim/evidence payloads, assertions, access tokens, or seeds in history.

`POST /consumer/history/detail` uses the same assertion and sends
`{"client_id","client_assertion","event_id"}`. It returns the authorized event
detail in the same event shape plus a `detail` object containing only the typed,
redacted business summary. Missing or cross-scope events are indistinguishable from a
missing event (`404`).

## Applicant status

`POST /join/status/challenge` is unauthenticated but separately rate limited. It sends
the public identifiers and derived verifying key from a downloaded credential:

```json
{"application_id":"app-example","key_id":"key-example","verifying_key":"<base64url>"}
```

It always returns a fresh challenge-shaped response without revealing whether the
identity exists:

```json
{"challenge_id":"ch_…","nonce":"<base64url>","expires_at_unix_seconds":1735689720,"proof_audience":"https://…/registration-status","proof_type":"ratahq-registration-status+jwt"}
```

The challenge is single-use, database-backed, and valid for 120 seconds. The page
signs a dedicated status proof with explicit type `ratahq-registration-status+jwt`, exact
status audience, `iss`/`sub` equal to the credential's client id, `kid` equal to its key id,
the challenge id, and `nonce_digest` equal to base64url-without-padding of
`SHA-256(decoded nonce)`. The proof is never a token-exchange assertion and does not grant
workload access.

`POST /join/status` sends:

```json
{
  "challenge_id":"ch_…",
  "proof":"<status proof>"
}
```

The response is:

```json
{
  "status":"pending",
  "request_id":"req_…",
  "application_id":"app-example",
  "filed_at_unix_seconds":1735689600,
  "expires_at_unix_seconds":1736294400,
  "reason":null,
  "approved_client_id":null,
  "approved_workload_id":null,
  "tenant_id":null
}
```

`status` is one of `pending`, `approved`, `refused`, or `expired`. A refused response
may include a safe operator reason. An approved response carries identifiers used to
open the console; the applicant loads the already downloaded credential file locally.
The bridge never creates a seed or logs credential contents. A pending refresh is only
performed while the status page is visible.

## Operator business history

`GET /operator/history` requires the existing operator session/bearer and CSRF rules
for mutations remain unchanged. Query parameters are `cursor`, `limit`, `from`, `to`,
`kind`, `state`, and `query`; tenant and client scope come from the authenticated
operator and are never browser controls. `limit` is 50 by default
and 200 maximum. The response uses the same `{events,next_cursor,upper_revision,has_more}`
envelope, but is scoped to the operator's authorized tenant.

`GET /operator/history/{event_id}` returns one authorized event detail. The event id
is validated before the upstream request; the bridge never falls back to a generic
operation lookup.

## Live applications and clients

`GET /operator/clients` requires the operator read gate and returns authoritative
current inventory, including clients admitted by approved registrations even when no
local console operation was recorded:

```json
{
  "clients":[
    {
      "client_id":"client-example",
      "application_id":"app-example",
      "tenant_id":"tenant-example",
      "workload_id":"workload-example",
      "key_id":"key-example",
      "enabled":true,
      "client_epoch":1,
      "key_epoch":1,
      "grant_epoch":1,
      "registration_status":"approved"
    }
  ],
  "observed_at_unix_seconds":1735689600
}
```

The browser may use `registration_status` for display only. The bridge does not
synthesize clients from history or telemetry.

## Existing operation responses

The BFF preserves the complete upstream result envelope for claim and lifecycle
submissions, including `operation_id`, `claim_id`/`event_id`, `state`, and epoch fields.
It adds the generated/requested idempotency key in the `idempotency-key` response
header. Registration decision checks use the typed registration-request lookup and
return registration fields alongside `operation_id`; they do not call the generic
management operation endpoint. Each registration decision entry returned by
`GET /operator/operations` also carries `request_id_param`, the immutable
registration request identifier used by that typed lookup. The field remains
available after the request leaves the pending queue, so a page reload does not
depend on an in-memory application-to-request map.
