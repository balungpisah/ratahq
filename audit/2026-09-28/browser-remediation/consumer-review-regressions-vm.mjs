// Regression checks for the consumer defects found by the independent frontend review.
// This is a browser-shaped VM test: it loads the shipped consumer.js and records the
// same fetch boundary the page uses. It intentionally does not touch production files.

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, "../../..");
const CONSUMER = readFileSync(resolve(ROOT, "engine/ratahq-shell/static/consumer.js"), "utf8");
const SEED = Buffer.from([...Array(32).keys()]).toString("base64url");
const AUDIENCE = "https://ratahq.internal/api/v1/token";

function fail(message) {
  throw new Error(message);
}

function deferred() {
  let resolvePromise;
  let rejectPromise;
  const promise = new Promise((resolve, reject) => {
    resolvePromise = resolve;
    rejectPromise = reject;
  });
  return { promise, resolve: resolvePromise, reject: rejectPromise };
}

class FakeElement {
  constructor(id = "") {
    this.id = id;
    this.disabled = false;
    this.hidden = false;
    this.value = "";
    this.files = [];
    this.className = "";
    this._innerHTML = "";
    this.textContent = "";
    this.children = [];
    this.listeners = Object.create(null);
    this.style = {};
  }

  get innerHTML() {
    return this._innerHTML;
  }

