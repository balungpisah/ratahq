// Drives the shipped /static/noble-ed25519.js + /static/signing.js in a clean
// Node vm realm and emits one JSON vector line on stdout: two EdDSA client
// assertions signed via globalThis.ratahqSigning.signClientAssertion plus the
// credential they came from. Diagnostics go to stderr; stdout carries only the
// vector. The Rust interop test (consumer_signing.rs) verifies both signatures
// and the exact header/claims bytes against ed25519-dalek, proving the browser
// signing path and ratahq_consumer_client::signed_assertion agree byte-for-byte.
//
// Determinism: Date.now and crypto.getRandomValues are stubbed, so iat and both
// jtis are fixed. The seed is bytes 0..31.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";
import { webcrypto } from "node:crypto";

const HERE = dirname(fileURLToPath(import.meta.url));
const STATIC = join(HERE, "..", "static");

function fail(message) {
  console.error(`harness: ${message}`);
  process.exit(1);
}

// The exact bytes the shell serves at /static/noble-ed25519.js (vendor
// bundle plus the shell's prelude/postlude wrap). The Rust interop test
// fetches them live and passes them here, so this executes what browsers get.
const bundlePath = process.argv[2];
if (!bundlePath) fail("usage: consumer_signing_harness.mjs <served-noble-bundle.js>");

const CLIENT_ID = "consumer-harness";
const KEY_ID = "key-harness-v1";
const SEED = [...Array(32).keys()];
const SEED_B64U = Buffer.from(SEED).toString("base64url");
const AUDIENCE = "https://ratahq.internal/api/v1/token";
const IAT = 1790333468;

let randomCounter = 0;
function getRandomValuesStub(array) {
  for (let i = 0; i < array.length; i += 1) array[i] = (randomCounter + i) & 0xff;
  randomCounter += array.length;
  return array;
}

class FakeDate extends Date {
  static now() {
    return IAT * 1000;
  }
}

// Copy cross-realm BufferSource bytes into Node's realm for WebCrypto subtle.digest.
const realmSafeSubtle = {
  digest: (algorithm, data) =>
    webcrypto.subtle.digest(
      algorithm,
      Uint8Array.from(new Uint8Array(data.buffer ?? data, data.byteOffset ?? 0, data.byteLength)),
    ),
};
const realmSafeCrypto = { getRandomValues: getRandomValuesStub, subtle: realmSafeSubtle };

const sandbox = {
  console,
  btoa: globalThis.btoa.bind(globalThis),
  atob: globalThis.atob.bind(globalThis),
  Date: FakeDate,
  crypto: realmSafeCrypto,
  self: { crypto: realmSafeCrypto },
  window: { crypto: realmSafeCrypto },
};
vm.createContext(sandbox);

// The context ships no TextEncoder, and noble's `instanceof Uint8Array` checks
// only pass for arrays of the context's own realm, so re-wrap inside.
const ContextUint8Array = vm.runInContext("Uint8Array", sandbox);
const nodeEncoder = new globalThis.TextEncoder();
sandbox.TextEncoder = class {
  encode(text) {
    return ContextUint8Array.from(nodeEncoder.encode(text));
  }
};

// Mirror the page's script tags: noble-ed25519.js followed by signing.js.
vm.runInContext(readFileSync(bundlePath, "utf8"), sandbox, {
  filename: "noble-ed25519.js",
});
if (!sandbox.window.nobleEd25519 || typeof sandbox.window.nobleEd25519.sign !== "function") {
  fail("served bundle did not publish window.nobleEd25519");
}
if (vm.runInContext("crypto !== window.crypto", sandbox)) {
  fail("served bundle shadowed the page crypto object");
}
for (const leaked of ["exports", "sign", "verify", "getPublicKey"]) {
  if (vm.runInContext(`typeof ${leaked}`, sandbox) !== "undefined") {
    fail(`served bundle leaks ${leaked} into the page realm`);
  }
}

vm.runInContext(readFileSync(join(STATIC, "signing.js"), "utf8"), sandbox, {
  filename: "signing.js",
});
const signing = sandbox.ratahqSigning ?? sandbox.window.ratahqSigning;
if (!signing || typeof signing.signClientAssertion !== "function") {
  fail("signing.js did not publish globalThis.ratahqSigning");
}

const unlockAssertion = await signing.signClientAssertion({
  clientId: CLIENT_ID,
  keyId: KEY_ID,
  audience: AUDIENCE,
  seedB64u: SEED_B64U,
  nowUnixSeconds: IAT,
});

const claimAssertion = await signing.signClientAssertion({
  clientId: CLIENT_ID,
  keyId: KEY_ID,
  audience: AUDIENCE,
  seedB64u: SEED_B64U,
  nowUnixSeconds: IAT,
});

for (const [label, assertion] of [
  ["unlock", unlockAssertion],
  ["claim", claimAssertion],
]) {
  if (typeof assertion !== "string" || assertion.split(".").length !== 3) {
    fail(`${label} assertion is not three dot-separated parts`);
  }
  if (assertion.includes(SEED_B64U)) {
    fail(`seed leaked into ${label} assertion`);
  }
}
if (claimAssertion === unlockAssertion) {
  fail("claim reused the unlock assertion");
}
if (randomCounter !== 32) {
  fail(`expected 32 deterministic random bytes for two 128-bit jtis, used ${randomCounter}`);
}

console.log(
  JSON.stringify({
    client_id: CLIENT_ID,
    key_id: KEY_ID,
    seed_b64u: SEED_B64U,
    audience: AUDIENCE,
    iat: IAT,
    unlock_assertion: unlockAssertion,
    claim_assertion: claimAssertion,
  }),
);
