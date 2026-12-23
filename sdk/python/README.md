# RataHQ Consumer SDK for Python

First-party Python 3.12+ client for the RataHQ Production Consumer API v1
(`api/production-consumer-v1/`), using stdlib `urllib.request` for HTTP and
`cryptography` for Ed25519 signing.

## Quick start

```python
from ratahq_consumer import Credential, RatahqClient

# Load a 0600 credential file (files granting group/other permissions are refused)
credential = Credential.load("/run/secrets/ratahq-consumer.json")

client = RatahqClient(
    origin="https://ratahq.internal",
    credential=credential,
)

# Enrol an application-local account
enrolled = client.enrol_member("member-042")
handle = enrolled["result"]["membership_handle"]

# Fetch the application's derived platform handle
platform = client.get_platform_handle()

# Ask the operator to renew when your access is in its last 60 days
access = client.get_access()["result"]
if access["renewal_due"]:
    print("access ends at", access["access_ends_at_unix_seconds"])

# Read a live trust opinion (read-only POST, no Idempotency-Key)
opinion = client.get_trust_opinion({
    "subject": handle,
    "context_id": "marketplace-fulfillment",
    "view": "community",
    "owner_presentation_grant_id": grant_id,  # from onboarding or your own grant registration
    "purpose": "living_record",
    "recipient": "app-consumer",
    "period": {
        "starts_at_unix_seconds": 1700000000,
        "ends_at_unix_seconds": 1800000000,
    },
})
```

## Scope

This client covers members, consent and grants, typed claims, signed evidence,
history, trust opinions and passport projections. It does not cover the
reliability derivation, the room moderation projection, claim links, or filing an
application registration and reading its status; nor the management routes and the
person's own `/subject` routes. For those, use the
[contract](../../api/production-consumer-v1/README.md) directly.

## Contract guarantees

- **`/api/v1` only** — never uses `/v1`.
- **`0600` credential custody** — `Credential.load()` inspects the opened file
  descriptor and refuses any file granting group or other permissions.
  `Credential.save_new()` writes atomically with mode `0600` and refuses to
  overwrite an existing file.
- **Single-use EdDSA `private_key_jwt`** — `mint_client_assertion()` mints
  120-second assertions with 128-bit CSPRNG `jti` values; `RatahqClient` caches
  the exchanged `rt1_…` bearer token and refreshes 30 seconds before expiry.
- **Strict `Idempotency-Key` discipline** — every consequential write sends a
  fresh 128-bit CSPRNG `Idempotency-Key` header (22–128 URL-safe ASCII chars);
  read-only POSTs (`/api/v1/history`, `/api/v1/history/detail`,
  `/api/v1/passport/trust-opinion`) never send `Idempotency-Key`.
- **Canonical evidence signing** — `canonical_evidence_record_content()`,
  `canonical_evidence_transition_content()`, `sign_evidence_record()`, and
  `sign_evidence_transition()` produce byte-for-byte identical canonical JSON
  and Ed25519 signatures to `engine/ratahq-consumer-client`.

## Running tests

```sh
PYTHONPATH=sdk/python python3 -m unittest discover -s sdk/python/tests -v
```
