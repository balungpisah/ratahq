// Browser & Node Ed25519 signing, encoding, canonical evidence signing, and
// bootstrap-summary binding resolution for RataHQ surfaces.
//
// Zero external npm dependencies: relies exclusively on Web Crypto and the
// audited vendored `nobleEd25519` bundle loaded on the page or in the VM.

export interface NobleEd25519 {
  utils: {
    randomPrivateKey(): Uint8Array;
  };
  getPublicKey(privateKey: Uint8Array): Promise<Uint8Array>;
  sign(message: Uint8Array, privateKey: Uint8Array): Promise<Uint8Array>;
}

declare global {
  // eslint-disable-next-line no-var
  var nobleEd25519: NobleEd25519 | undefined;
  // eslint-disable-next-line no-var
  var ratahqSigning: RatahqSigningApi | undefined;
}

export const STATUS_PROOF_TYPE = "ratahq-registration-status+jwt";
export const STATUS_MAX_SECONDS = 120;

export const EVIDENCE_SCHEMA_VERSIONS: Readonly<Record<string, string>> = Object.freeze({
  event: "ratahq-typed-interaction-event/1",
  assessment: "ratahq-assessment/1",
  outcome: "ratahq-outcome/1",
  resolution: "ratahq-resolution/1",
  "boundary-action": "ratahq-boundary-action/1",
  "safety-report": "ratahq-safety-report/1",
  "portable-claim": "ratahq-portable-claim/1",
  transition: "ratahq-evidence-lifecycle-transition/1",
});

function requireCrypto(): Crypto {
  if (!globalThis.crypto || typeof globalThis.crypto.getRandomValues !== "function") {
    throw new Error("Web Crypto randomness is unavailable");
  }
  return globalThis.crypto;
}

function requireNoble(): NobleEd25519 {
  const ed =
    globalThis.nobleEd25519 ??
    (globalThis as unknown as { window?: { nobleEd25519?: NobleEd25519 } }).window?.nobleEd25519;
  if (!ed || typeof ed.sign !== "function") {
    throw new Error("noble-ed25519 is unavailable");
  }
  return ed;
}

