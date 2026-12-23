import assert from 'node:assert/strict';
import { chmodSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { describe, it } from 'node:test';
import { fileURLToPath } from 'node:url';
import { inspect } from 'node:util';

import {
  CLIENT_ASSERTION_TYPE,
  CanonicalError,
  Credential,
  CredentialAlreadyExistsError,
  CredentialError,
  CredentialPermissionsError,
  InvalidEvidenceError,
  RatahqClient,
  RatahqError,
  RatahqProblemError,
  ValidationError,
  canonicalEvidenceRecordContent,
  canonicalEvidenceTransitionContent,
  decodeHex,
  decodeHexFixed,
  encodeHex,
  generateIdempotencyKey,
  isSha256Digest,
  lengthPrefixed,
  mintClientAssertion,
  parseSha256Digest,
  platformHandle,
  sha256Digest,
  sha256Hex,
  signEvidenceRecord,
  signEvidenceTransition,
  signingMessage,
  toBase64Url,
  validateOrigin,
  verifyClientAssertion,
  verifyEd25519,
} from '../src/index.mjs';

const __dirname = dirname(fileURLToPath(import.meta.url));
const FIXTURES_DIR = resolve(__dirname, '../../../api/production-consumer-v1/fixtures/positive');

function fixtureCredential() {
  return new Credential('application-example', 'key-example', Buffer.alloc(32, 12));
}

function startMockServer(handler) {
  return new Promise((resolveServer) => {
    const server = createServer((req, res) => {
      const chunks = [];
      req.on('data', (chunk) => chunks.push(chunk));
      req.on('end', () => {
        const rawBody = Buffer.concat(chunks).toString('utf8');
        let jsonBody = null;
        if (rawBody.length > 0) {
          try {
            jsonBody = JSON.parse(rawBody);
          } catch {
            jsonBody = null;
          }
        }
        handler(req, res, jsonBody, rawBody);
      });
    });
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      resolveServer({
        origin: `http://127.0.0.1:${addr.port}`,
        close: () => new Promise((r) => server.close(r)),
        closeAll: () => server.closeAllConnections(),
      });
    });
  });
}

