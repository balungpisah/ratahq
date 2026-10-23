"use strict";

const DEMO = Object.freeze({
  grant: "owner-grant-local-demo",
  recipient: "context-local-demo",
  epoch: 1,
});

// A subject or actor left empty signals "supply the provisioned membership handle";
// hardcoding a demo alias produced claims that could never be admitted (the handle
// is an opaque per-deployment value the browser cannot know).
const EMPTY_HANDLE = "";

function currentHandle() {
  return elements.captureSubject ? elements.captureSubject.value.trim() : EMPTY_HANDLE;
}

const elements = {
  captureForm: document.getElementById("capture-form"),
  captureSubject: document.getElementById("capture-subject"),
  captureContext: document.getElementById("capture-context"),
  captureApply: document.getElementById("capture-apply"),
  captureExample: document.getElementById("capture-example"),
  captureExampleNote: document.getElementById("capture-example-note"),
  captureBody: document.getElementById("capture-body"),
  captureEpoch: document.getElementById("capture-epoch"),
  captureGrant: document.getElementById("capture-grant"),
  captureKey: document.getElementById("capture-key"),
  captureSubmit: document.getElementById("capture-submit"),
  captureLocalResult: document.getElementById("capture-local-result"),
  captureBindingsFile: document.getElementById("capture-bindings-file"),
  captureBindingsNote: document.getElementById("capture-bindings-note"),
  lifecycleForm: document.getElementById("lifecycle-form"),
  lifecycleBody: document.getElementById("lifecycle-body"),
  lifecycleKind: document.getElementById("lifecycle-kind"),
  lifecycleEpoch: document.getElementById("lifecycle-epoch"),
  lifecycleKey: document.getElementById("lifecycle-key"),
  lifecycleSubmit: document.getElementById("lifecycle-submit"),
  lifecycleLocalResult: document.getElementById("lifecycle-local-result"),
  lifecycleKindNote: document.getElementById("lifecycle-kind-note"),
  disputeForm: document.getElementById("dispute-form"),
  disputeClaimId: document.getElementById("dispute-claim-id"),
  disputeSubmit: document.getElementById("dispute-submit"),
  disputeSummary: document.getElementById("dispute-summary"),
  passportForm: document.getElementById("passport-form"),
  passportSubject: document.getElementById("passport-subject"),
  passportGrant: document.getElementById("passport-grant"),
  passportPurpose: document.getElementById("passport-purpose"),
  passportRecipient: document.getElementById("passport-recipient"),
  passportStartDate: document.getElementById("passport-start-date"),
  passportEndDate: document.getElementById("passport-end-date"),
  passportStart: document.getElementById("passport-start"),
  passportEnd: document.getElementById("passport-end"),
  passportCursor: document.getElementById("passport-cursor"),
  passportLimit: document.getElementById("passport-limit"),
  passportSubmit: document.getElementById("passport-submit"),
  passportPrevious: document.getElementById("passport-previous"),
  passportNext: document.getElementById("passport-next"),
  passportPageStatus: document.getElementById("passport-page-status"),
  passportResults: document.getElementById("passport-results"),
  exchangeState: document.getElementById("exchange-state"),
  exchangeStateLabel: document.getElementById("exchange-state-label"),
  exchangeOperation: document.getElementById("exchange-operation"),
  responseStatus: document.getElementById("response-status"),
  responseRequestId: document.getElementById("response-request-id"),
  responseIdempotency: document.getElementById("response-idempotency"),
  requestOutput: document.getElementById("request-output"),
  responseOutput: document.getElementById("response-output"),
  copyRequest: document.getElementById("copy-request"),
  downloadRequest: document.getElementById("download-request"),
  copyResponse: document.getElementById("copy-response"),
  downloadResponse: document.getElementById("download-response"),
};

const editorState = {
  captureDirty: false,
  lifecycleDirty: false,
  lastCaptureTemplate: null,
  lastLifecycleTemplate: null,
};

const IDEMPOTENCY_KEY_PATTERN = /^[A-Za-z0-9_-]{22,128}$/;
const mutationState = {
  capture: null,
  lifecycle: null,
};

const JOURNEY_INTENTS = new Set(["demo", "change", "inspect"]);
const journey = { intent: null, step: "chooser" };
// Step keys marked done as the session progresses ("demo.bindings",
// "change.send", "inspect.read", …). The workbench has no credential gate, so
// only todo/current/done states apply.
const journeyDone = new Set();

// Keep every rail query behind one helper so the controller degrades to a
// no-op if this file ever runs without a queryable DOM.
function journeyNodes(selector) {
  return typeof document.querySelectorAll === "function" ? [...document.querySelectorAll(selector)] : [];
}

function updateRail() {
  for (const button of journeyNodes(".rail-step")) {
    const key = button.dataset.goto || "";
    const done = journeyDone.has(key);
    const current = !done && journey.step === key;
    button.classList.toggle("is-done", done);
    button.classList.toggle("is-current", current);
    button.classList.toggle("is-todo", !done && !current);
    if (current) button.setAttribute("aria-current", "step");
    else button.removeAttribute("aria-current");
    const status = button.querySelector(".rail-step-status");
    if (status) status.textContent = done ? "✓" : "";
  }
  for (const item of journeyNodes(".rail-intent")) {
    const intent = item.dataset.intent || "";
    const expanded = intent === journey.intent;
    item.classList.toggle("is-active", expanded);
    const header = item.querySelector(".rail-intent-button");
    if (header) header.setAttribute("aria-expanded", expanded ? "true" : "false");
    const list = item.querySelector(".rail-steps");
    if (list) list.hidden = !expanded;
  }
}

function showPane(focus = true) {
  const key = journey.step;
  let pane = null;
  for (const section of journeyNodes(".journey-step")) {
    const active = section.dataset.step === key;
    section.hidden = !active;
    if (active) pane = section;
  }
  updateRail();
  if (!pane) return;
  pane.scrollIntoView({ behavior: "smooth", block: "start" });
  if (focus) {
    const heading = pane.querySelector("h2");
    if (heading && typeof heading.focus === "function") heading.focus();
  }
}

function goToStep(intent, key) {
  if (intent === null || JOURNEY_INTENTS.has(intent)) journey.intent = intent;
  journey.step = key;
  showPane();
}

function selectIntent(intent, focus = true) {
  if (!JOURNEY_INTENTS.has(intent)) return;
  journey.intent = intent;
  const steps = journeyNodes(`.rail-step[data-intent="${intent}"]`).map((button) => button.dataset.goto || "");
  journey.step = steps.find((key) => !journeyDone.has(key)) || steps[steps.length - 1] || "chooser";
  showPane(focus);
}

function markDone(key) {
  if (journeyDone.has(key)) return;
  journeyDone.add(key);
  updateRail();
}

function wireJourney() {
  for (const button of journeyNodes(".rail-step")) {
    button.addEventListener("click", () => goToStep(button.dataset.intent || null, button.dataset.goto || "chooser"));
  }
  for (const button of journeyNodes(".rail-intent-button")) {
    button.addEventListener("click", () => {
      const intent = button.closest(".rail-intent")?.dataset.intent || "";
      selectIntent(intent);
    });
  }
  for (const button of journeyNodes("[data-intent-pick]")) {
    button.addEventListener("click", () => selectIntent(button.dataset.intentPick));
  }
}

