"use strict";

const DEMO = Object.freeze({
  subject: "subject-demo-alex",
  grant: "owner-grant-local-demo",
  recipient: "context-local-demo",
  epoch: 1,
});

const elements = {
  captureForm: document.getElementById("capture-form"),
  captureExample: document.getElementById("capture-example"),
  captureExampleNote: document.getElementById("capture-example-note"),
  captureBody: document.getElementById("capture-body"),
  captureEpoch: document.getElementById("capture-epoch"),
  captureGrant: document.getElementById("capture-grant"),
  captureKey: document.getElementById("capture-key"),
  captureSubmit: document.getElementById("capture-submit"),
  lifecycleForm: document.getElementById("lifecycle-form"),
  lifecycleBody: document.getElementById("lifecycle-body"),
  lifecycleKind: document.getElementById("lifecycle-kind"),
  lifecycleEpoch: document.getElementById("lifecycle-epoch"),
  lifecycleKey: document.getElementById("lifecycle-key"),
  lifecycleSubmit: document.getElementById("lifecycle-submit"),
  disputeForm: document.getElementById("dispute-form"),
  disputeClaimId: document.getElementById("dispute-claim-id"),
  disputeSubmit: document.getElementById("dispute-submit"),
  disputeSummary: document.getElementById("dispute-summary"),
  passportForm: document.getElementById("passport-form"),
  passportSubject: document.getElementById("passport-subject"),
  passportGrant: document.getElementById("passport-grant"),
  passportPurpose: document.getElementById("passport-purpose"),
  passportRecipient: document.getElementById("passport-recipient"),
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
};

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
function commonClaim(suffix, statementTime, period) {
  return {
    intended_use: "living_record",
    subject: DEMO.subject,
    recorded_at: statementTime,
    receipt: `receipt-demo-${suffix}`,
    context_ref: DEMO.recipient,
    contest_path: `demo://subjects/${DEMO.subject}/cases/${suffix}`,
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
      actor: "subject-demo-morgan",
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
      actor: DEMO.subject,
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
      actor: "subject-demo-samira",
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
      actor: DEMO.subject,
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
      actor: "issuer-demo-learning-lab",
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
      actor: "method-demo-collaboration-v1",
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
      actor: DEMO.subject,
      reason: reasons[kind] || "lifecycle state changed",
      occurred_at_unix_seconds: Math.floor((Date.now() - 60_000) / 1000),
      replacement_claim_id: null,
    },
  };
}

function formatJson(value) {
  return JSON.stringify(value, null, 2);
}

function syncPassportPeriod(claim) {
  if (!claim || typeof claim.period !== "object" || claim.period === null) {
    return;
  }
  const start = Date.parse(claim.period.from);
  const end = Date.parse(claim.period.to);
  if (Number.isFinite(start) && Number.isFinite(end)) {
    elements.passportStart.value = String(Math.floor(start / 1000));
    elements.passportEnd.value = String(Math.floor(end / 1000));
  }
}

function loadCaptureExample() {
  const name = elements.captureExample.value;
  const claim = exampleClaim(name);
  elements.captureBody.value = formatJson(claim);
  elements.captureExampleNote.textContent = exampleNotes[name];
  syncPassportPeriod(claim);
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
  const value = Number(input.value);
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
}

function resetResponseMeta() {
  elements.responseStatus.textContent = "Not received";
  elements.responseRequestId.textContent = "Not available";
  elements.responseIdempotency.textContent = "Not available";
}

function showLocalError(label, detail) {
  setExchangeState("error", "Local input error", label);
  resetResponseMeta();
  elements.requestOutput.textContent = "No request sent.";
  elements.responseOutput.textContent = detail;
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

function setLifecycleTarget(claimId) {
  elements.lifecycleBody.value = formatJson(
    lifecycleRequest(claimId, elements.lifecycleKind.value),
  );
}

elements.captureExample.addEventListener("change", loadCaptureExample);

elements.lifecycleKind.addEventListener("change", () => {
  setLifecycleTarget(elements.disputeClaimId.value.trim());
});
elements.captureForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const claim = parseEditor(elements.captureBody, "Claim JSON");
  const epoch = parseInteger(elements.captureEpoch, "Expected participation epoch", 1);
  if (claim === null || epoch === null) {
    return;
  }
  const payload = {
    claim,
    expected_participation_epoch: epoch,
    owner_presentation_grant_id: elements.captureGrant.value.trim(),
  };
  const key = elements.captureKey.value.trim();
  if (key !== "") {
    payload.idempotency_key = key;
  }

  void withBusy(elements.captureSubmit, async () => {
    const exchange = await performExchange(
      "Submit typed contribution signal",
      "/demo/contribution/typed-claims",
      "POST",
      payload,
    );
    if (!exchange.ok) {
      return;
    }
    if (typeof claim.context_ref === "string") {
      elements.passportRecipient.value = claim.context_ref;
    }
    syncPassportPeriod(claim);
    const result = extractResult(exchange.data);
    if (!result) {
      setExchangeState("error", "Protocol error", "Typed-claim response has no result object");
      return;
    }
    if (typeof result.claim_id === "string") {
      elements.disputeClaimId.value = result.claim_id;
      setLifecycleTarget(result.claim_id);
    }
    if (Number.isSafeInteger(result.participation_epoch) && result.participation_epoch > 0) {
      elements.captureEpoch.value = String(result.participation_epoch);
      elements.lifecycleEpoch.value = String(result.participation_epoch);
    }
    if (typeof claim.subject === "string") {
      elements.passportSubject.value = claim.subject;
    }
    elements.passportGrant.value = elements.captureGrant.value.trim();
  });
});

