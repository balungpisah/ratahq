// Approved-consumer console.
//
// The credential seed is intentionally kept in this closure's page memory only. It is
// used as noble-ed25519 input for one fresh assertion per request and is never included
// in a request, sessionStorage record, rendered response, or downloaded artifact.

"use strict";

const { base64urlEncode, base64urlDecode, randomHex, newIdempotencyKey, signCompactJws } = window.ratahqWire;
const {
  IDEMPOTENCY_KEY,
  validIdentifier,
  renderResult,
  dateToUnixSeconds,
  todayUTC,
  copyText,
  downloadText,
  createJourney,
} = window.ratahqUi;

const ed = window.nobleEd25519;
const UTF8 = new TextEncoder();
const MAX_JSON_BYTES = 1024 * 1024;
const MAX_RESPONSE_BYTES = 2 * 1024 * 1024;
const LIFECYCLE_KINDS = new Set([
  "Withdrawal",
  "Correction",
  "Supersession",
  "Dispute",
  "Revocation",
  "Expiry",
  "Finality",
]);

function $(id) {
  return document.getElementById(id);
}

const el = {
  unlockForm: $("unlock-form"),
  file: $("consumer-file"),
  unlock: $("consumer-unlock"),
  lock: $("consumer-lock"),
  secureNote: $("consumer-secure-note"),
  unlockError: $("consumer-unlock-error"),
  clientId: $("consumer-client-id"),
  keyId: $("consumer-key-id"),
  sessionState: $("consumer-session-state"),
  unlockResult: $("consumer-unlock-result"),
  overviewStatus: $("consumer-overview-status"),
  claimForm: $("claim-form"),
  claimTemplate: $("consumer-claim-template"),
  claimTemplateNote: $("consumer-claim-template-note"),
  guidedSubject: $("consumer-guided-subject"),
  guidedActor: $("consumer-guided-actor"),
  guidedCategory: $("consumer-guided-category"),
  guidedVantage: $("consumer-guided-vantage"),
  guidedClaim: $("consumer-guided-claim"),
  guidedContext: $("consumer-guided-context"),
  guidedApply: $("consumer-guided-apply"),
  claim: $("consumer-claim"),
  claimEpoch: $("consumer-claim-epoch"),
  claimGrant: $("consumer-claim-grant"),
  claimSubmit: $("consumer-claim-submit"),
  claimState: $("consumer-claim-state"),
  claimResult: $("consumer-claim-result"),
  claimHandoff: $("consumer-claim-handoff"),
  claimToLifecycle: $("consumer-claim-to-lifecycle"),
  claimToDispute: $("consumer-claim-to-dispute"),
  claimToPassport: $("consumer-claim-to-passport"),
  claimCopy: $("consumer-claim-copy"),
  claimDownload: $("consumer-claim-download"),
  eventForm: $("lifecycle-form"),
  eventKind: $("consumer-event-kind"),
  eventClaimId: $("consumer-event-claim-id"),
  eventActor: $("consumer-event-actor"),
  eventOccurred: $("consumer-event-occurred"),
  eventReason: $("consumer-event-reason"),
  eventReplacementField: $("consumer-replacement-field"),
  eventReplacement: $("consumer-event-replacement"),
  event: $("consumer-event"),
  eventEpoch: $("consumer-event-epoch"),
  eventSubmit: $("consumer-event-submit"),
  eventState: $("consumer-event-state"),
  eventResult: $("consumer-event-result"),
  eventCopy: $("consumer-event-copy"),
  eventDownload: $("consumer-event-download"),
  projectionForm: $("projection-form"),
  subject: $("consumer-subject"),
  projectionGrant: $("consumer-projection-grant"),
  purpose: $("consumer-purpose"),
  recipient: $("consumer-recipient"),
  periodStart: $("consumer-period-start"),
  periodEnd: $("consumer-period-end"),
  passportLimit: $("consumer-passport-limit"),
  passportCursor: $("consumer-passport-cursor"),
  projectionSubmit: $("consumer-projection-submit"),
  passportPrevious: $("consumer-passport-previous"),
  passportNext: $("consumer-passport-next"),
  passportPageStatus: $("consumer-passport-page-status"),
  passportResults: $("consumer-passport-results"),
  projectionState: $("consumer-projection-state"),
  projectionResult: $("consumer-projection-result"),
  projectionCopy: $("consumer-projection-copy"),
  projectionDownload: $("consumer-projection-download"),
  disputeForm: $("dispute-form"),
  disputeClaimId: $("consumer-claim-id"),
  disputeSubmit: $("consumer-dispute-submit"),
  disputeResult: $("consumer-dispute-result"),
  historyForm: $("history-form"),
  historyKind: $("consumer-history-kind"),
  historyFilterState: $("consumer-history-filter-state"),
  historyFrom: $("consumer-history-from"),
  historyTo: $("consumer-history-to"),
  historySearch: $("consumer-history-search"),
  historyLimit: $("consumer-history-limit"),
  historyLoad: $("consumer-history-load"),
  historyNext: $("consumer-history-next"),
  historyPageStatus: $("consumer-history-page-status"),
  historyState: $("consumer-history-state"),
  historyResult: $("consumer-history-result"),
  historyList: $("consumer-history-list"),
  historyCopy: $("consumer-history-copy"),
  historyDownload: $("consumer-history-download"),
};

// Unlocked credential in page memory only. `seed` is the raw 32-byte signing input.
const credential = {
  clientId: null,
  keyId: null,
  seed: null,
  audience: null,
  locked: true,
  generation: 0,
};

const state = {
  activeRequests: new Set(),
  mutations: Object.create(null),
  uncertain: Object.create(null),
  responses: Object.create(null),
  history: { cursor: null, upperRevision: null, loaded: false },
  passport: { cursor: null, next: null, previous: [], loaded: false },
  lastClaim: null,
  journey: { intent: null, step: "chooser" },
};

const JOURNEY_INTENTS = new Set(["record", "change", "inspect", "reconcile"]);
const CREDENTIAL_STEP = "credential";
// Step keys marked done as the session progresses. "credential" is shared by
// every rail; other keys are namespaced per intent ("record.send" etc.).
const journeyDone = new Set();

function stepIsLocked(key) {
  return key !== "chooser" && key !== CREDENTIAL_STEP && credential.locked;
}

const rail = createJourney({
  intents: JOURNEY_INTENTS,
  position: () => state.journey,
  done: journeyDone,
  isLocked: stepIsLocked,
  fallback: CREDENTIAL_STEP,
  lockedTitle: "Unlock your credential first",
});
const { updateRail, showPane, goToStep, selectIntent, markDone } = rail;
const wireJourney = rail.wire;
const ACTION_SUBMITS = [
  "claimSubmit",
  "eventSubmit",
  "projectionSubmit",
  "disputeSubmit",
  "historyLoad",
];

function has(node) {
  return node !== null && node !== undefined;
}

function setText(node, value) {
  if (has(node)) node.textContent = String(value ?? "");
}

function setDisabled(node, disabled) {
  if (has(node)) node.disabled = Boolean(disabled);
}

function setHidden(node, hidden) {
  if (has(node)) node.hidden = Boolean(hidden);
}

function focusNode(node) {
  if (has(node) && typeof node.focus === "function") node.focus();
}

function setInvalid(node, invalid) {
  if (has(node) && typeof node.setAttribute === "function") {
    if (invalid) node.setAttribute("aria-invalid", "true");
    else node.removeAttribute?.("aria-invalid");
  }
}

function appendRaw(node, value) {
  if (!has(node)) return;
  const details = document.createElement("details");
  details.className = "consumer-raw-response";
  const summary = document.createElement("summary");
  summary.textContent = "Full JSON response";
  const pre = document.createElement("pre");
  pre.textContent = formatJson(value);
  details.append(summary, pre);
  node.appendChild(details);
}

function renderComplete(node, tone, title, rows, value) {
  renderResult(node, tone, title, rows);
  appendRaw(node, value);
}

function setPill(node, label, tone) {
  if (!has(node)) return;
  node.className = `pill${tone ? ` is-${tone}` : ""}`;
  node.textContent = label;
}

function formatJson(value) {
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return String(value ?? "");
  }
}

function validText(value, maxBytes) {
  return typeof value === "string" && value.length > 0
    && !/[\u0000-\u001f\u007f-\u009f\uD800-\uDFFF]/u.test(value)
    && UTF8.encode(value).length <= maxBytes;
}

function validGrant(value) {
  return typeof value === "string" && IDEMPOTENCY_KEY.test(value);
}

// Byte-compatible with the Rust client's signed_assertion. Keep header and claim
// property order stable: the Rust interop test verifies the exact signing bytes.
function signAssertion() {
  const now = Math.floor(Date.now() / 1000);
  const header = { alg: "EdDSA", kid: credential.keyId, typ: "JWT" };
  const claims = {
    iss: credential.clientId,
    sub: credential.clientId,
    aud: credential.audience,
    iat: now,
    exp: now + 120,
    jti: randomHex(16),
  };
  return signCompactJws(header, claims, credential.seed);
}

function stableJson(value) {
  return JSON.stringify(value);
}

function immutablePayload(value) {
  const copy = JSON.parse(stableJson(value));
  const freeze = (node) => {
    if (node && typeof node === "object") {
      for (const child of Object.values(node)) freeze(child);
      Object.freeze(node);
    }
    return node;
  };
  return freeze(copy);
}

async function payloadDigest(value) {
  const encoded = new TextEncoder().encode(stableJson(value));
  if (!window.crypto?.subtle?.digest) return "unavailable";
  const digest = await window.crypto.subtle.digest("SHA-256", encoded);
  return base64urlEncode(new Uint8Array(digest));
}

function sessionStorageAvailable() {
  try {
    return typeof window.sessionStorage !== "undefined";
  } catch {
    return false;
  }
}

function pendingStorageKey(action) {
  return `ratahq.consumer.pending.${action}`;
}

function savePendingMeta(action, pending) {
  if (!sessionStorageAvailable() || !pending) return;
  try {
    window.sessionStorage.setItem(
      pendingStorageKey(action),
      JSON.stringify({
        client_id: pending.clientId,
        action,
        idempotency_key: pending.key,
        payload_digest: pending.payloadDigest || "pending",
      }),
    );
  } catch {
    // Storage is a convenience for reconciliation after a reload, never a blocker.
  }
}

function clearPendingMeta(action) {
  if (!sessionStorageAvailable()) return;
  try {
    window.sessionStorage.removeItem(pendingStorageKey(action));
  } catch {
    // Ignore storage policy errors.
  }
}

function pendingMetadata() {
  const values = [];
  if (!sessionStorageAvailable()) return values;
  for (const action of ["claim", "lifecycle"]) {
    try {
      const raw = window.sessionStorage.getItem(pendingStorageKey(action));
      if (raw) values.push(JSON.parse(raw));
    } catch {
      // An invalid old record is not actionable and is deliberately ignored.
    }
  }
  return values;
}

function trackRequest(controller) {
  if (controller) state.activeRequests.add(controller);
  return controller;
}

function untrackRequest(controller) {
  if (controller) state.activeRequests.delete(controller);
}

function newAbortController() {
  return typeof AbortController === "function" ? trackRequest(new AbortController()) : null;
}