  set innerHTML(value) {
    this._innerHTML = String(value);
    if (this._innerHTML === "") this.children = [];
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

  click() {
    for (const callback of this.listeners.click || []) callback({ preventDefault() {} });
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

function renderedText(node) {
  return [node.textContent, ...node.children.map(renderedText)].join(" ");
}

function response(status, body) {
  const text = JSON.stringify(body);
  return {
    ok: status >= 200 && status < 300,
    status,
    headers: { get: () => null },
    json: async () => body,
    text: async () => text,
  };
}

async function makePage(clientId = "client-review") {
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
  const sessionStorage = {
    getItem: (key) => storage.get(key) ?? null,
    setItem: (key, value) => storage.set(key, String(value)),
    removeItem: (key) => storage.delete(key),
  };
  const crypto = {
    getRandomValues(bytes) {
      bytes.fill(3);
      return bytes;
    },
    subtle: { digest: async () => new Uint8Array(32).buffer },
  };
  const calls = [];
  const signState = { sign: async () => new Uint8Array(64) };
  const sandbox = {
    console,
    document,
    sessionStorage,
    navigator: {},
    window: {
      crypto,
      sessionStorage,
      confirm: () => true,
      nobleEd25519: signState,
    },
    self: { crypto },
    TextEncoder,
    AbortController,
    setTimeout,
    clearTimeout,
    btoa: globalThis.btoa.bind(globalThis),
    atob: globalThis.atob.bind(globalThis),
    fetch: async (url, options = {}) => {
      calls.push({ url, options });
      if (url === "/consumer/config") return response(200, { token_audience: AUDIENCE });
      if (url === "/consumer/verify") return response(200, { expires_at: 1790334068, scope: ["trust-submit"] });
      if (url === "/consumer/projection") return response(200, { signals: [], next_cursor: null });
      if (url === "/consumer/dispute-state") return response(200, { claim_id: "claim-1", participation_epoch: 1, state: "active", lifecycle_event_ids: [] });
      if (url === "/consumer/history") return response(200, { events: [], next_cursor: null, upper_revision: 1, has_more: false });
      if (url === "/consumer/history/detail") return response(200, { event_id: "event-1", kind: "claim-submitted" });
      if (url === "/consumer/lifecycle-events") return response(200, { result: { operation_id: "operation-1", event_id: "event-1", claim_id: "claim-1", participation_epoch: 1, state: "active" } });
      return response(404, { code: "not-found" });
    },
  };
  vm.createContext(sandbox);
  vm.runInContext(CONSUMER, sandbox, { filename: "consumer.js" });
  const credential = JSON.stringify({ client_id: clientId, key_id: `${clientId}-key`, seed: SEED });
  document.getElementById("consumer-file").files = [{ size: credential.length, text: async () => credential }];
  await sandbox.unlock({ preventDefault() {} });
  if (document.getElementById("consumer-client-id").value !== clientId) fail(`failed to unlock ${clientId}`);
  return { sandbox, document, calls, signState };
}

function validLifecycle(kind = "Dispute", timestamp = 1700000000) {
  return {
    event: {
      event_id: "event-review-1",
      target_claim_id: "claim-review-1",
      kind,
      actor: "actor-review-1",
      reason: "review",
      occurred_at_unix_seconds: timestamp,
      replacement_claim_id: kind === "Supersession" ? "claim-replacement-1" : null,
    },
  };
}

async function staleUnlockFileRead() {
  const page = await makePage("client-before");
  const started = deferred();
  const release = deferred();
  const file = page.document.getElementById("consumer-file");
  file.files = [{ size: 32, text: async () => { started.resolve(); await release.promise; throw new Error("invalid"); } }];
  const stale = page.sandbox.unlock({ preventDefault() {} });
  await started.promise;
  file.files = [{
    size: 200,
    text: async () => JSON.stringify({ client_id: "client-after", key_id: "client-after-key", seed: SEED }),
  }];
  const fresh = page.sandbox.unlock({ preventDefault() {} });
  await fresh;
  release.resolve();
  await stale;
  if (file.value !== "" || page.document.getElementById("consumer-client-id").value !== "client-after") fail("new unlock did not remain active after stale file read");
  if (renderedText(page.document.getElementById("consumer-unlock-result")).includes("Credential file is not JSON")) fail("stale unlock error overwrote the newer unlock result");
}

async function lockReadPath(path, prepare) {
  const page = await makePage();
  prepare(page.document);
  const signingStarted = deferred();
  const releaseSigning = deferred();
  page.signState.sign = async () => {
    signingStarted.resolve();
    await releaseSigning.promise;
    return new Uint8Array(64);
  };
  const before = page.calls.length;
  const read = path(page.sandbox);
  await signingStarted.promise;
  const lockButton = page.document.getElementById("consumer-lock");
  if (lockButton.disabled) fail(`${path.route} disabled Lock while signing`);
  lockButton.click();
  releaseSigning.resolve();
  await read;
  if (page.calls.slice(before).some((call) => call.url === path.route)) fail(`${path.route} was sent after Lock`);
}

async function lockDuringVerification() {
  const page = await makePage("client-before");
  const verifyStarted = deferred();
  const releaseVerify = deferred();
  const originalFetch = page.sandbox.fetch;
  page.sandbox.fetch = async (url, options = {}) => {
    if (url === "/consumer/verify") {
      verifyStarted.resolve();
      await releaseVerify.promise;
    }
    return originalFetch(url, options);
  };
  const credential = JSON.stringify({ client_id: "client-after", key_id: "client-after-key", seed: SEED });
  page.document.getElementById("consumer-file").files = [{ size: credential.length, text: async () => credential }];
  const pendingUnlock = page.sandbox.unlock({ preventDefault() {} });
  await verifyStarted.promise;
  const lockButton = page.document.getElementById("consumer-lock");
  if (lockButton.disabled) fail("Lock remained disabled during credential verification");
  lockButton.click();
  releaseVerify.resolve();
  await pendingUnlock;
  if (page.document.getElementById("consumer-client-id").value !== "") fail("late verification response unlocked after button Lock");
  if (!renderedText(page.document.getElementById("consumer-session-state")).includes("Locked")) fail("button Lock did not leave the session locked");
}

async function lockReadPaths() {
  const projection = async (sandbox) => sandbox.loadProjection({ preventDefault() {} });
  projection.route = "/consumer/projection";
  await lockReadPath(projection, (document) => {
    for (const [id, value] of [
      ["consumer-subject", "subject-1"],
      ["consumer-projection-grant", "owner-grant-review-00001"],
      ["consumer-purpose", "living_record"],
      ["consumer-recipient", "integration-1"],
      ["consumer-period-start", "2026-09-01"],
      ["consumer-period-end", "2026-09-30"],
      ["consumer-passport-limit", "1"],
    ]) document.getElementById(id).value = value;
  });

  const dispute = async (sandbox) => sandbox.readDispute({ preventDefault() {} });
  dispute.route = "/consumer/dispute-state";
  await lockReadPath(dispute, (document) => {
    document.getElementById("consumer-claim-id").value = "claim-review-1";
  });

  const history = async (sandbox) => sandbox.loadHistory({ preventDefault() {} });
  history.route = "/consumer/history";
  await lockReadPath(history, () => {});

  const detail = async (sandbox) => sandbox.viewHistoryDetail("event-review-1", new FakeElement("history-item"));
  detail.route = "/consumer/history/detail";
  await lockReadPath(detail, () => {});
}

async function lifecycleValidation() {
  const page = await makePage();
  const valid = validLifecycle();
  if (page.sandbox.validateLifecycle(valid) !== null) fail("valid lifecycle was rejected");
  for (const [label, timestamp] of [["null", null], ["string", "1700000000"], ["unsafe", Number.MAX_SAFE_INTEGER + 1]]) {
    const candidate = validLifecycle();
    candidate.event.occurred_at_unix_seconds = timestamp;
    if (page.sandbox.validateLifecycle(candidate) === null) fail(`${label} lifecycle timestamp was accepted`);
  }
  if (page.sandbox.validateLifecycle(validLifecycle("MadeUp")) === null) fail("unknown lifecycle kind was accepted");
  const before = page.calls.filter((call) => call.url === "/consumer/lifecycle-events").length;
  page.document.getElementById("consumer-event").value = JSON.stringify(validLifecycle("MadeUp"));
  page.document.getElementById("consumer-event-epoch").value = "1";
  await page.sandbox.submitEvent({ preventDefault() {} });
  const after = page.calls.filter((call) => call.url === "/consumer/lifecycle-events").length;
  if (after !== before) fail("invalid lifecycle reached the network");
}

await staleUnlockFileRead();
await lockDuringVerification();
await lockReadPaths();
await lifecycleValidation();
console.log("CONSUMER_REVIEW_REGRESSIONS_VM_OK");
