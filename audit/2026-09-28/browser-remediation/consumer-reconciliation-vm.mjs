// Focused consumer reconciliation regression checks.
//
// This loads the shipped consumer.js in a small VM page, seeds only the
// secret-free session metadata that survives reload, and exercises the same
// reconciliation function used by History. It deliberately uses the backend's
// summary.idempotency_key shape as well as the accepted top-level compatibility
// shape.

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, "../../..");
const CONSUMER = readFileSync(resolve(ROOT, "engine/ratahq-shell/static/consumer.js"), "utf8");

function fail(message) {
  throw new Error(message);
}

class FakeElement {
  constructor(id = "") {
    this.id = id;
    this.disabled = false;
    this.hidden = false;
    this.value = "";
    this.files = [];
    this.className = "";
    this.innerHTML = "";
    this.textContent = "";
    this.children = [];
    this.listeners = Object.create(null);
    this.style = {};
  }

  addEventListener(name, callback) {
    (this.listeners[name] ||= []).push(callback);
  }

  appendChild(child) {
    this.children.push(child);
    return child;
  }

  append(...children) {
    children.forEach((child) => this.appendChild(child));
  }

  setAttribute(name, value) {
    this[name] = String(value);
  }

  removeAttribute(name) {
    delete this[name];
  }

  focus() {}
  scrollIntoView() {}
  remove() {}
}

async function makePage(metadata) {
  const elements = new Map();
  const document = {
    body: new FakeElement("body"),
    getElementById(id) {
      if (!elements.has(id)) elements.set(id, new FakeElement(id));
      return elements.get(id);
    },
    createElement() {
      return new FakeElement();
    },
  };
  const storage = new Map();
  for (const [action, value] of Object.entries(metadata)) {
    storage.set(`ratahq.consumer.pending.${action}`, JSON.stringify(value));
  }
  const sessionStorage = {
    getItem: (key) => storage.get(key) ?? null,
    setItem: (key, value) => storage.set(key, String(value)),
    removeItem: (key) => storage.delete(key),
  };
  const crypto = {
    getRandomValues(bytes) {
      bytes.fill(7);
      return bytes;
    },
    subtle: { digest: async () => new Uint8Array(32).buffer },
  };
  const response = (body) => ({
    ok: true,
    status: 200,
    headers: { get: () => null },
    json: async () => body,
    text: async () => JSON.stringify(body),
  });
  const sandbox = {
    console,
    document,
    fetch: async (url) => url === "/consumer/config"
      ? response({ token_audience: "https://ratahq.internal/api/v1/token" })
      : response({ expires_at: 1790334068, scope: ["trust-submit"] }),
    sessionStorage,
    navigator: {},
    window: {
      crypto,
      sessionStorage,
      confirm: () => true,
      nobleEd25519: { sign: async () => new Uint8Array(64) },
    },
    self: { crypto },
    TextEncoder,
    AbortController,
    setTimeout,
    clearTimeout,
    btoa: globalThis.btoa.bind(globalThis),
    atob: globalThis.atob.bind(globalThis),
  };
  vm.createContext(sandbox);
  vm.runInContext(CONSUMER, sandbox, { filename: "consumer.js" });
  const seed = Buffer.from([...Array(32).keys()]).toString("base64url");
  const file = JSON.stringify({ client_id: "client-reconcile", key_id: "key-reconcile", seed });
  document.getElementById("consumer-file").files = [{ size: file.length, text: async () => file }];
  await sandbox.unlock({ preventDefault() {} });
  if (document.getElementById("consumer-client-id").value !== "client-reconcile") fail("VM credential setup did not unlock");
  return { sandbox, document, storage };
}

function metadata(action, key) {
  return {
    client_id: "client-reconcile",
    action,
    idempotency_key: key,
    payload_digest: "digest-for-regression",
  };
}

function stored(storage, action) {
  return storage.get(`ratahq.consumer.pending.${action}`) ?? null;
}

function assertUnresolved(page, action, label) {
  if (stored(page.storage, action) === null) fail(`${label}: metadata was cleared`);
  const id = action === "claim" ? "consumer-claim-submit" : "consumer-event-submit";
  if (!page.document.getElementById(id).disabled) fail(`${label}: submit was re-enabled`);
}

function assertResolved(page, action, label) {
  if (stored(page.storage, action) !== null) fail(`${label}: metadata was not cleared`);
  const id = action === "claim" ? "consumer-claim-submit" : "consumer-event-submit";
  if (page.document.getElementById(id).disabled) fail(`${label}: submit remained disabled`);
}

const oldLifecycleKey = "lifecycle-old-key-000000000001";
const currentLifecycleKey = "lifecycle-current-key-00001";
const claimKey = "claim-current-key-00000001";

// A prior lifecycle event against the same claim is not proof for this write.
{
  const page = await makePage({ lifecycle: metadata("lifecycle", currentLifecycleKey) });
  page.sandbox.reconcileHistory([{
    kind: "lifecycle-changed",
    event_id: "event-old",
    target_claim_id: "claim-shared",
    summary: { idempotency_key: oldLifecycleKey },
  }]);
  assertUnresolved(page, "lifecycle", "same claim with a different key");
}

// The backend's durable event shape is summary.idempotency_key. Exact key and
// exact domain kind resolve a reload-surviving pending write.
{
  const page = await makePage({ claim: metadata("claim", claimKey) });
  page.sandbox.reconcileHistory([{
    kind: "claim-submitted",
    event_id: "event-claim-exact",
    summary: { idempotency_key: claimKey },
  }]);
  assertResolved(page, "claim", "exact summary key and kind");
}

// This simulates a fresh page after reload: no in-memory uncertain payload is
// available, but normalized session metadata still reconciles successfully.
{
  const page = await makePage({ lifecycle: metadata("lifecycle", currentLifecycleKey) });
  page.sandbox.reconcileHistory([{
    kind: "lifecycle-changed",
    event_id: "event-reload",
    summary: { idempotency_key: currentLifecycleKey },
  }]);
  assertResolved(page, "lifecycle", "reload metadata normalization");
}

// A key reused by a different business kind cannot resolve the pending claim.
{
  const page = await makePage({ claim: metadata("claim", claimKey) });
  page.sandbox.reconcileHistory([{
    kind: "lifecycle-changed",
    event_id: "event-wrong-kind",
    summary: { idempotency_key: claimKey },
  }]);
  assertUnresolved(page, "claim", "same key with a different kind");
}

// Keep the compatibility branch covered while the service rolls out the typed
// event envelope to every history reader.
{
  const page = await makePage({ claim: metadata("claim", claimKey) });
  page.sandbox.reconcileHistory([{
    kind: "claim-submitted",
    event_id: "event-top-level",
    idempotency_key: claimKey,
  }]);
  assertResolved(page, "claim", "exact top-level compatibility key");
}

// A well-formed rate refusal is actionable and does not claim a committed/unknown write.
{
  const page = await makePage({});
  page.sandbox.fetch = async () => ({ok:false,status:429,headers:{get:()=>"17"},text:async()=>JSON.stringify({code:"rate-limited",detail:"Wait"})});
  const node=page.document.getElementById("consumer-claim-result");
  const state=page.document.getElementById("consumer-claim-state");
  const submit=page.document.getElementById("consumer-claim-submit");
  await page.sandbox.runMutation("claim", "/consumer/typed-claims", {claim:{subject:"test"}}, node,state,submit);
  if (state.textContent!=="Rate limited" || submit.disabled || stored(page.storage,"claim")!==null) fail("429 did not remain an actionable refusal");
}
console.log("CONSUMER_RECONCILIATION_VM_OK");