function abortAll() {
  for (const controller of state.activeRequests) {
    try {
      controller.abort();
    } catch {
      // Ignore an already-completed controller.
    }
  }
  state.activeRequests.clear();
}

function currentGeneration(generation) {
  return generation === credential.generation && !credential.locked;
}

function sameGeneration(generation) {
  return generation === credential.generation;
}

async function api(path, body, options = {}) {
  let response;
  const controller = options.controller || null;
  try {
    const request = {
      method: "POST",
      headers: { accept: "application/json", "content-type": "application/json" },
      body: JSON.stringify(body),
      cache: "no-store",
      credentials: "same-origin",
      redirect: "error",
    };
    if (controller) request.signal = controller.signal;
    response = await fetch(path, request);
  } catch (error) {
    const aborted = error && error.name === "AbortError";
    return { ok: false, network: !aborted, aborted, timeout: false, status: 0, data: null, headers: null };
  } finally {
    untrackRequest(controller);
  }
  let data = null;
  try {
    const text = await response.text();
    if (text.length > MAX_RESPONSE_BYTES) {
      return { ok: false, network: false, malformed: true, status: response.status, data: null, headers: response.headers };
    }
    data = text === "" ? null : JSON.parse(text);
  } catch {
    return { ok: false, network: false, malformed: true, status: response.status, data: null, headers: response.headers };
  }
  return {
    ok: response.ok,
    network: false,
    malformed: false,
    status: response.status,
    data,
    headers: response.headers || null,
    retryAfter: response.headers?.get?.("retry-after") || null,
  };
}

function problemData(result) {
  return result && result.data && typeof result.data === "object" ? result.data : null;
}

function problemCode(result) {
  const data = problemData(result);
  return data && typeof data.code === "string" ? data.code : "";
}

function problemRows(result) {
  if (!result || result.network) return [["Reason", "No response arrived from the shell."]];
  if (result.aborted) return [["Reason", "The request was cancelled by Lock."]];
  if (result.malformed) return [["Reason", "The shell returned an unreadable response."], ["HTTP status", result.status]];
  const data = problemData(result);
  if (data === null) return [["HTTP status", String(result.status || "unknown")]];
  return [
    ["Code", typeof data.code === "string" ? data.code : "unknown"],
    ["Detail", typeof data.detail === "string" ? data.detail : ""],
    ["Request", typeof data.request_id === "string" ? data.request_id : ""],
    ["Retry after", result.retryAfter ? `${result.retryAfter} seconds` : ""],
  ];
}

function authFailure(result) {
  return [
    "invalid-client",
    "unknown-client",
    "invalid-client-key",
    "invalid-assertion",
    "invalid-client-assertion",
    "unauthorized-client",
  ].includes(problemCode(result));
}

function parseJsonTextarea(node, label) {
  if (!has(node) || node.value.trim() === "") return { value: null, error: `${label} is required.` };
  if (node.value.length > MAX_JSON_BYTES) return { value: null, error: `${label} is too large.` };
  try {
    const value = JSON.parse(node.value);
    if (value === null || typeof value !== "object" || Array.isArray(value)) throw new Error("shape");
    return { value, error: null };
  } catch {
    return { value: null, error: `${label} must be a JSON object.` };
  }
}

function parseEpoch(node) {
  const raw = has(node) ? String(node.value ?? "").trim() : "";
  if (raw === "") return null;
  const epoch = Number(raw);
  return Number.isSafeInteger(epoch) && epoch >= 1 ? epoch : null;
}

function firstInvalid(nodes) {
  for (const node of nodes) {
    if (has(node)) {
      setInvalid(node, true);
      focusNode(node);
      return node;
    }
  }
  return null;
}

function clearInvalid(nodes) {
  for (const node of nodes) setInvalid(node, false);
}

function setActionButtons(disabled) {
  for (const name of ACTION_SUBMITS) setDisabled(el[name], disabled);
  setDisabled(el.lock, disabled);
  setDisabled(el.historyNext, disabled || !state.history.cursor);
  setDisabled(el.passportPrevious, disabled || state.passport.previous.length === 0);
  setDisabled(el.passportNext, disabled || !state.passport.next);
}

function setLocked(locked, note, clearFile = true) {
  credential.generation += 1;
  credential.locked = Boolean(locked);
  abortAll();
  state.mutations = Object.create(null);
  state.uncertain = Object.create(null);
  if (locked) clearSensitiveViews();
  credential.clientId = null;
  credential.keyId = null;
  if (credential.seed instanceof Uint8Array) credential.seed.fill(0);
  credential.seed = null;
  credential.audience = null;
  if (has(el.clientId)) el.clientId.value = "";
  if (has(el.keyId)) el.keyId.value = "";
  if (clearFile && has(el.file)) el.file.value = "";
  setText(el.unlockError, "");
  setPill(el.sessionState, "Locked", null);
  setActionButtons(true);
  setDisabled(el.unlock, false);
  if (note) renderResult(el.unlockResult, "refused", note, []);
  journeyDone.delete(CREDENTIAL_STEP);
  if (state.journey.step !== "chooser" && stepIsLocked(state.journey.step)) {
    state.journey.step = CREDENTIAL_STEP;
    showPane(false);
  } else {
    updateRail();
  }
}

// The grant ID is declared by the caller on each claim, not issued by the
// service. Suggesting the client-derived convention gives the first
// claim-to-passport loop a coherent default; the field stays editable.
function suggestGrant(clientId) {
  const suffix = (typeof clientId === "string" ? clientId.replace(/^client-/, "") : "")
    .replace(/[^A-Za-z0-9_-]/g, "_").slice(0, 116).padEnd(10, "_");
  const suggestion = `owner-grant-${suffix}`;
  for (const node of [el.claimGrant, el.projectionGrant]) {
    if (!has(node)) continue;
    if (node.value.trim() === "" || node.value === node.dataset.suggestedGrant) {
      node.value = suggestion;
      node.dataset.suggestedGrant = suggestion;
      setInvalid(node, false);
    }
  }
}

function setUnlocked(clientId, keyId) {
  credential.locked = false;
  if (has(el.clientId)) el.clientId.value = clientId;
  if (has(el.keyId)) el.keyId.value = keyId;
  setPill(el.sessionState, "Unlocked", "ok");
  setActionButtons(false);
  setDisabled(el.lock, false);
  suggestGrant(clientId);
  markDone(CREDENTIAL_STEP);
  showStoredUnresolved(clientId);
}

function clearSensitiveViews() {
  state.responses = Object.create(null);
  state.lastClaim = null;
  state.history = { cursor: null, upperRevision: null, loaded: false };
  state.passport = { cursor: null, next: null, previous: [], loaded: false };
  for (const node of [el.claimResult, el.eventResult, el.disputeResult, el.projectionResult, el.historyResult, el.passportResults, el.historyList]) {
    if (has(node)) node.innerHTML = "";
  }
  setHidden(el.claimHandoff, true);
  setText(el.passportPageStatus, "No projection loaded.");
  setText(el.historyPageStatus, "History has not been loaded.");
  for (const node of [el.claimCopy, el.claimDownload, el.eventCopy, el.eventDownload, el.projectionCopy, el.projectionDownload, el.historyCopy, el.historyDownload]) setDisabled(node, true);
  setPill(el.claimState, "Ready", null);
  setPill(el.eventState, "Ready", null);
  setPill(el.projectionState, "Ready", null);
  setPill(el.historyState, "Ready", null);
}

async function fetchAudience(controller) {
  try {
    const request = { headers: { accept: "application/json" }, cache: "no-store", credentials: "same-origin", redirect: "error" };
    if (controller) request.signal = controller.signal;
    const response = await fetch("/consumer/config", request);
    const data = await response.json();
    if (response.ok && data && typeof data.token_audience === "string") return data.token_audience;
  } catch {
    // A null audience gives the caller one clear configuration error.
  }
  return null;
}

async function unlock(event) {
  event?.preventDefault?.();
  const file = el.file?.files && el.file.files[0];
  if (!file) {
    renderResult(el.unlockResult, "refused", "Choose a credential file first.", []);
    focusNode(el.file);
    return;
  }
  if (file.size > 64 * 1024) {
    renderResult(el.unlockResult, "refused", "Credential file is too large.", [["Limit", "64 KiB"]]);
    return;
  }

  // Invalidate the previous session before reading the candidate, so an old
  // verification response cannot unlock a newly locked page.
  setLocked(true, null, false);
  // Keep cancellation available for the whole unlock flow. Verification can
  // involve a slow network response, and the user must be able to invalidate
  // that response before it can establish a session.
  setDisabled(el.lock, false);
  renderResult(el.unlockResult, "degraded", "Reading and verifying the credential.", []);
  const generation = credential.generation;
  const controller = newAbortController();
  let fileText;
  let parsed;
  try {
    fileText = await file.text();
  } catch {
    untrackRequest(controller);
    if (!sameGeneration(generation)) return;
    renderResult(el.unlockResult, "refused", "Credential file is not JSON.", []);
    return;
  }
  if (!sameGeneration(generation)) return;
  try {
    parsed = JSON.parse(fileText);
  } catch {
    untrackRequest(controller);
    if (!sameGeneration(generation)) return;
    renderResult(el.unlockResult, "refused", "Credential file is not JSON.", []);
    return;
  }
  if (!sameGeneration(generation)) return;
  const candidate = parsed !== null && typeof parsed === "object" ? parsed : null;
  const clientId = candidate !== null ? candidate.client_id : null;
  const keyId = candidate !== null ? candidate.key_id : null;
  const seedB64 = candidate !== null ? candidate.seed : null;
  if (!validIdentifier(clientId) || !validIdentifier(keyId) || typeof seedB64 !== "string") {
    untrackRequest(controller);
    renderResult(el.unlockResult, "refused", "Credential file is not the declared shape.", [["Rule", "client_id and key_id identifiers plus a base64url seed"]]);
    return;
  }
  let seed;
  try {
    seed = base64urlDecode(seedB64);
  } catch {
    untrackRequest(controller);
    renderResult(el.unlockResult, "refused", "Credential seed is not valid base64url.", []);
    return;
  }
  if (seed.length !== 32) {
    untrackRequest(controller);
    renderResult(el.unlockResult, "refused", "Credential seed is not 32 bytes.", []);
    return;
  }
  const audience = await fetchAudience(controller);
  if (!sameGeneration(generation)) return;
  if (audience === null) {
    untrackRequest(controller);
    renderResult(el.unlockResult, "degraded", "Console configuration is unreachable.", [["Detail", "GET /consumer/config did not answer"]]);
    return;
  }
  credential.clientId = clientId;
  credential.keyId = keyId;
  credential.seed = seed;
  credential.audience = audience;
  let assertion;
  try {
    assertion = await signAssertion();
  } catch (error) {
    untrackRequest(controller);
    if (!sameGeneration(generation)) return;
    setLocked(true, null, false);
    renderResult(el.unlockResult, "refused", "Signing failed.", [["Detail", error instanceof Error ? error.message : String(error)]]);
    return;
  }
  if (!sameGeneration(generation)) return;
  const result = await api("/consumer/verify", { client_id: clientId, client_assertion: assertion }, { controller });
  if (!sameGeneration(generation)) return;
  if (!result.ok || !verifyResponseValid(result.data)) {
    setLocked(true, null, false);
    if (result.network || result.malformed) renderResult(el.unlockResult, "degraded", result.malformed ? "The shell returned an unreadable response." : "The shell is unreachable.", [["Next", "Check the connection and try Unlock again."]]);
    else if (result.ok) renderResult(el.unlockResult, "degraded", "The shell returned an unreadable verification response.", [["Next", "Check the connection and try Unlock again."]]);
    else renderResult(el.unlockResult, "refused", "This credential is not verified.", problemRows(result));
    return;
  }
  setUnlocked(clientId, keyId);
  const expires = result.data && typeof result.data.expires_at === "number" ? result.data.expires_at : null;
  const prior = pendingMetadata().filter((item) => item && item.client_id === clientId);
  renderComplete(el.unlockResult, "ok", "Unlocked and verified.", [
    ["Client", clientId],
    ["Proof expires", expires === null ? "unknown" : new Date(expires * 1000).toISOString()],
    ["Scope", Array.isArray(result.data?.scope) ? result.data.scope.join(", ") : "trust-submit"],
    ["Note", "each action below signs its own fresh proof"],
    ["Recovery", prior.length ? "An earlier write may need History reconciliation." : "ready"],
  ], result.data);
  renderResult(el.overviewStatus, prior.length ? "degraded" : "ok", prior.length ? "Reconcile the earlier action before retrying." : "Ready for a signed action.", prior.length ? [["Next", "Open History and inspect the committed record."]] : []);
}

