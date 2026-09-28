// Public registration and applicant status.
//
// Two boundaries are deliberate here:
//   * the credential seed lives only in page memory long enough to make a download or
//     status proof; it is never in a filing payload, DOM result, log, or storage value;
//   * a filing snapshot is immutable once its first network attempt starts. A retry is
//     the same request, identified by the same idempotency key and payload digest.

"use strict";

const ed = window.nobleEd25519;
const IDENT = /^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$/;
const CLIENT_ID = /^client-[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$/;
const STATUS_PROOF_TYPE = "ratahq-registration-status+jwt";
const STATUS_REFRESH_MS = 30_000;
const STATUS_MAX_SECONDS = 120;

function $(id) {
  return document.getElementById(id);
}

const el = {
  generateForm: $("generate-form"),
  application: $("join-application"),
  keyId: $("join-key-id"),
  contact: $("join-contact"),
  subjects: $("join-subjects"),
  generate: $("join-generate"),
  secureNote: $("join-secure-note"),
  appSummary: $("join-application-summary"),
  keySummary: $("join-key-summary"),
  subjectSummary: $("join-subject-summary"),
  draftPill: $("join-draft-pill"),
  flowStatus: $("join-flow-status"),
  generateResult: $("join-generate-result"),
  keySection: $("join-key-section"),
  keyGenerate: $("join-key-generate"),
  verifying: $("join-verifying"),
  keyPill: $("join-key-pill"),
  keyResult: $("join-key-result"),
  download: $("join-download"),
  downloadNote: $("join-download-note"),
  requestForm: $("request-form"),
  reviewSection: $("request-form"),
  reviewPill: $("join-review-pill"),
  submit: $("join-submit"),
  newRequest: $("join-new-request"),
  submitNote: $("join-submit-note"),
  preview: $("join-preview"),
  requestResult: $("join-request-result"),
  statusForm: $("join-status-form"),
  statusFile: $("join-status-file"),
  statusFileError: $("join-status-file-error"),
  statusCheck: $("join-status-check"),
  statusRefresh: $("join-status-refresh"),
  statusPill: $("join-status-pill"),
  statusIdentity: $("join-status-identity"),
  statusResult: $("join-status-result"),
  approvedConsole: $("join-approved-console"),
};

const state = {
  phase: "draft",
  keypair: {
    applicationId: null,
    keyId: null,
    seedB64: null,
    verifyingB64: null,
    downloaded: false,
  },
  filingKey: null,
  filingSnapshot: null,
  requestId: null,
  rateLimitUntil: 0,
  rateLimitTimer: null,
};

const statusState = {
  phase: "empty",
  credential: null,
  checking: false,
  generation: 0,
  abort: null,
  timer: null,
  lastResult: null,
};

function base64urlEncode(bytes) {
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

function base64urlDecode(value) {
  if (typeof value !== "string" || value.length === 0 || !/^[A-Za-z0-9_-]+$/.test(value) || value.length % 4 === 1) {
    throw new Error("seed must be unpadded base64url");
  }
  const padded = value.replaceAll("-", "+").replaceAll("_", "/").padEnd(Math.ceil(value.length / 4) * 4, "=");
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

function randomHex(bytes) {
  const raw = new Uint8Array(bytes);
  window.crypto.getRandomValues(raw);
  return [...raw].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

function newIdempotencyKey() {
  if (window.crypto && typeof window.crypto.randomUUID === "function") {
    return window.crypto.randomUUID().replaceAll("-", "");
  }
  return randomHex(16);
}

function renderResult(node, tone, title, rows = []) {
  node.className = `result-panel is-${tone}`;
  node.replaceChildren();
  const heading = document.createElement("p");
  heading.className = "result-head";
  const dot = document.createElement("span");
  dot.className = `status-dot is-${tone}`;
  dot.setAttribute("aria-hidden", "true");
  const text = document.createElement("span");
  text.textContent = title;
  heading.append(dot, text);
  node.appendChild(heading);
  if (rows.length === 0) return;
  const list = document.createElement("dl");
  list.className = "result-facts";
  for (const [term, value] of rows) {
    const dt = document.createElement("dt");
    dt.textContent = term;
    const dd = document.createElement("dd");
    dd.textContent = value == null ? "" : String(value);
    list.append(dt, dd);
  }
  node.appendChild(list);
}

function clearResult(node) {
  node.className = "result-panel";
  node.replaceChildren();
}

function firstString(...values) {
  return values.find((value) => typeof value === "string" && value.length > 0) || null;
}

function unwrap(value) {
  if (value && typeof value === "object" && value.result && typeof value.result === "object") return value.result;
  return value && typeof value === "object" ? value : null;
}

function problemRows(result) {
  const data = result.data && typeof result.data === "object" ? result.data : null;
  if (data === null) return [["HTTP status", result.status ? String(result.status) : "unavailable"]];
  return [
    ["Code", typeof data.code === "string" ? data.code : "unknown"],
    ["Detail", typeof data.detail === "string" ? data.detail : ""],
    ["Request", typeof data.request_id === "string" ? data.request_id : ""],
  ].filter(([, value]) => value !== "");
}

function validIdentifier(value, max) {
  return typeof value === "string" && value.length >= 1 && value.length <= max && IDENT.test(value);
}

function parseSubjects(raw) {
  const parts = String(raw || "").split(/[\s,]+/).filter((part) => part.length > 0);
  const seen = new Set();
  for (const part of parts) {
    if (!validIdentifier(part, 128) || seen.has(part)) return null;
    seen.add(part);
  }
  return parts.length >= 1 && parts.length <= 8 ? parts : null;
}

function setFieldError(input, errorNode, message) {
  const invalid = Boolean(message);
  input.setAttribute("aria-invalid", invalid ? "true" : "false");
  errorNode.hidden = !invalid;
  errorNode.textContent = message || "";
}

function validateDraft() {
  const values = {
    applicationId: el.application.value.trim(),
    keyId: el.keyId.value.trim(),
    contact: el.contact.value.trim(),
    subjects: parseSubjects(el.subjects.value),
  };
  const errors = [];
  const applicationError = !validIdentifier(values.applicationId, 64)
    ? "Use 1–64 letters, digits, dot, underscore, or hyphen; start and end with a letter or digit."
    : "";
  const keyError = !validIdentifier(values.keyId, 128)
    ? "Use 1–128 letters, digits, dot, underscore, or hyphen; start and end with a letter or digit."
    : "";
  const contactError = values.contact.length < 1 || values.contact.length > 256 || /[\0-\x1f\x7f]/.test(values.contact)
    ? "Use 1–256 characters without control characters."
    : "";
  const subjectError = values.subjects === null ? "Enter 1–8 unique canonical subject identifiers." : "";
  setFieldError(el.application, $("join-application-error"), applicationError);
  setFieldError(el.keyId, $("join-key-id-error"), keyError);
  setFieldError(el.contact, $("join-contact-error"), contactError);
  setFieldError(el.subjects, $("join-subjects-error"), subjectError);
  if (applicationError) errors.push(el.application);
  if (keyError) errors.push(el.keyId);
  if (contactError) errors.push(el.contact);
  if (subjectError) errors.push(el.subjects);
  if (errors.length > 0) {
    errors[0].focus();
    return null;
  }
  return values;
}

function updateSummary() {
  el.appSummary.textContent = el.application.value.trim() || "Not set";
  el.keySummary.textContent = el.keyId.value.trim() || "Not set";
  const subjects = parseSubjects(el.subjects.value);
  el.subjectSummary.textContent = subjects === null
    ? (el.subjects.value.trim() ? "Fix subjects" : "Not set")
    : subjects.join(", ");
}

function stepForPhase(phase) {
  if (phase === "draft") return 1;
  if (phase === "generated") return 2;
  if (phase === "downloaded") return 3;
  if (phase === "submitting" || phase === "uncertain" || phase === "rate_limited" || phase === "refused") return 3;
  return 4;
}

function setPill(node, tone, text) {
  node.className = `pill ${tone ? `is-${tone}` : "is-muted"}`;
  node.textContent = text;
}

function updateStepper() {
  const current = stepForPhase(state.phase);
  document.querySelectorAll("[data-step-item]").forEach((item) => {
    const step = Number(item.dataset.stepItem);
    item.classList.toggle("is-current", step === current);
    item.classList.toggle("is-complete", step < current);
  });
}

function updatePreview() {
  if (state.filingSnapshot) {
    el.preview.textContent = JSON.stringify(state.filingSnapshot, null, 2);
    return;
  }
  if (state.keypair.verifyingB64 === null) {
    el.preview.textContent = "Generate and download the credential file first.";
    return;
  }
  const subjects = parseSubjects(el.subjects.value);
  el.preview.textContent = JSON.stringify({
    application_id: state.keypair.applicationId,
    key_id: state.keypair.keyId,
    verifying_key: state.keypair.verifyingB64,
    contact: el.contact.value.trim(),
    subjects: subjects || "(fix subjects before filing)",
    idempotency_key: state.filingKey || "created when filing begins",
  }, null, 2);
}

function setFrozen(frozen) {
  for (const input of [el.application, el.keyId, el.contact, el.subjects]) input.disabled = frozen;
}

function updateControls() {
  const generated = state.keypair.verifyingB64 !== null;
  const filed = state.phase === "filed" || state.phase === "decided";
  const frozen = Boolean(state.filingSnapshot) || ["submitting", "uncertain", "rate_limited", "filed", "decided"].includes(state.phase);
  setFrozen(frozen);
  el.generate.disabled = !ed || !window.crypto || !window.crypto.subtle || filed || frozen;
  el.keyGenerate.disabled = !ed || !window.crypto || !window.crypto.subtle || filed || frozen;
  el.download.disabled = !generated || filed && state.keypair.seedB64 === null;
  el.submit.disabled = !state.keypair.downloaded || filed || state.phase === "submitting" || state.phase === "refused" || state.phase === "rate_limited" && Date.now() < state.rateLimitUntil;
  if (state.phase === "uncertain") el.submit.disabled = false;
  if (state.phase === "downloaded") el.submit.textContent = "File request for review";
  if (state.phase === "uncertain") el.submit.textContent = "Retry filing with the same request";
  if (state.phase === "submitting") el.submit.textContent = "Filing request…";
  if (state.phase === "rate_limited") el.submit.textContent = "Waiting for filing capacity…";
  if (filed) el.submit.textContent = "Request already filed";
  el.newRequest.hidden = state.phase !== "refused";
  el.download.textContent = state.keypair.downloaded ? "Download credential file again" : "Download credential file";
  el.downloadNote.textContent = state.keypair.downloaded
    ? "Downloaded. Downloading again never creates a new request or changes the filed request."
    : generated ? "Generated. Download the file before filing; the seed cannot be recovered later." : "No keypair exists yet.";
  el.submitNote.textContent = state.phase === "uncertain"
    ? "The outcome was not confirmed. Retry with the same immutable request; do not create a second key."
    : state.phase === "rate_limited"
      ? `Filing is paused by the registration limit. ${retryMessage()}`
      : state.keypair.downloaded ? "The request will carry the public key, metadata, and one stable idempotency key." : "Download the credential file to unlock filing.";
}

function setPhase(phase, message) {
  state.phase = phase;
  const current = stepForPhase(phase);
  el.keySection.hidden = current < 2;
  el.reviewSection.hidden = !["downloaded", "submitting", "uncertain", "rate_limited", "filed", "decided", "refused"].includes(phase);
  if (phase === "filed" || phase === "decided") {
    setPill(el.draftPill, "ok", "Filed");
    setPill(el.keyPill, "ok", "Saved");
    setPill(el.reviewPill, "ok", phase === "decided" ? "Decision recorded" : "Filed");
  } else if (phase === "submitting" || phase === "uncertain" || phase === "rate_limited") {
    setPill(el.draftPill, "degraded", "Frozen");
    setPill(el.keyPill, "ok", "Saved");
    setPill(el.reviewPill, "degraded", phase === "submitting" ? "Submitting" : phase === "rate_limited" ? "Rate limited" : "Outcome unknown");
  } else if (phase === "refused") {
    setPill(el.draftPill, "refused", "Review needed");
    setPill(el.keyPill, "ok", "Saved");
    setPill(el.reviewPill, "refused", "Refused");
  } else if (phase === "downloaded") {
    setPill(el.draftPill, "ok", "Ready");
    setPill(el.keyPill, "ok", "Downloaded");
    setPill(el.reviewPill, "degraded", "Ready to file");
  } else if (phase === "generated") {
    setPill(el.draftPill, "ok", "Described");
    setPill(el.keyPill, "degraded", "Download required");
    setPill(el.reviewPill, "muted", "Waiting for download");
  } else {
    setPill(el.draftPill, "muted", "Draft");
    setPill(el.keyPill, "muted", "Not generated");
    setPill(el.reviewPill, "muted", "Waiting for key");
  }
  el.flowStatus.textContent = message || phaseMessage(phase);
  updateStepper();
  updateControls();
  updatePreview();
}

function phaseMessage(phase) {
  return {
    draft: "Draft request. Nothing has been sent.",
    generated: "Keypair generated in this page. Download the credential file before filing.",
    downloaded: "Credential file downloaded. Review the frozen request before filing.",
    submitting: "Submitting one immutable request…",
    uncertain: "The outcome is unknown. Retry with the same request identity.",
    rate_limited: "Registration filing is temporarily rate limited.",
    filed: "Request filed. Use the downloaded credential file to check its decision.",
    decided: "Decision recorded. Use the downloaded credential file to see the result.",
    refused: "Filing was refused. Start a new request explicitly if the details need changing.",
  }[phase] || "Registration state unavailable.";
}

function resetKeypair() {
  if (state.keypair.seedB64) state.keypair.seedB64 = null;
  state.keypair.applicationId = null;
  state.keypair.keyId = null;
  state.keypair.verifyingB64 = null;
  state.keypair.downloaded = false;
  state.filingKey = null;
  state.filingSnapshot = null;
  el.verifying.value = "";
  clearResult(el.keyResult);
  setPhase("draft", "Application or key changed. Generate a new keypair before filing.");
}

function applicationOrKeyChanged() {
  if (state.keypair.verifyingB64 === null || state.phase === "filed" || state.phase === "decided") return;
  if (el.application.value.trim() !== state.keypair.applicationId || el.keyId.value.trim() !== state.keypair.keyId) resetKeypair();
}

async function generateKey(event) {
  if (event) event.preventDefault();
  if (state.filingSnapshot || state.phase === "filed" || state.phase === "decided") return;
  const values = validateDraft();
  if (values === null) return;
  if (!ed || typeof ed.getPublicKey !== "function" || !window.crypto || !window.crypto.subtle) {
    renderResult(el.generateResult, "refused", "Key generation is unavailable.", [["Detail", "Use HTTPS or localhost with the bundled Ed25519 implementation."]]);
    return;
  }
  el.generate.disabled = true;
  el.keyGenerate.disabled = true;
  // Keep the identity that is being signed stable until noble resolves. This is
  // short-lived UI freezing, not a filing freeze; failed generation reopens the draft.
  for (const input of [el.application, el.keyId, el.contact, el.subjects]) input.disabled = true;
  if (state.keypair.seedB64) state.keypair.seedB64 = null;
  state.keypair.verifyingB64 = null;
  state.keypair.downloaded = false;
  state.filingSnapshot = null;
  state.filingKey = null;
  el.verifying.value = "";
  renderResult(el.generateResult, "degraded", "Generating a keypair in this page…");
  try {
    const seed = ed.utils.randomPrivateKey();
    const pub = await ed.getPublicKey(seed);
    if (el.application.value.trim() !== values.applicationId || el.keyId.value.trim() !== values.keyId) {
      seed.fill(0);
      throw new Error("request identity changed while the keypair was being generated");
    }
    state.keypair.applicationId = values.applicationId;
    state.keypair.keyId = values.keyId;
    state.keypair.seedB64 = base64urlEncode(seed);
    state.keypair.verifyingB64 = base64urlEncode(pub);
    state.keypair.downloaded = false;
    state.filingKey = newIdempotencyKey();
    state.filingSnapshot = null;
    el.verifying.value = state.keypair.verifyingB64;
    renderResult(el.generateResult, "ok", "Keypair generated in this page.", [
      ["Client on approval", `client-${values.applicationId}`],
      ["Secret", "kept in page memory; gone when this page is left or reset"],
    ]);
    renderResult(el.keyResult, "degraded", "Download required before filing.", [["Boundary", "The seed is never included in the request."]]);
    setPhase("generated");
    el.keySection.scrollIntoView({ block: "start", behavior: "smooth" });
  } catch (error) {
    renderResult(el.generateResult, "refused", "Key generation failed.", [["Detail", error instanceof Error ? error.message : "unexpected browser error"]]);
    setPhase("draft");
  } finally {
    updateControls();
  }
}

function downloadCredential() {
  if (!state.keypair.seedB64 || !state.keypair.applicationId || !state.keypair.keyId) return;
  const file = {
    client_id: `client-${state.keypair.applicationId}`,
    key_id: state.keypair.keyId,
    seed: state.keypair.seedB64,
  };
  const blob = new Blob([JSON.stringify(file, null, 2) + "\n"], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = `credential-${state.keypair.applicationId}.json`;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 5_000);
  state.keypair.downloaded = true;
  renderResult(el.keyResult, "ok", "Credential file downloaded.", [
    ["Client", `client-${state.keypair.applicationId}`],
    ["Next", "review the immutable request before filing"],
  ]);
  // Re-downloading is a safe local action after filing. It must never reopen the
  // request, replace its snapshot, or enable a second submission.
  if (["draft", "generated"].includes(state.phase)) {
    setPhase("downloaded", "Credential file downloaded. Review the frozen request before filing.");
    el.reviewSection.scrollIntoView({ block: "start", behavior: "smooth" });
  } else {
    updateControls();
    updatePreview();
  }
}

function immutableSnapshot(values) {
  const snapshot = {
    idempotency_key: state.filingKey || newIdempotencyKey(),
    application_id: state.keypair.applicationId,
    key_id: state.keypair.keyId,
    verifying_key: state.keypair.verifyingB64,
    contact: values.contact,
    subjects: [...values.subjects],
  };
  state.filingKey = snapshot.idempotency_key;
  return Object.freeze(snapshot);
}

function retryAfterSeconds(response, data) {
  const header = response.headers && response.headers.get("retry-after");
  if (header && /^\d+$/.test(header.trim())) return Math.max(1, Math.min(86_400, Number(header.trim())));
  if (header) {
    const date = Date.parse(header);
    if (Number.isFinite(date)) return Math.max(1, Math.min(86_400, Math.ceil((date - Date.now()) / 1_000)));
  }
  const result = unwrap(data);
  const value = result && (result.retry_after_seconds ?? result.retry_after);
  if (typeof value === "number" && Number.isFinite(value)) return Math.max(1, Math.min(86_400, Math.ceil(value)));
  return 600;
}

function retryMessage() {
  const seconds = Math.max(0, Math.ceil((state.rateLimitUntil - Date.now()) / 1_000));
  if (seconds <= 0) return "You can retry with the same request now.";
  if (seconds >= 60) return `Retry in about ${Math.ceil(seconds / 60)} minute${Math.ceil(seconds / 60) === 1 ? "" : "s"}.`;
  return `Retry in ${seconds} second${seconds === 1 ? "" : "s"}.`;
}

function beginRateLimit(seconds) {
  state.rateLimitUntil = Date.now() + seconds * 1_000;
  if (state.rateLimitTimer !== null) window.clearInterval(state.rateLimitTimer);
  state.rateLimitTimer = window.setInterval(() => {
    if (Date.now() >= state.rateLimitUntil) {
      window.clearInterval(state.rateLimitTimer);
      state.rateLimitTimer = null;
      state.phase = "uncertain";
      el.flowStatus.textContent = "Filing capacity is available again. Retry with the same request identity.";
    } else {
      el.flowStatus.textContent = `Registration filing is rate limited. ${retryMessage()}`;
    }
    updateControls();
  }, 1_000);
  setPhase("rate_limited", `Registration filing is rate limited. ${retryMessage()}`);
}

async function fetchJson(path, body, signal) {
  let response;
  try {
    response = await fetch(path, {
      method: "POST",
      headers: { "content-type": "application/json", accept: "application/json" },
      body: JSON.stringify(body),
      cache: "no-store",
      credentials: "same-origin",
      redirect: "error",
      signal,
    });
  } catch (error) {
    if (error && error.name === "AbortError") return { aborted: true, network: false, status: 0, ok: false, data: null, headers: null };
    return { aborted: false, network: true, status: 0, ok: false, data: null, headers: null };
  }
  let data = null;
  try {
    const text = await response.text();
    data = text === "" ? null : JSON.parse(text);
  } catch {
    return { aborted: false, network: false, status: response.status, ok: response.ok, data: null, headers: response.headers };
  }
  return { aborted: false, network: false, status: response.status, ok: response.ok, data, headers: response.headers };
}

function responseRows(result) {
  const value = unwrap(result.data);
  return [
    ["Request", firstString(value && value.request_id, value && value.requestId, result.requestId)],
    ["Application", value && value.application_id],
    ["Status", value && value.status],
  ].filter(([, item]) => item != null && item !== "");
}

function acceptFiledResponse(result) {
  const value = unwrap(result.data);
  if (!value || typeof value !== "object") return false;
  const status = firstString(value.status, value.state);
  if (!status || !["pending", "approved", "refused", "expired"].includes(status)) return false;
  state.requestId = firstString(value.request_id, value.requestId, result.data && result.data.request_id);
  setPhase(status === "pending" ? "filed" : "decided", status === "pending" ? "Request filed. Use the credential file to check its decision." : "Request filed with a recorded decision.");
  renderResult(el.requestResult, status === "refused" ? "refused" : "ok", status === "pending" ? "Request filed — pending operator review." : `Request filed — ${status}.`, responseRows(result));
  if (status === "refused") {
    renderResult(el.requestResult, "refused", "Request filed and refused.", [...responseRows(result), ["Reason", firstString(value.reason, value.decision_reason, "The operator did not approve this request.")]]);
    setPhase("decided");
  }
  return true;
}

async function submitRequest(event) {
  if (event) event.preventDefault();
  if (!state.keypair.downloaded || state.phase === "filed" || state.phase === "decided" || state.phase === "submitting") return;
  if (state.phase === "rate_limited" && Date.now() < state.rateLimitUntil) return;
  const values = state.filingSnapshot ? {
    contact: state.filingSnapshot.contact,
    subjects: state.filingSnapshot.subjects,
  } : validateDraft();
  if (values === null) return;
  if (!state.filingSnapshot) state.filingSnapshot = immutableSnapshot(values);
  const snapshot = state.filingSnapshot;
  updatePreview();
  setPhase("submitting", "Submitting one immutable request…");
  renderResult(el.requestResult, "degraded", "Submitting…");
  const result = await fetchJson("/join/requests", snapshot);
  if (result.aborted) return;
  if (result.network) {
    setPhase("uncertain", "The filing connection ended before the result was known. Retry with the same request identity.");
    renderResult(el.requestResult, "degraded", "Filing outcome unknown.", [["Next", "Retry safely with the same request key; do not generate another key."]]);
    return;
  }
  if (result.status === 429) {
    beginRateLimit(retryAfterSeconds(result, result.data));
    renderResult(el.requestResult, "degraded", "Filing temporarily rate limited.", [["Retry", retryMessage()], ...problemRows(result)]);
    return;
  }
  if (result.ok && acceptFiledResponse(result)) return;
  if (result.status >= 500 || (result.status >= 200 && result.status < 300)) {
    setPhase("uncertain", "The response did not confirm the filing. Retry with the same request identity.");
    renderResult(el.requestResult, "degraded", "Filing outcome unknown.", problemRows(result));
    return;
  }
  if (result.status === 409 && unwrap(result.data) && firstString(unwrap(result.data).status, unwrap(result.data).state)) {
    if (acceptFiledResponse(result)) return;
  }
  state.filingSnapshot = null;
  setPhase("refused", "Filing was refused. Correct the details or start a new request explicitly.");
  renderResult(el.requestResult, "refused", "Filing refused.", problemRows(result));
}

function startNewRequest() {
  // The explicit button is the confirmation boundary. Avoid a native modal so keyboard
  // and automated browser users retain the same visible, focusable flow.
  state.filingSnapshot = null;
  state.requestId = null;
  state.filingKey = newIdempotencyKey();
  clearResult(el.requestResult);
  const next = state.keypair.downloaded ? "downloaded" : state.keypair.verifyingB64 ? "generated" : "draft";
  setPhase(next, "New request draft. Review the details before filing.");
}

function statusFailure(title, rows, stale = false, retryDelay = STATUS_REFRESH_MS) {
  statusState.phase = stale && statusState.lastResult ? "stale" : "error";
  const tone = stale && statusState.lastResult ? "degraded" : "refused";
  renderResult(el.statusResult, tone, title, rows);
  if (statusState.lastResult && stale) {
    const previous = statusState.lastResult;
    const previousStatus = firstString(previous.status, "unknown");
    const previousReason = previousStatus === "pending" ? "The last confirmed status remains pending." : `The last confirmed status was ${previousStatus}.`;
    const note = document.createElement("p");
    note.className = "field-note is-stale-note";
    note.textContent = previousReason;
    el.statusResult.appendChild(note);
    scheduleStatusRefresh(retryDelay);
  }
}

function clearStatusTimer() {
  if (statusState.timer !== null) {
    window.clearTimeout(statusState.timer);
    statusState.timer = null;
  }
}

function scheduleStatusRefresh(delay = STATUS_REFRESH_MS) {
  clearStatusTimer();
  if (!statusState.lastResult || statusState.lastResult.status !== "pending") return;
  statusState.timer = window.setTimeout(() => {
    statusState.timer = null;
    if (document.visibilityState === "visible" && statusState.credential && !statusState.checking) {
      checkStatus(true);
    } else if (statusState.lastResult && statusState.lastResult.status === "pending") {
      scheduleStatusRefresh();
    }
  }, Math.max(STATUS_REFRESH_MS, delay));
}

function normalizeCredential(value) {
  if (!value || typeof value !== "object" || !CLIENT_ID.test(value.client_id) || !validIdentifier(value.key_id, 128)) {
    throw new Error("credential file must contain client_id and key_id");
  }
  const seed = base64urlDecode(value.seed);
  if (seed.length !== 32) { seed.fill(0); throw new Error("credential seed must be exactly 32 bytes"); }
  return { clientId: value.client_id, keyId: value.key_id, seed };
}

async function loadStatusCredential(event) {
  const file = event.target.files && event.target.files[0];
  statusState.generation += 1;
  clearStatusTimer();
  if (statusState.abort) statusState.abort.abort();
  statusState.abort = null;
  statusState.checking = false;
  statusState.lastResult = null;
  statusState.phase = "empty";
  if (statusState.credential && statusState.credential.seed) statusState.credential.seed.fill(0);
  statusState.credential = null;
  el.statusCheck.disabled = true;
  el.statusRefresh.hidden = true;
  el.approvedConsole.hidden = true;
  el.statusIdentity.textContent = "No credential loaded.";
  clearResult(el.statusResult);
  setFieldError(el.statusFile, el.statusFileError, "");
  if (!file) {
    setPill(el.statusPill, "muted", "No file selected");
    return;
  }
  statusState.phase = "loading-file";
  setPill(el.statusPill, "degraded", "Reading file");
  renderResult(el.statusResult, "degraded", "Reading credential file…");
  const generation = statusState.generation;
  let normalized = null;
  try {
    let text = await file.text();
    if (generation !== statusState.generation) { text = ""; return; }
    const parsed = JSON.parse(text);
    text = "";
    normalized = normalizeCredential(parsed);
    parsed.seed = "";
    if (!ed || typeof ed.getPublicKey !== "function") throw new Error("Ed25519 support is unavailable");
    const verifying = await ed.getPublicKey(normalized.seed);
    if (generation !== statusState.generation) {
      normalized.seed.fill(0);
      return;
    }
    statusState.credential = {
      clientId: normalized.clientId,
      keyId: normalized.keyId,
      seed: normalized.seed,
      verifyingB64: base64urlEncode(verifying),
    };
    statusState.phase = "ready";
    el.statusIdentity.textContent = `Loaded ${normalized.clientId} · key ${normalized.keyId}.`;
    el.statusCheck.disabled = false;
    setPill(el.statusPill, "ok", "File loaded");
    renderResult(el.statusResult, "ok", "Credential ready for a status check.", [["Proof", "short-lived, status-only EdDSA proof"]]);
  } catch (error) {
    if (normalized?.seed) normalized.seed.fill(0);
    if (generation !== statusState.generation) return;
    statusState.phase = "error";
    statusState.credential = null;
    const message = error instanceof SyntaxError ? "The selected file is not valid JSON." : error instanceof Error ? error.message : "The credential file could not be read.";
    setFieldError(el.statusFile, el.statusFileError, message);
    setPill(el.statusPill, "refused", "Invalid file");
    renderResult(el.statusResult, "refused", "Credential file cannot be used.", [["Detail", message]]);
  }
}

function normalizeChallenge(data) {
  const value = unwrap(data);
  const challengeId = firstString(value && value.challenge_id, value && value.challengeId, value && value.id);
  const nonce = firstString(value && value.nonce, value && value.challenge_nonce);
  const audience = firstString(value && value.proof_audience, value && value.audience, value && value.status_audience);
  const proofType = firstString(value && value.proof_type, value && value.type);
  const expiryValue = value && (value.expires_at_unix_seconds ?? value.expires_at ?? value.exp);
  const expiresAt = typeof expiryValue === "number" ? expiryValue : typeof expiryValue === "string" && /^\d+$/.test(expiryValue) ? Number(expiryValue) : null;
  if (!challengeId || !nonce || !audience || proofType !== STATUS_PROOF_TYPE || !Number.isSafeInteger(expiresAt)) throw new Error("status challenge response is incomplete");
  return { challengeId, nonce, audience, proofType, expiresAt };
}

async function digestNonce(nonce) {
  const nonceBytes = base64urlDecode(nonce);
  const digest = await window.crypto.subtle.digest("SHA-256", nonceBytes);
  return base64urlEncode(new Uint8Array(digest));
}

async function signApplicantProof(challenge, credential) {
  const now = Math.floor(Date.now() / 1_000);
  const expires = Math.min(challenge.expiresAt, now + STATUS_MAX_SECONDS);
  if (expires <= now) throw new Error("status challenge expired before signing");
  const header = { alg: "EdDSA", typ: challenge.proofType, kid: credential.keyId };
  const nonceDigest = await digestNonce(challenge.nonce);
  const claims = {
    iss: credential.clientId,
    sub: credential.clientId,
    aud: challenge.audience,
    iat: now,
    exp: expires,
    jti: randomHex(16),
    challenge_id: challenge.challengeId,
    nonce_digest: nonceDigest,
    key_id: credential.keyId,
    verifying_key: credential.verifyingB64,
  };
  const input = `${base64urlEncode(new TextEncoder().encode(JSON.stringify(header)))}.${base64urlEncode(new TextEncoder().encode(JSON.stringify(claims)))}`;
  const signature = await ed.sign(new TextEncoder().encode(input), credential.seed);
  return `${input}.${base64urlEncode(signature)}`;
}

function normalizeStatus(data) {
  const value = unwrap(data);
  const status = firstString(value && value.status, value && value.decision, value && value.state);
  if (!status || !["pending", "approved", "refused", "expired"].includes(status)) throw new Error("status response is incomplete");
  return {
    status,
    requestId: firstString(value.request_id, value.requestId),
    applicationId: firstString(value.application_id, value.applicationId),
    reason: firstString(value.reason, value.decision_reason),
    expiresAt: value.expires_at_unix_seconds ?? value.expires_at ?? null,
    decidedAt: value.decided_at_unix_seconds ?? value.decided_at ?? null,
  };
}

function renderStatus(status, stale = false) {
  statusState.lastResult = status;
  statusState.phase = stale ? "stale" : status.status;
  const tone = status.status === "approved" ? "ok" : status.status === "refused" ? "refused" : "degraded";
  const rows = [];
  if (status.requestId) rows.push(["Request", status.requestId]);
  if (status.applicationId) rows.push(["Application", status.applicationId]);
  if (status.expiresAt) rows.push(["Expires", formatUnixTime(status.expiresAt)]);
  if (status.decidedAt) rows.push(["Decided", formatUnixTime(status.decidedAt)]);
  if (status.reason) rows.push(["Reason", status.reason]);
  if (status.status === "pending") rows.push(["Refresh", "while this page is visible in 30 seconds"]);
  const title = status.status === "approved"
    ? "Request approved."
    : status.status === "refused"
      ? "Request refused."
      : status.status === "expired"
        ? "Request expired."
        : "Request is pending operator review.";
  renderResult(el.statusResult, tone, title, rows);
  el.approvedConsole.hidden = status.status !== "approved";
  if (status.status === "refused") {
    const note = document.createElement("p");
    note.className = "field-note";
    note.textContent = "A new request needs a newly downloaded credential file and a fresh filing; this status proof cannot recover or alter the old request.";
    el.statusResult.appendChild(note);
  } else if (status.status === "expired") {
    const note = document.createElement("p");
    note.className = "field-note";
    note.textContent = "Generate and download a new credential, then file a new request. The old seed cannot be recovered.";
    el.statusResult.appendChild(note);
  } else if (status.status === "approved") {
    const note = document.createElement("p");
    note.className = "field-note";
    note.textContent = "Open the console and choose this same credential file. Approval never transfers the seed to the server.";
    el.statusResult.appendChild(note);
  }
  setPill(el.statusPill, tone, status.status);
  el.statusRefresh.hidden = status.status !== "pending";
  scheduleStatusRefresh();
}

function formatUnixTime(value) {
  const number = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(number) || number <= 0) return "not supplied";
  const date = new Date(number < 1e12 ? number * 1_000 : number);
  return Number.isNaN(date.valueOf()) ? "not supplied" : `${date.toISOString().slice(0, 19).replace("T", " ")}Z`;
}

async function checkStatus(automatic = false) {
  const credential = statusState.credential;
  if (!credential || statusState.checking || !ed || typeof ed.sign !== "function") return;
  if (automatic && document.visibilityState !== "visible") {
    scheduleStatusRefresh();
    return;
  }
  if (statusState.abort) statusState.abort.abort();
  const abort = new AbortController();
  statusState.abort = abort;
  statusState.checking = true;
  const generation = ++statusState.generation;
  el.statusCheck.disabled = true;
  el.statusRefresh.disabled = true;
  renderResult(el.statusResult, "degraded", automatic ? "Refreshing status…" : "Requesting a status challenge…");
  let challengeResult = await fetchJson("/join/status/challenge", {
    application_id: credential.clientId.slice("client-".length),
    key_id: credential.keyId,
    verifying_key: credential.verifyingB64,
  }, abort.signal);
  if (generation !== statusState.generation || challengeResult.aborted) return;
  if (challengeResult.network || !challengeResult.ok) {
    statusState.checking = false;
    const rows = challengeResult.network
      ? [["Detail", "The status service could not be reached."], ["Next", "Try again when the service is available."]]
      : challengeResult.status === 429
        ? [["Retry", `in about ${retryAfterSeconds(challengeResult, challengeResult.data)} seconds`], ...problemRows(challengeResult)]
        : problemRows(challengeResult);
    statusFailure(challengeResult.status === 429 ? "Status checks are temporarily rate limited." : "Status could not be verified.", rows, Boolean(statusState.lastResult), challengeResult.status === 429 ? retryAfterSeconds(challengeResult, challengeResult.data) * 1000 : STATUS_REFRESH_MS);
    el.statusCheck.disabled = false;
    el.statusRefresh.disabled = false;
    return;
  }
  let challenge;
  try {
    challenge = normalizeChallenge(challengeResult.data);
  } catch (error) {
    statusState.checking = false;
    statusFailure("Status challenge was invalid.", [["Detail", error instanceof Error ? error.message : "protocol error"]], Boolean(statusState.lastResult));
    el.statusCheck.disabled = false;
    el.statusRefresh.disabled = false;
    return;
  }
  let proof;
  try {
    proof = await signApplicantProof(challenge, credential);
  } catch (error) {
    if (generation !== statusState.generation) return;
    statusState.checking = false;
    statusFailure("Status proof could not be created.", [["Detail", error instanceof Error ? error.message : "browser signing error"]], Boolean(statusState.lastResult));
    el.statusCheck.disabled = false;
    el.statusRefresh.disabled = false;
    return;
  }
  if (generation !== statusState.generation) return;
  const result = await fetchJson("/join/status", {
    challenge_id: challenge.challengeId,
    proof,
  }, abort.signal);
  if (generation !== statusState.generation || result.aborted) return;
  statusState.checking = false;
  el.statusCheck.disabled = false;
  el.statusRefresh.disabled = false;
  if (result.network) {
    statusFailure("Status result is unknown.", [["Detail", "The status service could not be reached after the proof was sent."], ["Next", "Request a fresh challenge and try again."], ["Security", "This proof will not be reused."]], Boolean(statusState.lastResult));
    return;
  }
  if (!result.ok) {
    const rows = result.status === 429
      ? [["Retry", `in about ${retryAfterSeconds(result, result.data)} seconds`], ...problemRows(result)]
      : problemRows(result);
    statusFailure(result.status === 429 ? "Status checks are temporarily rate limited." : "Status could not be verified.", rows, Boolean(statusState.lastResult), result.status === 429 ? retryAfterSeconds(result, result.data) * 1000 : STATUS_REFRESH_MS);
    return;
  }
  try {
    const normalized = normalizeStatus(result.data);
    renderStatus(normalized);
  } catch (error) {
    statusFailure("Status response was invalid.", [["Detail", error instanceof Error ? error.message : "protocol error"]], Boolean(statusState.lastResult));
  }
}

function boot() {
  const secure = ed && typeof ed.getPublicKey === "function" && typeof ed.sign === "function" && window.crypto && window.crypto.subtle;
  if (!secure) {
    el.secureNote.hidden = false;
    el.generate.disabled = true;
    el.keyGenerate.disabled = true;
    el.statusCheck.disabled = true;
    renderResult(el.generateResult, "refused", "Key generation is unavailable.", [["Detail", "This page needs HTTPS or localhost plus the bundled Ed25519 implementation."]]);
  }
  el.generateForm.addEventListener("submit", generateKey);
  el.keyGenerate.addEventListener("click", generateKey);
  el.download.addEventListener("click", downloadCredential);
  el.requestForm.addEventListener("submit", submitRequest);
  el.newRequest.addEventListener("click", startNewRequest);
  el.application.addEventListener("input", () => { applicationOrKeyChanged(); updateSummary(); updatePreview(); });
  el.keyId.addEventListener("input", () => { applicationOrKeyChanged(); updateSummary(); updatePreview(); });
  el.contact.addEventListener("input", () => { updateSummary(); updatePreview(); });
  el.subjects.addEventListener("input", () => { updateSummary(); updatePreview(); });
  el.statusFile.addEventListener("change", loadStatusCredential);
  el.statusForm.addEventListener("submit", (event) => { event.preventDefault(); checkStatus(false); });
  el.statusRefresh.addEventListener("click", () => checkStatus(false));
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "visible" && statusState.lastResult && statusState.lastResult.status === "pending" && statusState.timer === null) scheduleStatusRefresh();
  });
  updateSummary();
  renderResult(el.statusResult, "degraded", "No status check yet.", [["Next", "Choose the downloaded credential file to begin."]]);
  updateControls();
  updateStepper();
}

boot();