const exampleNotes = {
  community: "Human expression. A reaction records appreciation with direct vantage; it is testimony, not platform observation.",
  collaboration: "App observation. A witnessed task event states what the platform saw and preserves off-platform gaps.",
  marketplace: "Human expression. A negative delivery reaction remains an authorized signal; it is not silently dropped as low quality.",
  learning: "Self-declaration. The subject and actor match, making the source explicit without pretending independent verification.",
  credential: "Platform credential. Evidence links and claim text identify what the platform issued, not a globally verified qualification.",
  inference: "Declared inference. Basis, criteria, evidence, and inferred vantage keep interpretation separate from witnessed fact.",
};

function freshSuffix() {
  const bytes = new Uint8Array(8);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function freshIdempotencyKey() {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

function commonClaim(suffix, statementTime, period) {
  const subject = currentHandle();
  return {
    intended_use: "living_record",
    subject,
    recorded_at: statementTime,
    receipt: `receipt-demo-${suffix}`,
    context_ref: elements.captureContext ? elements.captureContext.value.trim() || DEMO.recipient : DEMO.recipient,
    contest_path: subject ? `demo://subjects/${subject}/cases/${suffix}` : "",
    sensitivity: "member-visible",
    period,
  };
}
function exampleClaim(name) {
  const suffix = freshSuffix();
  const statementDate = new Date(Date.now() - 60_000);
  const statementTime = statementDate.toISOString();
  const dayStart = Date.UTC(
    statementDate.getUTCFullYear(),
    statementDate.getUTCMonth(),
    statementDate.getUTCDate(),
  );
  const period = {
    from: new Date(dayStart).toISOString(),
    to: new Date(dayStart + 86_399_000).toISOString(),
  };
  const common = commonClaim(suffix, statementTime, period);
  const examples = {
    community: {
      ...common,
      signal_type: "community:appreciation/v1",
      category: "reaction",
      authority: "human",
      actor: currentHandle(),
      claim: "Alex's context note helped me make a safer decision.",
      value: {
        sentiment: "positive",
        response: "appreciation",
      },
      incentive_context: {
        mechanisms: ["relatedness", "meaning"],
        description: "The community invites acknowledgements after a decision note is used.",
      },
      evidence: ["demo://community/decision-notes/42"],
      entitlement: "member who used the cited note",
      vantage: "direct",
      known_gaps: "the response describes one member's experience",
      claimed_at: statementTime,
    },
    collaboration: {
      ...common,
      signal_type: "collaboration:task-completed/v1",
      category: "observation",
      authority: "app",
      actor: currentHandle(),
      claim: "Accessibility review checklist completed for release candidate 14.",
      value: {
        checklist_revision: "14",
        completed_items: 17,
        reopened_items: 2,
      },
      incentive_context: {
        mechanisms: ["accomplishment"],
        description: "Completion unlocks review but does not prove the quality of work outside the checklist.",
      },
      evidence: [
        "demo://collaboration/release-14/checklist",
        "demo://collaboration/release-14/review-log",
      ],
      entitlement: "workspace activity recorded by the collaboration platform",
      vantage: "witnessed",
      known_gaps: "offline review and uncaptured assistance are not observed",
      observed_at: statementTime,
    },
    marketplace: {
      ...common,
      signal_type: "marketplace:delivery-review/v1",
      category: "reaction",
      authority: "human",
      actor: currentHandle(),
      claim: "The delivery arrived, but two accessibility labels did not match the listing.",
      value: {
        sentiment: "negative",
        delivery_received: true,
        issue: "accessibility labels",
      },
      incentive_context: {
        mechanisms: ["ownership", "loss-avoidance"],
        description: "The marketplace requests a review after delivery and discloses that refunds may follow.",
      },
      evidence: ["demo://marketplace/orders/804/review"],
      entitlement: "recipient of the cited delivery",
      vantage: "direct",
      known_gaps: "the reviewer did not observe packing or transit",
      claimed_at: statementTime,
    },
    learning: {
      ...common,
      signal_type: "learning:self-declared-skill/v1",
      category: "self_declaration",
      authority: "human",
      actor: currentHandle(),
      claim: "I can facilitate a structured incident retrospective.",
      value: {
        skill: "incident retrospective facilitation",
        confidence: "practised-with-support",
      },
      incentive_context: {
        mechanisms: ["development"],
        description: "The learner records a capability to request practice opportunities.",
      },
      evidence: ["demo://learning/reflections/retrospective-03"],
      entitlement: "subject describing their own learning",
      vantage: "direct",
      known_gaps: "no independent assessor verified this declaration",
      claimed_at: statementTime,
    },
    credential: {
      ...common,
      signal_type: "learning:course-credential/v1",
      category: "credential",
      authority: "app",
      actor: currentHandle(),
      claim: "Learning Lab issued completion for the practical incident review course.",
      value: {
        course_revision: "2026.3",
        assessment: "completed",
      },
      evidence: [
        "demo://learning/credentials/incident-review-2026",
        "demo://learning/assessments/incident-review-2026",
      ],
      entitlement: "platform that issued the cited course credential",
      vantage: "witnessed",
      known_gaps: "RataHQ has not independently verified the issuer or course quality",
      observed_at: statementTime,
    },
    inference: {
      ...common,
      signal_type: "inference:follow-through-pattern/v1",
      category: "interpretation",
      authority: "app",
      actor: currentHandle(),
      claim: "Three cited collaboration records match the declared follow-through rule.",
      value: {
        matched_records: 3,
        rule_revision: "follow-through/v1",
      },
      incentive_context: {
        mechanisms: ["accomplishment"],
        description: "Source work may be shaped by visible completion cues; the method does not correct for that effect.",
      },
      evidence: [
        "demo://collaboration/releases/11",
        "demo://collaboration/releases/12",
        "demo://collaboration/releases/14",
      ],
      entitlement: "application of a disclosed method to records in this workspace",
      vantage: "inferred",
      basis: "three cited task observations in the authorized period",
      criteria: "a task is counted only when closed and not later revoked",
      known_gaps: "the small sample excludes off-platform work and task difficulty",
      claimed_at: statementTime,
    },
  };
  return examples[name] || examples.community;
}

function lifecycleRequest(targetClaimId, kind = "Dispute") {
  const suffix = freshSuffix();
  const reasons = {
    Withdrawal: "source withdrew the assertion",
    Correction: "source supplied a corrected claim",
    Supersession: "a later claim replaces this record",
    Dispute: "subject requested review of the claim",
    Revocation: "issuing authority revoked the record",
    Expiry: "declared validity period ended",
    Finality: "declared review completed",
  };
  return {
    event: {
      event_id: `event-demo-${kind.toLowerCase()}-${suffix}`,
      target_claim_id: targetClaimId || "",
      kind,
      actor: currentHandle(),
      reason: reasons[kind] || "lifecycle state changed",
      occurred_at_unix_seconds: Math.floor((Date.now() - 60_000) / 1000),
      // Correction describes a corrected version without replacing the target.
      // Supersession points at a later claim and therefore gets an explicit,
      // editable demo value instead of silently sending null.
      replacement_claim_id: kind === "Supersession" ? "claim-replacement-demo" : null,
    },
  };
}

function formatJson(value) {
  return JSON.stringify(value, null, 2);
}

function cloneJson(value) {
  return JSON.parse(JSON.stringify(value));
}

function freezeJson(value) {
  if (!value || typeof value !== "object" || Object.isFrozen(value)) return value;
  for (const child of Object.values(value)) freezeJson(child);
  return Object.freeze(value);
}

function prepareMutation(kind, logicalPayload, keyInput, label) {
  const fingerprint = JSON.stringify(logicalPayload);
  const existing = mutationState[kind];
  let key = keyInput.value;

  // A blank field after an unknown response still means "retry that exact
  // logical write". The stored record is the authority for both the key and
  // the bytes sent; a later edit deliberately starts a new write identity.
  if (existing && existing.fingerprint === fingerprint && (key === "" || key === existing.key)) {
    keyInput.value = existing.key;
    return existing;
  }

  if (key === "") {
    key = freshIdempotencyKey();
    keyInput.value = key;
  } else if (key !== key.trim() || !IDEMPOTENCY_KEY_PATTERN.test(key)) {
    showLocalError(label, "Idempotency key must be 22–128 characters of A–Z, a–z, 0–9, - or _.");
    keyInput.focus();
    return null;
  }

  // The previous key belongs to a different payload. Do not let an unchanged
  // visible key accidentally bind a new body to an old idempotency record.
  if (existing && existing.key === key && existing.fingerprint !== fingerprint) {
    key = freshIdempotencyKey();
    keyInput.value = key;
  }

  const payload = freezeJson({ ...cloneJson(logicalPayload), idempotency_key: key });
  const pending = { fingerprint, key, payload, status: "pending" };
  mutationState[kind] = pending;
  return pending;
}

function mutationOutcomeUnknown(exchange) {
  return exchange.kind === "network"
    || exchange.kind === "protocol"
    || exchange.status === 408
    || exchange.status === 429
    || (Number.isInteger(exchange.status) && exchange.status >= 500);
}

function settleMutation(kind, pending, status) {
  if (mutationState[kind] === pending) pending.status = status;
}

function syncPassportPeriod(claim, { force = false } = {}) {
  if (!claim || typeof claim.period !== "object" || claim.period === null) {
    return;
  }
  const start = Date.parse(claim.period.from);
  const end = Date.parse(claim.period.to);
  if (Number.isFinite(start) && Number.isFinite(end)) {
    if (force || elements.passportStart.value.trim() === "") {
      elements.passportStart.value = String(Math.floor(start / 1000));
      if (elements.passportStartDate) {
        elements.passportStartDate.value = unixSecondsToUTCDate(elements.passportStart.value) || "";
      }
    }
    if (force || elements.passportEnd.value.trim() === "") {
      elements.passportEnd.value = String(Math.floor(end / 1000));
      if (elements.passportEndDate) {
        elements.passportEndDate.value = unixSecondsToUTCDate(elements.passportEnd.value) || "";
      }
    }
    if (elements.passportStartDate && elements.passportStartDate.value === "") {
      elements.passportStartDate.value = unixSecondsToUTCDate(elements.passportStart.value) || "";
    }
    if (elements.passportEndDate && elements.passportEndDate.value === "") {
      elements.passportEndDate.value = unixSecondsToUTCDate(elements.passportEnd.value) || "";
    }
  }
}

function dateToUnixSeconds(value, endOfDay = false) {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    return null;
  }
  const [year, month, day] = value.split("-").map(Number);
  const millis = Date.UTC(
    year,
    month - 1,
    day,
    endOfDay ? 23 : 0,
    endOfDay ? 59 : 0,
    endOfDay ? 59 : 0,
  );
  const date = new Date(millis);
  if (
    date.getUTCFullYear() !== year
    || date.getUTCMonth() !== month - 1
    || date.getUTCDate() !== day
    || !Number.isSafeInteger(millis / 1000)
  ) {
    return null;
  }
  return millis / 1000;
}

function todayUTC(offsetDays = 0) {
  const now = new Date(Date.now());
  const start = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate()) + offsetDays * 86_400_000;
  return new Date(start).toISOString().slice(0, 10);
}