function lock() {
  setLocked(true, "Locked. The credential was cleared from this session.");
}
function requireUnlocked(node = el.unlockResult) {
  if (credential.locked || credential.seed === null || credential.clientId === null || credential.audience === null) {
    renderResult(node, "refused", "Unlock with an approved credential first.", []);
    goToStep(state.journey.intent, CREDENTIAL_STEP);
    focusNode(el.file);
    return false;
  }
  return true;
}

async function signedBody(extra) {
  return { client_id: credential.clientId, client_assertion: await signAssertion(), ...extra };
}

async function signedReadBody(generation, extra, controller = null) {
  try {
    const body = await signedBody(extra);
    if (!currentGeneration(generation)) {
      untrackRequest(controller);
      return { stale: true, body: null, error: null };
    }
    return { stale: false, body, error: null };
  } catch (error) {
    untrackRequest(controller);
    if (!currentGeneration(generation)) return { stale: true, body: null, error: null };
    return { stale: false, body: null, error };
  }
}

function templateClaim(name) {
  const suffix = newIdempotencyKey().slice(0, 10);
  const statement = new Date(Date.now() - 60000).toISOString();
  const dayStart = dateToUnixSeconds(statement.slice(0, 10));
  const period = { from: new Date(dayStart * 1000).toISOString(), to: new Date((dayStart + 86399) * 1000).toISOString() };
  // A workload client id is not a membership handle. Reuse an explicitly entered
  // handle, or leave it empty for the operator to supply from trusted provisioning.
  const defaultSubject = el.guidedSubject?.value?.trim() || el.subject?.value?.trim() || "";
  const defaultActor = el.guidedActor?.value?.trim() || defaultSubject;
  const defaultContext = el.guidedContext?.value?.trim() || "";
  const common = {
    intended_use: "living_record",
    subject: defaultSubject,
    recorded_at: statement,
    receipt: `receipt-consumer-${suffix}`,
    context_ref: defaultContext,
    contest_path: `consumer://subjects/${defaultSubject}/cases/${suffix}`,
    sensitivity: "member-visible",
    period,
  };
  const examples = {
    community: { ...common, signal_type: "community:appreciation/v1", category: "reaction", authority: "human", actor: defaultActor, claim: "The context note helped me make a safer decision.", value: { sentiment: "positive", response: "appreciation" }, vantage: "direct", known_gaps: "The response describes one member experience.", evidence: ["consumer://community/decision-notes/42"], entitlement: "member who used the cited note", claimed_at: statement },
    collaboration: { ...common, signal_type: "collaboration:task-completed/v1", category: "observation", authority: "app", actor: defaultActor, claim: "The accessibility review checklist was completed.", value: { checklist_revision: "1", completed_items: 1 }, vantage: "witnessed", known_gaps: "Offline review is not observed.", evidence: ["consumer://collaboration/release-1/checklist"], entitlement: "workspace activity recorded by the collaboration platform", observed_at: statement },
    marketplace: { ...common, signal_type: "marketplace:delivery-review/v1", category: "reaction", authority: "human", actor: defaultActor, claim: "The delivery arrived and matched the listing.", value: { sentiment: "positive", delivery_received: true }, vantage: "direct", known_gaps: "The reviewer did not observe packing or transit.", evidence: ["consumer://marketplace/orders/1/review"], entitlement: "recipient of the cited delivery", claimed_at: statement },
    learning: { ...common, signal_type: "learning:self-declared-skill/v1", category: "self_declaration", authority: "human", actor: defaultSubject, claim: "I can facilitate a structured incident retrospective.", value: { skill: "incident retrospective facilitation", confidence: "practised-with-support" }, vantage: "direct", known_gaps: "No independent assessor verified this declaration.", evidence: ["consumer://learning/reflections/retrospective-1"], entitlement: "subject describing their own learning", claimed_at: statement },
    credential: { ...common, signal_type: "learning:course-credential/v1", category: "credential", authority: "app", actor: defaultActor, claim: "The issuer recorded course completion.", value: { course_revision: "1", assessment: "completed" }, vantage: "witnessed", known_gaps: "RataHQ has not independently verified the issuer.", evidence: ["consumer://learning/credentials/course-1"], entitlement: "platform that issued the cited course credential", observed_at: statement },
    inference: { ...common, signal_type: "inference:follow-through-pattern/v1", category: "interpretation", authority: "app", actor: defaultActor, claim: "Cited records match the disclosed follow-through rule.", value: { matched_records: 3, rule_revision: "follow-through/v1" }, basis: "Three cited task observations.", criteria: "Count closed records not later revoked.", vantage: "inferred", known_gaps: "The sample excludes off-platform work.", evidence: ["consumer://collaboration/releases/1", "consumer://collaboration/releases/2", "consumer://collaboration/releases/3"], entitlement: "application of a disclosed method to records in this workspace", claimed_at: statement },
  };
  return examples[name] || examples.community;
}

function claimEditorDirty() {
  return has(el.claim) && el.claim.value.trim() !== "";
}

function populateGuidedFields(value) {
  const claim = value && typeof value === "object" && !Array.isArray(value) ? value : {};
  if (has(el.guidedSubject)) el.guidedSubject.value = typeof claim.subject === "string" ? claim.subject : "";
  if (has(el.guidedActor)) el.guidedActor.value = typeof claim.actor === "string" ? claim.actor : "";
  if (has(el.guidedCategory)) el.guidedCategory.value = typeof claim.category === "string" ? claim.category : "";
  if (has(el.guidedVantage)) el.guidedVantage.value = typeof claim.vantage === "string" ? claim.vantage : "";
  if (has(el.guidedClaim)) el.guidedClaim.value = typeof claim.claim === "string" ? claim.claim : "";
  if (has(el.guidedContext)) el.guidedContext.value = typeof claim.context_ref === "string" ? claim.context_ref : "";
}

function applyGuidedFields() {
  const parsed = parseJsonTextarea(el.claim, "Claim JSON");
  if (parsed.error !== null) {
    renderResult(el.claimResult, "refused", "Load a valid JSON object before applying guided fields.", [["Claim", parsed.error]]);
    focusNode(el.claim);
    return;
  }
  const value = { ...parsed.value };
  const fields = [
    ["subject", el.guidedSubject],
    ["actor", el.guidedActor],
    ["category", el.guidedCategory],
    ["vantage", el.guidedVantage],
    ["claim", el.guidedClaim],
    ["context_ref", el.guidedContext],
  ];
  for (const [key, node] of fields) {
    const text = node?.value?.trim?.() || "";
    if (text !== "") value[key] = text;
  }
  if (value.category === "self_declaration") {
    value.actor = value.subject;
    if (has(el.guidedActor)) el.guidedActor.value = value.subject;
  }
  // contest_path embeds the subject; rebuild it whenever it is stale or was generated
  // with an empty subject, keeping the /cases/ suffix or deriving it from receipt.
  if (typeof value.contest_path === "string" && typeof value.subject === "string" && value.subject.trim() !== "") {
    const match = /^(consumer:\/\/subjects\/)[^/]*(\/cases\/.+)$/.exec(value.contest_path);
    if (match) {
      value.contest_path = match[1] + value.subject.trim() + match[2];
    } else if (value.contest_path.trim() === "" && typeof value.receipt === "string") {
      const suffix = /^receipt-consumer-([0-9a-f]+)$/.exec(value.receipt);
      if (suffix) value.contest_path = `consumer://subjects/${value.subject.trim()}/cases/${suffix[1]}`;
    }
  }
  el.claim.value = formatJson(value);
  setText(el.claimTemplateNote, "Guided fields applied. Extra JSON properties were preserved.");
  markDone("record.compose");
}

function chooseTemplate() {
  const name = el.claimTemplate?.value;
  if (!name) return;
  if (claimEditorDirty() && typeof window.confirm === "function" && !window.confirm("Replace the current claim draft with this template?")) {
    if (el.claimTemplate) el.claimTemplate.value = "";
    return;
  }
  el.claim.value = formatJson(templateClaim(name));
  populateGuidedFields(JSON.parse(el.claim.value));
  setInvalid(el.claim, false);
  setText(el.claimTemplateNote, "Template loaded. Supply the provisioned membership handle and context, then review the claim before submitting.");
  markDone("record.compose");
}

function setResponseTools(copyNode, downloadNode, kind, value) {
  state.responses[kind] = value;
  setDisabled(copyNode, false);
  setDisabled(downloadNode, false);
}

function copyValue(value) {
  return copyText(formatJson(value));
}

function downloadValue(value, filename) {
  return downloadText(filename, formatJson(value), "application/json");
}

function actionRows(data, result = null) {
  const value = data && typeof data === "object" ? data : {};
  const nested = value.result && typeof value.result === "object" ? value.result : value;
  const rows = [
    ["Operation", nested.operation_id || value.operation_id],
    ["Claim", nested.claim_id || value.claim_id],
    ["State", nested.state || value.state || nested.status || value.status],
    ["Participation epoch", nested.participation_epoch || value.participation_epoch || nested.epoch || value.epoch],
    ["Event", nested.event_id || value.event_id],
  ];
  if (result?.headers?.get) rows.push(["Idempotency key", result.headers.get("idempotency-key") || ""]);
  return rows;
}

function mutationResponseValid(data) {
  if (data === null || typeof data !== "object" || Array.isArray(data)) return false;
  if (Object.prototype.hasOwnProperty.call(data, "result") && (data.result === null || typeof data.result !== "object" || Array.isArray(data.result))) return false;
  const value = data.result && typeof data.result === "object" && !Array.isArray(data.result) ? data.result : data;
  return typeof value.operation_id === "string" && value.operation_id.length > 0;
}

