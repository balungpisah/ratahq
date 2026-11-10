// Drives the shipped consumer.js through stub DOM/fetch and emits one JSON
// vector line on stdout: the two assertions the page signs (unlock verify +
// one claim submit) plus the credential they came from. Diagnostics go to
// stderr; stdout carries only the vector. The Rust interop test
// (consumer_signing.rs) verifies both signatures and the exact header/claims
// bytes against ed25519-dalek, proving the browser signing path and the Rust
// client's signed_assertion agree.
//
// Determinism: Date.now and crypto.getRandomValues are stubbed, so the iat,
// both jtis, and the generated idempotency key are fixed. The seed is bytes
// 0..31.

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

function makeElement() {
  return {
    dataset: {},
    disabled: true,
    value: "",
    files: [],
    hidden: true,
    className: "",
    innerHTML: "",
    textContent: "",
    addEventListener() {},
    appendChild() {},
    append() {},
    replaceChildren() {},
    setAttribute() {},
  };
}

const elements = new Map();
const documentStub = {
  getElementById(id) {
    if (!elements.has(id)) elements.set(id, makeElement());
    return elements.get(id);
  },
  createElement() {
    return makeElement();
  },
};

const calls = [];
async function fetchStub(url, options = {}) {
  calls.push({ url, options });
  if (url === "/consumer/config" && (options.method === undefined || options.method === "GET")) {
    const body = JSON.stringify({ token_audience: AUDIENCE });
    return { ok: true, status: 200, json: async () => JSON.parse(body), text: async () => body };
  }
  if (url === "/consumer/verify" && options.method === "POST") {
    const body = JSON.stringify({ expires_at: IAT + 600, scope: ["trust-submit"] });
    return { ok: true, status: 200, json: async () => JSON.parse(body), text: async () => body };
  }
  if (url === "/consumer/typed-claims" && options.method === "POST") {
    const body = JSON.stringify({ result: { operation_id: "0".repeat(64) } });
    return { ok: true, status: 200, json: async () => JSON.parse(body), text: async () => body };
  }
  return { ok: false, status: 404, json: async () => ({}), text: async () => "{}" };
}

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

// The page runs in a vm context, a second JavaScript realm, but digests with Node's own
// WebCrypto. Some Node releases reject a BufferSource from another realm ("2nd argument is
// not instance of ArrayBuffer"), which a browser page, having one realm, never meets. Copy
// the input into this realm first; the output is a fresh ArrayBuffer either way.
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
  document: documentStub,
  fetch: fetchStub,
  btoa: globalThis.btoa.bind(globalThis),
  atob: globalThis.atob.bind(globalThis),
  Date: FakeDate,
  crypto: realmSafeCrypto,
  self: { crypto: realmSafeCrypto },
  window: { crypto: realmSafeCrypto },
};
vm.createContext(sandbox);

// The context ships no TextEncoder, and noble's `instanceof Uint8Array`
// checks only pass for arrays of the context's own realm, so encode outside
// and re-wrap inside.
const ContextUint8Array = vm.runInContext("Uint8Array", sandbox);
const nodeEncoder = new globalThis.TextEncoder();
sandbox.TextEncoder = class {
  encode(text) {
    return ContextUint8Array.from(nodeEncoder.encode(text));
  }
};

// Mirror the page's script tags: the served bytes define their own `exports`
// and publish it to window.nobleEd25519, exactly as browsers run them.
vm.runInContext(readFileSync(bundlePath, "utf8"), sandbox, {
  filename: "noble-ed25519.js",
});
if (!sandbox.window.nobleEd25519 || typeof sandbox.window.nobleEd25519.sign !== "function") {
  fail("served bundle did not publish window.nobleEd25519");
}
// The IIFE wrap must leak no top-level bundle binding into the page realm.
// `crypto` is a legitimate browser global, so verify that the wrapper did not
// replace it with noble's private helper object instead of treating its
// presence as a leak.
if (vm.runInContext("crypto !== window.crypto", sandbox)) {
  fail("served bundle shadowed the page crypto object");
}
for (const leaked of ["exports", "sign", "verify", "getPublicKey"]) {
  if (vm.runInContext(`typeof ${leaked}`, sandbox) !== "undefined") {
    fail(`served bundle leaks ${leaked} into the page realm`);
  }
}