function unixSecondsToUTCDate(raw) {
  const value = typeof raw === "number" ? raw : Number(String(raw).trim());
  if (!Number.isSafeInteger(value) || value < 0) {
    return null;
  }
  const date = new Date(value * 1000);
  return Number.isFinite(date.getTime()) ? date.toISOString().slice(0, 10) : null;
}

function syncPassportDateToUnix(dateInput, unixInput, endOfDay) {
  if (!dateInput || !unixInput) return;
  const value = dateInput.value.trim();
  const seconds = value === "" ? null : dateToUnixSeconds(value, endOfDay);
  unixInput.value = seconds === null ? "" : String(seconds);
}

function syncPassportDateFromUnix(unixInput, dateInput) {
  if (!dateInput || !unixInput) return;
  const value = unixInput.value.trim();
  dateInput.value = value === "" ? "" : (unixSecondsToUTCDate(value) || "");
}

function initializePassportDateRange() {
  if (!elements.passportStart.value.trim() && elements.passportStartDate && !elements.passportStartDate.value) {
    elements.passportStartDate.value = todayUTC(-30);
    syncPassportDateToUnix(elements.passportStartDate, elements.passportStart, false);
  }
  if (!elements.passportEnd.value.trim() && elements.passportEndDate && !elements.passportEndDate.value) {
    elements.passportEndDate.value = todayUTC();
    syncPassportDateToUnix(elements.passportEndDate, elements.passportEnd, true);
  }
}

function loadCaptureExample() {
  const name = elements.captureExample.value;
  const claim = exampleClaim(name);
  elements.captureBody.value = formatJson(claim);
  elements.captureExampleNote.textContent = exampleNotes[name];
  editorState.captureDirty = false;
  editorState.lastCaptureTemplate = name;
  showInlineResult(elements.captureLocalResult, "", "Template loaded. Review the editable JSON before sending.");
  syncPassportPeriod(claim);
  markDone("demo.compose");
}

function showInlineResult(target, kind, message) {
  if (!target) return;
  target.className = `inline-result${kind ? ` is-${kind}` : " empty-state"}`;
  target.textContent = message;
}

function parseEditor(editor, label) {
  try {
    const value = JSON.parse(editor.value);
    if (value === null || typeof value !== "object" || Array.isArray(value)) {
      throw new Error(`${label} must be a JSON object`);
    }
    return value;
  } catch (error) {
    showLocalError(label, error instanceof Error ? error.message : "invalid JSON");
    editor.focus();
    return null;
  }
}

function parseInteger(input, label, minimum, maximum = Number.MAX_SAFE_INTEGER) {
  const raw = input.value.trim();
  if (raw === "") {
    showLocalError(label, "Enter a value; blank dates are not treated as Unix zero.");
    input.focus();
    return null;
  }
  const value = Number(raw);
  if (!Number.isSafeInteger(value) || value < minimum || value > maximum) {
    showLocalError(label, `Enter an integer from ${minimum} through ${maximum}.`);
    input.focus();
    return null;
  }
  return value;
}