function verifyResponseValid(data) {
  return data !== null
    && typeof data === "object"
    && !Array.isArray(data)
    && typeof data.expires_at === "number"
    && Number.isFinite(data.expires_at)
    && Array.isArray(data.scope);
}

function projectionResponseValid(data) {
  return data !== null
    && typeof data === "object"
    && !Array.isArray(data)
    && Array.isArray(data.signals)
    && (data.next_cursor === null || typeof data.next_cursor === "string");
}

function historyResponseValid(data) {
  return data !== null
    && typeof data === "object"
    && !Array.isArray(data)
    && Array.isArray(data.events)
    && (data.next_cursor === null || typeof data.next_cursor === "string");
}

function appendRetry(node, action, submitNode, stateNode) {
  const pending = state.uncertain[action];
  if (!has(node) || !pending) return;
  const wrap = document.createElement("p");
  wrap.className = "result-action";
  const button = document.createElement("button");
  button.type = "button";
  button.className = "secondary-action small-action";
  button.textContent = "Retry the same action";
  button.addEventListener("click", () => retryMutation(action));
  wrap.appendChild(button);
  const abandon = document.createElement("button");
  abandon.type = "button";
  abandon.className = "ghost-action small-action";
  abandon.textContent = "Abandon unresolved outcome";
  abandon.addEventListener("click", () => {
    delete state.uncertain[action];
    clearPendingMeta(action);
    setDisabled(submitNode, false);
    setPill(stateNode, "Ready", null);
    renderResult(node, "degraded", "Outcome was left unresolved locally.", [["Next", "Use History to confirm whether the server committed it before sending a new action."]]);
  });
  wrap.appendChild(abandon);
  node.appendChild(wrap);
}

function appendAbandon(node, action, submitNode, stateNode) {
  if (!has(node)) return;
  const wrap = document.createElement("p");
  wrap.className = "result-action";
  const abandon = document.createElement("button");
  abandon.type = "button";
  abandon.className = "ghost-action small-action";
  abandon.textContent = "Abandon unresolved outcome";
  abandon.addEventListener("click", () => {
    clearPendingMeta(action);
    setDisabled(submitNode, false);
    setPill(stateNode, "Ready", null);
    renderResult(node, "degraded", "Outcome was left unresolved locally.", [["Next", "Use History to confirm whether the server committed it before sending a new action."]]);
  });
  wrap.appendChild(abandon);
  node.appendChild(wrap);
}

function showStoredUnresolved(clientId) {
  for (const item of pendingMetadata().filter((value) => value && value.client_id === clientId)) {
    const action = item.action === "claim" || item.action === "lifecycle" ? item.action : null;
    if (!action) continue;
    const node = action === "claim" ? el.claimResult : el.eventResult;
    const stateNode = action === "claim" ? el.claimState : el.eventState;
    const submitNode = action === "claim" ? el.claimSubmit : el.eventSubmit;
    setDisabled(submitNode, true);
    setPill(stateNode, "Unknown", "degraded");
    renderResult(node, "degraded", "An earlier write needs reconciliation.", [["Idempotency key", item.idempotency_key], ["Next", "Load History before sending or retrying an action."]]);
    appendAbandon(node, action, submitNode, stateNode);
  }
}

function unknownMutation(node, stateNode, action, pending, submitNode) {
  state.uncertain[action] = pending;
  savePendingMeta(action, pending);
  setDisabled(submitNode, true);
  setPill(stateNode, "Unknown", "degraded");
  renderResult(node, "degraded", "Outcome unknown; reconcile before retrying.", [
    ["Idempotency key", pending.key],
    ["Next", "Open History to find the committed action. Retry keeps the same key."],
  ]);
  appendRetry(node, action, submitNode, stateNode);
  renderResult(el.overviewStatus, "degraded", "A write response was lost.", [["Next", "Load History before sending another action."]]);
}

async function runMutation(action, path, payload, node, stateNode, submitNode, keyOverride = null) {
  if (!requireUnlocked(node)) return;
  if (state.mutations[action]) {
    renderResult(node, "degraded", "This action is already being sent.", [["Next", "Wait for the current response."]]);
    return;
  }
  if (state.uncertain[action] && !keyOverride) {
    unknownMutation(node, stateNode, action, state.uncertain[action], submitNode);
    return;
  }
  const stored = pendingMetadata().find((item) => item && item.client_id === credential.clientId && item.action === action);
  if (stored && !keyOverride) {
    setDisabled(submitNode, true);
    setPill(stateNode, "Unknown", "degraded");
    renderResult(node, "degraded", "An earlier write needs reconciliation.", [["Idempotency key", stored.idempotency_key], ["Next", "Load History before sending or explicitly abandon this outcome."]]);
    appendAbandon(node, action, submitNode, stateNode);
    return;
  }
  const generation = credential.generation;
  const key = keyOverride || newIdempotencyKey();
  const frozenPayload = immutablePayload(payload);
  const pending = { action, path, payload: frozenPayload, key, clientId: credential.clientId, generation, payloadDigest: "pending" };
  const copyNode = action === "claim" ? el.claimCopy : el.eventCopy;
  const downloadNode = action === "claim" ? el.claimDownload : el.eventDownload;
  state.responses[action] = null;
  setDisabled(copyNode, true);
  setDisabled(downloadNode, true);
  // This guard is set before digesting or signing, so a double click cannot issue
  // two proofs or two writes even on a slow device.
  state.mutations[action] = pending;
  delete state.uncertain[action];
  setDisabled(submitNode, true);
  setPill(stateNode, "Preparing", "degraded");
  renderResult(node, "degraded", "Preparing a fresh signed request.", []);
  savePendingMeta(action, pending);
  try {
    pending.payloadDigest = await payloadDigest(frozenPayload);
    savePendingMeta(action, pending);
    if (!currentGeneration(generation)) return;
    const body = await signedBody({ ...frozenPayload, idempotency_key: key });
    if (!currentGeneration(generation)) return;
    const controller = newAbortController();
    const result = await api(path, body, { controller });
    if (!currentGeneration(generation)) return;
    delete state.mutations[action];
    if (result.aborted) return;
    const uncertain = result.network || result.malformed || result.status === 408 || result.status === 425 || result.status >= 500;
    const protocolInvalid = result.ok && !mutationResponseValid(result.data);
    if (uncertain || protocolInvalid) {
      unknownMutation(node, stateNode, action, pending, submitNode);
      return;
    }
    clearPendingMeta(action);
    if (!result.ok) {
      setDisabled(submitNode, false);
      if (authFailure(result)) {
        setLocked(true, "This credential is no longer valid. Unlock with the current downloaded file.");
        renderResult(node, "refused", "Credential verification failed.", problemRows(result));
      } else if (result.status === 429) {
        renderResult(node, "degraded", "The service is rate limiting this action.", [["Retry after", result.retryAfter ? `${result.retryAfter} seconds` : "Wait and try again."], ...problemRows(result)]);
        setPill(stateNode, "Rate limited", "degraded");
      } else {
        renderResult(node, "refused", "The action was refused.", problemRows(result));
        setPill(stateNode, "Refused", "refused");
      }
      return;
    }
    state.responses[action] = result.data;
    setPill(stateNode, "Committed", "ok");
    renderComplete(node, "ok", action === "claim" ? "Claim committed." : "Lifecycle event committed.", actionRows(result.data, result), result.data);
    setResponseTools(action === "claim" ? el.claimCopy : el.eventCopy, action === "claim" ? el.claimDownload : el.eventDownload, action, result.data);
    if (action === "claim") handleClaimHandoff(result.data, pending.payload);
    setDisabled(submitNode, false);
    const intent = action === "claim" ? "record" : "change";
    markDone(`${intent}.send`);
    markDone(`${intent}.result`);
    goToStep(intent, `${intent}.result`);
  } catch (error) {
    delete state.mutations[action];
    if (!currentGeneration(generation)) return;
    setDisabled(submitNode, false);
    renderResult(node, "degraded", "The action could not be completed.", [["Reason", error instanceof Error ? error.message : String(error)], ["Next", "Load History before retrying."]]);
    unknownMutation(node, stateNode, action, pending, submitNode);
  }
}

async function retryMutation(action) {
  const previous = state.uncertain[action];
  if (!previous) return;
  const config = action === "claim"
    ? { path: "/consumer/typed-claims", node: el.claimResult, stateNode: el.claimState, submitNode: el.claimSubmit }
    : { path: "/consumer/lifecycle-events", node: el.eventResult, stateNode: el.eventState, submitNode: el.eventSubmit };
  await runMutation(action, config.path, previous.payload, config.node, config.stateNode, config.submitNode, previous.key);
}

function extractClaimId(data) {
  const value = data && typeof data === "object" ? data : {};
  const nested = value.result && typeof value.result === "object" ? value.result : value;
  return nested.claim_id || value.claim_id || null;
}

// The claim envelope's consent bindings are caller-declared at submit time
// (grant, subject, context_ref as recipient, intended_use as purpose, period).
// Keep them with the result so the passport read can name the same bindings.
function handleClaimHandoff(data, payload) {
  const claimId = extractClaimId(data);
  const claim = payload && typeof payload.claim === "object" && payload.claim !== null ? payload.claim : {};
  const period = claim.period && typeof claim.period === "object" ? claim.period : {};
  state.lastClaim = claimId ? {
    id: String(claimId),
    response: data,
    subject: typeof claim.subject === "string" ? claim.subject : null,
    grant: typeof payload?.owner_presentation_grant_id === "string" ? payload.owner_presentation_grant_id : null,
    purpose: typeof claim.intended_use === "string" ? claim.intended_use : null,
    recipient: typeof claim.context_ref === "string" ? claim.context_ref : null,
    periodStart: typeof period.from === "string" ? period.from.slice(0, 10) : null,
    periodEnd: typeof period.to === "string" ? period.to.slice(0, 10) : null,
    // Claims may omit period; the projection still requires recorded_at inside the
    // query window, so keep its day as the fallback period to widen toward.
    recordedAt: typeof claim.recorded_at === "string" ? claim.recorded_at.slice(0, 10) : null,
  } : null;
  setHidden(el.claimHandoff, !claimId);
}

function fillIfBlank(node, value) {
  if (!has(node) || String(node.value ?? "").trim() !== "") return false;
  node.value = value;
  setInvalid(node, false);
  return true;
}

function useClaimInLifecycle() {
  const claimId = state.lastClaim?.id;
  if (!claimId) return;
  if (!fillIfBlank(el.eventClaimId, claimId)) {
    goToStep("change", "change.result");
    renderResult(el.eventResult, "degraded", "Lifecycle draft kept intact.", [["Next", "Clear Target claim ID if you want to use the returned claim."]]);
    return;
  }
  if (state.lastClaim.subject) fillIfBlank(el.eventActor, state.lastClaim.subject);
  goToStep("change", "change.compose");
  focusNode(el.eventKind);
}

function useClaimInDispute() {
  const claimId = state.lastClaim?.id;
  if (!claimId) return;
  if (!fillIfBlank(el.disputeClaimId, claimId)) {
    goToStep("change", "change.dispute");
    renderResult(el.disputeResult, "degraded", "Dispute draft kept intact.", [["Next", "Clear Claim ID if you want to use the returned claim."]]);
    return;
  }
  goToStep("change", "change.dispute");
  focusNode(el.disputeClaimId);
}

