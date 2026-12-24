/**
 * RataHQ canonical byte rules, platform handle derivation, and canonical
 * evidence JSON serialization.
 *
 * Matches `engine/ratahq-canonical/src/lib.rs` and
 * `engine/ratahq-consumer-client/src/evidence.rs` byte-for-byte.
 */

import { createHash } from 'node:crypto';

import {
  InvalidEvidenceError,
  canonicalRecord,
  canonicalTransition,
  isPlainObject,
} from './evidence-wire.mjs';

export { InvalidEvidenceError };

export const SHA256_PREFIX = 'sha256:';
export const SHA256_DIGEST_STRING_LEN = SHA256_PREFIX.length + 64;
export const PLATFORM_HANDLE_DOMAIN = 'ratahq-platform-handle/1';

const IDEMPOTENCY_KEY_RE = /^[A-Za-z0-9_-]{22,128}$/;

export class CanonicalError extends Error {
  constructor(message) {
    super(message);
    this.name = 'CanonicalError';
  }
}

function toBytes(field) {
  if (typeof field === 'string') {
    return Buffer.from(field, 'utf8');
  }
  if (field instanceof Uint8Array) {
    return Buffer.from(field.buffer, field.byteOffset, field.byteLength);
  }
  throw new CanonicalError('canonical field must be a string or Uint8Array');
}

/**
 * Rule 1: each field as u64 big-endian byte length followed by its raw bytes.
 * @param {Iterable<string | Uint8Array>} fields
 * @returns {Buffer}
 */
export function lengthPrefixed(fields) {
  const chunks = [];
  for (const field of fields) {
    const bytes = toBytes(field);
    const lenBuf = Buffer.allocUnsafe(8);
    lenBuf.writeBigUInt64BE(BigInt(bytes.length), 0);
    chunks.push(lenBuf, bytes);
  }
  return Buffer.concat(chunks);
}

/**
 * Rule 1 with domain separation: domain is the first length-prefixed field.
 * @param {string} domain
 * @param {Iterable<string | Uint8Array>} fields
 * @returns {Buffer}
 */
export function signingMessage(domain, fields = []) {
  if (typeof domain !== 'string') {
    throw new CanonicalError('domain must be a string');
  }
  return lengthPrefixed([domain, ...fields]);
}

/**
 * Rule 2: strict lowercase hex encoding.
 * @param {Uint8Array} bytes
 * @returns {string}
 */
export function encodeHex(bytes) {
  return Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength).toString('hex');
}

/**
 * Rule 2: strict lowercase hex decoding (refuses uppercase, odd length, non-hex).
 * @param {string} text
 * @returns {Buffer}
 */
export function decodeHex(text) {
  if (typeof text !== 'string') {
    throw new CanonicalError('hex text must be a string');
  }
  if (text.length % 2 !== 0) {
    throw new CanonicalError(`hex text of length ${text.length} has the wrong length`);
  }
  if (!/^[0-9a-f]*$/.test(text)) {
    throw new CanonicalError('hex text contains a non-lowercase-hex character');
  }
  return Buffer.from(text, 'hex');
}

/**
 * Rule 2: decode exactly `byteLength` bytes from `2 * byteLength` lowercase hex digits.
 * @param {string} text
 * @param {number} byteLength
 * @returns {Buffer}
 */
export function decodeHexFixed(text, byteLength) {
  if (typeof text !== 'string' || text.length !== byteLength * 2) {
    throw new CanonicalError(`hex text of length ${typeof text === 'string' ? text.length : 'invalid'} has the wrong length`);
  }
  return decodeHex(text);
}

/**
 * Raw 32-byte SHA-256 digest.
 * @param {Uint8Array | string} data
 * @returns {Buffer}
 */
export function sha256(data) {
  return createHash('sha256').update(toBytes(data)).digest();
}

/**
 * 64-digit lowercase hex SHA-256 without prefix.
 * @param {Uint8Array | string} data
 * @returns {string}
 */
export function sha256Hex(data) {
  return sha256(data).toString('hex');
}

/**
 * Rule 3: `sha256:<64 lowercase hex>`.
 * @param {Uint8Array | string} data
 * @returns {string}
 */
export function sha256Digest(data) {
  return `${SHA256_PREFIX}${sha256Hex(data)}`;
}

/**
 * Rule 3: parse `sha256:<64 lowercase hex>` into 32 raw bytes.
 * @param {string} text
 * @returns {Buffer}
 */
export function parseSha256Digest(text) {
  if (typeof text !== 'string' || !text.startsWith(SHA256_PREFIX)) {
    throw new CanonicalError(`digest does not start with ${SHA256_PREFIX}`);
  }
  return decodeHexFixed(text.slice(SHA256_PREFIX.length), 32);
}

/**
 * Rule 3: check exact `sha256:<64 lowercase hex>` shape.
 * @param {string} text
 * @returns {boolean}
 */
export function isSha256Digest(text) {
  try {
    parseSha256Digest(text);
    return true;
  } catch {
    return false;
  }
}

/**
 * Derive an application's 32-hex platform handle:
 * first 16 bytes of SHA-256(signingMessage("ratahq-platform-handle/1", [tenantId, applicationId])).
 *
 * @param {string} tenantId
 * @param {string} applicationId
 * @returns {string}
 */