export function base64urlEncode(bytes: Uint8Array): string {
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

export function base64urlDecode(text: string): Uint8Array {
  if (typeof text !== "string" || !/^[A-Za-z0-9_-]*$/.test(text) || text.length % 4 === 1) {
    throw new Error("invalid base64url");
  }
  const padded = text
    .replaceAll("-", "+")
    .replaceAll("_", "/")
    .padEnd(Math.ceil(text.length / 4) * 4, "=");
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

export function bytesToHex(bytes: Uint8Array): string {
  let out = "";
  for (const byte of bytes) {
    out += byte.toString(16).padStart(2, "0");
  }
  return out;
}

export function randomHex(byteLength: number): string {
  const raw = new Uint8Array(byteLength);
  requireCrypto().getRandomValues(raw);
  return bytesToHex(raw);
}

/** 16 CSPRNG bytes as 32 lowercase hex characters (matches ratahq-consumer-client). */
export function newIdempotencyKey(): string {
  return randomHex(16);
}

export async function sha256Digest(bytes: Uint8Array): Promise<string> {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle || typeof subtle.digest !== "function") {
    throw new Error("Web Crypto SHA-256 is unavailable");
  }
  const digest = new Uint8Array(await subtle.digest("SHA-256", bytes as BufferSource));
  return `sha256:${bytesToHex(digest)}`;
}

export async function signEd25519(
  bytes: Uint8Array,
  seed: Uint8Array,
): Promise<{ signatureHex: string; signatureSha256: string }> {
  const ed = requireNoble();
  const signature = new Uint8Array(await ed.sign(bytes, seed));
  return {
    signatureHex: bytesToHex(signature),
    signatureSha256: await sha256Digest(signature),
  };
}

/**
 * Compact EdDSA JWS over `header` and `claims` with the 32-byte Ed25519 `seed`.
 * JSON property insertion order of both objects is the exact signed byte order.
 */
export async function signCompactJws(
  header: Record<string, unknown>,
  claims: Record<string, unknown>,
  seed: Uint8Array,
): Promise<string> {
  const ed = requireNoble();
  const utf8 = new TextEncoder();
  const encodedHeader = base64urlEncode(utf8.encode(JSON.stringify(header)));
  const encodedClaims = base64urlEncode(utf8.encode(JSON.stringify(claims)));
  const input = `${encodedHeader}.${encodedClaims}`;
  const signature = new Uint8Array(await ed.sign(utf8.encode(input), seed));
  return `${input}.${base64urlEncode(signature)}`;
}

export interface ClientAssertionInput {
  clientId: string;
  keyId: string;
  audience: string;
  seedB64u?: string;
  seed?: Uint8Array;
  nowUnixSeconds?: number;
  jti?: string;
}

/**
 * Signs a single-use EdDSA `private_key_jwt` assertion byte-identical to
 * `ratahq_consumer_client::signed_assertion`.
 * Header key order: `alg`, `kid`, `typ`.
 * Claims key order: `iss`, `sub`, `aud`, `iat`, `exp`, `jti`.
 */
export async function signClientAssertion(input: ClientAssertionInput): Promise<string> {
  const seedBytes = input.seed ?? (input.seedB64u ? base64urlDecode(input.seedB64u) : null);
  if (!seedBytes || seedBytes.length !== 32) {
    throw new Error("credential seed must be exactly 32 bytes");
  }
  const iat =
    typeof input.nowUnixSeconds === "number" && Number.isSafeInteger(input.nowUnixSeconds)
      ? input.nowUnixSeconds
      : Math.floor(Date.now() / 1000);
  const jti = input.jti ?? randomHex(16);
  const header = {
    alg: "EdDSA",
    kid: input.keyId,
    typ: "JWT",
  };
  const claims = {
    iss: input.clientId,
    sub: input.clientId,
    aud: input.audience,
    iat,
    exp: iat + 120,
    jti,
  };
  return signCompactJws(header, claims, seedBytes);
}

export interface GeneratedApplicantCredential {
  applicationId: string;
  clientId: string;
  keyId: string;
  seedB64u: string;
  verifyingKeyB64u: string;
  credentialJson: string;
}

/** Generates a fresh Ed25519 workload credential locally in browser memory. */
export async function generateApplicantCredential(input: {
  applicationId: string;
  keyId: string;
}): Promise<GeneratedApplicantCredential> {
  const ed = requireNoble();
  if (typeof ed.getPublicKey !== "function") {
    throw new Error("noble-ed25519 getPublicKey is unavailable");
  }
  const seed = ed.utils.randomPrivateKey();
  const verifying = new Uint8Array(await ed.getPublicKey(seed));
  const seedB64u = base64urlEncode(seed);
  const verifyingKeyB64u = base64urlEncode(verifying);
  seed.fill(0);
  const clientId = `client-${input.applicationId}`;
  const credentialJson =
    JSON.stringify(
      {
        client_id: clientId,
        key_id: input.keyId,
        seed: seedB64u,
      },
      null,
      2,
    ) + "\n";
  return {
    applicationId: input.applicationId,
    clientId,
    keyId: input.keyId,
    seedB64u,
    verifyingKeyB64u,
    credentialJson,
  };
}

export interface StatusProofInput {
  challengeId: string;
  nonce: string;
  audience: string;
  proofType: string;
  expiresAtUnixSeconds: number;
  clientId: string;
  keyId: string;
  verifyingKeyB64u: string;
  seed: Uint8Array;
  nowUnixSeconds?: number;
}

/** Signs a short-lived, status-only EdDSA proof for `POST /join/status`. */
export async function signStatusProof(input: StatusProofInput): Promise<string> {
  const subtle = globalThis.crypto?.subtle;
  if (!subtle || typeof subtle.digest !== "function") {
    throw new Error("Web Crypto SHA-256 is unavailable");
  }
  const now =
    typeof input.nowUnixSeconds === "number" && Number.isSafeInteger(input.nowUnixSeconds)
      ? input.nowUnixSeconds
      : Math.floor(Date.now() / 1000);
  const expires = Math.min(input.expiresAtUnixSeconds, now + STATUS_MAX_SECONDS);
  if (expires <= now) {
    throw new Error("status challenge expired before signing");
  }
  const nonceBytes = base64urlDecode(input.nonce);
  const nonceHash = new Uint8Array(await subtle.digest("SHA-256", nonceBytes as BufferSource));
  const nonceDigest = base64urlEncode(nonceHash);

  const header = {
    alg: "EdDSA",
    typ: input.proofType,
    kid: input.keyId,
  };
  const claims = {
    iss: input.clientId,
    sub: input.clientId,
    aud: input.audience,
    iat: now,
    exp: expires,
    jti: randomHex(16),
    challenge_id: input.challengeId,
    nonce_digest: nonceDigest,
    key_id: input.keyId,
    verifying_key: input.verifyingKeyB64u,
  };
  return signCompactJws(header, claims, input.seed);
}

export interface EvidenceRecordDraft {
  kind: string;
  content: Record<string, unknown>;
  provenance: Record<string, unknown>;
  authority: Record<string, unknown>;
  protected_references?: unknown[];
  retention?: Record<string, unknown>;
}

/** Signs canonical evidence record content bytes for `POST /api/v1/evidence/records`. */
export async function signCanonicalEvidenceRecord(
  draft: EvidenceRecordDraft,
  seed: Uint8Array,
): Promise<Record<string, unknown>> {
  const schemaVersion = EVIDENCE_SCHEMA_VERSIONS[draft.kind];
  if (!schemaVersion || draft.kind === "transition") {
    throw new Error(`Unknown evidence record kind: ${draft.kind}`);
  }
  const contentBytes = new TextEncoder().encode(JSON.stringify(draft.content));
  const contentDigest = await sha256Digest(contentBytes);
  const { signatureHex, signatureSha256 } = await signEd25519(contentBytes, seed);
  return {
    record: {
      kind: draft.kind,
      wire: {
        schema_version: schemaVersion,
        content: draft.content,
        signature_sha256: signatureSha256,
        content_digest: contentDigest,
      },
    },
    signature_hex: signatureHex,
    provenance: draft.provenance,
    authority: draft.authority,
    protected_references: draft.protected_references ?? [],
    retention: draft.retention,
  };
}

export interface EvidenceTransitionDraft {
  content: Record<string, unknown>;
  provenance: Record<string, unknown>;
}

/** Signs canonical evidence transition content bytes for `POST /api/v1/evidence/transitions`. */
export async function signCanonicalEvidenceTransition(
  draft: EvidenceTransitionDraft,
  seed: Uint8Array,
): Promise<Record<string, unknown>> {
  const contentBytes = new TextEncoder().encode(JSON.stringify(draft.content));
  const contentDigest = await sha256Digest(contentBytes);
  const { signatureHex, signatureSha256 } = await signEd25519(contentBytes, seed);
  return {
    transition: {
      schema_version: EVIDENCE_SCHEMA_VERSIONS.transition,
      content: draft.content,
      signature_sha256: signatureSha256,
      content_digest: contentDigest,
    },
    signature_hex: signatureHex,
    provenance: draft.provenance,
  };
}

export interface SeededMembershipEntry {
  application?: string;
  subject?: string;
  tenant?: string;
  membership?: string;
  handle?: string;
}

export interface BootstrapSummaryInput {
  management_tenant_id?: string;
  demo_application_id?: string;
  demo_subject?: string;
  demo_subject_handle?: string;
  demo_context_ref?: string;
  owner_presentation_grant_id?: string;
  expected_participation_epoch?: number;
  demo_purpose?: string;
  demo_recipient?: string;
  demo_period_starts_at_unix_seconds?: number;
  demo_period_ends_at_unix_seconds?: number;
  seeded_memberships?: SeededMembershipEntry[];
}

export interface ResolvedBootstrapBindings {
  subjectHandle: string;
  contextRef: string;
  ownerPresentationGrantId: string;
  expectedParticipationEpoch: number | null;
  purpose: string;
  recipient: string;
  periodStartsAtUnixSeconds: number | null;
  periodEndsAtUnixSeconds: number | null;
  applied: string[];
  note: string;
}

const HEX_32 = /^[0-9a-f]{32}$/;

/**
 * Resolves deployment bindings from a provisioning `bootstrap-summary.json`.
 * Strict tenant + application + subject matching guarantees foreign handles are
 * never adopted when `demo_subject_handle` is absent.
 */
export function resolveBootstrapBindings(summary: unknown): ResolvedBootstrapBindings {
  if (typeof summary !== "object" || summary === null || Array.isArray(summary)) {
    throw new Error("Expected a JSON object.");
  }
  const s = summary as BootstrapSummaryInput;
  const applied: string[] = [];
  const mark = (label: string) => {
    if (!applied.includes(label)) applied.push(label);
  };

  const contextRef = typeof s.demo_context_ref === "string" ? s.demo_context_ref : "";
  if (contextRef !== "") mark("context reference");

  const ownerPresentationGrantId =
    typeof s.owner_presentation_grant_id === "string" ? s.owner_presentation_grant_id : "";
  if (ownerPresentationGrantId !== "") mark("owner presentation grant");

  const purpose = typeof s.demo_purpose === "string" ? s.demo_purpose : "";
  if (purpose !== "") mark("purpose");

  const recipient = typeof s.demo_recipient === "string" ? s.demo_recipient : "";
  if (recipient !== "") mark("recipient");

  let expectedParticipationEpoch: number | null = null;
  if (
    typeof s.expected_participation_epoch === "number" &&
    Number.isSafeInteger(s.expected_participation_epoch) &&
    s.expected_participation_epoch >= 1
  ) {
    expectedParticipationEpoch = s.expected_participation_epoch;
    mark("participation epoch");
  }

  let periodStartsAtUnixSeconds: number | null = null;
  let periodEndsAtUnixSeconds: number | null = null;
  if (
    typeof s.demo_period_starts_at_unix_seconds === "number" &&
    Number.isSafeInteger(s.demo_period_starts_at_unix_seconds) &&
    s.demo_period_starts_at_unix_seconds >= 0 &&
    typeof s.demo_period_ends_at_unix_seconds === "number" &&
    Number.isSafeInteger(s.demo_period_ends_at_unix_seconds) &&
    s.demo_period_ends_at_unix_seconds >= 0
  ) {
    periodStartsAtUnixSeconds = s.demo_period_starts_at_unix_seconds;
    periodEndsAtUnixSeconds = s.demo_period_ends_at_unix_seconds;
    mark("passport period");
  }

  let subjectHandle = "";
  if (typeof s.demo_subject_handle === "string" && HEX_32.test(s.demo_subject_handle)) {
    subjectHandle = s.demo_subject_handle;
  } else if (Array.isArray(s.seeded_memberships)) {
    const hasAliasSubject =
      typeof s.demo_subject === "string" && s.demo_subject !== "" && !HEX_32.test(s.demo_subject);
    const match = s.seeded_memberships.find(
      (entry) =>
        entry &&
        typeof entry === "object" &&
        typeof entry.handle === "string" &&
        HEX_32.test(entry.handle) &&
        (!s.demo_application_id || entry.application === s.demo_application_id) &&
        (!s.management_tenant_id || !entry.tenant || entry.tenant === s.management_tenant_id) &&
        (!hasAliasSubject || entry.subject === s.demo_subject),
    );
    if (match?.handle) {
      subjectHandle = match.handle;
    }
  } else if (typeof s.demo_subject === "string" && HEX_32.test(s.demo_subject)) {
    subjectHandle = s.demo_subject;
  }

  if (subjectHandle !== "") {
    mark("membership handle");
  }

  let note: string;
  if (applied.length === 0) {
    note = "No recognized bindings found in this file.";
  } else if (applied.includes("membership handle")) {
    note = `Loaded: ${applied.join(", ")}.`;
  } else {
    note = `Loaded: ${applied.join(", ")}. The membership handle still comes from provisioning output.`;
  }

  return {
    subjectHandle,
    contextRef,
    ownerPresentationGrantId,
    expectedParticipationEpoch,
    purpose,
    recipient,
    periodStartsAtUnixSeconds,
    periodEndsAtUnixSeconds,
    applied,
    note,
  };
}

export interface RatahqSigningApi {
  base64urlEncode: typeof base64urlEncode;
  base64urlDecode: typeof base64urlDecode;
  bytesToHex: typeof bytesToHex;
  randomHex: typeof randomHex;
  newIdempotencyKey: typeof newIdempotencyKey;
  sha256Digest: typeof sha256Digest;
  signEd25519: typeof signEd25519;
  signCompactJws: typeof signCompactJws;
  signClientAssertion: typeof signClientAssertion;
  generateApplicantCredential: typeof generateApplicantCredential;
  signStatusProof: typeof signStatusProof;
  signCanonicalEvidenceRecord: typeof signCanonicalEvidenceRecord;
  signCanonicalEvidenceTransition: typeof signCanonicalEvidenceTransition;
  resolveBootstrapBindings: typeof resolveBootstrapBindings;
  EVIDENCE_SCHEMA_VERSIONS: typeof EVIDENCE_SCHEMA_VERSIONS;
  STATUS_PROOF_TYPE: typeof STATUS_PROOF_TYPE;
}

export const ratahqSigningApi: RatahqSigningApi = Object.freeze({
  base64urlEncode,
  base64urlDecode,
  bytesToHex,
  randomHex,
  newIdempotencyKey,
  sha256Digest,
  signEd25519,
  signCompactJws,
  signClientAssertion,
  generateApplicantCredential,
  signStatusProof,
  signCanonicalEvidenceRecord,
  signCanonicalEvidenceTransition,
  resolveBootstrapBindings,
  EVIDENCE_SCHEMA_VERSIONS,
  STATUS_PROOF_TYPE,
});

// Publish global for standalone `/static/signing.js` and Node `vm` interop tests.
globalThis.ratahqSigning = ratahqSigningApi;
if (typeof globalThis.window !== "undefined") {
  (globalThis.window as unknown as { ratahqSigning?: RatahqSigningApi }).ratahqSigning =
    ratahqSigningApi;
}