function setExchangeState(kind, label, operation) {
  elements.exchangeState.className = `exchange-state is-${kind}`;
  elements.exchangeStateLabel.textContent = label;
  elements.exchangeOperation.textContent = operation;
  if (kind !== "loading" && kind !== "idle") markDone("demo.exchange");
}

function resetResponseMeta() {
  elements.responseStatus.textContent = "Not received";
  elements.responseRequestId.textContent = "Not available";
  elements.responseIdempotency.textContent = "Not available";
  setOutputControls(false, false);
}

function setOutputControls(requestReady, responseReady) {
  for (const button of [elements.copyRequest, elements.downloadRequest]) {
    if (button) button.disabled = !requestReady;
  }
  for (const button of [elements.copyResponse, elements.downloadResponse]) {
    if (button) button.disabled = !responseReady;
  }
}

function downloadText(filename, text) {
  const blob = new Blob([text], { type: "application/json;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 0);
}

async function copyText(text, button) {
  try {
    if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
      await navigator.clipboard.writeText(text);
    } else {
      const area = document.createElement("textarea");
      area.value = text;
      area.setAttribute("readonly", "");
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.select();
      document.execCommand("copy");
      area.remove();
    }
    const old = button.textContent;
    button.textContent = "Copied";
    setTimeout(() => { button.textContent = old; }, 1200);
  } catch {
    showInlineResult(elements.captureLocalResult, "error", "Clipboard access was unavailable. Use the focused raw output below.");
  }
}

function showLocalError(label, detail) {
  setExchangeState("error", "Local input error", label);
  resetResponseMeta();
  elements.requestOutput.textContent = "No request sent.";
  elements.responseOutput.textContent = detail;
  setOutputControls(false, true);
}

function requestText(method, path, payload) {
  const lines = [`${method} ${path}`];
  if (payload !== undefined) {
    lines.push("Content-Type: application/json", "", formatJson(payload));
  }
  return lines.join("\n");
}

async function performExchange(label, path, method, payload) {
  setExchangeState("loading", "Sending", label);
  resetResponseMeta();
  elements.requestOutput.textContent = requestText(method, path, payload);
  elements.responseOutput.textContent = "Waiting for the BFF response.";
  setOutputControls(true, false);

  let response;
  try {
    const init = { method, headers: { accept: "application/json" } };
    if (payload !== undefined) {
      init.headers["content-type"] = "application/json";
      init.body = JSON.stringify(payload);
    }
    response = await fetch(path, init);
  } catch (error) {
    const detail = error instanceof Error ? error.message : "request failed";
    setExchangeState("error", "Network error", label);
    elements.responseOutput.textContent = `No HTTP response received.\n${detail}`;
    setOutputControls(true, true);
    return { ok: false, kind: "network" };
  }

  const requestId = response.headers.get("x-request-id");
  const idempotencyKey = response.headers.get("idempotency-key");
  let text;
  try {
    text = await response.text();
  } catch (error) {
    const detail = error instanceof Error ? error.message : "response body could not be read";
    elements.responseStatus.textContent = `${response.status} ${response.statusText}`.trim();
    elements.responseRequestId.textContent = requestId || "Not provided";
    elements.responseIdempotency.textContent = idempotencyKey || "Not provided";
    elements.responseOutput.textContent = `HTTP response body was unavailable.\n${detail}`;
    setExchangeState("error", "Network error", label);
    setOutputControls(true, true);
    return {
      ok: false,
      kind: "network",
      status: response.status,
      requestId,
      idempotencyKey,
    };
  }
  let data = null;
  let jsonError = null;
  if (text !== "") {
    try {
      data = JSON.parse(text);
    } catch (error) {
      jsonError = error;
    }
  }

  elements.responseStatus.textContent = `${response.status} ${response.statusText}`.trim();
  elements.responseRequestId.textContent = requestId || "Not provided";
  elements.responseIdempotency.textContent = idempotencyKey || "Not provided";
  elements.responseOutput.textContent = data === null ? (text || "(empty response body)") : formatJson(data);
  setOutputControls(true, true);

  if (jsonError !== null || data === null) {
    setExchangeState("error", "Protocol error", label);
    return {
      ok: false,
      kind: "protocol",
      status: response.status,
      requestId,
      idempotencyKey,
    };
  }
  if (!response.ok) {
    setExchangeState("error", "Refused", `${label} returned HTTP ${response.status}`);
    return {
      ok: false,
      kind: "http",
      status: response.status,
      data,
      requestId,
      idempotencyKey,
    };
  }

  setExchangeState("success", "Succeeded", label);
  return {
    ok: true,
    status: response.status,
    data,
    requestId,
    idempotencyKey,
  };
}

async function withBusy(button, task, restoreEnabled = true) {
  button.disabled = true;
  button.setAttribute("aria-busy", "true");
  try {
    return await task();
  } finally {
    if (restoreEnabled) {
      button.disabled = false;
    }
    button.removeAttribute("aria-busy");
  }
}

function extractResult(data) {
  return data && typeof data === "object" && data.result && typeof data.result === "object"
    ? data.result
    : null;
}

function setLifecycleTarget(claimId, { force = false } = {}) {
  if (editorState.lifecycleDirty && !force) {
    showInlineResult(elements.lifecycleLocalResult, "degraded", "Lifecycle draft kept. Review the new claim ID and update your draft manually.");
    return false;
  }
  elements.lifecycleBody.value = formatJson(
    lifecycleRequest(claimId, elements.lifecycleKind.value),
  );
  editorState.lifecycleDirty = false;
  editorState.lastLifecycleTemplate = elements.lifecycleKind.value;
  return true;
}

// A provisioning bootstrap-summary carries the deployment bindings; loading one
// fills every form the values belong to so the consumer never transcribes them.
async function loadBindingsSummary(file) {
  let summary;
  try {
    summary = JSON.parse(await file.text());
  } catch {
    showLocalError("Provisioning summary", "The selected file is not valid JSON.");
    return;
  }
  if (typeof summary !== "object" || summary === null || Array.isArray(summary)) {
    showLocalError("Provisioning summary", "Expected a JSON object.");
    return;
  }
  const applied = [];
  const setField = (el, value, label) => {
    if (el && typeof value === "string" && value !== "") {
      el.value = value;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      if (!applied.includes(label)) applied.push(label);
    }
  };
  setField(elements.captureContext, summary.demo_context_ref, "context reference");
  setField(elements.captureGrant, summary.owner_presentation_grant_id, "owner presentation grant");
  setField(elements.passportGrant, summary.owner_presentation_grant_id, "owner presentation grant");
  setField(elements.passportPurpose, summary.demo_purpose, "purpose");
  setField(elements.passportRecipient, summary.demo_recipient, "recipient");
  if (Number.isSafeInteger(summary.expected_participation_epoch) && summary.expected_participation_epoch >= 1) {
    const epoch = String(summary.expected_participation_epoch);
    for (const el of [elements.captureEpoch, elements.lifecycleEpoch]) {
      if (el) { el.value = epoch; el.dispatchEvent(new Event("input", { bubbles: true })); }
    }
    applied.push("participation epoch");
  }
  const periodSet = [elements.passportStart, elements.passportEnd].every((el, i) => {
    const value = i === 0 ? summary.demo_period_starts_at_unix_seconds : summary.demo_period_ends_at_unix_seconds;
    if (!el || !Number.isSafeInteger(value) || value < 0) return false;
    el.value = String(value);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  });
  if (periodSet) {
    applied.push("passport period");
    // The required date inputs sync date→unix only; fill them directly so the
    // summary-loaded period is actually submittable.
    if (elements.passportStartDate) elements.passportStartDate.value = unixSecondsToUTCDate(elements.passportStart.value) || "";
    if (elements.passportEndDate) elements.passportEndDate.value = unixSecondsToUTCDate(elements.passportEnd.value) || "";
  }
  // demo_subject is a display alias ("subject-demo-alex"), not the membership handle;
  // resolve the 32-hex handle from demo_subject_handle, seeded_memberships, or a
  // legacy 32-hex demo_subject.
  const seededHandle = (() => {
    if (/^[0-9a-f]{32}$/.test(summary.demo_subject_handle || "")) {
      return summary.demo_subject_handle;
    }
    if (Array.isArray(summary.seeded_memberships)) {
      const hasAliasSubject =
        typeof summary.demo_subject === "string"
        && summary.demo_subject !== ""
        && !/^[0-9a-f]{32}$/.test(summary.demo_subject);
      const match = summary.seeded_memberships.find(
        (entry) =>
          entry
          && typeof entry === "object"
          && /^[0-9a-f]{32}$/.test(entry.handle || "")
          && (!summary.demo_application_id || entry.application === summary.demo_application_id)
          && (!summary.management_tenant_id || !entry.tenant || entry.tenant === summary.management_tenant_id)
          && (!hasAliasSubject || entry.subject === summary.demo_subject),
      );
      if (match) return match.handle;
    }
    if (/^[0-9a-f]{32}$/.test(summary.demo_subject || "")) {
      return summary.demo_subject;
    }
    return "";
  })();
  if (seededHandle !== "") {
    setField(elements.captureSubject, seededHandle, "membership handle");
    setField(elements.passportSubject, seededHandle, "membership handle");
  }
  const note = elements.captureBindingsNote;
  if (note) {
    if (!applied.length) {
      note.textContent = "No recognized bindings found in this file.";
    } else if (applied.includes("membership handle")) {
      note.textContent = `Loaded: ${applied.join(", ")}.`;
    } else {
      note.textContent = `Loaded: ${applied.join(", ")}. The membership handle still comes from provisioning output.`;
    }
  }
  if (applied.length) markDone("demo.bindings");
}

elements.captureBindingsFile?.addEventListener("change", (event) => {
  const file = event.target.files && event.target.files[0];
  if (file) void loadBindingsSummary(file);
});

function updateLifecycleGuidance() {
  if (!elements.lifecycleKindNote) return;
  const kind = elements.lifecycleKind.value;
  const guidance = {
    Correction: "Correction records a corrected version with replacement_claim_id set to null.",
    Supersession: "Supersession requires replacement_claim_id to name the later claim.",
    Dispute: "Dispute records a review request and leaves replacement_claim_id empty.",
    Finality: "Finality records completed review and leaves replacement_claim_id empty.",
    Withdrawal: "Withdrawal records a source withdrawal and leaves replacement_claim_id empty.",
    Revocation: "Revocation records issuer withdrawal and leaves replacement_claim_id empty.",
    Expiry: "Expiry records the end of a declared period and leaves replacement_claim_id empty.",
  };
  elements.lifecycleKindNote.textContent = guidance[kind] || "Choose a lifecycle transition.";
}

function validateLifecycleRequest(request) {
  const event = request && typeof request.event === "object" && request.event !== null
    ? request.event
    : null;
  if (!event) return "The editor must contain an event object.";
  if (typeof event.target_claim_id !== "string" || event.target_claim_id.trim() === "") {
    return "Enter the target claim ID before sending a lifecycle event.";
  }
  if (typeof event.event_id !== "string" || event.event_id.trim() === "") {
    return "Every lifecycle event needs an event_id.";
  }
  const allowedKinds = new Set(["Withdrawal", "Correction", "Supersession", "Dispute", "Revocation", "Expiry", "Finality"]);
  if (!allowedKinds.has(event.kind)) {
    return "Choose one of the seven supported lifecycle transitions.";
  }
  if (!Number.isSafeInteger(event.occurred_at_unix_seconds) || event.occurred_at_unix_seconds < 0) {
    return "occurred_at_unix_seconds must be a non-negative safe integer.";
  }
  const kind = event.kind;
  const replacement = event.replacement_claim_id;
  const replacementText = typeof replacement === "string" ? replacement.trim() : "";
  if (kind === "Correction" && replacement !== null && replacementText !== "") {
    return "Correction does not take a replacement claim ID; set replacement_claim_id to null.";
  }
  if (kind === "Supersession" && replacementText === "") {
    return "Supersession requires the replacement claim ID of the later record.";
  }
  if (kind !== "Correction" && kind !== "Supersession" && replacement !== null && replacementText !== "") {
    return `${kind || "This transition"} does not take a replacement claim ID; leave it empty.`;
  }
  return null;
}

elements.captureExample.addEventListener("change", () => {
  if (editorState.captureDirty && !window.confirm("Replace your edited claim with the selected template? Your current draft will be discarded.")) {
    elements.captureExample.value = editorState.lastCaptureTemplate || "community";
    return;
  }
  loadCaptureExample();
});

function applyCaptureBindings() {
  const parsed = (() => {
    try { return JSON.parse(elements.captureBody.value); } catch { return null; }
  })();
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    showLocalError("Capture", "Load a valid claim JSON object before applying bindings.");
    elements.captureBody.focus();
    return;
  }
  const subject = currentHandle();
  if (subject !== "") {
    parsed.subject = subject;
    if (typeof parsed.actor === "string") parsed.actor = subject;
    // Rebuild contest_path whenever it is empty or carries a stale/empty subject
    // segment; the /cases/ suffix is preserved from whatever was generated.
    if (typeof parsed.contest_path === "string") {
      const match = /^(demo:\/\/subjects\/)[^/]*(\/cases\/.+)$/.exec(parsed.contest_path);
      if (match) {
        parsed.contest_path = match[1] + subject + match[2];
      } else if (parsed.contest_path.trim() === "" && typeof parsed.receipt === "string") {
        const suffix = /^receipt-demo-([0-9a-f]+)$/.exec(parsed.receipt);
        if (suffix) parsed.contest_path = `demo://subjects/${subject}/cases/${suffix[1]}`;
      }
    }
  }
  const context = elements.captureContext ? elements.captureContext.value.trim() : "";
  if (context !== "") parsed.context_ref = context;
  elements.captureBody.value = JSON.stringify(parsed, null, 2);
  editorState.captureDirty = true;
  markDone("demo.bindings");
  goToStep("demo", "demo.compose");
}