function useClaimInPassport() {
  const last = state.lastClaim;
  if (!last?.id) return;
  const fields = [
    [el.subject, last.subject],
    [el.projectionGrant, last.grant],
    [el.purpose, last.purpose],
    [el.recipient, last.recipient],
  ];
  if (fields.some(([node, value]) => !has(node) || typeof value !== "string" || value === "")) {
    goToStep("inspect", "inspect.read");
    renderResult(el.projectionResult, "refused", "This claim does not contain complete passport bindings.", []);
    return;
  }
  for (const [node, value] of fields) {
    node.value = value;
    setInvalid(node, false);
  }
  // Date fields carry defaults; widen them to cover the claim's period but
  // never narrow a range the caller set. YYYY-MM-DD compares as text, and a
  // malformed claim timestamp is skipped rather than blanking a field.
  const validDay = (value) => /^\d{4}-\d{2}-\d{2}$/.test(value);
  const coverStart = last.periodStart || last.recordedAt;
  const coverEnd = last.periodEnd || last.recordedAt;
  if (validDay(coverStart ?? "") && has(el.periodStart) && (el.periodStart.value.trim() === "" || el.periodStart.value > coverStart)) {
    el.periodStart.value = coverStart;
    setInvalid(el.periodStart, false);
  }
  if (validDay(coverEnd ?? "") && has(el.periodEnd) && (el.periodEnd.value.trim() === "" || el.periodEnd.value < coverEnd)) {
    el.periodEnd.value = coverEnd;
    setInvalid(el.periodEnd, false);
  }
  // New bindings select a different projection; a stale page cursor or the
  // previous result list do not belong to it.
  state.passport = { cursor: null, next: null, previous: [], loaded: false };
  if (has(el.passportCursor)) el.passportCursor.value = "";
  if (has(el.passportResults)) el.passportResults.innerHTML = "";
  setDisabled(el.passportNext, true);
  setDisabled(el.passportPrevious, true);
  setText(el.passportPageStatus, "Bindings set from the committed claim. Read the projection.");
  goToStep("inspect", "inspect.load");
  focusNode(el.projectionSubmit);
}

async function submitClaim(event) {
  event?.preventDefault?.();
  if (!requireUnlocked(el.claimResult)) return;
  const claim = parseJsonTextarea(el.claim, "Claim JSON");
  const epoch = parseEpoch(el.claimEpoch);
  const grant = el.claimGrant.value.trim();
  if (claim.error === null) markDone("record.compose");
  const invalid = [];
  if (claim.error !== null) invalid.push(el.claim);
  if (epoch === null) invalid.push(el.claimEpoch);
  if (!validGrant(grant)) invalid.push(el.claimGrant);
  if (invalid.length > 0) {
    firstInvalid(invalid);
    renderResult(el.claimResult, "refused", "The claim form needs attention.", [
      ["Claim", claim.error === null ? "valid JSON object" : claim.error],
      ["Epoch", epoch === null ? "must be a safe integer of at least 1" : String(epoch)],
      ["Grant", validGrant(grant) ? grant : "must contain 22–128 ASCII letters, digits, hyphens or underscores"],
    ]);
    setPill(el.claimState, "Needs input", "refused");
    return;
  }
  // Fields present but empty are what the service refuses ("must be non-empty,
  // bounded UTF-8"); absent keys are legal — the signing harness proves it.
  const empties = ["subject", "actor", "context_ref", "claim"].filter(
    (field) => typeof claim.value[field] === "string" && claim.value[field].trim() === "",
  );
  if (empties.length > 0) {
    renderResult(el.claimResult, "refused", "The claim form needs attention.", [
      ["Empty", empties.join(", ")],
      ["Action", "Fill the guided fields (or the JSON), apply, then send."],
    ]);
    setPill(el.claimState, "Needs input", "refused");
    goToStep("record", "record.compose");
    return;
  }
  const payload = { claim: claim.value, expected_participation_epoch: epoch, owner_presentation_grant_id: grant };
  await runMutation("claim", "/consumer/typed-claims", payload, el.claimResult, el.claimState, el.claimSubmit);
}

function updateReplacementVisibility() {
  const kind = el.eventKind?.value || "Dispute";
  setHidden(el.eventReplacementField, kind !== "Supersession");
}

function generatedLifecycle() {
  const kind = el.eventKind.value || "Dispute";
  const target = el.eventClaimId.value.trim();
  const actor = el.eventActor.value.trim();
  const reason = el.eventReason.value.trim();
  const occurred = dateToUnixSeconds(el.eventOccurred.value || todayUTC());
  const replacement = el.eventReplacement.value.trim();
  const event = {
    event_id: `event-consumer-${kind.toLowerCase()}-${newIdempotencyKey().slice(0, 12)}`,
    target_claim_id: target,
    kind,
    actor,
    reason,
    occurred_at_unix_seconds: occurred,
    replacement_claim_id: replacement === "" ? null : replacement,
  };
  return { event };
}

function validateLifecycle(value) {
  const event = value && typeof value.event === "object" && value.event !== null ? value.event : value;
  const kind = typeof event.kind === "string" ? event.kind : "";
  const replacement = event.replacement_claim_id;
  if (!LIFECYCLE_KINDS.has(kind)) return "Lifecycle kind is not supported.";
  if (kind === "Correction" && replacement !== null && replacement !== undefined && String(replacement).trim() !== "") return "Correction does not take replacement_claim_id; only Supersession does.";
  if (kind === "Supersession" && (replacement === null || replacement === undefined || String(replacement).trim() === "")) return "Supersession requires a replacement claim ID.";
  if (typeof event.target_claim_id !== "string" || event.target_claim_id.trim() === "") return "Target claim ID is required.";
  if (typeof event.actor !== "string" || event.actor.trim() === "") return "Actor is required.";
  if (typeof event.occurred_at_unix_seconds !== "number" || !Number.isSafeInteger(event.occurred_at_unix_seconds) || event.occurred_at_unix_seconds < 0) return "Occurred time must be a valid UTC timestamp.";
  return null;
}

async function submitEvent(event) {
  event?.preventDefault?.();
  if (!requireUnlocked(el.eventResult)) return;
  let parsed;
  if (el.event.value.trim() === "") parsed = { value: generatedLifecycle(), error: null };
  else parsed = parseJsonTextarea(el.event, "Event JSON");
  const epoch = parseEpoch(el.eventEpoch);
  clearInvalid([el.event, el.eventEpoch, el.eventClaimId, el.eventActor, el.eventOccurred, el.eventReplacement]);
  const semanticError = parsed.error === null ? validateLifecycle(parsed.value) : null;
  const invalid = [];
  if (parsed.error !== null || semanticError !== null) invalid.push(el.event.value.trim() === "" ? el.eventClaimId : el.event);
  if (epoch === null) invalid.push(el.eventEpoch);
  if (invalid.length > 0) {
    firstInvalid(invalid);
    renderResult(el.eventResult, "refused", "The lifecycle form needs attention.", [["Event", parsed.error || semanticError], ["Epoch", epoch === null ? "must be a safe integer of at least 1" : String(epoch)]]);
    setPill(el.eventState, "Needs input", "refused");
    return;
  }
  markDone("change.compose");
  const payload = { event: parsed.value, expected_participation_epoch: epoch };
  await runMutation("lifecycle", "/consumer/lifecycle-events", payload, el.eventResult, el.eventState, el.eventSubmit);
}

function validateProjectionFields() {
  const subject = el.subject.value.trim();
  const grant = el.projectionGrant.value.trim();
  const purpose = el.purpose.value.trim();
  const recipient = el.recipient.value.trim();
  const start = dateToUnixSeconds(el.periodStart.value);
  const end = dateToUnixSeconds(el.periodEnd.value, true);
  const limit = Number(el.passportLimit.value);
  clearInvalid([el.subject, el.projectionGrant, el.purpose, el.recipient, el.periodStart, el.periodEnd, el.passportLimit]);
  const errors = [];
  if (!validText(subject, 512)) errors.push([el.subject, "subject is required and must be non-control UTF-8 of at most 512 bytes"]);
  if (!validGrant(grant)) errors.push([el.projectionGrant, "grant must contain 22–128 ASCII letters, digits, hyphens or underscores"]);
  if (!validIdentifier(purpose)) errors.push([el.purpose, "purpose must be a valid identifier"]);
  if (!validText(recipient, 512)) errors.push([el.recipient, "recipient must be non-control UTF-8 of at most 512 bytes"]);
  if (start === null) errors.push([el.periodStart, "choose a valid start date"]);
  if (end === null) errors.push([el.periodEnd, "choose a valid end date"]);
  if (start !== null && end !== null && start > end) errors.push([el.periodEnd, "end date must be on or after start date"]);
  if (!Number.isSafeInteger(limit) || limit < 1 || limit > 200) errors.push([el.passportLimit, "page size must be a safe integer from 1 to 200"]);
  return { subject, grant, purpose, recipient, start, end, limit, errors };
}