vm.runInContext(readFileSync(join(STATIC, "crypto.js"), "utf8"), sandbox, {
  filename: "crypto.js",
});

vm.runInContext(readFileSync(join(STATIC, "ui.js"), "utf8"), sandbox, {
  filename: "ui.js",
});
if (!sandbox.window.ratahqUi || typeof sandbox.window.ratahqUi.renderResult !== "function") {
  fail("ui.js did not publish window.ratahqUi");
}

// Record every outcome the page renders, so a refusal that stops a POST names its reason. The
// page takes `renderResult` from window.ratahqUi when it loads, so wrap it first.
const rendered = [];
const sharedUi = sandbox.window.ratahqUi;
sandbox.window.ratahqUi = Object.freeze({
  ...sharedUi,
  renderResult(target, kind, message, rows) {
    rendered.push({ kind, message, rows });
    return sharedUi.renderResult(target, kind, message, rows);
  },
});
const renderedSoFar = () => JSON.stringify(rendered);

vm.runInContext(readFileSync(join(STATIC, "consumer.js"), "utf8"), sandbox, {
  filename: "consumer.js",
});

if (typeof sandbox.unlock !== "function" || typeof sandbox.submitClaim !== "function") {
  fail("consumer.js did not define the expected page functions");
}

const credentialJson = JSON.stringify({ client_id: CLIENT_ID, key_id: KEY_ID, seed: SEED_B64U });
const fileEl = documentStub.getElementById("consumer-file");
fileEl.files = [{ size: credentialJson.length, text: async () => credentialJson }];

const noEvent = { preventDefault() {} };
await sandbox.unlock(noEvent);

const posted = (url) =>
  calls
    .filter((call) => call.url === url)
    .map((call) => JSON.parse(call.options.body));

const verifies = posted("/consumer/verify");
if (verifies.length !== 1) {
  fail(`expected 1 verify POST, saw ${verifies.length}; page rendered ${renderedSoFar()}`);
}
const unlockBody = verifies[0];
if (Object.keys(unlockBody).sort().join(",") !== "client_assertion,client_id") {
  fail(`verify body carries unexpected keys: ${Object.keys(unlockBody).join(",")}`);
}
if (unlockBody.client_id !== CLIENT_ID) fail("verify body client_id mismatch");
const unlockAssertion = unlockBody.client_assertion;
if (typeof unlockAssertion !== "string" || unlockAssertion.split(".").length !== 3) {
  fail("verify assertion is not three dot-separated parts");
}
if (!documentStub.getElementById("consumer-unlock-result").className.includes("is-ok")) {
  fail("unlock did not render success");
}
for (const id of [
  "consumer-claim-submit",
  "consumer-event-submit",
  "consumer-projection-submit",
  "consumer-dispute-submit",
]) {
  if (documentStub.getElementById(id).disabled !== false) fail(`action stayed disabled: ${id}`);
}

// One action signs its own fresh proof: never the unlock assertion again.
documentStub.getElementById("consumer-claim").value = JSON.stringify({
  signal_type: "community:appreciation/v1",
});
documentStub.getElementById("consumer-claim-epoch").value = "1";
documentStub.getElementById("consumer-claim-grant").value = "owner-grant-harness-00001";
await sandbox.submitClaim(noEvent);

const claims = posted("/consumer/typed-claims");
if (claims.length !== 1) {
  fail(`expected 1 claim POST, saw ${claims.length}; page rendered ${renderedSoFar()}`);
}
const claimAssertion = claims[0].client_assertion;
if (typeof claimAssertion !== "string" || claimAssertion.split(".").length !== 3) {
  fail("claim assertion is not three dot-separated parts");
}
if (claimAssertion === unlockAssertion) fail("claim reused the unlock assertion");
if (!documentStub.getElementById("consumer-claim-result").className.includes("is-ok")) {
  fail("claim submit did not render success");
}

// Credential boundary: the seed appears in no request body.
const wire = JSON.stringify(calls.map((call) => call.options.body));
if (wire.includes(SEED_B64U)) fail("seed leaked into a request body");
if (randomCounter !== 48) fail(`expected 48 deterministic random bytes, used ${randomCounter}`);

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