elements.captureApply?.addEventListener("click", applyCaptureBindings);

elements.lifecycleKind.addEventListener("change", () => {
  if (editorState.lifecycleDirty && !window.confirm("Replace your edited lifecycle draft with the selected transition template? Your current draft will be discarded.")) {
    elements.lifecycleKind.value = editorState.lastLifecycleTemplate || "Dispute";
    updateLifecycleGuidance();
    return;
  }
  updateLifecycleGuidance();
  setLifecycleTarget(elements.disputeClaimId.value.trim());
});
elements.captureBody.addEventListener("input", () => { editorState.captureDirty = true; });
elements.lifecycleBody.addEventListener("input", () => { editorState.lifecycleDirty = true; });
elements.captureForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const claim = parseEditor(elements.captureBody, "Claim JSON");
  const epoch = parseInteger(elements.captureEpoch, "Expected participation epoch", 1);
  if (claim === null || epoch === null) {
    return;
  }
  // Warn on fields that are present-but-empty (the service refusal class);
  // absent keys are legal. The exchange still fires — a refused response is itself
  // the teaching moment on this surface.
  const emptyFields = ["subject", "actor", "context_ref", "claim"].filter(
    (field) => typeof claim[field] === "string" && claim[field].trim() === "",
  );
  if (emptyFields.length > 0) {
    elements.captureLocalResult.textContent = `Empty required fields: ${emptyFields.join(", ")} — the service will refuse; fill them in the bindings step or the JSON first.`;
  }
  const logicalPayload = {
    claim,
    expected_participation_epoch: epoch,
    owner_presentation_grant_id: elements.captureGrant.value.trim(),
  };
  const pending = prepareMutation("capture", logicalPayload, elements.captureKey, "Capture idempotency key");
  if (!pending) return;

  void withBusy(elements.captureSubmit, async () => {
    const exchange = await performExchange(
      "Submit typed contribution signal",
      "/demo/contribution/typed-claims",
      "POST",
      pending.payload,
    );
    goToStep("demo", "demo.result");
    if (!exchange.ok) {
      const unknown = mutationOutcomeUnknown(exchange);
      settleMutation("capture", pending, unknown ? "unknown" : "refused");
      showInlineResult(
        elements.captureLocalResult,
        unknown ? "degraded" : "error",
        unknown
          ? (exchange.kind === "network"
            ? "No response received. The outcome is unknown; the idempotency key is retained for reconciliation or a safe retry."
            : "The response was not definitive. The outcome may be unknown; the idempotency key is retained for reconciliation or a safe retry.")
          : `Signal was not admitted${exchange.status ? ` (HTTP ${exchange.status})` : ""}. Review the Exchange response; your draft is preserved.`,
      );
      return;
    }
    const result = extractResult(exchange.data);
    if (!result) {
      settleMutation("capture", pending, "unknown");
      setExchangeState("error", "Protocol error", "Typed-claim response has no result object");
      showInlineResult(elements.captureLocalResult, "error", "The server response had no typed result. The request may have committed; reconcile it before retrying.");
      return;
    }
    settleMutation("capture", pending, "committed");
    markDone("demo.send");
    markDone("demo.result");
    showInlineResult(
      elements.captureLocalResult,
      "ok",
      `Signal admitted${result.claim_id ? ` · claim ${result.claim_id}` : ""}${result.state ? ` · ${result.state}` : ""}${result.participation_epoch ? ` · epoch ${result.participation_epoch}` : ""}${result.operation_id ? ` · operation ${result.operation_id}` : ""}.`,
    );
    if (typeof result.claim_id === "string") {
      elements.disputeClaimId.value = result.claim_id;
      setLifecycleTarget(result.claim_id);
      markDone("change.target");
    }
    if (Number.isSafeInteger(result.participation_epoch) && result.participation_epoch > 0) {
      elements.captureEpoch.value = String(result.participation_epoch);
      elements.lifecycleEpoch.value = String(result.participation_epoch);
    }
    if (typeof claim.subject === "string" && elements.passportSubject.value.trim() === "") {
      elements.passportSubject.value = claim.subject;
    }
    if (elements.passportGrant.value.trim() === "") {
      elements.passportGrant.value = elements.captureGrant.value.trim();
    }
    if (typeof claim.context_ref === "string" && elements.passportRecipient.value.trim() === "") {
      elements.passportRecipient.value = claim.context_ref;
    }
  });
});