async function loadProjection(event, mode = "submit") {
  event?.preventDefault?.();
  if (!requireUnlocked(el.projectionResult)) return;
  const fields = validateProjectionFields();
  if (fields.errors.length > 0) {
    firstInvalid(fields.errors.map(([node]) => node));
    renderResult(el.projectionResult, "refused", "The passport form needs attention.", fields.errors.map(([, error]) => ["Rule", error]));
    setPill(el.projectionState, "Needs input", "refused");
    return;
  }
  const cursor = el.passportCursor.value.trim();
  // Keep the cursor that selected the current request. It is the page to return
  // to when moving backwards; the response's next cursor belongs to the page
  // after this one and must never be used as its own predecessor.
  const previousCursor = state.passport.cursor;
  if (mode === "submit") state.passport.previous = [];
  const generation = credential.generation;
  const controller = newAbortController();
  state.responses.projection = null;
  setDisabled(el.projectionCopy, true);
  setDisabled(el.projectionDownload, true);
  setDisabled(el.projectionSubmit, true);
  setPill(el.projectionState, "Reading", "degraded");
  renderResult(el.projectionResult, "degraded", "Reading the authorized projection.", []);
  const signed = await signedReadBody(generation, {
    subject: fields.subject,
    owner_presentation_grant_id: fields.grant,
    purpose: fields.purpose,
    recipient: fields.recipient,
    period_starts_at_unix_seconds: fields.start,
    period_ends_at_unix_seconds: fields.end,
    after_claim_id: cursor === "" ? undefined : cursor,
    limit: fields.limit,
  }, controller);
  if (signed.stale) return;
  if (signed.error) {
    state.passport = { cursor: null, next: null, previous: [], loaded: false };
    el.passportCursor.value = "";
    setDisabled(el.projectionSubmit, false);
    setDisabled(el.passportNext, true);
    setDisabled(el.passportPrevious, true);
    setText(el.passportPageStatus, "Projection signing failed; page cursor reset.");
    renderResult(el.projectionResult, "degraded", "The projection request was not signed.", [["Reason", signed.error instanceof Error ? signed.error.message : String(signed.error)], ["Next", "Check the credential and try again."]]);
    setPill(el.projectionState, "Unavailable", "degraded");
    return;
  }
  const result = await api("/consumer/projection", signed.body, { controller });
  if (!currentGeneration(generation)) return;
  setDisabled(el.projectionSubmit, false);
  if (!result.ok) {
    state.passport = { cursor: null, next: null, previous: [], loaded: false };
    el.passportCursor.value = "";
    setDisabled(el.passportNext, true);
    setDisabled(el.passportPrevious, true);
    setText(el.passportPageStatus, "Projection failed; page cursor reset.");
    if (authFailure(result)) {
      setLocked(true, "This credential is no longer valid. Unlock with the current downloaded file.");
      renderResult(el.projectionResult, "refused", "Credential verification failed.", problemRows(result));
    } else if (result.network || result.malformed) {
      renderResult(el.projectionResult, "degraded", "Projection unavailable; no response arrived.", [["Next", "Check the connection and try again."], ...problemRows(result)]);
    } else renderResult(el.projectionResult, "refused", "The projection was refused.", problemRows(result));
    setPill(el.projectionState, result.network || result.malformed ? "Unavailable" : "Refused", result.network || result.malformed ? "degraded" : "refused");
    return;
  }
  if (!projectionResponseValid(result.data)) {
    state.passport = { cursor: null, next: null, previous: [], loaded: false };
    el.passportCursor.value = "";
    setDisabled(el.passportNext, true);
    setDisabled(el.passportPrevious, true);
    setText(el.passportPageStatus, "Projection response was unreadable; page cursor reset.");
    renderResult(el.projectionResult, "degraded", "The shell returned an unreadable projection response.", [["Next", "Check the connection and try again."]]);
    setPill(el.projectionState, "Unavailable", "degraded");
    return;
  }
  const data = result.data;
  const next = data && typeof data === "object" ? data.next_cursor || data.nextCursor || null : null;
  state.passport.cursor = cursor || null;
  state.passport.next = typeof next === "string" && next !== "" ? next : null;
  state.passport.loaded = true;
  if (mode === "next") state.passport.previous.push(previousCursor || null);
  else if (mode === "previous") state.passport.previous.pop();
  setDisabled(el.passportNext, !state.passport.next);
  setDisabled(el.passportPrevious, state.passport.previous.length === 0);
  setText(el.passportPageStatus, `${cursor ? `After cursor: ${cursor}` : "First page"}${next ? ` · next cursor: ${next}` : " · final page"}`);
  renderComplete(el.projectionResult, "ok", "Projection read.", [["Records", Array.isArray(data?.signals) ? data.signals.length : "returned"], ["Next cursor", next || "none"]], data);
  if (has(el.passportResults)) {
    el.passportResults.innerHTML = "";
    const pre = document.createElement("pre");
    pre.textContent = formatJson(data);
    el.passportResults.appendChild(pre);
  }
  setPill(el.projectionState, "Loaded", "ok");
  setResponseTools(el.projectionCopy, el.projectionDownload, "projection", data);
  markDone("inspect.load");
  markDone("inspect.read");
  if (mode === "submit") goToStep("inspect", "inspect.read");
}

function nextProjection() {
  if (!state.passport.next) return;
  el.passportCursor.value = state.passport.next;
  void loadProjection(null, "next");
}

function previousProjection() {
  if (state.passport.previous.length === 0) return;
  const previous = state.passport.previous[state.passport.previous.length - 1];
  el.passportCursor.value = previous || "";
  void loadProjection(null, "previous");
}

async function readDispute(event) {
  event?.preventDefault?.();
  if (!requireUnlocked(el.disputeResult)) return;
  const claimId = el.disputeClaimId.value.trim();
  setInvalid(el.disputeClaimId, false);
  if (!validText(claimId, 128)) {
    firstInvalid([el.disputeClaimId]);
    renderResult(el.disputeResult, "refused", "Claim ID is not valid.", [["Rule", "Use non-control UTF-8 of at most 128 bytes; URI identifiers are allowed."]]);
    return;
  }
  const generation = credential.generation;
  const controller = newAbortController();
  setDisabled(el.disputeSubmit, true);
  renderResult(el.disputeResult, "degraded", "Reading the current dispute state.", []);
  const signed = await signedReadBody(generation, { claim_id: claimId }, controller);
  if (signed.stale) return;
  if (signed.error) {
    setDisabled(el.disputeSubmit, false);
    renderResult(el.disputeResult, "degraded", "The dispute request was not signed.", [["Reason", signed.error instanceof Error ? signed.error.message : String(signed.error)], ["Next", "Check the credential and try again."]]);
    return;
  }
  const result = await api("/consumer/dispute-state", signed.body, { controller });
  if (!currentGeneration(generation)) return;
  setDisabled(el.disputeSubmit, false);
  if (!result.ok) {
    if (authFailure(result)) {
      setLocked(true, "This credential is no longer valid. Unlock with the current downloaded file.");
      renderResult(el.disputeResult, "refused", "Credential verification failed.", problemRows(result));
    } else if (result.network || result.malformed) renderResult(el.disputeResult, "degraded", "Dispute state unavailable; the response could not be read.", problemRows(result));
    else renderResult(el.disputeResult, "refused", "The dispute state was refused.", problemRows(result));
    return;
  }
  const data = result.data;
  const stateValue = data && typeof data === "object" ? data.state || data.status || "returned" : "returned";
  renderComplete(el.disputeResult, "ok", "Dispute state read.", [["Claim", claimId], ["State", stateValue]], data);
  markDone("change.dispute");
}

function historyFilters() {
  const from = dateToUnixSeconds(el.historyFrom.value);
  const to = dateToUnixSeconds(el.historyTo.value, true);
  const errors = [];
  if (el.historyFrom.value && from === null) errors.push([el.historyFrom, "choose a valid From date"]);
  if (el.historyTo.value && to === null) errors.push([el.historyTo, "choose a valid To date"]);
  if (from !== null && to !== null && from > to) errors.push([el.historyTo, "To must be on or after From"]);
  const rawLimit = el.historyLimit?.value || "50";
  const limit = Number(rawLimit);
  if (!Number.isSafeInteger(limit) || limit < 1 || limit > 200) errors.push([el.historyLimit, "page size must be a safe integer from 1 to 200"]);
  return {
    kind: el.historyKind.value || null,
    state: el.historyFilterState?.value || null,
    from,
    to,
    identifier: el.historySearch.value.trim() || null,
    limit,
    errors,
  };
}

function historyBody(filters, cursor) {
  const body = { limit: filters.limit };
  if (cursor) body.cursor = cursor;
  if (filters.kind) body.kind = filters.kind;
  if (filters.state) body.state = filters.state;
  if (filters.from !== null) body.from_unix_seconds = filters.from;
  if (filters.to !== null) body.to_unix_seconds = filters.to;
  if (filters.identifier) body.query = filters.identifier;
  return body;
}

function responseEvents(data) {
  if (!data || typeof data !== "object") return [];
  if (Array.isArray(data.events)) return data.events;
  if (Array.isArray(data.items)) return data.items;
  if (Array.isArray(data.history)) return data.history;
  if (Array.isArray(data.results)) return data.results;
  return [];
}

function eventIdentifier(event) {
  if (!event || typeof event !== "object") return "";
  const target = event.target && typeof event.target === "object" ? event.target : {};
  const summary = event.summary && typeof event.summary === "object" ? event.summary : {};
  return String(event.event_id || event.id || event.operation_id || summary.claim_id || target.resource_id || target.subject_id || "");
}

function eventSummary(event) {
  if (!event || typeof event !== "object") return { kind: "event", state: "unknown", time: "", target: "" };
  const kind = event.kind || event.event_kind || "business action";
  const state = event.result_state || event.state || event.status || "committed";
  // Submit-type rows record the state at commit; later lifecycle events can change it.
  // Annotate so a "claim-submitted · active" row is not read as the claim's live state.
  const label = kind === "claim-submitted" || kind === "registration-filed" ? `${state} at commit` : state;
  return {
    kind,
    state: label,
    time: event.server_recorded_at_unix_seconds || event.recorded_at_unix_seconds || event.created_at_unix_seconds || event.recorded_at || "",
    target: event.target_id || event.target_claim_id || event.operation_id || event.application_id || event.target?.subject_id || event.target?.application_id || event.target?.resource_id || "",
  };
}

function renderHistoryList(events) {
  if (!has(el.historyList)) return;
  el.historyList.innerHTML = "";
  if (!Array.isArray(events) || events.length === 0) {
    const empty = document.createElement("p");
    empty.className = "panel-empty";
    empty.textContent = "No committed actions match these filters.";
    el.historyList.appendChild(empty);
    return;
  }
  const list = document.createElement("ul");
  list.className = "consumer-history-items";
  for (const event of events) {
    const item = document.createElement("li");
    item.className = "consumer-history-item";
    const summary = eventSummary(event);
    const heading = document.createElement("div");
    heading.className = "consumer-history-item-heading";
    const title = document.createElement("strong");
    title.textContent = String(summary.kind);
    const status = document.createElement("span");
    const live = String(summary.state).toLowerCase();
    status.className = `pill ${/refused|revoked|expired|withdrawn/.test(live) ? "is-refused" : /disputed|degraded|pending/.test(live) ? "is-degraded" : "is-ok"}`;
    status.textContent = String(summary.state);
    heading.append(title, status);
    const meta = document.createElement("p");
    meta.className = "field-note";
    meta.textContent = [summary.target ? `Target ${summary.target}` : "", summary.time ? `Recorded ${summary.time}` : ""].filter(Boolean).join(" · ");
    item.append(heading, meta);
    const id = eventIdentifier(event);
    if (id) {
      const button = document.createElement("button");
      button.type = "button";
      button.className = "ghost-action small-action";
      button.textContent = "View authorized detail";
      button.addEventListener("click", () => viewHistoryDetail(id, item));
      item.appendChild(button);
    }
    const eventBindings = event?.summary && typeof event.summary === "object" ? event.summary : {};
    if (event?.kind === "claim-submitted" && eventBindings.subject && eventBindings.owner_presentation_grant_id && eventBindings.recipient) {
      const passportButton = document.createElement("button");
      passportButton.type = "button";
      passportButton.className = "ghost-action small-action";
      passportButton.textContent = "Read passport";
      passportButton.addEventListener("click", () => {
        const day = typeof event.recorded_at_unix_seconds === "number"
          ? new Date(event.recorded_at_unix_seconds * 1000).toISOString().slice(0, 10)
          : null;
        state.lastClaim = {
          id: String(summary.target || id || "claim"),
          subject: eventBindings.subject,
          grant: eventBindings.owner_presentation_grant_id,
          purpose: eventBindings.purpose || "living_record",
          recipient: eventBindings.recipient,
          periodStart: day,
          periodEnd: day,
          recordedAt: day,
        };
        useClaimInPassport();
      });
      item.appendChild(passportButton);
    }
    list.appendChild(item);
  }
  el.historyList.appendChild(list);
}

function historyEventMatches(event, pending) {
  if (!event || !pending) return false;
  // A target can have many earlier actions. Only the exact scoped action key
  // proves this unknown write committed; a shared claim ID or payload does not.
  const key = pending.key || pending.idempotency_key;
  const expectedKind = pending.action === "claim" ? "claim-submitted" : "lifecycle-changed";
  return typeof key === "string" && key !== "" && event.kind === expectedKind &&
    (event.idempotency_key || event.summary?.idempotency_key) === key;
}