export function platformHandle(tenantId, applicationId) {
  const msg = signingMessage(PLATFORM_HANDLE_DOMAIN, [tenantId, applicationId]);
  return sha256(msg).subarray(0, 16).toString('hex');
}

const RECORD_DECLARATIONS = [
  'provenance',
  'authority',
  'protected_references',
  'retention',
];
const TRANSITION_DECLARATIONS = ['provenance'];

/**
 * Produce canonical UTF-8 JSON bytes for one evidence record's `content`.
 * @param {string} kind
 * @param {Record<string, unknown>} content
 * @returns {Buffer}
 */
export function canonicalEvidenceRecordContent(kind, content) {
  return Buffer.from(canonicalRecord(kind, content).bytes);
}

/**
 * Produce canonical UTF-8 JSON bytes for one evidence lifecycle transition's `content`.
 * @param {Record<string, unknown>} content
 * @returns {Buffer}
 */
export function canonicalEvidenceTransitionContent(content) {
  return Buffer.from(canonicalTransition(content).bytes);
}

/**
 * Sign canonical evidence content bytes with a Credential's Ed25519 key.
 * Returns 128 lowercase hex characters.
 * @param {{ sign(data: Uint8Array): Buffer }} credential
 * @param {Uint8Array} contentBytes
 * @returns {string}
 */
export function signEvidenceContent(credential, contentBytes) {
  return encodeHex(credential.sign(contentBytes));
}

function closedObject(value, allowed, path) {
  if (!isPlainObject(value)) {
    throw new InvalidEvidenceError(
      path ? `\`${path}\` must be an object` : 'the evidence request must be a JSON object',
    );
  }
  const at = (name) => (path ? `${path}.${name}` : name);
  const allowedSet = new Set(allowed);
  for (const key of Object.keys(value)) {
    if (!allowedSet.has(key)) {
      throw new InvalidEvidenceError(`unknown member \`${at(key)}\``);
    }
  }
  for (const name of allowed) {
    if (!Object.prototype.hasOwnProperty.call(value, name)) {
      throw new InvalidEvidenceError(`missing member \`${at(name)}\``);
    }
  }
  return value;
}

function extractDeliveryKey(route, canonicalObj) {
  const path = route === 'record'
    ? 'content.envelope.idempotency_key'
    : 'content.idempotency_key';
  const key = route === 'record'
    ? canonicalObj.envelope?.idempotency_key
    : canonicalObj.idempotency_key;
  if (typeof key !== 'string') {
    throw new InvalidEvidenceError(`\`${path}\` must be a string`);
  }
  if (!IDEMPOTENCY_KEY_RE.test(key)) {
    throw new InvalidEvidenceError(
      `\`${path}\` must be 22 to 128 URL-safe characters (it is the Idempotency-Key)`,
    );
  }
  return key;
}

/**
 * Sign an unsigned evidence record request:
 * `{ kind, content, provenance, authority, protected_references, retention }`.
 *
 * @param {{ sign(data: Uint8Array): Buffer }} credential
 * @param {Record<string, unknown>} unsigned
 * @returns {{ route: 'record', idempotencyKey: string, body: Record<string, unknown> }}
 */
export function signEvidenceRecord(credential, unsigned) {
  const object = closedObject(unsigned, ['kind', 'content', ...RECORD_DECLARATIONS], '');
  if (typeof object.kind !== 'string') {
    throw new InvalidEvidenceError('`kind` must be a string');
  }
  const { schemaVersion, bytes, content: canonical } = canonicalRecord(object.kind, object.content);
  const contentDigest = sha256Digest(bytes);
  const idempotencyKey = extractDeliveryKey('record', canonical);
  const sigBytes = credential.sign(bytes);
  const signatureHex = encodeHex(sigBytes);
  const signatureSha256 = sha256Digest(sigBytes);

  const body = {
    record: {
      kind: object.kind,
      wire: {
        schema_version: schemaVersion,
        content: canonical,
        signature_sha256: signatureSha256,
        content_digest: contentDigest,
      },
    },
    signature_hex: signatureHex,
  };
  for (const name of RECORD_DECLARATIONS) {
    body[name] = object[name];
  }
  return { route: 'record', idempotencyKey, body };
}

/**
 * Sign an unsigned evidence lifecycle transition request:
 * `{ content, provenance }`.
 *
 * @param {{ sign(data: Uint8Array): Buffer }} credential
 * @param {Record<string, unknown>} unsigned
 * @returns {{ route: 'transition', idempotencyKey: string, body: Record<string, unknown> }}
 */
export function signEvidenceTransition(credential, unsigned) {
  const object = closedObject(unsigned, ['content', ...TRANSITION_DECLARATIONS], '');
  const { schemaVersion, bytes, content: canonical } = canonicalTransition(object.content);
  const contentDigest = sha256Digest(bytes);
  const idempotencyKey = extractDeliveryKey('transition', canonical);
  const sigBytes = credential.sign(bytes);
  const signatureHex = encodeHex(sigBytes);
  const signatureSha256 = sha256Digest(sigBytes);

  const body = {
    transition: {
      schema_version: schemaVersion,
      content: canonical,
      signature_sha256: signatureSha256,
      content_digest: contentDigest,
    },
    signature_hex: signatureHex,
  };
  for (const name of TRANSITION_DECLARATIONS) {
    body[name] = object[name];
  }
  return { route: 'transition', idempotencyKey, body };
}
