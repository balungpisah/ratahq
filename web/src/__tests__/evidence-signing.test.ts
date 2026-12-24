import { webcrypto } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  signCanonicalEvidenceRecord,
  signCanonicalEvidenceTransition,
} from "../crypto/signing";

const FIXTURES = resolve(process.cwd(), "../api/production-consumer-v1/fixtures/positive");
const named = (prefix: string) =>
  readdirSync(FIXTURES)
    .filter((file) => file.startsWith(prefix))
    .map((file) => [file, JSON.parse(readFileSync(resolve(FIXTURES, file), "utf8"))] as const);

const SEED = new Uint8Array(32);
type Json = Record<string, unknown>;

/** The same content as a person may type it: members in another order, absent ones left out. */
function retyped(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(retyped);
  if (value === null || typeof value !== "object") return value;
  return Object.fromEntries(
    Object.entries(value)
      .filter(([, member]) => member !== null)
      .map(([name, member]) => [
        name,
        name === "contexts" && Array.isArray(member)
          ? member.map(retyped).reverse()
          : retyped(member),
      ])
      .reverse(),
  );
}

beforeEach(() => {
  vi.stubGlobal("crypto", webcrypto);
  vi.stubGlobal("nobleEd25519", { sign: async () => new Uint8Array(64) });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("signing evidence in the browser", () => {
  it.each(named("evidence-record-request"))("signs the canonical content of %s", async (_, sent) => {
    const { kind, wire } = sent.record;
    const signed = await signCanonicalEvidenceRecord(
      { ...sent, kind, content: retyped(wire.content) as Json },
      SEED,
    );
    const record = signed.record as { wire: Json };
    expect(record.wire.content_digest).toBe(wire.content_digest);
    expect(record.wire.schema_version).toBe(wire.schema_version);
    expect(JSON.stringify(record.wire.content)).toBe(JSON.stringify(wire.content));
    expect(signed.retention).toBe(sent.retention);
  });

  it.each(named("evidence-transition-request"))(
    "signs the canonical content of %s",
    async (_, sent) => {
      const signed = await signCanonicalEvidenceTransition(
        { ...sent, content: retyped(sent.transition.content) as Json },
        SEED,
      );
      const transition = signed.transition as Json;
      expect(transition.content_digest).toBe(sent.transition.content_digest);
      expect(JSON.stringify(transition.content)).toBe(JSON.stringify(sent.transition.content));
    },
  );

  it("names a member the contract does not have", async () => {
    await expect(
      signCanonicalEvidenceTransition({ content: { transiton_id: "x" }, provenance: {} }, SEED),
    ).rejects.toThrow("unknown member `content.transiton_id`");
  });
});