function reconcileHistory(events) {
  const metadata = pendingMetadata().filter((item) => item && item.client_id === credential.clientId)
    .map((item) => ({ ...item, key: item.idempotency_key, payloadDigest: item.payload_digest }));
  const unresolved = Object.values(state.uncertain);
  const pending = [];
  for (const item of [...metadata, ...unresolved]) {
    if (!item || pending.some((other) => other.action === item.action && other.key === item.key)) continue;
    pending.push(item);
  }
  for (const item of pending) {
    const match = events.find((event) => historyEventMatches(event, item));
    if (match) {
      delete state.uncertain[item.action];
      clearPendingMeta(item.action);
      const node = item.action === "claim" ? el.claimResult : el.eventResult;
      const stateNode = item.action === "claim" ? el.claimState : el.eventState;
      const submitNode = item.action === "claim" ? el.claimSubmit : el.eventSubmit;
      setDisabled(submitNode, false);
      setPill(stateNode, "Committed", "ok");
      renderComplete(node, "ok", "Committed action found in History.", [["Event", eventIdentifier(match)], ["Idempotency key", item.key]], match);
    }
  }
  return pending.filter((item) => !events.some((event) => historyEventMatches(event, item)));
}

async function loadHistory(event, mode = "first") {
  event?.preventDefault?.();
  if (!requireUnlocked(el.historyResult)) return;
  const filters = historyFilters();
  clearInvalid([el.historyFrom, el.historyTo, el.historyLimit]);
  if (filters.errors.length > 0) {
    firstInvalid(filters.errors.map(([node]) => node));
    renderResult(el.historyResult, "refused", "History filters need attention.", filters.errors.map(([, message]) => ["Rule", message]));
    setPill(el.historyState, "Needs input", "refused");
    return;
  }
  const cursor = mode === "next" ? state.history.cursor : null;
  if (mode === "first") state.history = { cursor: null, upperRevision: null, loaded: false };
  const generation = credential.generation;
  const controller = newAbortController();
  state.responses.history = null;
  setDisabled(el.historyCopy, true);
  setDisabled(el.historyDownload, true);
  setDisabled(el.historyLoad, true);
  setDisabled(el.historyNext, true);
  setPill(el.historyState, "Loading", "degraded");
  renderResult(el.historyResult, "degraded", "Loading committed business history.", []);
  const signed = await signedReadBody(generation, historyBody(filters, cursor), controller);
  if (signed.stale) return;
  if (signed.error) {
    state.history = { cursor: null, upperRevision: null, loaded: false };
    renderHistoryList([]);
    setDisabled(el.historyLoad, false);
    setDisabled(el.historyNext, true);
    setText(el.historyPageStatus, "History signing failed; page cursor reset.");
    renderResult(el.historyResult, "degraded", "The history request was not signed.", [["Reason", signed.error instanceof Error ? signed.error.message : String(signed.error)], ["Next", "Check the credential and try again."]]);
    setPill(el.historyState, "Unavailable", "degraded");
    return;
  }
  const result = await api("/consumer/history", signed.body, { controller });
  if (!currentGeneration(generation)) return;
  setDisabled(el.historyLoad, false);
  if (!result.ok) {
    // A failed page must not leave the old cursor beside a new error.
    state.history = { cursor: null, upperRevision: null, loaded: false };
    renderHistoryList([]);
    setText(el.historyPageStatus, "History failed; page cursor reset.");
    if (authFailure(result)) {
      setLocked(true, "This credential is no longer valid. Unlock with the current downloaded file.");
      renderResult(el.historyResult, "refused", "Credential verification failed.", problemRows(result));
    } else if (result.network || result.malformed) renderResult(el.historyResult, "degraded", "History unavailable; the response could not be read.", problemRows(result));
    else renderResult(el.historyResult, "refused", "History was refused.", problemRows(result));
    setPill(el.historyState, result.network || result.malformed ? "Unavailable" : "Refused", result.network || result.malformed ? "degraded" : "refused");
    return;
  }
  if (!historyResponseValid(result.data)) {
    state.history = { cursor: null, upperRevision: null, loaded: false };
    renderHistoryList([]);
    setText(el.historyPageStatus, "History response was unreadable; page cursor reset.");
    renderResult(el.historyResult, "degraded", "The shell returned an unreadable history response.", [["Next", "Check the connection and try again."]]);
    setPill(el.historyState, "Unavailable", "degraded");
    return;
  }
  const events = responseEvents(result.data);
  const data = result.data && typeof result.data === "object" ? result.data : {};
  state.history.cursor = data.next_cursor || data.nextCursor || null;
  state.history.upperRevision = data.upper_revision || data.snapshot_revision || data.revision || state.history.upperRevision;
  state.history.loaded = true;
  setDisabled(el.historyNext, !state.history.cursor);
  setText(el.historyPageStatus, `${events.length} committed action${events.length === 1 ? "" : "s"}${state.history.cursor ? " · next page available" : " · final page"}${state.history.upperRevision ? ` · at ledger revision ${state.history.upperRevision}` : ""}`);
  renderHistoryList(events);
  const unresolved = reconcileHistory(events);
  renderComplete(el.historyResult, "ok", events.length ? "History loaded." : state.history.cursor ? "No matching actions on this page; continue to the next page." : "History is empty.", [["Records", events.length], ["Scope", credential.clientId], ["Retention", "Configured by the operator"]], result.data);
  if (unresolved.length > 0) {
    const note = document.createElement("p");
    note.className = "field-note";
    note.textContent = "An earlier write has no matching event on this page. Continue through the pages before retrying.";
    el.historyResult.appendChild(note);
  }
  setResponseTools(el.historyCopy, el.historyDownload, "history", result.data);
  markDone("reconcile.load");
  if (mode === "first") goToStep("reconcile", "reconcile.detail");
}

async function viewHistoryDetail(eventId, item) {
  if (!requireUnlocked(el.historyResult)) return;
  const generation = credential.generation;
  const controller = newAbortController();
  const signed = await signedReadBody(generation, { event_id: eventId }, controller);
  if (signed.stale) return;
  if (signed.error) {
    renderResult(el.historyResult, "degraded", "The history detail request was not signed.", [["Reason", signed.error instanceof Error ? signed.error.message : String(signed.error)], ["Next", "Check the credential and try again."]]);
    return;
  }
  const result = await api("/consumer/history/detail", signed.body, { controller });
  if (!currentGeneration(generation)) return;
  if (!result.ok) {
    renderResult(el.historyResult, result.network ? "degraded" : "refused", result.network ? "History detail unavailable." : "History detail was refused.", problemRows(result));
    return;
  }
  const details = document.createElement("details");
  details.open = true;
  const summary = document.createElement("summary");
  summary.textContent = "Authorized detail";
  const pre = document.createElement("pre");
  pre.textContent = formatJson(result.data);
  details.append(summary, pre);
  item.appendChild(details);
  markDone("reconcile.detail");
}

function wireResponseTools(copyNode, downloadNode, kind, filename) {
  copyNode?.addEventListener?.("click", async () => {
    const ok = await copyValue(state.responses[kind]);
    renderResult(el.overviewStatus, ok ? "ok" : "degraded", ok ? "Copied full JSON response." : "Copy was unavailable.", []);
  });
  downloadNode?.addEventListener?.("click", () => {
    const ok = downloadValue(state.responses[kind], filename);
    renderResult(el.overviewStatus, ok ? "ok" : "degraded", ok ? "JSON download started." : "Download was unavailable.", []);
  });
}
function boot() {
  wireJourney();
  if (!ed || typeof ed.sign !== "function" || !window.crypto || !window.crypto.subtle) {
    setHidden(el.secureNote, false);
    setLocked(true);
    setDisabled(el.unlock, true);
    renderResult(el.unlockResult, "refused", "Signing is unavailable.", [["Detail", "This page needs HTTPS (or localhost) plus the vendored Ed25519 bundle."]]);
    return;
  }
  el.unlockForm?.addEventListener?.("submit", unlock);
  el.lock?.addEventListener?.("click", lock);
  el.claimForm?.addEventListener?.("submit", submitClaim);
  el.claimTemplate?.addEventListener?.("change", chooseTemplate);
  el.guidedApply?.addEventListener?.("click", applyGuidedFields);
  el.claim?.addEventListener?.("change", () => {
    const parsed = parseJsonTextarea(el.claim, "Claim JSON");
    if (parsed.error === null) populateGuidedFields(parsed.value);
  });
  el.eventForm?.addEventListener?.("submit", submitEvent);
  el.eventKind?.addEventListener?.("change", updateReplacementVisibility);
  el.projectionForm?.addEventListener?.("submit", loadProjection);
  el.passportNext?.addEventListener?.("click", nextProjection);
  el.passportPrevious?.addEventListener?.("click", previousProjection);
  el.disputeForm?.addEventListener?.("submit", readDispute);
  el.disputeSubmit?.addEventListener?.("click", readDispute);
  el.disputeClaimId?.addEventListener?.("keydown", (event) => {
    if (event.key === "Enter") readDispute(event);
  });
  el.historyForm?.addEventListener?.("submit", loadHistory);
  el.historyNext?.addEventListener?.("click", () => void loadHistory(null, "next"));
  el.claimToLifecycle?.addEventListener?.("click", useClaimInLifecycle);
  el.claimToDispute?.addEventListener?.("click", useClaimInDispute);
  el.claimToPassport?.addEventListener?.("click", useClaimInPassport);
  wireResponseTools(el.claimCopy, el.claimDownload, "claim", "ratahq-claim-response.json");
  wireResponseTools(el.eventCopy, el.eventDownload, "lifecycle", "ratahq-lifecycle-response.json");
  wireResponseTools(el.projectionCopy, el.projectionDownload, "projection", "ratahq-projection-response.json");
  wireResponseTools(el.historyCopy, el.historyDownload, "history", "ratahq-history-response.json");
  wireExtendedSurface();
  if (has(el.periodStart) && !el.periodStart.value) el.periodStart.value = todayUTC(-30);
  if (has(el.periodEnd) && !el.periodEnd.value) el.periodEnd.value = todayUTC();
  if (has(el.eventOccurred) && !el.eventOccurred.value) el.eventOccurred.value = todayUTC();
  updateReplacementVisibility();
  setLocked(true);
  renderResult(el.overviewStatus, "degraded", "Locked until an approved credential is verified.", [["Next", "Choose the downloaded credential file above."]]);
}

const EVIDENCE_SCHEMA_VERSIONS = Object.freeze({
  event: "ratahq-typed-interaction-event/1",
  assessment: "ratahq-assessment/1",
  outcome: "ratahq-outcome/1",
  resolution: "ratahq-resolution/1",
  "boundary-action": "ratahq-boundary-action/1",
  "safety-report": "ratahq-safety-report/1",
  "portable-claim": "ratahq-portable-claim/1",
  transition: "ratahq-evidence-lifecycle-transition/1",
});

