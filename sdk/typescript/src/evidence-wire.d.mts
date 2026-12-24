/** One content in canonical form: the bytes to sign, and the same value to send. */
export interface CanonicalContent {
  schemaVersion: string;
  bytes: Uint8Array;
  content: Record<string, unknown>;
}

export class InvalidEvidenceError extends Error {}
export function canonicalRecord(kind: string, content: unknown): CanonicalContent;
export function canonicalTransition(content: unknown): CanonicalContent;
