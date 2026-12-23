# RataHQ Consumer SDK for Node.js / TypeScript

First-party zero-dependency ESM client with TypeScript declarations for the
RataHQ Production Consumer API v1 (`api/production-consumer-v1/`).

Requires **Node.js 22+** (uses native `node:crypto` Ed25519 and native `fetch`).

## Quick start

```js
import { Credential, RatahqClient } from '@ratahq/consumer-sdk';

// Load a 0600 credential file (files granting group/other permissions are refused)
const credential = Credential.load('/run/secrets/ratahq-consumer.json');

const client = new RatahqClient({
  origin: 'https://ratahq.internal',
  credential,
});

// Enrol an application-local account
const enrolled = await client.enrolMember('member-042');
const handle = enrolled.result.membership_handle;

// Fetch the application's derived platform handle
const { result } = await client.getPlatformHandle();

// Ask the operator to renew when your access is in its last 60 days
const { result: access } = await client.getAccess();
if (access.renewal_due) console.warn('access ends at', access.access_ends_at_unix_seconds);

// Read a live trust opinion (read-only POST, no Idempotency-Key)
const opinion = await client.getTrustOpinion({
  subject: handle,
  context_id: 'marketplace-fulfillment',
  view: 'community',
  owner_presentation_grant_id: grantId, // from onboarding or your own grant registration
  purpose: 'living_record',
  recipient: 'app-consumer',
  period: {
    starts_at_unix_seconds: 1700000000,
    ends_at_unix_seconds: 1800000000,
  },
});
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
  `Credential.saveNew()` writes atomically with mode `0600` and refuses to
  overwrite an existing file.
- **Single-use EdDSA `private_key_jwt`** — `mintClientAssertion()` mints
  120-second assertions with 128-bit CSPRNG `jti` values; `RatahqClient` caches
  the exchanged `rt1_…` bearer token and refreshes 30 seconds before expiry.
- **Strict `Idempotency-Key` discipline** — every consequential write sends a
  fresh 128-bit CSPRNG `Idempotency-Key` header (22–128 URL-safe ASCII chars);
  read-only POSTs (`/api/v1/history`, `/api/v1/history/detail`,
  `/api/v1/passport/trust-opinion`) never send `Idempotency-Key`.
- **Canonical evidence signing** — `canonicalEvidenceRecordContent()`,
  `canonicalEvidenceTransitionContent()`, `signEvidenceRecord()`, and
  `signEvidenceTransition()` produce byte-for-byte identical canonical JSON and
  Ed25519 signatures to `engine/ratahq-consumer-client`.

## Running tests

```sh
node --test sdk/typescript/test/client.test.mjs
```