elements.lifecycleForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const upstreamRequest = parseEditor(elements.lifecycleBody, "Lifecycle request JSON");
  const epoch = parseInteger(elements.lifecycleEpoch, "Expected participation epoch", 1);
  if (upstreamRequest === null || epoch === null) {
    return;
  }
  const payload = {
    event: upstreamRequest,
    expected_participation_epoch: epoch,
  };
  const key = elements.lifecycleKey.value.trim();
  if (key !== "") {
    payload.idempotency_key = key;
  }

  void withBusy(elements.lifecycleSubmit, async () => {
    const exchange = await performExchange(
      "Submit contribution lifecycle event",
      "/demo/contribution/lifecycle-events",
      "POST",
      payload,
    );
    if (!exchange.ok) {
      elements.disputeSummary.className = "inline-result is-error";
      elements.disputeSummary.textContent = `Lifecycle submission failed${exchange.status ? ` with HTTP ${exchange.status}` : ""}. See the exchange response.`;
      return;
    }
    const result = extractResult(exchange.data);
    if (!result) {
      elements.disputeSummary.className = "inline-result is-error";
      elements.disputeSummary.textContent = "The successful response did not match the lifecycle result contract.";
      setExchangeState("error", "Protocol error", "Lifecycle response has no result object");
      return;
    }
    if (typeof result.claim_id === "string") {
      elements.disputeClaimId.value = result.claim_id;
    }
    if (Number.isSafeInteger(result.participation_epoch) && result.participation_epoch > 0) {
      elements.captureEpoch.value = String(result.participation_epoch);
      elements.lifecycleEpoch.value = String(result.participation_epoch);
    }
    elements.disputeSummary.className = "inline-result";
    elements.disputeSummary.textContent = `Lifecycle event admitted. Claim ${String(result.claim_id || "unknown")} is ${String(result.state || "state unavailable")}.`;
  });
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
    if (Number.isSafeInteger(data.participation_epoch) && data.participation_epoch > 0) {
      elements.captureEpoch.value = String(data.participation_epoch);
      elements.lifecycleEpoch.value = String(data.participation_epoch);
    }
  });
});

let passportHistory = [];
let passportNextCursor = null;
let passportCurrentCursor = "";

function passportPath() {
  const subject = elements.passportSubject.value.trim();
  const start = parseInteger(elements.passportStart, "Passport period start", 0);
  const end = parseInteger(elements.passportEnd, "Passport period end", 0);
  const limit = elements.passportLimit.value.trim() === ""
    ? null
    : parseInteger(elements.passportLimit, "Passport page limit", 1, 200);
  if (start === null || end === null || (elements.passportLimit.value.trim() !== "" && limit === null)) {
    return null;
  }
  if (start > end) {
    showLocalError("Passport period", "The start must not be after the end.");
    elements.passportStart.focus();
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

async function fetchPassportPage() {
  const path = passportPath();
  if (path === null) {
    return false;
  }
  const exchange = await performExchange("Fetch owner-presented Passport page", path, "GET");
  if (!exchange.ok) {
    elements.passportResults.className = "passport-results empty-state is-error";
    elements.passportResults.textContent = `Passport request failed${exchange.status ? ` with HTTP ${exchange.status}` : ""}. Inspect the Exchange response; no result page was rendered.`;
    elements.passportNext.disabled = true;
    return false;
  }
  return renderPassport(exchange.data);
}

elements.passportForm.addEventListener("submit", (event) => {
  event.preventDefault();
  passportHistory = [];
  passportCurrentCursor = elements.passportCursor.value.trim();
  void withBusy(elements.passportSubmit, fetchPassportPage);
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
      passportHistory.pop();
      passportCurrentCursor = previousCursor;
      elements.passportCursor.value = previousCursor;
      elements.passportPrevious.disabled = passportHistory.length === 0;
      elements.passportNext.disabled = passportNextCursor === null;
    }
  }, false);
});

elements.passportPrevious.addEventListener("click", () => {
  if (passportHistory.length === 0) {
    return;
  }
  const currentCursor = passportCurrentCursor;
  const previousCursor = passportHistory.pop();
  passportCurrentCursor = previousCursor;
  elements.passportCursor.value = previousCursor;
  void withBusy(elements.passportPrevious, async () => {
    const ok = await fetchPassportPage();
    if (!ok) {
      passportHistory.push(previousCursor);
      passportCurrentCursor = currentCursor;
      elements.passportCursor.value = currentCursor;
      elements.passportNext.disabled = passportNextCursor === null;
    }
    elements.passportPrevious.disabled = passportHistory.length === 0;
  }, false);
});

loadCaptureExample();
elements.captureEpoch.value = String(DEMO.epoch);
elements.lifecycleEpoch.value = String(DEMO.epoch);
elements.captureGrant.value = DEMO.grant;
elements.passportGrant.value = DEMO.grant;
elements.passportSubject.value = DEMO.subject;
elements.passportRecipient.value = DEMO.recipient;
setLifecycleTarget("");
