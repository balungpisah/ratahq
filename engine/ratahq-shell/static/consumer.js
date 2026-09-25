// Approved-consumer console: unlock with a credential file, sign one fresh
// client assertion per action (vendored noble-ed25519), and send each action
// with its assertion to POST /consumer/*.
//
// The seed never leaves this page: it is read from the chosen file into page
// memory, used only as noble's signing input, and never placed in the DOM or
// a request. Assertions expire in two minutes and are never reused, and the
// page keeps no storage: navigation forgets everything.

"use strict";

const ed = window.nobleEd25519;
const IDENT = /^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$/;

const el = {
  unlockForm: $("unlock-form"),
  file: $("consumer-file"),
  unlock: $("consumer-unlock"),
  lock: $("consumer-lock"),
  secureNote: $("consumer-secure-note"),
  clientId: $("consumer-client-id"),
  keyId: $("consumer-key-id"),
  unlockResult: $("consumer-unlock-result"),
  claimForm: $("claim-form"),
  claim: $("consumer-claim"),
  claimEpoch: $("consumer-claim-epoch"),
  claimGrant: $("consumer-claim-grant"),
  claimSubmit: $("consumer-claim-submit"),
  claimResult: $("consumer-claim-result"),
  eventForm: $("lifecycle-form"),
  event: $("consumer-event"),
  eventEpoch: $("consumer-event-epoch"),
  eventSubmit: $("consumer-event-submit"),
  eventResult: $("consumer-event-result"),
  projectionForm: $("projection-form"),
  subject: $("consumer-subject"),
  projectionGrant: $("consumer-projection-grant"),
  purpose: $("consumer-purpose"),
  recipient: $("consumer-recipient"),
  periodStart: $("consumer-period-start"),
  periodEnd: $("consumer-period-end"),
  projectionSubmit: $("consumer-projection-submit"),
  projectionResult: $("consumer-projection-result"),
  disputeForm: $("dispute-form"),
  disputeClaimId: $("consumer-claim-id"),
  disputeSubmit: $("consumer-dispute-submit"),
  disputeResult: $("consumer-dispute-result"),
};

function $(id) {
  return document.getElementById(id);
}

// Unlocked credential in page memory only. `seed` is the raw 32 bytes; it is
// noble's signing input and nothing else's.
const credential = {
  clientId: null,
  keyId: null,
  seed: null,
  audience: null,
};

const ACTION_SUBMITS = ["claimSubmit", "eventSubmit", "projectionSubmit", "disputeSubmit"];