elements.lifecycleForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const upstreamRequest = parseEditor(elements.lifecycleBody, "Lifecycle request JSON");
  const epoch = parseInteger(elements.lifecycleEpoch, "Expected participation epoch", 1);
  if (upstreamRequest === null || epoch === null) {
    return;
  }
  const lifecycleError = validateLifecycleRequest(upstreamRequest);
  if (lifecycleError !== null) {
    showInlineResult(elements.lifecycleLocalResult, "error", lifecycleError);
    elements.lifecycleBody.focus();
    return;
  }
  markDone("change.compose");
  const logicalPayload = {
    event: upstreamRequest,
    expected_participation_epoch: epoch,
  };
  const pending = prepareMutation("lifecycle", logicalPayload, elements.lifecycleKey, "Lifecycle idempotency key");
  if (!pending) return;

  void withBusy(elements.lifecycleSubmit, async () => {
    const exchange = await performExchange(
      "Submit contribution lifecycle event",
      "/demo/contribution/lifecycle-events",
      "POST",
      pending.payload,
    );
    goToStep("change", "change.result");
    if (!exchange.ok) {
      const unknown = mutationOutcomeUnknown(exchange);
      settleMutation("lifecycle", pending, unknown ? "unknown" : "refused");
      showInlineResult(
        elements.lifecycleLocalResult,
        unknown ? "degraded" : "error",
        unknown
          ? (exchange.kind === "network"
            ? "No response received. The lifecycle outcome is unknown; the idempotency key is retained for reconciliation or a safe retry."
            : "The lifecycle response was not definitive. The outcome may be unknown; the idempotency key is retained for reconciliation or a safe retry.")
          : `Lifecycle event was refused${exchange.status ? ` (HTTP ${exchange.status})` : ""}. Your draft is preserved.`,
      );
      return;
    }
    const result = extractResult(exchange.data);
    if (!result) {
      settleMutation("lifecycle", pending, "unknown");
      showInlineResult(elements.lifecycleLocalResult, "error", "The successful response did not match the lifecycle result contract. Reconcile before retrying.");
      setExchangeState("error", "Protocol error", "Lifecycle response has no result object");
      return;
    }
    settleMutation("lifecycle", pending, "committed");
    markDone("change.send");
    markDone("change.result");
    if (typeof result.claim_id === "string") {
      elements.disputeClaimId.value = result.claim_id;
    }
    if (Number.isSafeInteger(result.participation_epoch) && result.participation_epoch > 0) {
      elements.captureEpoch.value = String(result.participation_epoch);
      elements.lifecycleEpoch.value = String(result.participation_epoch);
    }
    showInlineResult(elements.lifecycleLocalResult, "ok", `Lifecycle event admitted${result.event_id ? ` · event ${result.event_id}` : ""}. Claim ${String(result.claim_id || "unknown")} is ${String(result.state || "state unavailable")}${result.operation_id ? ` · operation ${result.operation_id}` : ""}.`);
    elements.disputeSummary.className = "inline-result";
    elements.disputeSummary.textContent = `Lifecycle event admitted. Claim ${String(result.claim_id || "unknown")} is ${String(result.state || "state unavailable")}.`;
    editorState.lifecycleDirty = false;
  });
});

elements.disputeClaimId?.addEventListener("change", () => {
  if (elements.disputeClaimId.value.trim() !== "") markDone("change.target");
});