async function signEvidenceInBrowser(route, payload) {
  if (payload && typeof payload === "object" && typeof payload.signature_hex === "string") {
    return payload;
  }
  const wire = globalThis.ratahqWire;
  if (!wire || typeof wire.signEd25519 !== "function" || typeof wire.sha256Digest !== "function") {
    throw new Error("In-browser Ed25519 signing is unavailable.");
  }
  if (!credential.seed) throw new Error("Unlock a credential before signing evidence.");
  const utf8 = new TextEncoder();
  if (route === "record") {
    const kind = payload?.kind;
    const schemaVersion = typeof kind === "string" ? EVIDENCE_SCHEMA_VERSIONS[kind] : null;
    if (!schemaVersion) throw new Error("Unknown evidence record kind.");
    const contentBytes = utf8.encode(JSON.stringify(payload.content));
    const contentDigest = await wire.sha256Digest(contentBytes);
    const { signatureHex, signatureSha256 } = await wire.signEd25519(contentBytes, credential.seed);
    return {
      record: {
        kind,
        wire: {
          schema_version: schemaVersion,
          content: payload.content,
          signature_sha256: signatureSha256,
          content_digest: contentDigest,
        },
      },
      signature_hex: signatureHex,
      provenance: payload.provenance,
      authority: payload.authority,
      protected_references: payload.protected_references ?? [],
      retention: payload.retention,
    };
  }
  const contentBytes = utf8.encode(JSON.stringify(payload.content));
  const contentDigest = await wire.sha256Digest(contentBytes);
  const { signatureHex, signatureSha256 } = await wire.signEd25519(contentBytes, credential.seed);
  return {
    transition: {
      schema_version: EVIDENCE_SCHEMA_VERSIONS.transition,
      content: payload.content,
      signature_sha256: signatureSha256,
      content_digest: contentDigest,
    },
    signature_hex: signatureHex,
    provenance: payload.provenance,
  };
}

function trustOpinionSummaryRows(data) {
  const result = data && typeof data === "object" && data.result && typeof data.result === "object" ? data.result : data;
  const rows = [];
  const abstentions = Array.isArray(result?.abstentions) ? result.abstentions : [];
  if (abstentions.length > 0) {
    rows.push(["Abstentions", abstentions.join(", ")]);
    rows.push(["Values", "Withheld by abstention (absent fields are not zero)"]);
  } else {
    rows.push(["Abstentions", "none"]);
  }
  if (result && typeof result === "object") {
    for (const [label, key] of [
      ["View", "view"],
      ["Context", "context_id"],
      ["Subject", "subject"],
      ["Rule set", "rule_set"],
    ]) {
      if (typeof result[key] === "string" && result[key] !== "") rows.push([label, result[key]]);
    }
    if (result.opinion && typeof result.opinion === "object") {
      for (const [k, v] of Object.entries(result.opinion)) {
        if (v !== null && v !== undefined) rows.push([`Opinion · ${k}`, typeof v === "object" ? JSON.stringify(v) : String(v)]);
      }
    }
  }
  return rows;
}

function wireExtendedSurface() {
  const enrolForm = document.getElementById("consumer-enrol-form");
  const inspectMemberForm = document.getElementById("consumer-member-inspect-form");
  const memberResult = document.getElementById("consumer-member-result");
  enrolForm?.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!requireUnlocked(memberResult)) return;
    const accountRef = document.getElementById("consumer-member-account-ref")?.value.trim() || "";
    if (!accountRef) {
      renderResult(memberResult, "refused", "Enter a local account reference.", []);
      return;
    }
    const generation = credential.generation;
    const controller = newAbortController();
    const signed = await signedReadBody(generation, { account_ref: accountRef, idempotency_key: newIdempotencyKey() }, controller);
    if (signed.stale) return;
    if (signed.error) {
      renderResult(memberResult, "degraded", "Request was not signed.", [["Reason", String(signed.error)]]);
      return;
    }
    const result = await api("/consumer/memberships", signed.body, { controller });
    if (!currentGeneration(generation)) return;
    if (!result.ok) {
      renderResult(memberResult, result.network ? "degraded" : "refused", "Enrolment was refused.", problemRows(result));
      return;
    }
    const handle = result.data?.result?.membership_handle;
    if (typeof handle === "string") {
      const handleInput = document.getElementById("consumer-member-handle");
      if (handleInput) handleInput.value = handle;
    }
    renderComplete(memberResult, "ok", "Member enrolled.", [["Membership handle", handle || "see JSON"]], result.data);
  });

  inspectMemberForm?.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!requireUnlocked(memberResult)) return;
    const handle = document.getElementById("consumer-member-handle")?.value.trim() || "";
    if (!handle) {
      renderResult(memberResult, "refused", "Enter a 32-hex membership handle.", []);
      return;
    }
    const generation = credential.generation;
    const controller = newAbortController();
    const signed = await signedReadBody(generation, { membership_handle: handle }, controller);
    if (signed.stale) return;
    if (signed.error) {
      renderResult(memberResult, "degraded", "Request was not signed.", [["Reason", String(signed.error)]]);
      return;
    }
    const result = await api("/consumer/memberships/inspect", signed.body, { controller });
    if (!currentGeneration(generation)) return;
    if (!result.ok) {
      renderResult(memberResult, result.network ? "degraded" : "refused", "Membership lookup was refused.", problemRows(result));
      return;
    }
    renderComplete(memberResult, "ok", "Membership state loaded.", [["Membership handle", handle]], result.data);
  });

  const platformBtn = document.getElementById("consumer-platform-handle-load");
  const platformResult = document.getElementById("consumer-platform-handle-result");
  platformBtn?.addEventListener("click", async () => {
    if (!requireUnlocked(platformResult)) return;
    const generation = credential.generation;
    const controller = newAbortController();
    const signed = await signedReadBody(generation, {}, controller);
    if (signed.stale) return;
    if (signed.error) {
      renderResult(platformResult, "degraded", "Request was not signed.", [["Reason", String(signed.error)]]);
      return;
    }
    const result = await api("/consumer/evidence/platform-handle", signed.body, { controller });
    if (!currentGeneration(generation)) return;
    if (!result.ok) {
      renderResult(platformResult, result.network ? "degraded" : "refused", "Platform handle lookup was refused.", problemRows(result));
      return;
    }
    const ph = result.data?.result?.platform_handle || result.data?.platform_handle || "see JSON";
    renderComplete(platformResult, "ok", "Platform handle loaded.", [["Platform handle", ph]], result.data);
  });

  const evidenceForm = document.getElementById("consumer-evidence-form");
  const evidenceResult = document.getElementById("consumer-evidence-result");
  evidenceForm?.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!requireUnlocked(evidenceResult)) return;
    const route = document.getElementById("consumer-evidence-route")?.value === "transition" ? "transition" : "record";
    const raw = document.getElementById("consumer-evidence-json")?.value || "";
    const parsed = parseJsonObject(raw);
    if (parsed.error !== null) {
      renderResult(evidenceResult, "refused", "Evidence JSON is invalid.", [["Reason", parsed.error]]);
      return;
    }
    let signedPayload;
    try {
      signedPayload = await signEvidenceInBrowser(route, parsed.value);
    } catch (error) {
      renderResult(evidenceResult, "refused", "Evidence signing failed.", [["Reason", error instanceof Error ? error.message : String(error)]]);
      return;
    }
    const generation = credential.generation;
    const controller = newAbortController();
    const signed = await signedReadBody(generation, { signed: signedPayload }, controller);
    if (signed.stale) return;
    if (signed.error) {
      renderResult(evidenceResult, "degraded", "Request was not signed.", [["Reason", String(signed.error)]]);
      return;
    }
    const path = route === "transition" ? "/consumer/evidence/transitions" : "/consumer/evidence/records";
    const result = await api(path, signed.body, { controller });
    if (!currentGeneration(generation)) return;
    if (!result.ok) {
      renderResult(evidenceResult, result.network ? "degraded" : "refused", "Evidence submission was refused.", problemRows(result));
      return;
    }
    renderComplete(evidenceResult, "ok", `Evidence ${route} accepted.`, [["Route", path]], result.data);
  });

  const grantForm = document.getElementById("consumer-grant-form");
  const grantResult = document.getElementById("consumer-grant-result");
  grantForm?.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!requireUnlocked(grantResult)) return;
    const action = document.getElementById("consumer-grant-action")?.value || "inspect";
    const grantId = document.getElementById("consumer-grant-id")?.value.trim() || "";
    const subject = document.getElementById("consumer-grant-subject")?.value.trim() || "";
    if (!grantId) {
      renderResult(grantResult, "refused", "Enter an owner presentation grant ID.", []);
      return;
    }
    const generation = credential.generation;
    const controller = newAbortController();
    let path;
    let extra;
    if (action === "inspect") {
      if (!subject) {
        renderResult(grantResult, "refused", "Enter the 32-hex subject handle to inspect a grant.", []);
        return;
      }
      path = "/consumer/passport/grants/inspect";
      extra = { owner_presentation_grant_id: grantId, subject };
    } else {
      const parsed = parseJsonObject(document.getElementById("consumer-grant-json")?.value || "");
      if (parsed.error !== null) {
        renderResult(grantResult, "refused", "Grant JSON is invalid.", [["Reason", parsed.error]]);
        return;
      }
      path = action === "register" ? "/consumer/passport/grants" : `/consumer/passport/grants/${action}`;
      extra = { owner_presentation_grant_id: grantId, body: parsed.value, idempotency_key: newIdempotencyKey() };
    }
    const signed = await signedReadBody(generation, extra, controller);
    if (signed.stale) return;
    if (signed.error) {
      renderResult(grantResult, "degraded", "Request was not signed.", [["Reason", String(signed.error)]]);
      return;
    }
    const result = await api(path, signed.body, { controller });
    if (!currentGeneration(generation)) return;
    if (!result.ok) {
      renderResult(grantResult, result.network ? "degraded" : "refused", `Grant ${action} was refused.`, problemRows(result));
      return;
    }
    renderComplete(grantResult, "ok", `Grant ${action} succeeded.`, [["Grant ID", grantId]], result.data);
  });

  const trustForm = document.getElementById("consumer-trust-opinion-form");
  const trustResult = document.getElementById("consumer-trust-opinion-result");
  trustForm?.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!requireUnlocked(trustResult)) return;
    const parsed = parseJsonObject(document.getElementById("consumer-trust-opinion-json")?.value || "");
    if (parsed.error !== null) {
      renderResult(trustResult, "refused", "Trust opinion request JSON is invalid.", [["Reason", parsed.error]]);
      return;
    }
    const generation = credential.generation;
    const controller = newAbortController();
    const signed = await signedReadBody(generation, { request: parsed.value }, controller);
    if (signed.stale) return;
    if (signed.error) {
      renderResult(trustResult, "degraded", "Request was not signed.", [["Reason", String(signed.error)]]);
      return;
    }
    const result = await api("/consumer/passport/trust-opinion", signed.body, { controller });
    if (!currentGeneration(generation)) return;
    if (!result.ok) {
      renderResult(trustResult, result.network ? "degraded" : "refused", "Trust opinion read was refused.", problemRows(result));
      return;
    }
    const rows = trustOpinionSummaryRows(result.data);
    renderComplete(trustResult, "ok", "Trust opinion loaded.", rows, result.data);
  });
}

boot();