function base64urlEncode(bytes) {
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

function base64urlDecode(text) {
  const padded = text.replaceAll("-", "+").replaceAll("_", "/").padEnd(Math.ceil(text.length / 4) * 4, "=");
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  return bytes;
}

function renderResult(node, tone, title, rows) {
  node.className = `result-panel is-${tone}`;
  node.innerHTML = "";
  const heading = document.createElement("p");
  heading.className = "result-head";
  const dot = document.createElement("span");
  dot.className = `status-dot is-${tone}`;
  dot.setAttribute("aria-hidden", "true");
  const text = document.createElement("span");
  text.textContent = title;
  heading.append(dot, text);
  node.appendChild(heading);
  if (rows && rows.length > 0) {
    const list = document.createElement("dl");
    list.className = "result-facts";
    for (const [term, value] of rows) {
      const dt = document.createElement("dt");
      dt.textContent = term;
      const dd = document.createElement("dd");
      dd.textContent = value;
      list.append(dt, dd);
    }
    node.appendChild(list);
  }
}

function validIdentifier(value, max) {
  return (
    typeof value === "string" &&
    value.length >= 1 &&
    value.length <= max &&
    IDENT.test(value)
  );
}

function randomHex(bytes) {
  const raw = new Uint8Array(bytes);
  window.crypto.getRandomValues(raw);
  return [...raw].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

// Byte-compatible with the Rust client's signed_assertion: field order is the
// contract, and every value here is ASCII so both serializers agree.
async function signAssertion() {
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
  const signingInput = `${base64urlEncode(new TextEncoder().encode(JSON.stringify(header)))}.${base64urlEncode(new TextEncoder().encode(JSON.stringify(claims)))}`;
  const signature = await ed.sign(new TextEncoder().encode(signingInput), credential.seed);
  return `${signingInput}.${base64urlEncode(signature)}`;
}

async function api(path, body) {
  let response;
  try {
    response = await fetch(path, {
      method: "POST",
      headers: { accept: "application/json", "content-type": "application/json" },
      body: JSON.stringify(body),
      cache: "no-store",
      credentials: "same-origin",
      redirect: "error",
    });
  } catch {
    return { ok: false, network: true, status: 0, data: null };
  }
  let data = null;
  try {
    const text = await response.text();
    data = text === "" ? null : JSON.parse(text);
  } catch {
    return { ok: false, network: false, status: response.status, data: null };
  }
  return { ok: response.ok, network: false, status: response.status, data };
}

function problemRows(result) {
  const data = result.data !== null && typeof result.data === "object" ? result.data : null;
  if (data === null) return [["HTTP status", String(result.status)]];
  return [
    ["Code", typeof data.code === "string" ? data.code : "unknown"],
    ["Detail", typeof data.detail === "string" ? data.detail : ""],
    ["Request", typeof data.request_id === "string" ? data.request_id : ""],
  ];
}

function setLocked(locked, note) {
  for (const name of ACTION_SUBMITS) el[name].disabled = locked;
  el.lock.disabled = locked;
  if (locked) {
    credential.clientId = null;
    credential.keyId = null;
    credential.seed = null;
    el.clientId.value = "";
    el.keyId.value = "";
    el.file.value = "";
    if (note) renderResult(el.unlockResult, "refused", note, []);
  }
}

async function fetchAudience() {
  try {
    const response = await fetch("/consumer/config", {
      headers: { accept: "application/json" },
      cache: "no-store",
      credentials: "same-origin",
      redirect: "error",
    });
    const data = await response.json();
    if (response.ok && data && typeof data.token_audience === "string") return data.token_audience;
  } catch {
    // Falls through to null below.
  }
  return null;
}

async function unlock(event) {
  event.preventDefault();
  const file = el.file.files && el.file.files[0];
  if (!file) {
    renderResult(el.unlockResult, "refused", "Choose a credential file first.", []);
    return;
  }
  if (file.size > 64 * 1024) {
    renderResult(el.unlockResult, "refused", "Credential file is too large.", [["Limit", "64 KiB"]]);
    return;
  }
  let parsed;
  try {
    parsed = JSON.parse(await file.text());
  } catch {
    renderResult(el.unlockResult, "refused", "Credential file is not JSON.", []);
    return;
  }
  const candidate = parsed !== null && typeof parsed === "object" ? parsed : null;
  const clientId = candidate !== null ? candidate.client_id : null;
  const keyId = candidate !== null ? candidate.key_id : null;
  const seedB64 = candidate !== null ? candidate.seed : null;
  if (!validIdentifier(clientId, 128) || !validIdentifier(keyId, 128) || typeof seedB64 !== "string") {
    renderResult(el.unlockResult, "refused", "Credential file is not the declared shape.", [
      ["Rule", "client_id and key_id identifiers plus a base64url seed"],
    ]);
    return;
  }
  let seed;
  try {
    seed = base64urlDecode(seedB64);
  } catch {
    renderResult(el.unlockResult, "refused", "Credential seed is not valid base64url.", []);
    return;
  }
  if (seed.length !== 32) {
    renderResult(el.unlockResult, "refused", "Credential seed is not 32 bytes.", []);
    return;
  }
  const audience = await fetchAudience();
  if (audience === null) {
    renderResult(el.unlockResult, "refused", "Console configuration is unreachable.", [
      ["Detail", "GET /consumer/config did not answer"],
    ]);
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
    setLocked(true);
    renderResult(el.unlockResult, "refused", "Signing failed.", [
      ["Detail", error instanceof Error ? error.message : String(error)],
    ]);
    return;
  }
  const result = await api("/consumer/verify", { client_id: clientId, client_assertion: assertion });
  if (!result.ok) {
    setLocked(true);
    if (result.network) {
      renderResult(el.unlockResult, "refused", "The shell is unreachable.", []);
    } else {
      renderResult(el.unlockResult, "refused", "This credential is not verified.", problemRows(result));
    }
    return;
  }
  el.clientId.value = clientId;
  el.keyId.value = keyId;
  for (const name of ACTION_SUBMITS) el[name].disabled = false;
  el.lock.disabled = false;
  const expires = result.data && typeof result.data.expires_at === "number" ? result.data.expires_at : null;
  renderResult(el.unlockResult, "ok", "Unlocked and verified.", [
    ["Client", clientId],
    ["Proof expires", expires === null ? "unknown" : new Date(expires * 1000).toISOString()],
    ["Note", "each action below signs its own fresh proof"],
  ]);
}

function lock() {
  setLocked(true, "Locked. The seed left page memory with the lock.");
}

function requireUnlocked() {
  return credential.seed !== null && credential.clientId !== null && credential.audience !== null;
}

async function signedBody(extra) {
  return {
    client_id: credential.clientId,
    client_assertion: await signAssertion(),
    ...extra,
  };
}

function parseJsonTextarea(node, label) {
  try {
    const value = JSON.parse(node.value);
    if (value === null || typeof value !== "object" || Array.isArray(value)) throw new Error("shape");
    return { value, error: null };
  } catch {
    return { value: null, error: `${label} is not a JSON object.` };
  }
}

function parseEpoch(node) {
  const epoch = Number(node.value);
  if (!Number.isInteger(epoch) || epoch < 1) return null;
  return epoch;
}

async function submitClaim(event) {
  event.preventDefault();
  if (!requireUnlocked()) return;
  const claim = parseJsonTextarea(el.claim, "Claim JSON");
  const epoch = parseEpoch(el.claimEpoch);
  const grant = el.claimGrant.value.trim();
  if (claim.error !== null || epoch === null || !validIdentifier(grant, 128)) {
    renderResult(el.claimResult, "refused", "The form is not complete.", [
      ["Claim", claim.error === null ? "valid JSON object" : claim.error],
      ["Epoch", epoch === null ? "must be an integer of at least 1" : String(epoch)],
      ["Grant", validIdentifier(grant, 128) ? grant : "must be an identifier of at most 128 characters"],
    ]);
    return;
  }
  const result = await api(
    "/consumer/typed-claims",
    await signedBody({
      claim: claim.value,
      expected_participation_epoch: epoch,
      owner_presentation_grant_id: grant,
    }),
  );
  if (!result.ok) {
    renderResult(el.claimResult, "refused", "The claim was refused.", problemRows(result));
    return;
  }
  renderResult(el.claimResult, "ok", "Claim submitted.", [
    ["Operation", result.data && result.data.result ? String(result.data.result.operation_id || "") : ""],
  ]);
}

async function submitEvent(event) {
  event.preventDefault();
  if (!requireUnlocked()) return;
  const parsed = parseJsonTextarea(el.event, "Event JSON");
  const epoch = parseEpoch(el.eventEpoch);
  if (parsed.error !== null || epoch === null) {
    renderResult(el.eventResult, "refused", "The form is not complete.", [
      ["Event", parsed.error === null ? "valid JSON object" : parsed.error],
      ["Epoch", epoch === null ? "must be an integer of at least 1" : String(epoch)],
    ]);
    return;
  }
  const result = await api(
    "/consumer/lifecycle-events",
    await signedBody({ event: parsed.value, expected_participation_epoch: epoch }),
  );
  if (!result.ok) {
    renderResult(el.eventResult, "refused", "The event was refused.", problemRows(result));
    return;
  }
  renderResult(el.eventResult, "ok", "Event submitted.", [
    ["Operation", result.data && result.data.result ? String(result.data.result.operation_id || "") : ""],
  ]);
}

async function readProjection(event) {
  event.preventDefault();
  if (!requireUnlocked()) return;
  const subject = el.subject.value.trim();
  const grant = el.projectionGrant.value.trim();
  const purpose = el.purpose.value.trim();
  const recipient = el.recipient.value.trim();
  const start = Number(el.periodStart.value);
  const end = Number(el.periodEnd.value);
  const periodOk =
    Number.isInteger(start) && Number.isInteger(end) && start >= 0 && end >= 0 && start <= end;
  if (
    subject === "" ||
    subject.length > 512 ||
    grant === "" ||
    purpose === "" ||
    recipient === "" ||
    !periodOk
  ) {
    renderResult(el.projectionResult, "refused", "The form is not complete.", [
      ["Rule", "subject plus grant, purpose, recipient, and an ordered period"],
    ]);
    return;
  }
  const result = await api(
    "/consumer/projection",
    await signedBody({
      subject,
      owner_presentation_grant_id: grant,
      purpose,
      recipient,
      period_starts_at_unix_seconds: start,
      period_ends_at_unix_seconds: end,
    }),
  );
  if (!result.ok) {
    renderResult(el.projectionResult, "refused", "The projection was refused.", problemRows(result));
    return;
  }
  renderResult(el.projectionResult, "ok", "Projection read.", [
    ["Body", JSON.stringify(result.data).slice(0, 480)],
  ]);
}

async function readDispute(event) {
  event.preventDefault();
  if (!requireUnlocked()) return;
  const claimId = el.disputeClaimId.value.trim();
  if (claimId === "" || claimId.length > 128) {
    renderResult(el.disputeResult, "refused", "Claim ID is not valid.", []);
    return;
  }
  const result = await api(
    "/consumer/dispute-state",
    await signedBody({ claim_id: claimId }),
  );
  if (!result.ok) {
    renderResult(el.disputeResult, "refused", "The dispute state was refused.", problemRows(result));
    return;
  }
  const state = result.data && typeof result.data === "object" ? result.data.state || result.data.status || "" : "";
  renderResult(el.disputeResult, "ok", "Dispute state read.", [["State", String(state)]]);
}

function boot() {
  if (!ed || typeof ed.sign !== "function" || !window.crypto || !window.crypto.subtle) {
    el.secureNote.hidden = false;
    el.unlock.disabled = true;
    setLocked(true);
    renderResult(el.unlockResult, "refused", "Signing is unavailable.", [
      ["Detail", "this page needs https (or localhost) plus the vendored ed25519 bundle"],
    ]);
    return;
  }
  el.unlockForm.addEventListener("submit", unlock);
  el.lock.addEventListener("click", lock);
  el.claimForm.addEventListener("submit", submitClaim);
  el.eventForm.addEventListener("submit", submitEvent);
  el.projectionForm.addEventListener("submit", readProjection);
  el.disputeForm.addEventListener("submit", readDispute);
  setLocked(true);
}

boot();