elements.disputeForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const claimId = elements.disputeClaimId.value.trim();
  const path = `/demo/contribution/claims/${encodeURIComponent(claimId)}/dispute-state`;
  void withBusy(elements.disputeSubmit, async () => {
    const exchange = await performExchange("Read dispute state", path, "GET");
    if (!exchange.ok) {
      elements.disputeSummary.className = "inline-result is-error";
      elements.disputeSummary.textContent = `State read failed${exchange.status ? ` with HTTP ${exchange.status}` : ""}. See the exchange response.`;
      return;
    }
    const data = exchange.data;
    if (!data || typeof data !== "object" || typeof data.state !== "string") {
      elements.disputeSummary.className = "inline-result is-error";
      elements.disputeSummary.textContent = "The successful response did not match the dispute-state contract.";
      setExchangeState("error", "Protocol error", "Dispute-state response shape is invalid");
      return;
    }
    elements.disputeSummary.className = "inline-result";
    elements.disputeSummary.textContent = `Claim ${String(data.claim_id || claimId)} is ${data.state}. Participation epoch ${String(data.participation_epoch || "unavailable")}.`;
    markDone("change.dispute");
    if (claimId !== "") markDone("change.target");
    if (Number.isSafeInteger(data.participation_epoch) && data.participation_epoch > 0) {
      elements.captureEpoch.value = String(data.participation_epoch);
      elements.lifecycleEpoch.value = String(data.participation_epoch);
    }
  });
});

let passportHistory = [];
let passportNextCursor = null;
let passportCurrentCursor = "";
let passportRangeLastEdited = null;

function passportPath() {
  const subject = elements.passportSubject.value.trim();
  const editedDate = passportRangeLastEdited === elements.passportStartDate
    ? { input: elements.passportStartDate, label: "Passport period start", endOfDay: false }
    : passportRangeLastEdited === elements.passportEndDate
      ? { input: elements.passportEndDate, label: "Passport period end", endOfDay: true }
      : null;
  if (editedDate && dateToUnixSeconds(editedDate.input?.value || "", editedDate.endOfDay) === null) {
    showLocalError(editedDate.label, `Choose a valid UTC ${editedDate.endOfDay ? "end" : "start"} date.`);
    editedDate.input?.focus();
    return null;
  }
  const start = parseInteger(elements.passportStart, "Passport period start", 0);
  const end = parseInteger(elements.passportEnd, "Passport period end", 0);
  const limit = elements.passportLimit.value.trim() === ""
    ? null
    : parseInteger(elements.passportLimit, "Passport page limit", 1, 200);
  if (start === null || end === null || (elements.passportLimit.value.trim() !== "" && limit === null)) {
    return null;
  }
  const startDate = dateToUnixSeconds(elements.passportStartDate?.value || "");
  const endDate = dateToUnixSeconds(elements.passportEndDate?.value || "", true);
  if (startDate === null) {
    showLocalError("Passport period start", "Choose a valid UTC start date.");
    elements.passportStartDate?.focus();
    return null;
  }
  if (endDate === null) {
    showLocalError("Passport period end", "Choose a valid UTC end date.");
    elements.passportEndDate?.focus();
    return null;
  }
  if (startDate > endDate) {
    showLocalError("Passport period", "The start date must not be after the end date.");
    elements.passportEndDate?.focus();
    return null;
  }
  if (start > end) {
    showLocalError("Passport period", "The start must not be after the end.");
    elements.passportEnd.focus();
    return null;
  }
  const query = new URLSearchParams({
    owner_presentation_grant_id: elements.passportGrant.value.trim(),
    purpose: elements.passportPurpose.value,
    recipient: elements.passportRecipient.value.trim(),
    period_starts_at_unix_seconds: String(start),
    period_ends_at_unix_seconds: String(end),
  });
  const cursor = elements.passportCursor.value.trim();
  if (cursor !== "") {
    query.set("after_claim_id", cursor);
  }
  if (limit !== null) {
    query.set("limit", String(limit));
  }
  return `/demo/passport/subjects/${encodeURIComponent(subject)}/projection?${query.toString()}`;
}

function appendText(parent, tag, text, className) {
  const child = document.createElement(tag);
  child.textContent = text;
  if (className) {
    child.className = className;
  }
  parent.appendChild(child);
  return child;
}

function provenanceValue(value) {
  if (value === undefined || value === null || value === "") {
    return "not declared";
  }
  return typeof value === "string" ? value : JSON.stringify(value);
}

function renderPassport(data) {
  if (
    !data ||
    typeof data !== "object" ||
    !Array.isArray(data.signals) ||
    !data.counts_by_type ||
    typeof data.counts_by_type !== "object" ||
    (data.next_cursor !== null && typeof data.next_cursor !== "string")
  ) {
    elements.passportResults.className = "passport-results empty-state is-error";
    elements.passportResults.textContent = "The successful response did not match the Passport page contract. Inspect the raw response in Exchange.";
    setExchangeState("error", "Protocol error", "Passport response shape is invalid");
    resetPassportPagination("No Passport page loaded. Cursor state was reset after the invalid response.");
    return false;
  }

  elements.passportResults.className = "passport-results";
  elements.passportResults.replaceChildren();

  const overview = document.createElement("div");
  overview.className = "passport-overview";
  const scope = document.createElement("div");
  appendText(scope, "h3", String(data.subject || elements.passportSubject.value.trim()));
  appendText(
    scope,
    "p",
    `${String(data.purpose || elements.passportPurpose.value)} for ${String(data.recipient || elements.passportRecipient.value.trim())}`,
  );
  appendText(
    scope,
    "p",
    `${data.signals.length} signal${data.signals.length === 1 ? "" : "s"} on this page. Counts cover the full authorized selection and are not a ranking.`,
  );
  if (Array.isArray(data.coverage_states)) {
    appendText(scope, "p", `Coverage states: ${data.coverage_states.length > 0 ? data.coverage_states.join(", ") : "none declared"}`);
  }
  overview.appendChild(scope);

  const counts = document.createElement("dl");
  counts.className = "count-list";
  const countEntries = Object.entries(data.counts_by_type).sort(([left], [right]) => left.localeCompare(right));
  if (countEntries.length === 0) {
    const row = document.createElement("div");
    appendText(row, "dt", "No matching signal counts");
    counts.appendChild(row);
  } else {
    for (const [signalType, value] of countEntries) {
      const row = document.createElement("div");
      appendText(row, "dt", signalType);
      appendText(row, "dd", `active ${String(value && value.active !== undefined ? value.active : 0)}`);
      appendText(row, "dd", `disputed ${String(value && value.disputed !== undefined ? value.disputed : 0)}`);
      counts.appendChild(row);
    }
  }
  overview.appendChild(counts);
  elements.passportResults.appendChild(overview);

  if (data.signals.length === 0) {
    appendText(
      elements.passportResults,
      "div",
      "No authorized supplied records matched this page. This does not assert inactivity or a complete dossier.",
      "empty-state",
    );
  } else {
    const signals = document.createElement("div");
    signals.className = "signals";
    data.signals.forEach((entry, index) => {
      const claim = entry && typeof entry.claim === "object" && entry.claim !== null ? entry.claim : {};
      const envelope = claim.envelope && typeof claim.envelope === "object" ? claim.envelope : {};
      const article = document.createElement("article");
      article.className = "signal";

      const header = document.createElement("header");
      header.className = "signal-header";
      const title = document.createElement("div");
      appendText(title, "h3", provenanceValue(claim.signal_type));
      appendText(
        title,
        "p",
        `Claim ${provenanceValue(claim.claim_id)} · category ${provenanceValue(claim.category)} · evidence ${provenanceValue(claim.evidence_kind)}`,
      );
      if (typeof claim.claim_text === "string") {
        appendText(title, "p", claim.claim_text);
      }
      header.appendChild(title);
      const state = provenanceValue(entry && entry.state);
      const badge = appendText(header, "span", `${state}${entry && entry.finalized ? " · finalized" : ""}`, "state-badge");
      if (state.toLowerCase() === "disputed") {
        badge.classList.add("is-disputed");
      }
      article.appendChild(header);

      const provenance = document.createElement("dl");
      provenance.className = "provenance-grid";
      const provenanceItems = [
        ["Origin", claim.origin],
        ["Witness source", envelope.witness_source],
        ["Actor", envelope.actor],
        ["Context", envelope.activity_context],
        ["Known gaps", envelope.known_gaps],
        ["Evidence", envelope.evidence_uris],
      ];
      for (const [label, value] of provenanceItems) {
        const item = document.createElement("div");
        appendText(item, "dt", label);
        appendText(item, "dd", provenanceValue(value));
        provenance.appendChild(item);
      }
      article.appendChild(provenance);

      const details = document.createElement("details");
      const summary = document.createElement("summary");
      summary.textContent = `Raw signal and provenance ${index + 1}`;
      details.appendChild(summary);
      appendText(details, "pre", formatJson(entry));
      article.appendChild(details);
      signals.appendChild(article);
    });
    elements.passportResults.appendChild(signals);
  }

  passportNextCursor = data.next_cursor;
  elements.passportNext.disabled = passportNextCursor === null;
  elements.passportPrevious.disabled = passportHistory.length === 0;
  elements.passportPageStatus.textContent = `After cursor: ${passportCurrentCursor || "start"} · next cursor: ${passportNextCursor || "none"}`;
  return true;
}