describe('Credential custody and 0600 enforcement', () => {
  it('enforces 0600 permissions on load and writes atomically with 0600', () => {
    const dir = mkdtempSync(join(tmpdir(), 'ratahq-ts-cred-'));
    try {
      const cred = Credential.generate('client-mode', 'key-mode');
      const credPath = join(dir, 'consumer.json');
      cred.saveNew(credPath);

      assert.equal(statSync(credPath).mode & 0o777, 0o600);
      assert.throws(() => cred.saveNew(credPath), CredentialAlreadyExistsError);

      for (const badMode of [0o640, 0o644, 0o604, 0o620, 0o660, 0o666]) {
        chmodSync(credPath, badMode);
        assert.throws(
          () => Credential.load(credPath),
          (err) => err instanceof CredentialPermissionsError
            && err.mode === badMode
            && err.message.includes('0600'),
        );
      }

      for (const goodMode of [0o600, 0o400]) {
        chmodSync(credPath, goodMode);
        const loaded = Credential.load(credPath);
        assert.equal(loaded.clientId, 'client-mode');
        assert.equal(loaded.keyId, 'key-mode');
        assert.equal(loaded.publicCredential().verifying_key, cred.publicCredential().verifying_key);
      }

      chmodSync(credPath, 0o600);
      const raw = JSON.parse(readFileSync(credPath, 'utf8'));
      raw.extra = true;
      writeFileSync(credPath, JSON.stringify(raw), { mode: 0o600 });
      assert.throws(() => Credential.load(credPath), CredentialError);

      // Seed is redacted from inspect() and JSON.stringify()
      assert.ok(!inspect(cred).includes(raw.seed));
      assert.ok(!JSON.stringify(cred).includes(raw.seed));
      assert.equal(JSON.parse(JSON.stringify(cred)).seed, '[REDACTED]');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe('EdDSA private_key_jwt assertions', () => {
  it('mints and verifies exact EdDSA JWT format', () => {
    const cred = Credential.generate('client-one', 'key-one');
    const jwt = mintClientAssertion(cred, 'https://rata.test/api/v1/token', { now: 1700000000 });
    const pub = cred.publicCredential();
    const { header, claims, valid } = verifyClientAssertion(jwt, pub.verifying_key_bytes);

    assert.equal(valid, true);
    assert.deepEqual(header, { alg: 'EdDSA', kid: 'key-one', typ: 'JWT' });
    assert.equal(Object.keys(claims).length, 6);
    assert.equal(claims.iss, 'client-one');
    assert.equal(claims.sub, 'client-one');
    assert.equal(claims.aud, 'https://rata.test/api/v1/token');
    assert.equal(claims.iat, 1700000000);
    assert.equal(claims.exp, 1700000120);
    assert.match(claims.jti, /^[0-9a-f]{32}$/);

    // Rejects tampering
    const parts = jwt.split('.');
    const tampered = `${parts[0]}.${toBase64Url(Buffer.from(JSON.stringify({ ...claims, sub: 'other' })))}.${parts[2]}`;
    assert.equal(verifyClientAssertion(tampered, pub.verifying_key_bytes).valid, false);
  });
});

describe('Canonical bytes and Rust vector parity', () => {
  it('matches ratahq-canonical hand-computed vectors', () => {
    const msg = signingMessage('dom', ['ab', '']);
    const expected = Buffer.from([
      0, 0, 0, 0, 0, 0, 0, 3, ...Buffer.from('dom'),
      0, 0, 0, 0, 0, 0, 0, 2, ...Buffer.from('ab'),
      0, 0, 0, 0, 0, 0, 0, 0,
    ]);
    assert.deepEqual(msg, expected);
    assert.notDeepEqual(lengthPrefixed(['ab', 'c']), lengthPrefixed(['a', 'bc']));

    assert.equal(
      sha256Digest('abc'),
      'sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
    );
    assert.equal(
      sha256Hex(''),
      'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    );
    assert.equal(isSha256Digest(sha256Digest('abc')), true);
    assert.equal(isSha256Digest('SHA256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad'), false);
    assert.deepEqual(parseSha256Digest(sha256Digest('abc')).length, 32);

    assert.equal(encodeHex(Buffer.from([0x00, 0x0f, 0xa0, 0xff])), '000fa0ff');
    assert.deepEqual(decodeHex('000fa0ff'), Buffer.from([0x00, 0x0f, 0xa0, 0xff]));
    assert.throws(() => decodeHex('0A'), CanonicalError);
    assert.throws(() => decodeHexFixed('00f', 2), CanonicalError);
  });

  it('matches platform-handle-response.json fixture', () => {
    const fixture = JSON.parse(readFileSync(join(FIXTURES_DIR, 'platform-handle-response.json'), 'utf8'));
    assert.equal(
      platformHandle(fixture.result.tenant_id, fixture.result.application_id),
      fixture.result.platform_handle,
    );
  });

  it('reproduces every positive evidence fixture byte-for-byte', () => {
    const cred = fixtureCredential();
    const pub = cred.publicCredential();
    const files = readdirSync(FIXTURES_DIR).filter(
      (f) => f.startsWith('evidence-') && f.includes('-request') && f.endsWith('.json'),
    );
    assert.ok(files.length >= 10, `expected >= 10 evidence request fixtures, got ${files.length}`);

    for (const file of files) {
      const fixture = JSON.parse(readFileSync(join(FIXTURES_DIR, file), 'utf8'));
      if (fixture.record) {
        // Reverse contexts order to verify canonical sorting!
        const contentCopy = structuredClone(fixture.record.wire.content);
        contentCopy.envelope.contexts.reverse();

        const unsigned = {
          kind: fixture.record.kind,
          content: contentCopy,
          provenance: fixture.provenance,
          authority: fixture.authority,
          protected_references: fixture.protected_references,
          retention: fixture.retention,
        };
        const signed = signEvidenceRecord(cred, unsigned);
        assert.equal(
          signed.body.record.wire.content_digest,
          fixture.record.wire.content_digest,
          `${file}: content_digest mismatch`,
        );
        assert.equal(
          signed.body.signature_hex,
          fixture.signature_hex,
          `${file}: signature_hex mismatch`,
        );
        assert.equal(
          signed.body.record.wire.signature_sha256,
          fixture.record.wire.signature_sha256,
          `${file}: signature_sha256 mismatch`,
        );
        assert.equal(
          signed.idempotencyKey,
          fixture.record.wire.content.envelope.idempotency_key,
          `${file}: idempotencyKey mismatch`,
        );
        const rawBytes = canonicalEvidenceRecordContent(fixture.record.kind, contentCopy);
        assert.equal(
          verifyEd25519(rawBytes, decodeHex(signed.body.signature_hex), pub.verifying_key_bytes),
          true,
          `${file}: Ed25519 signature verification failed`,
        );
      } else if (fixture.transition) {
        const unsigned = {
          content: fixture.transition.content,
          provenance: fixture.provenance,
        };
        const signed = signEvidenceTransition(cred, unsigned);
        assert.equal(
          signed.body.transition.content_digest,
          fixture.transition.content_digest,
          `${file}: content_digest mismatch`,
        );
        assert.equal(
          signed.body.signature_hex,
          fixture.signature_hex,
          `${file}: signature_hex mismatch`,
        );
        assert.equal(
          signed.body.transition.signature_sha256,
          fixture.transition.signature_sha256,
          `${file}: signature_sha256 mismatch`,
        );
        const rawBytes = canonicalEvidenceTransitionContent(fixture.transition.content);
        assert.equal(
          verifyEd25519(rawBytes, decodeHex(signed.body.signature_hex), pub.verifying_key_bytes),
          true,
          `${file}: Ed25519 transition signature verification failed`,
        );
      }
    }
  });

  it('sends integers above 2^53 with the exact digits it signed', async () => {
    const fixture = JSON.parse(
      readFileSync(join(FIXTURES_DIR, 'evidence-record-request-event.json'), 'utf8'),
    );
    const transition = JSON.parse(
      readFileSync(join(FIXTURES_DIR, 'evidence-transition-request.json'), 'utf8'),
    );
    const sent = [];
    const server = await startMockServer((req, res, body, rawBody) => {
      res.writeHead(200, { 'Content-Type': 'application/json' });
      if (req.url === '/api/v1/token') {
        res.end(JSON.stringify({
          access_token: `rt1_${'a'.repeat(64)}`,
          token_type: 'Bearer',
          expires_at: Math.floor(Date.now() / 1000) + 300,
          scope: ['trust-submit'],
        }));
        return;
      }
      sent.push(rawBody);
      res.end('{}');
    });
    try {
      const client = new RatahqClient({ origin: server.origin, credential: fixtureCredential() });
      for (const epoch of [2n ** 53n + 1n, 2n ** 64n - 1n]) {
        const content = structuredClone(fixture.record.wire.content);
        content.envelope.key_epoch = epoch;
        await client.submitEvidenceRecord({
          kind: fixture.record.kind,
          content,
          provenance: fixture.provenance,
          authority: fixture.authority,
          protected_references: fixture.protected_references,
          retention: fixture.retention,
        });
        const signedContent = canonicalEvidenceRecordContent(fixture.record.kind, content);
        assert.ok(signedContent.includes(`"key_epoch":${epoch}`));
        assert.ok(sent.at(-1).includes(`"content":${signedContent}`), sent.at(-1));

        const moved = { ...transition.transition.content, key_epoch: epoch };
        await client.submitEvidenceTransition({
          content: moved,
          provenance: transition.provenance,
        });
        const signedMove = canonicalEvidenceTransitionContent(moved);
        assert.ok(sent.at(-1).includes(`"content":${signedMove}`), sent.at(-1));
      }
      // A host application may have defined this common workaround.
      BigInt.prototype.toJSON = function toJSON() { return this.toString(); };
      const content = { ...transition.transition.content, key_epoch: 2n ** 53n + 1n };
      await client.submitEvidenceTransition({ content, provenance: transition.provenance });
      const signedContent = canonicalEvidenceTransitionContent(content);
      assert.ok(sent.at(-1).includes(`"content":${signedContent}`), sent.at(-1));
    } finally {
      delete BigInt.prototype.toJSON;
      await server.close();
    }
  });

  it('refuses duplicate contexts in canonical evidence', () => {
    const fixture = JSON.parse(
      readFileSync(join(FIXTURES_DIR, 'evidence-record-request-event.json'), 'utf8'),
    );
    const dupContent = structuredClone(fixture.record.wire.content);
    dupContent.envelope.contexts.push(structuredClone(dupContent.envelope.contexts[0]));
    assert.throws(
      () => canonicalEvidenceRecordContent('event', dupContent),
      InvalidEvidenceError,
    );
  });
});

describe('RatahqClient full /api/v1 round-trips and contract rules', () => {
  it('validates origins fail-closed', () => {
    assert.equal(validateOrigin('https://ratahq.example/'), 'https://ratahq.example');
    assert.equal(validateOrigin('http://127.0.0.1:8080'), 'http://127.0.0.1:8080');
    assert.throws(() => validateOrigin('http://ratahq.example'), ValidationError);
    assert.throws(() => validateOrigin('https://u:p@ratahq.example'), ValidationError);
    assert.throws(() => validateOrigin('https://ratahq.example/path'), ValidationError);
  });

  it('exercises all 18 /api/v1 methods, token caching, 401 retry, and idempotency rules', async () => {
    const cred = fixtureCredential();
    const pub = cred.publicCredential();
    let now = 1700000000;
    let tokenCalls = 0;
    let forceOne401 = false;
    const seenJtis = new Set();
    const recordedRequests = [];

    const server = await startMockServer((req, res, body) => {
      if (req.url === '/api/v1/token' && req.method === 'POST') {
        tokenCalls += 1;
        assert.equal(body.client_id, cred.clientId);
        assert.equal(body.client_assertion_type, CLIENT_ASSERTION_TYPE);
        const verified = verifyClientAssertion(body.client_assertion, pub.verifying_key_bytes);
        assert.equal(verified.valid, true);
        assert.ok(!seenJtis.has(verified.claims.jti), 'jti must be single-use');
        seenJtis.add(verified.claims.jti);

        res.writeHead(200, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({
          access_token: `rt1_${String(tokenCalls).padStart(64, '0')}`,
          token_type: 'Bearer',
          expires_at: now + 300,
          scope: ['trust-submit'],
        }));
        return;
      }

      if (forceOne401) {
        forceOne401 = false;
        recordedRequests.push({
          method: req.method,
          url: req.url,
          headers: { ...req.headers },
          body,
          status: 401,
        });
        res.writeHead(401, { 'Content-Type': 'application/problem+json' });
        res.end(JSON.stringify({
          code: 'invalid-token',
          detail: 'expired',
          request_id: 'req-401',
        }));
        return;
      }

      assert.match(req.headers.authorization ?? '', /^Bearer rt1_[0-9a-f]{64}$/);
      recordedRequests.push({
        method: req.method,
        url: req.url,
        headers: { ...req.headers },
        body,
        status: 200,
      });

      res.writeHead(200, { 'Content-Type': 'application/json' });
      res.end(JSON.stringify({ ok: true, method: req.method, url: req.url }));
    });

    try {
      const client = new RatahqClient({
        origin: server.origin,
        credential: cred,
        clock: () => now,
      });

      const handle = '0123456789abcdef0123456789abcdef';
      const grantId = 'grant_0123456789abcdef0123456789';

      // 1. enrolMember (write -> Idempotency-Key present)
      await client.enrolMember('member-042');
      let last = recordedRequests.at(-1);
      assert.equal(last.method, 'POST');
      assert.equal(last.url, '/api/v1/memberships');
      assert.deepEqual(last.body, { account_ref: 'member-042' });
      assert.match(last.headers['idempotency-key'], /^[A-Za-z0-9_-]{22,128}$/);

      // 2. getMembership (GET -> no Idempotency-Key)
      await client.getMembership(handle);
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'GET');
      assert.equal(last.url, `/api/v1/memberships/${handle}`);
      assert.equal(last.headers['idempotency-key'], undefined);

      // 3. issueMembershipInvitation (write -> Idempotency-Key)
      await client.issueMembershipInvitation(handle, { created_at_unix_seconds: now });
      last = recordedRequests.at(-1);
      assert.equal(last.url, `/api/v1/memberships/${handle}/invitations`);
      assert.ok(last.headers['idempotency-key']);

      // 4. submitTypedClaim (write -> Idempotency-Key + Epoch + Grant)
      await client.submitTypedClaim(
        { claim_id: 'c1' },
        { expectedParticipationEpoch: 3, ownerPresentationGrantId: grantId },
      );
      last = recordedRequests.at(-1);
      assert.equal(last.url, '/api/v1/contribution/typed-claims');
      assert.ok(last.headers['idempotency-key']);
      assert.equal(last.headers['expected-participation-epoch'], '3');
      assert.equal(last.headers['owner-presentation-grant-id'], grantId);

      // 5. submitLifecycleEvent (write -> Idempotency-Key + Epoch, no Grant)
      await client.submitLifecycleEvent(
        { claim_id: 'c1', kind: 'Withdrawal' },
        { expectedParticipationEpoch: 3 },
      );
      last = recordedRequests.at(-1);
      assert.equal(last.url, '/api/v1/contribution/lifecycle-events');
      assert.ok(last.headers['idempotency-key']);
      assert.equal(last.headers['expected-participation-epoch'], '3');
      assert.equal(last.headers['owner-presentation-grant-id'], undefined);

      // 6. getDisputeState (URI-shaped claimId encoded as single segment)
      await client.getDisputeState('example://member/alex/event/3');
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'GET');
      assert.equal(
        last.url,
        '/api/v1/contribution/claims/example%3A%2F%2Fmember%2Falex%2Fevent%2F3/dispute-state',
      );

      // 7. submitEvidenceRecord (signed + Idempotency-Key == content.envelope.idempotency_key)
      const evFixture = JSON.parse(
        readFileSync(join(FIXTURES_DIR, 'evidence-record-request-event.json'), 'utf8'),
      );
      await client.submitEvidenceRecord({
        kind: evFixture.record.kind,
        content: evFixture.record.wire.content,
        provenance: evFixture.provenance,
        authority: evFixture.authority,
        protected_references: evFixture.protected_references,
        retention: evFixture.retention,
      });
      last = recordedRequests.at(-1);
      assert.equal(last.url, '/api/v1/evidence/records');
      assert.equal(
        last.headers['idempotency-key'],
        evFixture.record.wire.content.envelope.idempotency_key,
      );
      assert.equal(last.body.signature_hex, evFixture.signature_hex);

      // 8. submitEvidenceTransition (signed + Idempotency-Key == content.idempotency_key)
      const trFixture = JSON.parse(
        readFileSync(join(FIXTURES_DIR, 'evidence-transition-request.json'), 'utf8'),
      );
      await client.submitEvidenceTransition({
        content: trFixture.transition.content,
        provenance: trFixture.provenance,
      });
      last = recordedRequests.at(-1);
      assert.equal(last.url, '/api/v1/evidence/transitions');
      assert.equal(last.headers['idempotency-key'], trFixture.transition.content.idempotency_key);
      assert.equal(last.body.signature_hex, trFixture.signature_hex);

      // 9. getPlatformHandle
      await client.getPlatformHandle();
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'GET');
      assert.equal(last.url, '/api/v1/evidence/platform-handle');

      await client.getAccess();
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'GET');
      assert.equal(last.url, '/api/v1/access');
      assert.equal(last.headers['idempotency-key'], undefined);

      // 10. getPassportProjection
      await client.getPassportProjection({
        subject: handle,
        ownerPresentationGrantId: grantId,
        purpose: 'living_record',
        recipient: 'app-consumer',
        periodStartsAtUnixSeconds: 100,
        periodEndsAtUnixSeconds: 200,
        limit: 50,
        sources: ['app-a', 'app-b'],
      });
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'GET');
      assert.ok(last.url.startsWith(`/api/v1/passport/subjects/${handle}/projection?`));
      const params = new URLSearchParams(last.url.split('?')[1]);
      assert.equal(params.get('owner_presentation_grant_id'), grantId);
      assert.equal(params.get('sources'), 'app-a,app-b');
      assert.equal(params.get('limit'), '50');

      // 11. getTrustOpinion (read-only POST -> MUST NOT carry Idempotency-Key)
      await client.getTrustOpinion({ subject: handle, context_id: 'ctx-1', view: 'community' });
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'POST');
      assert.equal(last.url, '/api/v1/passport/trust-opinion');
      assert.equal(last.headers['idempotency-key'], undefined);

      // 12-16. Grant lifecycle (register, inspect, withdraw, supersede, narrow)
      await client.registerGrant({ subject: handle }, { ownerPresentationGrantId: grantId });
      last = recordedRequests.at(-1);
      assert.equal(last.url, '/api/v1/passport/grants');
      assert.ok(last.headers['idempotency-key']);
      assert.equal(last.headers['owner-presentation-grant-id'], grantId);

      await client.inspectGrant(grantId, handle);
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'GET');
      assert.equal(last.url, `/api/v1/passport/grants/${grantId}?subject=${handle}`);

      await client.withdrawGrant({ subject: handle, expected_consent_revision: 1 }, { ownerPresentationGrantId: grantId });
      last = recordedRequests.at(-1);
      assert.equal(last.url, `/api/v1/passport/grants/${grantId}/withdraw`);
      assert.ok(last.headers['idempotency-key']);

      await client.supersedeGrant({ subject: handle, expected_consent_revision: 2 }, { ownerPresentationGrantId: grantId });
      last = recordedRequests.at(-1);
      assert.equal(last.url, `/api/v1/passport/grants/${grantId}/supersede`);
      assert.ok(last.headers['idempotency-key']);

      await client.narrowGrant({ subject: handle, expected_consent_revision: 3 }, { ownerPresentationGrantId: grantId });
      last = recordedRequests.at(-1);
      assert.equal(last.url, `/api/v1/passport/grants/${grantId}/narrow`);
      assert.ok(last.headers['idempotency-key']);

      // 17-18. getHistory & getHistoryDetail (read-only POSTs -> MUST NOT carry Idempotency-Key)
      await client.getHistory({ limit: 10 });
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'POST');
      assert.equal(last.url, '/api/v1/history');
      assert.equal(last.headers['idempotency-key'], undefined);

      await client.getHistoryDetail('evt-001');
      last = recordedRequests.at(-1);
      assert.equal(last.method, 'POST');
      assert.equal(last.url, '/api/v1/history/detail');
      assert.deepEqual(last.body, { event_id: 'evt-001' });
      assert.equal(last.headers['idempotency-key'], undefined);

      // Token was cached across all 18 calls!
      assert.equal(tokenCalls, 1);

      // Single 401 retry preserves the exact same Idempotency-Key on a write
      forceOne401 = true;
      const customKey = generateIdempotencyKey();
      await client.enrolMember('member-retry', { idempotencyKey: customKey });
      assert.equal(tokenCalls, 2);
      const retryAttempt1 = recordedRequests.at(-2);
      const retryAttempt2 = recordedRequests.at(-1);
      assert.equal(retryAttempt1.status, 401);
      assert.equal(retryAttempt2.status, 200);
      assert.equal(retryAttempt1.headers['idempotency-key'], customKey);
      assert.equal(retryAttempt2.headers['idempotency-key'], customKey);

      // Early token refresh when within 30s of expires_at
      now += 275;
      await client.getPlatformHandle();
      assert.equal(tokenCalls, 3);
    } finally {
      await server.close();
    }
  });

  it('parses application/problem+json errors with Retry-After', async () => {
    const cred = fixtureCredential();
    const server = await startMockServer((req, res) => {
      if (req.url === '/api/v1/token') {
        res.writeHead(200, { 'Content-Type': 'application/json' });
        res.end(JSON.stringify({
          access_token: `rt1_${'a'.repeat(64)}`,
          token_type: 'Bearer',
          expires_at: Math.floor(Date.now() / 1000) + 300,
          scope: ['trust-submit'],
        }));
        return;
      }
      res.writeHead(503, {
        'Content-Type': 'application/problem+json',
        'Retry-After': '12',
      });
      res.end(JSON.stringify({
        code: 'registration-capacity-exhausted',
        detail: 'try later',
        request_id: 'req-503',
      }));
    });

    try {
      const client = new RatahqClient({ origin: server.origin, credential: cred });
      await assert.rejects(
        () => client.enrolMember('member-cap'),
        (err) => err instanceof RatahqProblemError
          && err.status === 503
          && err.code === 'registration-capacity-exhausted'
          && err.retryAfter === 12
          && err.requestId === 'req-503',
      );
    } finally {
      await server.close();
    }
  });

  // Headers arrive at once; the body then stalls or the connection drops.
  for (const [name, breakBody, expected] of [
    ['stalls', () => {}, /transport failed/],
    ['is cut off', (res) => res.socket.destroy(), /transport failed/],
  ]) {
    it(`ends a token exchange whose body ${name}, and recovers on the next call`, async () => {
      let tokenCalls = 0;
      const server = await startMockServer((req, res) => {
        res.writeHead(200, { 'Content-Type': 'application/json' });
        if (req.url !== '/api/v1/token') {
          res.end(JSON.stringify({ result: {} }));
          return;
        }
        tokenCalls += 1;
        if (tokenCalls === 1) {
          res.write('{"access_token":');
          setTimeout(() => breakBody(res), 20);
          return;
        }
        res.end(JSON.stringify({
          access_token: `rt1_${'a'.repeat(64)}`,
          token_type: 'Bearer',
          expires_at: Math.floor(Date.now() / 1000) + 300,
          scope: ['trust-submit'],
        }));
      });
      try {
        const client = new RatahqClient({
          origin: server.origin,
          credential: fixtureCredential(),
          timeoutMs: 200,
        });
        const outcome = await Promise.race([
          client.getPlatformHandle().then(() => 'answered', (err) => err),
          new Promise((r) => setTimeout(() => r('still waiting'), 2000)),
        ]);
        assert.ok(outcome instanceof RatahqError, `got ${outcome}`);
        assert.match(outcome.message, expected);
        assert.deepEqual(await client.getPlatformHandle(), { result: {} });
        assert.equal(tokenCalls, 2);
      } finally {
        server.closeAll();
        await server.close();
      }
    });
  }
});