function resetPassportPagination(message = "No Passport page loaded.") {
  passportHistory = [];
  passportCurrentCursor = "";
  passportNextCursor = null;
  elements.passportCursor.value = "";
  elements.passportPrevious.disabled = true;
  elements.passportNext.disabled = true;
  elements.passportPageStatus.textContent = message;
}

async function fetchPassportPage() {
  const path = passportPath();
  if (path === null) {
    resetPassportPagination("No Passport page loaded. Cursor state was reset after invalid filters.");
    return false;
  }
  const exchange = await performExchange("Fetch owner-presented Passport page", path, "GET");
  if (!exchange.ok) {
    elements.passportResults.className = "passport-results empty-state is-error";
    elements.passportResults.textContent = `Passport request failed${exchange.status ? ` with HTTP ${exchange.status}` : ""}. Inspect the Exchange response; no result page was rendered.`;
    // A failed page is not the page represented by the old cursor. Clear every
    // cursor datum together so status text and buttons cannot describe stale data.
    resetPassportPagination("No Passport page loaded. Cursor state was reset after the failed request.");
    return false;
  }
  const rendered = renderPassport(exchange.data);
  if (rendered) {
    markDone("inspect.scope");
    markDone("inspect.read");
    goToStep("inspect", "inspect.read");
  }
  return rendered;
}

elements.passportForm.addEventListener("submit", (event) => {
  event.preventDefault();
  passportHistory = [];
  passportCurrentCursor = elements.passportCursor.value.trim();
  void withBusy(elements.passportSubmit, fetchPassportPage);
});

elements.passportStartDate?.addEventListener("input", () => {
  passportRangeLastEdited = elements.passportStartDate;
  syncPassportDateToUnix(elements.passportStartDate, elements.passportStart, false);
});
elements.passportStartDate?.addEventListener("change", () => {
  passportRangeLastEdited = elements.passportStartDate;
  syncPassportDateToUnix(elements.passportStartDate, elements.passportStart, false);
});
elements.passportEndDate?.addEventListener("input", () => {
  passportRangeLastEdited = elements.passportEndDate;
  syncPassportDateToUnix(elements.passportEndDate, elements.passportEnd, true);
});
elements.passportEndDate?.addEventListener("change", () => {
  passportRangeLastEdited = elements.passportEndDate;
  syncPassportDateToUnix(elements.passportEndDate, elements.passportEnd, true);
});
elements.passportStart?.addEventListener("input", () => {
  passportRangeLastEdited = elements.passportStart;
  syncPassportDateFromUnix(elements.passportStart, elements.passportStartDate);
});
elements.passportEnd?.addEventListener("input", () => {
  passportRangeLastEdited = elements.passportEnd;
  syncPassportDateFromUnix(elements.passportEnd, elements.passportEndDate);
});

elements.passportNext.addEventListener("click", () => {
  if (passportNextCursor === null) {
    return;
  }
  const previousCursor = passportCurrentCursor;
  const nextCursor = passportNextCursor;
  void withBusy(elements.passportNext, async () => {
    passportHistory.push(previousCursor);
    passportCurrentCursor = nextCursor;
    elements.passportCursor.value = nextCursor;
    const ok = await fetchPassportPage();
    if (!ok) {
      // fetchPassportPage resets every cursor datum on failure. Do not restore
      // the page-2 cursor here or the UI will claim it reset while retaining a
      // stale cursor that can silently skip records on the next request.
      resetPassportPagination("No Passport page loaded. Cursor state was reset after the failed request.");
    }
  }, false);
});

elements.passportPrevious.addEventListener("click", () => {
  if (passportHistory.length === 0) {
    return;
  }
  const previousCursor = passportHistory.pop();
  passportCurrentCursor = previousCursor;
  elements.passportCursor.value = previousCursor;
  void withBusy(elements.passportPrevious, async () => {
    const ok = await fetchPassportPage();
    if (!ok) {
      resetPassportPagination("No Passport page loaded. Cursor state was reset after the failed request.");
    }
    elements.passportPrevious.disabled = passportHistory.length === 0;
  }, false);
});

elements.copyRequest?.addEventListener("click", () => copyText(elements.requestOutput.textContent, elements.copyRequest));
elements.copyResponse?.addEventListener("click", () => copyText(elements.responseOutput.textContent, elements.copyResponse));
elements.downloadRequest?.addEventListener("click", () => downloadText("ratahq-request.json", elements.requestOutput.textContent));
elements.downloadResponse?.addEventListener("click", () => downloadText("ratahq-response.json", elements.responseOutput.textContent));

initializePassportDateRange();
loadCaptureExample();
elements.captureEpoch.value = String(DEMO.epoch);
elements.lifecycleEpoch.value = String(DEMO.epoch);
elements.captureGrant.value = DEMO.grant;
elements.passportGrant.value = DEMO.grant;
elements.passportSubject.value = currentHandle();
elements.passportRecipient.value = DEMO.recipient;
setLifecycleTarget("");
updateLifecycleGuidance();
wireJourney();
updateRail();
