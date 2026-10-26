"use strict";

// RataHQ operator console. Same-origin only. The operator secret is exchanged once at
// login for an HttpOnly session cookie; it is never stored in this tab. Mutations send
// the per-session CSRF token from page memory as an x-csrf-token header. Every server
// value is rendered with textContent.

const POLL_MS = 5_000;
const OPERATIONS_EVERY = 3; // ticks
const STATUS_EVERY = 12; // ticks
const MAX_BACKOFF_MS = 60_000;
const MAX_EVENTS = 500;

const $ = (id) => document.getElementById(id);

const el = {
  gateForm: $("gate-form"),
  gateToken: $("gate-token"),
  gateSubmit: $("gate-submit"),
  gateMessage: $("gate-message"),
  gateSso: $("gate-sso"),
  absent: $("absent"),
  absentMessage: $("absent-message"),
  live: $("live"),
  decisionPanel: $("decision-panel"),
  decisionRecord: $("decision-record"),
  disputeToLifecycle: $("dispute-to-lifecycle"),
  topbarStatus: $("topbar-status"),
  globalHealth: $("global-health"),
  sampleState: $("sample-state"),
  sampleLabel: $("sample-label"),
  pollToggle: $("poll-toggle"),
  lockButton: $("lock-button"),
  attention: $("attention"),
  verdictDot: $("verdict-dot"),
  verdictText: $("verdict-text"),
  attentionItems: $("attention-items"),
  attentionMeta: $("attention-meta"),
  tileShell: $("tile-shell"),
  tileEdge: $("tile-edge"),
  tileManagement: $("tile-management"),
  tileProcess: $("tile-process"),
  components: $("components"),
  feed: $("activity-feed"),
  feedEmpty: $("activity-empty"),
  feedFilters: document.querySelectorAll("[data-filter]"),
  alertsBody: $("alerts-body"),
  alertsMeta: $("alerts-meta"),
  trafficBody: $("traffic-body"),
  trafficMeta: $("traffic-meta"),
  operationsBody: $("operations-body"),
  operationsMeta: $("operations-meta"),
  clientsRefresh: $("clients-refresh"),
  clientsMeta: $("clients-meta"),
  clientsState: $("clients-state"),
  clientsBody: $("clients-body"),
  onboardForm: $("onboard-form"),
  onboardApp: $("onboard-app"),
  onboardKey: $("onboard-key"),
  onboardKeyRegen: $("onboard-key-regen"),
  onboardSubmit: $("onboard-submit"),
  onboardResult: $("onboard-result"),
  lookupForm: $("lookup-form"),
  lookupId: $("lookup-id"),
  lookupSubmit: $("lookup-submit"),
  lookupResult: $("lookup-result"),
  approvalsFilterForm: $("approvals-filter-form"),
  approvalsFilter: $("approvals-filter"),
  approvalsRefresh: $("approvals-refresh"),
  approvalsMeta: $("approvals-meta"),
  approvalsList: $("approvals-list"),
  approvalsResult: $("approvals-result"),
  historyFilterForm: $("history-filter-form"),
  historyKind: $("history-kind"),
  historyState: $("history-result-state"),
  historyIdentifier: $("history-identifier"),
  historyFrom: $("history-from"),
  historyTo: $("history-to"),
  historyLimit: $("history-limit"),
  historySubmit: $("history-submit"),
  historyClear: $("history-clear"),
  historyStateMessage: $("history-state"),
  historyMeta: $("history-meta"),
  historyBody: $("history-body"),
  historyPage: $("history-page"),
  historyNext: $("history-next"),
  historyDetail: $("history-detail"),
  lifecycleForm: $("lifecycle-form"),
  lifecycleClient: $("lifecycle-client"),
  lifecycleEpochClient: $("lifecycle-epoch-client"),
  lifecycleEpochKey: $("lifecycle-epoch-key"),
  lifecycleEpochGrant: $("lifecycle-epoch-grant"),
  lifecycleCreated: $("lifecycle-created"),
  lifecycleKeyId: $("lifecycle-key-id"),
  lifecycleVerifying: $("lifecycle-verifying"),
  lifecycleKeyFields: $("lifecycle-key-fields"),
  lifecycleKey: $("lifecycle-key"),
  lifecycleKeyRegen: $("lifecycle-key-regen"),
  lifecycleSubmit: $("lifecycle-submit"),
  lifecycleResult: $("lifecycle-result"),
  lifecycleLookupForm: $("lifecycle-lookup-form"),
  lifecycleLookupId: $("lifecycle-lookup-id"),
  lifecycleLookupSubmit: $("lifecycle-lookup-submit"),
  lifecycleLookupResult: $("lifecycle-lookup-result"),
  disputeForm: $("dispute-form"),
  disputeApplication: $("dispute-application"),
  disputeClaim: $("dispute-claim"),
  disputeSubmit: $("dispute-submit"),
  disputeResult: $("dispute-result"),
  rosterIdentity: $("roster-identity"),
  rosterApps: $("roster-apps"),
  confirmDialog: $("confirm-dialog"),
  confirmHeading: $("confirm-heading"),
  confirmFacts: $("confirm-facts"),
  confirmAccept: $("confirm-accept"),
};

const state = {
  view: "boot",
  ssoAvailable: false,
  status: null,
  readiness: null,
  alerts: null,
  traffic: null,
  operations: null,
  events: new Map(),
  latestSeq: 0,
  activitySince: null,
  filter: "all",
  paused: false,
  tick: 0,
  timer: null,
  backoffMs: 0,
  lastGoodAt: null,
  lastProblem: null,
  inFlight: false,
  pendingOnboard: null,
  pendingLifecycle: null,
  pendingDecision: null,
  approvals: [],
  approvalDrafts: new Map(),
  registrationByApplication: new Map(),
  attentionSignature: null,
  feedRestarted: false,
  csrf: null,
  clients: null,
  approvalsLoaded: false,
  history: {
    cursor: null,
    nextCursor: null,
    upperRevision: null,
    filters: null,
    loading: false,
  },
  journey: { intent: null, step: "chooser" },
  decisionRequest: null,
};

// ---------------------------------------------------------------- Intent rail

// Same contract as the consumer console: one step pane at a time, the rail marks
// every step todo/current/done/locked, and the credential step is shared by all
// journeys. "Locked" here means the operator session is not established.
const JOURNEY_INTENTS = new Set(["onboard", "decide", "lifecycle", "dispute", "reconcile"]);
const CREDENTIAL_STEP = "credential";
const journeyDone = new Set();

function credentialLocked() {
  return state.view !== "live";
}

function stepIsLocked(key) {
  return key !== "chooser" && key !== CREDENTIAL_STEP && credentialLocked();
}

function journeyNodes(selector) {
  return typeof document.querySelectorAll === "function" ? [...document.querySelectorAll(selector)] : [];
}

function updateRail() {
  for (const button of journeyNodes(".rail-step")) {
    const key = button.dataset.goto || "";
    const locked = stepIsLocked(key);
    const done = !locked && journeyDone.has(key);
    const current = !locked && !done && state.journey.step === key;
    button.classList.toggle("is-done", done);
    button.classList.toggle("is-current", current);
    button.classList.toggle("is-locked", locked);
    if (locked) button.setAttribute("aria-disabled", "true");
    else button.removeAttribute("aria-disabled");
    const status = button.querySelector(".rail-step-status");
    if (status) status.textContent = locked ? "🔒" : done ? "✓" : "";
    button.title = locked ? "Unlock with the operator token first" : "";
  }
  for (const item of journeyNodes(".rail-intent")) {
    const intent = item.dataset.intent || "";
    const expanded = intent === state.journey.intent;
    item.classList.toggle("is-active", expanded);
    const header = item.querySelector(".rail-intent-button");
    if (header) header.setAttribute("aria-expanded", expanded ? "true" : "false");
    const list = item.querySelector(".rail-steps");
    if (list) list.hidden = !expanded;
    const note = item.querySelector(".rail-lock-note");
    if (note) note.hidden = !(expanded && credentialLocked());
  }
}

function showPane(focus = true) {
  const key = state.journey.step;
  let pane = null;
  for (const section of journeyNodes(".journey-step")) {
    const active = section.dataset.step === key;
    section.hidden = !active;
    if (active) pane = section;
  }
  updateRail();
  if (!pane) return;
  // Only user-initiated navigation scrolls and focuses; silent refreshes (lock,
  // unlock, background fills) leave the page where the operator put it.
  if (focus) {
    pane.scrollIntoView({ behavior: "smooth", block: "start" });
    const heading = pane.querySelector("h2");
    if (heading && typeof heading.focus === "function") heading.focus();
  }
}

function goToStep(intent, key) {
  if (intent === null || JOURNEY_INTENTS.has(intent)) state.journey.intent = intent;
  state.journey.step = stepIsLocked(key) ? CREDENTIAL_STEP : key;
  showPane();
}

function selectIntent(intent, focus = true) {
  if (!JOURNEY_INTENTS.has(intent)) return;
  state.journey.intent = intent;
  const steps = journeyNodes(`.rail-step[data-intent="${intent}"]`).map((button) => button.dataset.goto || "");
  let target;
  if (credentialLocked()) target = CREDENTIAL_STEP;
  else target = steps.find((key) => key !== CREDENTIAL_STEP && !journeyDone.has(key)) || steps[steps.length - 1] || CREDENTIAL_STEP;
  state.journey.step = target;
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

// ---------------------------------------------------------------- Transport

// Every call returns a typed outcome. Problem bodies are read only as problem+json fields.
// Auth is the session cookie (sent automatically, same-origin); mutations also send the
// CSRF token the session endpoints issued to page memory.
async function api(path, { method = "GET", body } = {}) {
  const headers = { accept: "application/json" };
  if ((method === "POST" || method === "PUT" || method === "PATCH" || method === "DELETE") && state.csrf) {
    headers["x-csrf-token"] = state.csrf;
  }
  const init = { method, headers, cache: "no-store", credentials: "same-origin", redirect: "error" };
  if (body !== undefined) {
    headers["content-type"] = "application/json";
    init.body = JSON.stringify(body);
  }
  let response;
  try {
    response = await fetch(path, init);
  } catch {
    return { ok: false, kind: "network", status: 0, requestId: null };
  }
  const retryAfter = response.headers.get("retry-after");
  const requestId = response.headers.get("x-request-id");
  const contentType = response.headers.get("content-type") || "";
  let data = null;
  try {
    const text = await response.text();
    data = text === "" ? null : JSON.parse(text);
  } catch {
    return { ok: false, kind: "protocol", status: response.status, requestId, retryAfter };
  }
  if (response.ok) {
    if (data === null || typeof data !== "object") {
      return { ok: false, kind: "protocol", status: response.status, requestId };
    }
    return { ok: true, status: response.status, data, requestId, retryAfter };
  }
  const problem = contentType.startsWith("application/problem+json") && data && typeof data === "object"
    ? {
      code: typeof data.code === "string" ? data.code : "unknown",
      detail: typeof data.detail === "string" ? data.detail : "",
      requestId: typeof data.request_id === "string" ? data.request_id : requestId,
    }
    : { code: "non-problem-response", detail: `HTTP ${response.status} without problem+json`, requestId };
  return { ok: false, kind: "http", status: response.status, problem, requestId, data, retryAfter };
}

// Route-independent reactions to the typed problem contract.
function classify(result) {
  if (result.ok) return "ok";
  if (result.kind === "network") return "unreachable";
  if (result.kind === "protocol") return "protocol";
  if (result.status === 401) return "unauthorized";
  if (result.status === 404 && result.problem && result.problem.code === "not-found") return "absent";
  if (result.status === 429 || result.status === 503) return "backoff";
  return "refused";
}

// Upstream management refusals reuse the gate's codes (401 invalid-token, 404 not-found). Before
// locking or declaring the role absent, ask the gate itself whether this session still opens it.
async function gateReaction(result) {
  const reaction = classify(result);
  if (reaction !== "unauthorized" && reaction !== "absent") return reaction;
  const probe = await api("/operator/status");
  return probe.ok ? "upstream" : classify(probe);
}

// ---------------------------------------------------------------- Small DOM helpers

function node(tag, { className, text, attrs } = {}, children = []) {
  const element = document.createElement(tag);
  if (className) element.className = className;
  if (text !== undefined && text !== null) element.textContent = String(text);
  if (attrs) {
    for (const [name, value] of Object.entries(attrs)) {
      if (value !== undefined && value !== null) element.setAttribute(name, String(value));
    }
  }
  for (const child of children) {
    if (child) element.appendChild(child);
  }
  return element;
}

function dot(tone) {
  return node("span", { className: `status-dot${tone ? ` is-${tone}` : ""}`, attrs: { "aria-hidden": "true" } });
}

function factList(target, rows) {
  target.replaceChildren();
  for (const [label, value, title] of rows) {
    target.appendChild(node("dt", { text: label }));
    const dd = node("dd", { text: value === null || value === undefined || value === "" ? "—" : value });
    if (title) dd.title = title;
    target.appendChild(dd);
  }
}

function setTone(element, tone, prefix = "") {
  for (const candidate of ["ok", "degraded", "refused", "muted"]) {
    element.classList.remove(`is-${candidate}`);
  }
  if (tone) element.classList.add(`is-${tone}`);
  if (prefix) element.className = `${prefix} ${tone ? `is-${tone}` : ""}`.trim();
}

function table(columns, rows, { rowClass } = {}) {
  const head = node("thead", {}, [node("tr", {}, columns.map((column) => node("th", {
    text: column.label,
    className: column.num ? "num" : undefined,
    attrs: { scope: "col" },
  })))]);
  const body = node("tbody");
  for (const row of rows) {
    const tr = node("tr", { className: rowClass ? rowClass(row) : undefined });
    for (const column of columns) {
      const content = column.render(row);
      const td = node("td", { className: [column.num ? "num" : "", column.mono ? "mono" : ""].join(" ").trim() || undefined });
      if (content instanceof Node) td.appendChild(content);
      else td.textContent = content === null || content === undefined ? "—" : String(content);
      tr.appendChild(td);
    }
    body.appendChild(tr);
  }
  return node("table", { className: "data-table" }, [head, body]);
}

// ---------------------------------------------------------------- Formatting

function utcTime(ms) {
  if (!Number.isFinite(ms)) return "—";
  return `${new Date(ms).toISOString().slice(11, 19)}Z`;
}

function utcStamp(ms) {
  if (!Number.isFinite(ms)) return "—";
  return `${new Date(ms).toISOString().slice(0, 19).replace("T", " ")}Z`;
}

function duration(seconds) {
  if (!Number.isFinite(seconds) || seconds < 0) return "—";
  const s = Math.floor(seconds);
  const d = Math.floor(s / 86_400);
  const h = Math.floor((s % 86_400) / 3_600);
  const m = Math.floor((s % 3_600) / 60);
  if (d > 0) return `${d}d ${h}h`;
  if (h > 0) return `${h}h ${m}m`;
  if (m > 0) return `${m}m ${s % 60}s`;
  return `${s}s`;
}

function ago(ms) {
  if (!Number.isFinite(ms)) return "—";
  return `${duration((Date.now() - ms) / 1000)} ago`;
}

function seconds(value) {
  if (!Number.isFinite(value)) return "—";
  if (value < 0.001) return `${(value * 1_000_000).toFixed(0)} µs`;
  if (value < 1) return `${(value * 1000).toFixed(value < 0.01 ? 2 : 1)} ms`;
  return `${value.toFixed(2)} s`;
}

function count(value) {
  return Number.isFinite(value) ? value.toLocaleString("en-US") : "—";
}

function shortId(value) {
  return typeof value === "string" && value.length > 16 ? `${value.slice(0, 12)}…` : value;
}

// The operation lookup routes read management receipts with the management credential.
// Identity adjudication receipts belong to the adjudicator, so a check on them would always
// be a 404: no Check action is offered for identity-* journal entries.
function operationCheckable(op) {
  return Boolean(op && op.operation_id) && !(typeof op.action === "string" && op.action.startsWith("identity-"));
}

function randomKey() {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

const PROBE_LABEL = { ready: "Ready", "not-ready": "Not ready", unreachable: "Unreachable" };
const PROBE_TONE = { ready: "ok", "not-ready": "refused", unreachable: "refused" };
const ALERT_TONE = { firing: null, pending: "degraded", ok: "ok", unknown: "degraded" };

function alertTone(alert) {
  if (alert.state === "firing") return alert.severity === "page" ? "refused" : "degraded";
  return ALERT_TONE[alert.state] || "muted";
}

// ---------------------------------------------------------------- Views

function resetDecisionPanel() {
  state.decisionRequest = null;
  el.decisionPanel.replaceChildren(node("p", {
    className: "panel-empty",
    text: "Pick Decide… on a pending request in the queue.",
  }));
}

function resetDecisionRecord() {
  el.decisionRecord.removeAttribute("class");
  el.decisionRecord.replaceChildren(node("p", {
    className: "panel-empty",
    text: "Use Check record on a queue row to read the registration record here.",
  }));
}

function showView(view, message) {
  state.view = view;
  document.body.classList.toggle("is-locked", view !== "live");
  document.body.classList.toggle("is-absent", view === "absent");
  el.absent.hidden = view !== "absent";
  el.topbarStatus.hidden = view !== "live";
  el.gateToken.value = "";
  if (view === "locked") {
    el.gateMessage.textContent = message || "";
    el.gateToken.value = "";
    el.gateSubmit.disabled = false;
    el.gateSso.hidden = !state.ssoAvailable;
  }
  if (view === "absent") {
    el.absentMessage.textContent = message || "";
  }
  if (view === "locked" && state.journey.step !== "chooser" && stepIsLocked(state.journey.step)) {
    state.journey.step = CREDENTIAL_STEP;
    showPane(false);
  } else {
    updateRail();
  }
  if (view === "locked" && state.journey.step === CREDENTIAL_STEP) {
    el.gateToken.focus();
  }
}

function lock(message) {
  stopPolling();
  state.csrf = null;
  state.pendingOnboard = null;
  state.pendingLifecycle = null;
  state.pendingDecision = null;
  journeyDone.clear();
  resetData();
  showView("locked", message);
}

function logout() {
  // Best effort: the cookie dies server-side when reachable; the page locks regardless.
  void api("/operator/session", { method: "DELETE" });
  lock("Console locked and logged out.");
}

function resetData() {
  state.status = null;
  state.readiness = null;
  state.alerts = null;
  state.traffic = null;
  state.operations = null;
  state.clients = null;
  state.approvals = [];
  state.approvalsLoaded = false;
  state.registrationByApplication.clear();
  state.approvalDrafts.clear();
  state.decisionRequest = null;
  state.history.cursor = null;
  state.history.nextCursor = null;
  state.history.upperRevision = null;
  state.history.filters = null;
  state.history.loading = false;
  state.events.clear();
  state.latestSeq = 0;
  state.activitySince = null;
  state.lastGoodAt = null;
  state.lastProblem = null;
  state.backoffMs = 0;
  state.tick = 0;
  state.attentionSignature = null;
  el.feed.replaceChildren();
  el.onboardResult.replaceChildren();
  el.lookupResult.replaceChildren();
  el.lifecycleResult.replaceChildren();
  el.lifecycleLookupResult.replaceChildren();
  el.disputeResult.replaceChildren();
  el.clientsBody.replaceChildren();
  el.clientsMeta.textContent = "Not loaded";
  setPanelMessage(el.clientsState, "", "Client inventory has not been loaded.");
  el.approvalsList.replaceChildren();
  el.approvalsMeta.textContent = "Not loaded";
  resetDecisionPanel();
  resetDecisionRecord();
  el.historyBody.replaceChildren();
  el.historyDetail.replaceChildren();
  el.historyMeta.textContent = "Not loaded";
  el.historyPage.textContent = "No page loaded.";
  el.historyNext.disabled = true;
  setPanelMessage(el.historyStateMessage, "", "Choose filters, then load the first page.");
}

// ---------------------------------------------------------------- Overview

function overallVerdict() {
  const alerts = state.alerts && Array.isArray(state.alerts.alerts) ? state.alerts.alerts : null;
  if (!alerts) return { tone: null, text: "Waiting for first sample", pill: "Sampling" };
  const firingPage = alerts.filter((a) => a.state === "firing" && a.severity === "page");
  const firingWarn = alerts.filter((a) => a.state === "firing" && a.severity !== "page");
  const unknown = alerts.filter((a) => a.state === "unknown");
  if (firingPage.length > 0) {
    return { tone: "refused", text: `Action needed · ${firingPage.length} paging alert${firingPage.length === 1 ? "" : "s"} firing`, pill: "Action needed" };
  }
  if (firingWarn.length > 0) {
    return { tone: "degraded", text: `Degraded · ${firingWarn.length} warning${firingWarn.length === 1 ? "" : "s"} firing`, pill: "Degraded" };
  }
  if (unknown.length > 0) {
    return { tone: "degraded", text: `Partly unknown · ${unknown.length} rule${unknown.length === 1 ? "" : "s"} cannot be evaluated`, pill: "Unknown inputs" };
  }
  const pending = alerts.filter((a) => a.state === "pending");
  if (pending.length > 0) {
    return { tone: "degraded", text: `Watching · ${pending.length} rule${pending.length === 1 ? "" : "s"} pending`, pill: "Pending" };
  }
  return { tone: "ok", text: "Healthy · nothing firing", pill: "Healthy" };
}

function renderAttention() {
  const verdict = overallVerdict();
  setTone(el.attention, verdict.tone, "attention");
  el.verdictDot.className = `status-dot${verdict.tone ? ` is-${verdict.tone}` : ""}`;
  setTextIfChanged(el.verdictText, verdict.text);
  el.globalHealth.className = `pill${verdict.tone ? ` is-${verdict.tone}` : ""}`;
  setTextIfChanged(el.globalHealth, verdict.pill);
  el.attentionMeta.textContent = state.alerts ? `sampled ${utcTime(state.alerts.observed_at_unix_ms)}` : "";

  const alerts = state.alerts && Array.isArray(state.alerts.alerts) ? state.alerts.alerts : [];
  const urgent = alerts.filter((a) => a.state === "firing" || a.state === "pending" || a.state === "unknown");
  // The list is a live region: rebuild it only when its content changes, so a steady state is
  // not re-announced on every poll.
  const signature = state.alerts ? urgent.map((a) => `${a.id}:${a.state}`).join("|") || "quiet" : "";
  if (signature === state.attentionSignature) return;
  state.attentionSignature = signature;
  el.attentionItems.replaceChildren();
  if (state.alerts && urgent.length === 0) {
    el.attentionItems.appendChild(node("li", { className: "attention-quiet", text: `${alerts.length} rules evaluated, all ok. Nothing needs you right now.` }));
  }
  for (const alert of urgent) {
    const tone = alertTone(alert);
    const item = node("li", { className: `is-${tone}` }, [
      dot(tone),
      node("strong", { text: alert.id }),
      node("span", { text: alert.state === "unknown" ? "input unavailable" : alert.state === "pending" ? `pending: ${alert.summary || ""}` : alert.summary || "" }),
    ]);
    if (Number.isFinite(alert.since_unix_ms)) item.title = `Since ${utcStamp(alert.since_unix_ms)}`;
    el.attentionItems.appendChild(item);
  }
}

function setTextIfChanged(element, text) {
  if (element.textContent !== text) element.textContent = text;
}

function renderTile(tile, tone, value, facts) {
  setTone(tile, tone === "ok" ? null : tone);
  tile.querySelector(".status-dot").className = `status-dot${tone ? ` is-${tone}` : ""}`;
  tile.querySelector('[data-slot="value"]').textContent = value;
  factList(tile.querySelector('[data-slot="facts"]'), facts);
}

function renderOverview() {
  const readiness = state.readiness;
  const status = state.status;
  if (!readiness) return;

  const shell = readiness.shell || {};
  const startedShell = Number.isFinite(shell.started_at_unix_seconds) ? shell.started_at_unix_seconds * 1000 : null;
  renderTile(el.tileShell, "ok", "Live", [
    ["Version", shell.version],
    ["Up", startedShell ? duration((Date.now() - startedShell) / 1000) : null],
    ["Started", startedShell ? utcStamp(startedShell) : null],
  ]);

  const probes = Array.isArray(readiness.probes) ? readiness.probes : [];
  const probeTile = (tile, target, origin) => {
    const probe = probes.find((p) => p.target === target);
    if (!probe) {
      renderTile(tile, null, "Not exposed", [["Probe", "not exposed by this build"]]);
      return;
    }
    renderTile(tile, PROBE_TONE[probe.state] || "degraded", PROBE_LABEL[probe.state] || String(probe.state), [
      ["HTTP", Number.isFinite(probe.http_status) ? String(probe.http_status) : "no response"],
      ["Latency", Number.isFinite(probe.latency_ms) ? `${probe.latency_ms} ms` : null],
      ["Upstream", origin],
    ]);
  };
  probeTile(el.tileEdge, "edge", status ? status.base_url : null);
  probeTile(el.tileManagement, "management", "tunnel origin (server-side)");

  const process = readiness.process;
  if (process) {
    const components = Array.isArray(process.components) ? process.components : [];
    const unhealthy = components.filter((c) => c.healthy === false);
    const startedProcess = Number.isFinite(process.started_at_unix_seconds) ? process.started_at_unix_seconds * 1000 : null;
    renderTile(el.tileProcess, unhealthy.length ? "refused" : "ok", unhealthy.length ? `${unhealthy.length} component${unhealthy.length === 1 ? "" : "s"} down` : "Serving", [
      ["Version", process.version],
      ["Up", startedProcess ? duration((Date.now() - startedProcess) / 1000) : null],
      ["Started", startedProcess ? utcStamp(startedProcess) : null],
    ]);
  } else {
    const error = readiness.process_error || {};
    renderTile(el.tileProcess, "refused", "Metrics unavailable", [
      ["Reason", error.code || "unknown"],
      ["HTTP", Number.isFinite(error.http_status) ? String(error.http_status) : "no response"],
      ["Gauges", "not shown; no guess"],
    ]);
  }

  el.components.replaceChildren();
  const componentCell = (name, content) => node("div", { className: "component" }, [
    node("span", { className: "component-name", text: name }),
    content,
  ]);
  if (process) {
    for (const component of process.components || []) {
      const tone = component.healthy ? "ok" : "refused";
      el.components.appendChild(componentCell(component.name, node("span", { className: "component-state" }, [
        dot(tone),
        node("span", { text: component.healthy ? "healthy" : "unhealthy" }),
      ])));
    }
    const drift = process.clock_drift_seconds;
    const driftTone = Number.isFinite(drift) && Math.abs(drift) > 0.5 ? "degraded" : null;
    const driftValue = node("span", { className: `component-value${driftTone ? " is-degraded" : ""}`, text: Number.isFinite(drift) ? `${drift >= 0 ? "+" : ""}${drift.toFixed(3)} s` : "—" });
    el.components.appendChild(componentCell("clock drift", driftValue));
    const steps = process.clock_steps || {};
    const stepTotal = (steps.backward || 0) + (steps.forward || 0);
    el.components.appendChild(componentCell("clock steps", node("span", {
      className: "component-value",
      text: `${count(steps.backward)} back · ${count(steps.forward)} fwd`,
      attrs: { title: stepTotal > 0 ? "A step beyond tolerance was detected since start" : "No steps since start" },
    })));
  } else {
    for (const name of ["accepting", "database", "service", "clock"]) {
      el.components.appendChild(componentCell(name, node("span", { className: "component-state is-muted", text: "unavailable" })));
    }
    el.components.appendChild(componentCell("clock drift", node("span", { className: "component-state is-muted", text: "unavailable" })));
    el.components.appendChild(componentCell("clock steps", node("span", { className: "component-state is-muted", text: "unavailable" })));
  }
}

// ---------------------------------------------------------------- Alerts

function renderAlerts() {
  const payload = state.alerts;
  if (!payload) return;
  const alerts = Array.isArray(payload.alerts) ? payload.alerts : [];
  const firing = alerts.filter((a) => a.state === "firing").length;
  el.alertsMeta.textContent = `${firing} firing · ${alerts.length} rules`;
  if (alerts.length === 0) {
    el.alertsBody.replaceChildren(node("p", { className: "panel-empty", text: "No alert rules are defined in this build." }));
    return;
  }
  const columns = [
    {
      label: "State",
      render: (a) => node("span", { className: "state-cell" }, [dot(alertTone(a) === "muted" ? null : alertTone(a)), node("span", { text: a.state })]),
    },
    {
      label: "Rule",
      render: (a) => {
        const cell = node("span", { className: "mono", text: a.id });
        const wrap = node("span", {}, [cell, node("span", { className: "sub", text: a.summary || "" })]);
        if (a.runbook) wrap.title = `Runbook: ${a.runbook}`;
        return wrap;
      },
    },
    { label: "Sev", render: (a) => node("span", { className: "state-cell", text: a.severity || "—" }) },
    {
      label: "Since",
      num: true,
      render: (a) => {
        if (!Number.isFinite(a.since_unix_ms)) return "—";
        return node("time", { text: utcTime(a.since_unix_ms), attrs: { datetime: new Date(a.since_unix_ms).toISOString(), title: ago(a.since_unix_ms) } });
      },
    },
  ];
  const rowClass = (a) => (a.state === "firing" || a.state === "pending" ? `is-${alertTone(a)}` : undefined);
  el.alertsBody.replaceChildren(table(columns, alerts, { rowClass }));
}

// ---------------------------------------------------------------- Traffic

function renderTraffic() {
  const payload = state.traffic;
  if (!payload) return;
  el.trafficMeta.textContent = `sampled ${utcTime(payload.observed_at_unix_ms)}`;
  if (!payload.available) {
    const error = payload.error || {};
    el.trafficBody.replaceChildren(node("p", {
      className: "panel-empty",
      text: `Unavailable: management metrics ${error.code || "could not be read"}${Number.isFinite(error.http_status) ? ` (HTTP ${error.http_status})` : ""}. No counters are shown rather than stale guesses.`,
    }));
    return;
  }
  const requests = Array.isArray(payload.requests) ? payload.requests : [];
  const problems = Array.isArray(payload.problems) ? payload.problems : [];
  const latency = Array.isArray(payload.latency) ? payload.latency : [];
  const blocks = [];

  const maxRequests = requests.reduce((max, r) => Math.max(max, r.count || 0), 0);
  blocks.push(node("div", {}, [
    node("p", { className: "table-caption", text: "Requests by route" }),
    requests.length === 0
      ? node("p", { className: "panel-empty", text: "No consumer requests counted since the process started." })
      : table([
        {
          label: "Route",
          mono: true,
          render: (r) => {
            const bar = node("span", { className: "bar" });
            bar.style.setProperty("width", `${maxRequests ? Math.max(2, (r.count / maxRequests) * 100) : 0}%`);
            return node("span", {}, [node("span", { text: `${r.method} ${r.route}` }), bar]);
          },
        },
        {
          label: "Status",
          num: true,
          render: (r) => node("span", { className: r.status >= 500 ? "is-refused" : r.status >= 400 ? "is-degraded" : undefined, text: r.status }),
        },
        { label: "Count", num: true, render: (r) => count(r.count) },
      ], requests.slice(0, 12)),
  ]));

  blocks.push(node("div", {}, [
    node("p", { className: "table-caption", text: "Typed problems by code" }),
    problems.length === 0
      ? node("p", { className: "panel-empty", text: "No problem responses since the process started." })
      : table([
        { label: "Code", mono: true, render: (p) => p.code },
        { label: "Count", num: true, render: (p) => count(p.count) },
      ], problems.slice(0, 10)),
  ]));

  blocks.push(node("div", {}, [
    node("p", { className: "table-caption", text: "Latency by route" }),
    latency.length === 0
      ? node("p", { className: "panel-empty", text: "No latency samples since the process started." })
      : table([
        { label: "Route", mono: true, render: (l) => l.route },
        { label: "n", num: true, render: (l) => count(l.count) },
        { label: "Mean", num: true, render: (l) => seconds(l.mean_seconds) },
        { label: "p95 ≤", num: true, render: (l) => (Number.isFinite(l.p95_upper_bound_seconds) ? seconds(l.p95_upper_bound_seconds) : "> top bucket") },
      ], latency.slice(0, 10)),
  ]));
  el.trafficBody.replaceChildren(...blocks);
}

// ---------------------------------------------------------------- Activity

function eventTone(event) {
  if (event.level === "error") return "refused";
  if (event.level === "warn") return "degraded";
  return "ok";
}

function eventMatchesFilter(event) {
  switch (state.filter) {
    case "problems":
      return event.level === "warn" || event.level === "error";
    case "state":
      return event.kind === "readiness" || event.kind === "alert";
    case "operator":
      return event.kind === "operator";
    default:
      return true;
  }
}

function toneSpan(text, tone) {
  return node("span", { className: tone ? `is-${tone}` : undefined, text });
}

function eventMessage(event) {
  const message = node("span", { className: "feed-message" });
  switch (event.kind) {
    case "request": {
      message.append(node("b", { text: event.method }), ` ${event.route} `,
        toneSpan(String(event.status), event.status >= 500 ? "refused" : event.status >= 400 ? "degraded" : "ok"));
      message.title = `${event.method} ${event.route} → ${event.status}`;
      return { message, meta: `${event.duration_ms} ms · ${event.request_id}` };
    }
    case "readiness": {
      const toTone = event.to === "ready" || event.to === "healthy" ? "ok" : "refused";
      message.append(node("b", { text: event.target }), ` ${event.from} → `, toneSpan(event.to, toTone));
      return { message, meta: "" };
    }
    case "alert": {
      const toTone = event.to === "firing" ? (event.level === "error" ? "refused" : "degraded") : event.to === "ok" ? "ok" : "degraded";
      message.append(node("b", { text: event.alert }), ` ${event.from} → `, toneSpan(event.to, toTone));
      return { message, meta: "" };
    }
    case "operator": {
      const tone = event.outcome === "accepted" ? "ok" : event.outcome === "refused" ? "refused" : "degraded";
      message.append(node("b", { text: event.action }), ` ${event.application_id} `, toneSpan(event.outcome, tone));
      if (event.code) message.append(` ${event.code}`);
      return { message, meta: event.operation_id ? `op ${shortId(event.operation_id)}` : event.request_id || "" };
    }
    default:
      message.textContent = `unrecognised event kind ${String(event.kind)}`;
      return { message, meta: "" };
  }
}

function eventItem(event, isNew) {
  const { message, meta } = eventMessage(event);
  const time = node("time", {
    text: utcTime(event.at_unix_ms),
    attrs: { datetime: new Date(event.at_unix_ms).toISOString(), title: utcStamp(event.at_unix_ms) },
  });
  const item = node("li", { className: `feed-item${isNew ? " is-new" : ""}`, attrs: { "data-seq": event.seq } }, [
    time,
    dot(eventTone(event)),
    node("span", { className: "feed-kind", text: event.kind }),
    message,
    node("span", { className: "feed-meta", text: meta }),
  ]);
  return item;
}

function renderFeedEmpty() {
  const visible = el.feed.children.length;
  el.feedEmpty.hidden = visible > 0;
  if (visible > 0) return;
  if (state.events.size === 0) {
    el.feedEmpty.textContent = state.activitySince
      ? `No activity since the shell started at ${utcStamp(state.activitySince)}.`
      : "No activity recorded yet.";
  } else {
    el.feedEmpty.textContent = "No events match this filter.";
  }
}

function rebuildFeed() {
  const sorted = [...state.events.values()].sort((a, b) => b.seq - a.seq).filter(eventMatchesFilter);
  el.feed.replaceChildren(...sorted.map((event) => eventItem(event, false)));
  renderFeedEmpty();
}

function mergeActivity(payload) {
  if (!payload || !Array.isArray(payload.events)) return;
  const restarted = (state.activitySince !== null && payload.since_unix_ms !== state.activitySince)
    || (Number.isSafeInteger(payload.latest_seq) && payload.latest_seq < state.latestSeq);
  if (restarted) {
    // The shell restarted: its sequence began again at 1. Drop the old run and refetch in full.
    state.events.clear();
    state.latestSeq = 0;
    el.feed.replaceChildren();
    state.activitySince = payload.since_unix_ms;
    state.feedRestarted = true;
    return;
  }
  state.activitySince = Number.isFinite(payload.since_unix_ms) ? payload.since_unix_ms : state.activitySince;
  const firstLoad = state.latestSeq === 0;
  // The server returns newest first; prepend oldest-to-newest so the newest lands on top.
  const fresh = payload.events.filter((event) => Number.isSafeInteger(event.seq) && !state.events.has(event.seq))
    .sort((a, b) => a.seq - b.seq);
  for (const event of fresh) {
    state.events.set(event.seq, event);
    if (eventMatchesFilter(event)) {
      el.feed.prepend(eventItem(event, !firstLoad));
    }
  }
  if (Number.isSafeInteger(payload.latest_seq)) {
    state.latestSeq = Math.max(state.latestSeq, payload.latest_seq);
  }
  if (state.events.size > MAX_EVENTS) {
    const drop = [...state.events.keys()].sort((a, b) => a - b).slice(0, state.events.size - MAX_EVENTS);
    for (const seq of drop) {
      state.events.delete(seq);
      const stale = el.feed.querySelector(`[data-seq="${seq}"]`);
      if (stale) stale.remove();
    }
  }
  renderFeedEmpty();
}

// ---------------------------------------------------------------- Operations and roster

function operationTone(op) {
  if (op.outcome === "accepted") return "ok";
  if (op.outcome === "refused") return "refused";
  return "degraded";
}

function payloadArray(payload, names) {
  for (const name of names) {
    if (payload && Array.isArray(payload[name])) return payload[name];
    if (payload && payload.result && Array.isArray(payload.result[name])) return payload.result[name];
  }
  return [];
}

function setPanelMessage(target, tone, message) {
  if (!target) return;
  target.classList.add("inline-result");
  target.classList.toggle("empty-state", !tone);
  for (const candidate of ["ok", "warning", "error", "degraded", "refused"]) {
    target.classList.toggle(`is-${candidate}`, tone === candidate);
  }
  target.textContent = message;
}

function clientField(client, ...keys) {
  for (const key of keys) {
    const value = client && client[key];
    if (value !== undefined && value !== null && value !== "") return value;
    if (client && client.authority && client.authority[key] !== undefined && client.authority[key] !== null && client.authority[key] !== "") {
      return client.authority[key];
    }
  }
  return null;
}

function renderClients(payload) {
  state.clients = payload;
  const clients = payloadArray(payload, ["clients", "applications"]);
  const observedRaw = payload && (payload.observed_at_unix_ms ?? payload.observed_at_unix_seconds);
  const observedMs = Number.isFinite(observedRaw) ? (observedRaw < 10_000_000_000 ? observedRaw * 1000 : observedRaw) : NaN;
  const observed = Number.isFinite(observedMs)
    ? ` · sampled ${utcTime(observedMs)}`
    : "";
  el.clientsMeta.textContent = `${clients.length} live entr${clients.length === 1 ? "y" : "ies"}${observed}`;
  if (clients.length === 0) {
    el.clientsBody.replaceChildren(node("p", { className: "panel-empty", text: "No active applications or clients are visible to this operator." }));
    setPanelMessage(el.clientsState, "", "Inventory loaded. No active records matched this authority.");
    return;
  }
  setPanelMessage(el.clientsState, "ok", "Live authority inventory loaded from the management origin.");
  el.clientsBody.replaceChildren(table([
    { label: "Application", mono: true, render: (client) => clientField(client, "application_id", "app_id", "id") || "—" },
    { label: "Client", mono: true, render: (client) => clientField(client, "client_id", "approved_client_id") || "—" },
    { label: "Key", mono: true, render: (client) => clientField(client, "key_id", "active_key_id") || "—" },
    {
      label: "Authority",
      render: (client) => {
        const enabled = clientField(client, "enabled", "authority_enabled", "active");
        const text = enabled === null ? clientField(client, "status", "state") || "unknown" : enabled ? "enabled" : "disabled";
        const tone = enabled === false || text === "disabled" ? "refused" : enabled === true || text === "enabled" ? "ok" : "degraded";
        return node("span", { className: "state-cell" }, [dot(tone), node("span", { text })]);
      },
    },
    { label: "Source", render: (client) => clientField(client, "source", "registration_status") || "authoritative inventory" },
    {
      label: "Epochs",
      render: (client) => {
        const epochs = client.epochs || client.authority || client;
        const values = ["client_epoch", "key_epoch", "grant_epoch"].map((key) => Number.isSafeInteger(epochs[key]) ? `${key.replace("_epoch", "")} ${epochs[key]}` : null).filter(Boolean);
        return values.length ? values.join(" · ") : "not reported";
      },
    },
    { label: "Updated", render: (client) => {
      const raw = clientField(client, "updated_at_unix_ms", "updated_at_unix_seconds", "last_changed_at_unix_ms");
      const ms = Number.isFinite(raw) ? (raw < 10_000_000_000 ? raw * 1000 : raw) : NaN;
      return Number.isFinite(ms) ? node("time", { text: utcStamp(ms), attrs: { datetime: new Date(ms).toISOString() } }) : "—";
    } },
    { label: "Actions", render: (client) => {
      const clientId = clientField(client, "client_id", "approved_client_id");
      if (!clientId) return "";
      const button = node("button", {
        className: "secondary-action small-action",
        text: "Use in lifecycle",
        attrs: { type: "button", "aria-label": `Compose a lifecycle change for client ${clientId}` },
      });
      button.addEventListener("click", () => {
        el.lifecycleClient.value = clientId;
        const epochs = client.epochs || client.authority || {};
        const set = (input, value) => {
          if (Number.isSafeInteger(value)) input.value = String(value);
        };
        set(el.lifecycleEpochClient, epochs.client_epoch);
        set(el.lifecycleEpochKey, epochs.key_epoch);
        set(el.lifecycleEpochGrant, epochs.grant_epoch);
        markDone("lifecycle.lookup");
        goToStep("lifecycle", "lifecycle.compose");
      });
      return button;
    } },
  ], clients, { rowClass: (client) => clientField(client, "enabled", "authority_enabled") === false ? "is-refused" : undefined }));
}

async function refreshClients() {
  if (!el.clientsBody) return { ok: true, skipped: true };
  el.clientsRefresh.disabled = true;
  el.clientsRefresh.setAttribute("aria-busy", "true");
  setPanelMessage(el.clientsState, "degraded", "Loading live applications and clients…");
  try {
    const result = await api("/operator/clients");
    const reaction = await gateReaction(result);
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return result;
    }
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return result;
    }
    if (!result.ok) {
    setPanelMessage(el.clientsState, result.kind === "network" ? "degraded" : "error", result.kind === "network" ? "Client inventory could not be reached. The previous view is not refreshed." : `Client inventory refused (HTTP ${result.status}).`);
      return result;
    }
    renderClients(result.data);
    markDone("lifecycle.lookup");
    return result;
  } finally {
    el.clientsRefresh.disabled = false;
    el.clientsRefresh.removeAttribute("aria-busy");
  }
}

function historyFiltersFromForm() {
  const from = el.historyFrom.value.trim();
  const to = el.historyTo.value.trim();
  if (from !== "" && !/^\d{4}-\d{2}-\d{2}$/.test(from)) {
    return { error: "From date must use YYYY-MM-DD." };
  }
  if (to !== "" && !/^\d{4}-\d{2}-\d{2}$/.test(to)) {
    return { error: "Through date must use YYYY-MM-DD." };
  }
  if (from !== "" && to !== "" && from > to) {
    return { error: "The from date must be on or before the through date." };
  }
  const filters = {
    kind: el.historyKind.value.trim(),
    state: el.historyState.value.trim(),
    identifier: el.historyIdentifier.value.trim(),
    from,
    to,
    limit: Math.min(200, Math.max(1, Number.parseInt(el.historyLimit.value, 10) || 50)),
  };
  for (const [label, date] of [["from", from], ["through", to]]) {
    if (date !== "" && !Number.isFinite(Date.parse(`${date}T00:00:00Z`))) {
      return { error: `The ${label} date is not a real UTC calendar date.` };
    }
  }
  return { filters };
}

function historyQuery(filters, cursor) {
  const query = new URLSearchParams({ limit: String(filters.limit) });
  if (filters.kind) query.set("kind", filters.kind);
  if (filters.state) query.set("state", filters.state);
  if (filters.identifier) query.set("query", filters.identifier);
  if (filters.from) query.set("from", `${Math.floor(Date.parse(`${filters.from}T00:00:00Z`) / 1000)}`);
  if (filters.to) query.set("to", `${Math.floor(Date.parse(`${filters.to}T23:59:59Z`) / 1000)}`);
  if (cursor) query.set("cursor", cursor);
  return `?${query}`;
}

function historyEventValue(event, ...keys) {
  for (const key of keys) {
    const value = event && event[key];
    if (value !== undefined && value !== null && value !== "") return value;
    if (event && event.summary && event.summary[key] !== undefined && event.summary[key] !== null && event.summary[key] !== "") return event.summary[key];
  }
  return null;
}

function historyEventTime(event) {
  const raw = historyEventValue(event, "recorded_at_unix_ms", "server_recorded_at_unix_ms", "recorded_at_unix_seconds", "server_recorded_at_unix_seconds");
  if (!Number.isFinite(raw)) return null;
  return raw < 10_000_000_000 ? raw * 1000 : raw;
}

function renderHistory(payload, append = false) {
  const events = payloadArray(payload, ["events", "history"]);
  const next = payload && (payload.next_cursor ?? payload.nextCursor ?? payload.cursor?.next);
  state.history.nextCursor = typeof next === "string" && next !== "" ? next : null;
  state.history.upperRevision = payload && (payload.upper_revision ?? payload.snapshot_upper_revision ?? payload.snapshot_revision ?? null);
  if (!append) el.historyBody.replaceChildren();
  const rows = events.map((event) => {
    const eventId = historyEventValue(event, "event_id", "id");
    const at = historyEventTime(event);
    return {
      event,
      eventId,
      at,
      kind: historyEventValue(event, "kind", "event_kind", "action") || "—",
      // Submit-type rows record the state at commit; later lifecycle events can
      // change it. Same "at commit" annotation the consumer console applies.
      state: (() => {
        const kind = historyEventValue(event, "kind", "event_kind", "action") || "";
        const raw = historyEventValue(event, "result_state", "state", "status") || "—";
        return (kind === "claim-submitted" || kind === "registration-filed") && raw !== "—" ? `${raw} at commit` : raw;
      })(),
      target: (() => {
        const target = event && event.target;
        if (target && typeof target === "object") {
          return [target.resource_type, target.resource_id, target.secondary_id, event.operation_id]
            .filter((value) => typeof value === "string" && value !== "").join(" · ") || "—";
        }
        return historyEventValue(event, "target_id", "client_id", "application_id", "operation_id") || "—";
      })(),
      actor: historyEventValue(event, "actor_client_id", "actor", "client_id") || "—",
    };
  });
  if (!append && rows.length === 0) {
    el.historyBody.replaceChildren(node("p", { className: "panel-empty", text: state.history.nextCursor ? "No matching actions on this page; load the next page to continue." : "No committed business actions match these filters." }));
  } else if (rows.length > 0) {
    const rendered = table([
      { label: "Recorded", render: (row) => row.at === null ? "—" : node("time", { text: utcStamp(row.at), attrs: { datetime: new Date(row.at).toISOString() } }) },
      { label: "Action", render: (row) => row.kind },
      { label: "Recorded state", render: (row) => row.state },
      { label: "Target", mono: true, render: (row) => row.target },
      { label: "Actor", mono: true, render: (row) => row.actor },
      { label: "Event", mono: true, render: (row) => row.eventId || "—" },
      { label: "Details", render: (row) => {
        const button = node("button", { className: "secondary-action small-action", text: "View", attrs: { type: "button", "aria-label": `View history event ${row.eventId || "record"}` } });
        button.disabled = !row.eventId;
        button.addEventListener("click", () => void loadHistoryDetail(row.eventId, button));
        return button;
      } },
    ], rows);
    if (append && el.historyBody.firstElementChild && el.historyBody.firstElementChild.tagName === "TABLE") {
      el.historyBody.firstElementChild.querySelector("tbody").append(...rendered.querySelectorAll("tbody > tr"));
    } else {
      el.historyBody.replaceChildren(rendered);
    }
  }
  const shown = el.historyBody.querySelectorAll("tbody > tr").length;
  el.historyMeta.textContent = `${shown} shown${state.history.upperRevision !== null ? ` · at ledger revision ${state.history.upperRevision}` : ""}`;
  el.historyPage.textContent = state.history.nextCursor ? `${shown} shown · more records available` : `${shown} shown · end of history`;
  el.historyNext.disabled = !state.history.nextCursor || state.history.loading;
}

async function loadHistory({ reset = true, cursor = null } = {}) {
  if (!el.historyBody) return { ok: true, skipped: true };
  const parsed = reset ? historyFiltersFromForm() : { filters: state.history.filters };
  if (parsed.error) {
    setPanelMessage(el.historyStateMessage, "error", parsed.error);
    return { ok: false, kind: "validation" };
  }
  const filters = parsed.filters;
  state.history.filters = filters;
  state.history.loading = true;
  el.historySubmit.disabled = true;
  el.historyNext.disabled = true;
  setPanelMessage(el.historyStateMessage, "degraded", reset ? "Loading committed business history…" : "Loading the next history page…");
  try {
    const result = await api(`/operator/history${historyQuery(filters, cursor)}`);
    const reaction = await gateReaction(result);
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return result;
    }
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return result;
    }
    if (!result.ok) {
      state.history.nextCursor = null;
      el.historyNext.disabled = true;
      setPanelMessage(el.historyStateMessage, result.kind === "network" ? "degraded" : "error", result.kind === "network" ? "History could not be reached. No retry was sent; the prior page remains visible." : `History refused (HTTP ${result.status}).`);
      return result;
    }
    if (reset) state.history.cursor = null;
    else state.history.cursor = cursor;
    renderHistory(result.data, !reset && Boolean(cursor));
    setPanelMessage(el.historyStateMessage, "ok", "History is scoped to this operator authority and the selected filters.");
    if (reset) markDone("reconcile.filter");
    markDone("reconcile.load");
    if (state.journey.intent === "reconcile" && reset && cursor === null) {
      goToStep("reconcile", "reconcile.detail");
    }
    return result;
  } finally {
    state.history.loading = false;
    el.historySubmit.disabled = false;
    el.historyNext.disabled = !state.history.nextCursor;
  }
}

async function loadHistoryDetail(eventId, trigger) {
  if (!eventId) return;
  trigger.disabled = true;
  setPanelMessage(el.historyDetail, "degraded", "Loading event detail…");
  try {
    const result = await api(`/operator/history/${encodeURIComponent(eventId)}`);
    const reaction = await gateReaction(result);
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return;
    }
    if (!result.ok) {
      setPanelMessage(el.historyDetail, result.kind === "network" ? "warning" : "error", `Event detail unavailable${result.status ? ` (HTTP ${result.status})` : ""}.`);
      return;
    }
    el.historyDetail.className = "result-panel is-ok";
    el.historyDetail.replaceChildren(
      node("h3", { text: `Business event ${eventId}` }),
      node("pre", { text: JSON.stringify(result.data, null, 2), attrs: { tabindex: "0" } }),
    );
    markDone("reconcile.detail");
  } finally {
    trigger.disabled = false;
  }
}

function renderOperations() {
  const payload = state.operations;
  if (!payload) return;
  const operations = Array.isArray(payload.operations) ? payload.operations : [];
  el.operationsMeta.textContent = `${operations.length} of last ${payload.capacity || "—"}`;
  if (operations.length === 0) {
    el.operationsBody.replaceChildren(node("p", {
      className: "panel-empty",
      text: "No management writes have been submitted through this shell since it started.",
    }));
  } else {
    el.operationsBody.replaceChildren(table([
      {
        label: "Submitted",
        render: (op) => node("time", { text: utcTime(op.submitted_at_unix_ms), attrs: { datetime: new Date(op.submitted_at_unix_ms).toISOString(), title: utcStamp(op.submitted_at_unix_ms) } }),
      },
      { label: "Action", render: (op) => op.action || "onboard" },
      { label: "Subject", mono: true, render: (op) => op.application_id },
      {
        label: "Outcome",
        render: (op) => node("span", { className: "state-cell" }, [dot(operationTone(op)), node("span", { text: op.code ? `${op.outcome} · ${op.code}` : op.outcome })]),
      },
      { label: "Operation", mono: true, render: (op) => (op.operation_id ? node("span", { text: shortId(op.operation_id), attrs: { title: op.operation_id } }) : "none issued") },
      {
        label: "Last state",
        render: (op) => (op.last_state
          ? node("span", { text: op.last_state, attrs: { title: Number.isFinite(op.last_checked_at_unix_ms) ? `checked ${utcStamp(op.last_checked_at_unix_ms)}` : "from submission" } })
          : "—"),
      },
      {
        label: "Actions",
        render: (op) => {
          if (!operationCheckable(op)) return "";
          const button = node("button", { className: "secondary-action small-action", text: "Check", attrs: { type: "button", "aria-label": `Check operation ${op.operation_id}` } });
          button.addEventListener("click", () => {
            if (op.action === "client-lifecycle") {
              el.lifecycleLookupId.value = op.operation_id;
              goToStep("lifecycle", "lifecycle.result");
              void lookupLifecycleOperation(button);
            } else if (op.action === "registration-approve" || op.action === "registration-refuse") {
              const registrationId = registrationIdForOperation(op);
              if (registrationId) {
                void lookupRegistration(registrationId, button);
              } else {
                setPanelMessage(el.approvalsMeta, "", "This decision has no linked registration record in the current queue. Refresh Registrations before checking it.");
                goToStep("decide", "decide.queue");
              }
            } else {
              el.lookupId.value = op.operation_id;
              goToStep("onboard", "onboard.result");
              void lookupOperation(button);
            }
          });
          return button;
        },
      },
    ], operations, { rowClass: (op) => (op.outcome === "refused" ? "is-refused" : undefined) }));
  }
  markDone("onboard.queue");
  renderRosterApps();
}

function registrationIdForOperation(operation) {
  const explicit = [operation.registration_request_id, operation.request_id_param, operation.target_id]
    .find((value) => typeof value === "string" && value !== "");
  if (explicit) return explicit;
  const app = operation.application_id;
  const remembered = state.registrationByApplication.get(app);
  if (remembered) return remembered;
  const request = (state.approvals || []).find((candidate) => candidate.application_id === app);
  return request && typeof request.request_id === "string" ? request.request_id : null;
}

async function lookupRegistration(requestId, trigger = el.approvalsRefresh) {
  trigger.disabled = true;
  try {
    const result = await api(`/operator/registration-requests/${encodeURIComponent(requestId)}`);
    const reaction = await gateReaction(result);
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return result;
    }
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return result;
    }
    if (!result.ok) {
      renderProblemResult(el.decisionRecord, "Registration record unavailable", result);
      goToStep("decide", "decide.result");
      return result;
    }
    const record = result.data && result.data.result ? result.data.result : result.data;
    renderResult(el.decisionRecord, "ok", "Registration record", [
      ["Request", record.request_id || requestId],
      ["Application", record.application_id],
      ["Status", record.status || record.decision],
      ["Client", record.approved_client_id || record.client_id || "none"],
      ["Decision", record.decision_operation_id || record.operation_id || "not reported"],
      ["Reason", record.reason || "none recorded"],
    ], result.data);
    markDone("decide.result");
    goToStep("decide", "decide.result");
    return result;
  } finally {
    trigger.disabled = false;
  }
}

function renderRoster() {
  const status = state.status;
  if (!status) {
    factList(el.rosterIdentity, [["Status", "unavailable"]]);
    return;
  }
  factList(el.rosterIdentity, [
    ["Client ID", status.client_id],
    ["Key ID", status.key_id],
    ["Token audience", status.token_audience],
    ["Public origin", status.base_url],
    ["Management", status.management_enabled ? "enabled" : "disabled"],
    ["Shell version", status.version],
  ]);
}

function renderRosterApps() {
  const operations = state.operations && Array.isArray(state.operations.operations) ? state.operations.operations : [];
  const byApp = new Map();
  for (const op of operations) {
    if (op.action !== undefined && !["onboard", "registration-approve"].includes(op.action)) continue;
    const entry = byApp.get(op.application_id);
    if (!entry || op.submitted_at_unix_ms > entry.submitted_at_unix_ms) byApp.set(op.application_id, op);
  }
  if (byApp.size === 0) {
    el.rosterApps.replaceChildren(node("p", { className: "panel-empty", text: "No applications submitted by this shell since it started." }));
    return;
  }
  el.rosterApps.replaceChildren(table([
    { label: "Application", mono: true, render: (op) => op.application_id },
    { label: "Latest outcome", render: (op) => node("span", { className: "state-cell" }, [dot(operationTone(op)), node("span", { text: op.action === "registration-approve" ? "approved registration" : (op.last_state || op.outcome) })]) },
    { label: "Seen", num: true, render: (op) => utcTime(op.submitted_at_unix_ms) },
  ], [...byApp.values()]));
}

function renderResult(target, tone, heading, facts, raw) {
  target.className = `result-panel is-${tone}`;
  const list = node("dl", { className: "result-facts" });
  factList(list, facts);
  const children = [node("p", { className: "result-head" }, [dot(tone), node("span", { text: heading })]), list];
  if (raw !== undefined) {
    children.push(node("details", {}, [node("summary", { text: "Raw response" }), node("pre", { text: JSON.stringify(raw, null, 2), attrs: { tabindex: "0" } })]));
  }
  target.replaceChildren(...children);
}

function renderProblemResult(target, heading, result) {
  const problem = result.problem || {};
  const reason = classify(result);
  const facts = [
    ["HTTP", result.status ? String(result.status) : "no response"],
    ["Code", problem.code || (result.kind === "network" ? "shell unreachable" : result.kind)],
    ["Detail", problem.detail || null],
    ["Request", problem.requestId || result.requestId],
  ];
  if (result.status === 429) {
    const retry = result.retryAfter || problem.retry_after || "a short while";
    facts.push(["Retry", `This shell is rate limited. Try again after ${retry}${/^\d+$/.test(String(retry)) ? " seconds" : ""}; keep the form and idempotency key.`]);
  }
  if (result.status === 401 || result.status === 404) {
    facts.push(["Source", "management upstream; the session is still valid"]);
  }
  renderResult(target, reason === "backoff" ? "degraded" : "refused", heading, facts);
}

function pickString(value, ...keys) {
  for (const key of keys) {
    if (value && typeof value === "object" && typeof value[key] === "string") return value[key];
  }
  return null;
}

async function submitOnboard(applicationId, idempotencyKey) {
  el.onboardSubmit.disabled = true;
  el.onboardSubmit.setAttribute("aria-busy", "true");
  renderResult(el.onboardResult, "degraded", "Submitting…", [["Application", applicationId], ["Key", idempotencyKey]]);
  try {
    const result = await api("/operator/applications", {
      method: "POST",
      body: { application_id: applicationId, idempotency_key: idempotencyKey },
    });
    const reaction = await gateReaction(result);
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return;
    }
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return;
    }
    if (result.ok) {
      const data = result.data;
      const operationId = pickString(data, "operation_id") || pickString(data && data.result, "operation_id");
      const opState = pickString(data, "state", "status") || pickString(data && data.result, "state", "status");
      renderResult(el.onboardResult, "ok", "Onboarding accepted", [
        ["Application", applicationId],
        ["Operation", operationId || "not reported"],
        ["State", opState || "not reported"],
        ["Request", result.requestId],
      ], data);
      el.onboardKey.value = randomKey();
      if (operationId) el.lookupId.value = operationId;
      markDone("onboard.file");
      markDone("onboard.result");
      goToStep("onboard", "onboard.result");
    } else {
      renderProblemResult(el.onboardResult, "Onboarding refused · same key kept for a safe retry", result);
    }
    await refreshOperations();
    await refreshActivity();
  } finally {
    el.onboardSubmit.disabled = false;
    el.onboardSubmit.removeAttribute("aria-busy");
  }
}

async function lookupOperation(trigger = el.lookupSubmit) {
  const operationId = el.lookupId.value.trim();
  if (!/^[0-9a-f]{64}$/.test(operationId)) {
    renderResult(el.lookupResult, "refused", "Not sent", [["Reason", "Operation ID must be 64 lowercase hexadecimal characters."]]);
    el.lookupId.focus();
    return;
  }
  trigger.disabled = true;
  try {
    const result = await api(`/operator/operations/${operationId}`);
    const reaction = await gateReaction(result);
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return;
    }
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return;
    }
    if (result.ok) {
      const data = result.data;
      renderResult(el.lookupResult, "ok", "Operation found", [
        ["Operation", pickString(data, "operation_id") || operationId],
        ["State", pickString(data, "state", "status") || pickString(data && data.result, "state", "status") || "not reported"],
        ["Request", result.requestId],
      ], data);
      markDone("onboard.result");
      await refreshOperations();
    } else {
      renderProblemResult(el.lookupResult, "Lookup refused", result);
    }
  } finally {
    trigger.disabled = false;
  }
}

async function submitLifecycle(pending) {
  el.lifecycleSubmit.disabled = true;
  el.lifecycleSubmit.setAttribute("aria-busy", "true");
  const summary = pending.action === "rotate-key"
    ? [["Client", pending.clientId], ["New key", pending.keyId], ["Key", pending.idempotencyKey]]
    : [["Client", pending.clientId], ["Key", pending.idempotencyKey]];
  renderResult(el.lifecycleResult, "degraded", "Submitting…", summary);
  try {
    const body = {
      action: pending.action,
      created_at_unix_seconds: pending.created,
      expected_client_epoch: pending.epochs.client,
      expected_key_epoch: pending.epochs.key,
      expected_grant_epoch: pending.epochs.grant,
      idempotency_key: pending.idempotencyKey,
    };
    if (pending.action === "rotate-key") {
      body.key_id = pending.keyId;
      body.verifying_key = pending.verifyingKey;
    }
    const result = await api(`/operator/clients/${encodeURIComponent(pending.clientId)}/lifecycle`, {
      method: "POST",
      body,
    });
    const reaction = await gateReaction(result);
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return;
    }
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return;
    }
    if (result.ok) {
      const data = result.data;
      const inner = (data && data.result) || {};
      const operationId = pickString(data, "operation_id") || pickString(inner, "operation_id");
      const opState = pickString(data, "state", "status") || pickString(inner, "state", "status");
      const epoch = (name) => (Number.isInteger(inner[name]) ? String(inner[name]) : "not reported");
      renderResult(el.lifecycleResult, "ok", "Lifecycle change accepted", [
        ["Client", pending.clientId],
        ["Action", pending.action],
        ["Operation", operationId || "not reported"],
        ["State", opState || "not reported"],
        ["Epochs now", `client ${epoch("client_epoch")} · key ${epoch("key_epoch")} · grant ${epoch("grant_epoch")}`],
        ["Request", result.requestId],
      ], data);
      el.lifecycleKey.value = randomKey();
      el.lifecycleCreated.value = "";
      if (operationId) el.lifecycleLookupId.value = operationId;
      markDone("lifecycle.compose");
      markDone("lifecycle.confirm");
      markDone("lifecycle.result");
      goToStep("lifecycle", "lifecycle.result");
    } else {
      renderProblemResult(el.lifecycleResult, "Lifecycle change refused · same key kept for a safe retry", result);
    }
    await refreshOperations();
    await refreshActivity();
  } finally {
    el.lifecycleSubmit.disabled = false;
    el.lifecycleSubmit.removeAttribute("aria-busy");
  }
}

async function lookupLifecycleOperation(trigger = el.lifecycleLookupSubmit) {
  const operationId = el.lifecycleLookupId.value.trim();
  if (!/^[0-9a-f]{64}$/.test(operationId)) {
    renderResult(el.lifecycleLookupResult, "refused", "Not sent", [["Reason", "Operation ID must be 64 lowercase hexadecimal characters."]]);
    el.lifecycleLookupId.focus();
    return;
  }
  trigger.disabled = true;
  try {
    const result = await api(`/operator/client-lifecycle-operations/${operationId}`);
    const reaction = await gateReaction(result);
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return;
    }
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return;
    }
    if (result.ok) {
      const data = result.data;
      renderResult(el.lifecycleLookupResult, "ok", "Operation found", [
        ["Operation", pickString(data, "operation_id") || operationId],
        ["State", pickString(data, "state", "status") || pickString(data && data.result, "state", "status") || "not reported"],
        ["Request", result.requestId],
      ], data);
      markDone("lifecycle.result");
      await refreshOperations();
    } else {
      renderProblemResult(el.lifecycleLookupResult, "Lookup refused", result);
    }
  } finally {
    trigger.disabled = false;
  }
}

async function lookupDispute(trigger = el.disputeSubmit) {
  const applicationId = el.disputeApplication.value.trim();
  if (applicationId === "") {
    renderResult(el.disputeResult, "refused", "Not sent", [["Reason", "Enter the application ID."]]);
    el.disputeApplication.focus();
    return;
  }
  const claimId = el.disputeClaim.value.trim();
  if (claimId === "") {
    renderResult(el.disputeResult, "refused", "Not sent", [["Reason", "Enter the claim ID."]]);
    el.disputeClaim.focus();
    return;
  }
  trigger.disabled = true;
  try {
    const result = await api(`/operator/applications/${encodeURIComponent(applicationId)}/claims/${encodeURIComponent(claimId)}/dispute-state`);
    const reaction = await gateReaction(result);
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return;
    }
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return;
    }
    if (result.ok) {
      const data = result.data;
      const events = Array.isArray(data.lifecycle_event_ids) ? data.lifecycle_event_ids : [];
      renderResult(el.disputeResult, "ok", "Dispute state", [
        ["Application", applicationId],
        ["Claim", typeof data.claim_id === "string" ? data.claim_id : claimId],
        ["State", typeof data.state === "string" ? data.state : "not reported"],
        ["Participation epoch", Number.isFinite(data.participation_epoch) ? String(data.participation_epoch) : "not reported"],
        ["Lifecycle events", events.length === 0 ? "none" : events.join(", ")],
        ["Request", result.requestId],
      ], data);
      markDone("dispute.read");
      markDone("dispute.result");
      goToStep("dispute", "dispute.result");
    } else {
      renderProblemResult(el.disputeResult, "Lookup refused", result);
    }
  } finally {
    trigger.disabled = false;
  }
}

async function refreshApprovals() {
  const status = el.approvalsFilter.value;
  const focusedId = document.activeElement && document.activeElement.id;
  const focusedSelection = document.activeElement && typeof document.activeElement.selectionStart === "number"
    ? [document.activeElement.selectionStart, document.activeElement.selectionEnd]
    : null;
  el.approvalsRefresh.disabled = true;
  el.approvalsRefresh.setAttribute("aria-busy", "true");
  // Queue refreshes must not discard a refusal reason someone is composing.
  for (const input of document.querySelectorAll("input[id^='decision-reason-']")) {
    const requestId = input.id.slice("decision-reason-".length);
    if (requestId && input.value !== "") state.approvalDrafts.set(requestId, input.value);
  }
  if (!state.approvalsLoaded) {
    setPanelMessage(el.approvalsList, "degraded", "Loading registration queue…");
  }
  try {
    const result = await api(`/operator/registration-requests?status=${encodeURIComponent(status)}`);
    const reaction = await gateReaction(result);
    if (reaction === "absent") {
      showView("absent", "The operator role disappeared while you were working.");
      return;
    }
    if (reaction === "unauthorized") {
      lock("The session ended. Log in again.");
      return;
    }
    if (!result.ok) {
      if (!state.approvalsLoaded) {
        setPanelMessage(el.approvalsList, result.kind === "network" ? "degraded" : "error", result.kind === "network" ? "Registration queue could not be reached." : `Registration queue refused (HTTP ${result.status}).`);
      } else {
        el.approvalsMeta.textContent = "Refresh failed · showing previous queue";
      }
      renderProblemResult(el.approvalsResult, "Queue refresh failed", result);
      return;
    }
    const requests = Array.isArray(result.data.requests) ? result.data.requests : [];
    state.approvals = requests;
    for (const request of requests) {
      if (typeof request.application_id === "string" && typeof request.request_id === "string") {
        state.registrationByApplication.set(request.application_id, request.request_id);
      }
    }
    state.approvalsLoaded = true;
    el.approvalsMeta.textContent = `${requests.length} ${status}`;
    renderApprovals(requests);
    markDone("decide.queue");
    if (focusedId) {
      const focused = $(focusedId);
      if (focused) {
        focused.focus({ preventScroll: true });
        if (focusedSelection && typeof focused.setSelectionRange === "function") {
          focused.setSelectionRange(focusedSelection[0], focusedSelection[1]);
        }
      }
    }
  } finally {
    el.approvalsRefresh.disabled = false;
    el.approvalsRefresh.removeAttribute("aria-busy");
  }
}

async function warmRegistrationIndex() {
  const result = await api("/operator/registration-requests?status=all");
  if (!result.ok) return result;
  const requests = Array.isArray(result.data.requests) ? result.data.requests : [];
  for (const request of requests) {
    if (typeof request.application_id === "string" && typeof request.request_id === "string") {
      state.registrationByApplication.set(request.application_id, request.request_id);
    }
  }
  return result;
}

function approvalFacts(request) {
  const requestId = typeof request.request_id === "string" ? request.request_id : "";
  const facts = [
    ["Application", pickString(request, "application_id")],
    ["Request", requestId ? `${requestId.slice(0, 12)}…` : null],
    ["Key", pickString(request, "key_id")],
    ["Verifying key", pickString(request, "verifying_key")],
    ["Contact", pickString(request, "contact")],
    ["Subjects", Array.isArray(request.subjects) ? request.subjects.join(", ") : null],
    ["Filed by", pickString(request, "filed_by_client_id")],
    ["Filed at", Number.isFinite(request.filed_at_unix_seconds) ? utcStamp(request.filed_at_unix_seconds * 1000) : null],
    ["Status", pickString(request, "status")],
  ];
  if (request.status !== "pending") {
    facts.push(
      ["Decided by", pickString(request, "decided_by_client_id")],
      ["Decision operation", pickString(request, "decision_operation_id")],
      ["Client", pickString(request, "approved_client_id")],
      ["Reason", pickString(request, "reason")],
    );
  }
  const list = node("dl", { className: "result-facts" });
  factList(list, facts.filter(([, value]) => value !== null && value !== ""));
  return list;
}

function checkRecordButton(requestId) {
  const check = node("button", {
    className: "secondary-action small-action",
    text: "Check record",
    attrs: { type: "button", "aria-label": `Check registration record ${requestId}` },
  });
  check.addEventListener("click", () => void lookupRegistration(requestId, check));
  return node("div", { className: "approval-record-actions" }, [check]);
}

function buildApprovalCard(request) {
  const requestId = typeof request.request_id === "string" ? request.request_id : "";
  const card = node("article", { className: "approval-card" }, [
    node("h4", { text: pickString(request, "application_id") || requestId }),
    approvalFacts(request),
  ]);
  if (request.status === "pending" && requestId !== "") {
    const decide = node("button", {
      className: "secondary-action",
      text: "Decide…",
      attrs: { type: "button", "aria-label": `Decide registration ${requestId}` },
    });
    decide.addEventListener("click", () => openDecision(request));
    card.appendChild(node("div", { className: "approval-actions" }, [decide]));
  }
  if (requestId !== "") {
    card.appendChild(checkRecordButton(requestId));
  }
  return card;
}

function renderApprovals(requests) {
  if (requests.length === 0) {
    el.approvalsList.replaceChildren(node("p", {
      className: "panel-empty",
      text: "No registration requests match this filter. The queue is loaded and current.",
    }));
  } else {
    el.approvalsList.replaceChildren(...requests.map((request) => buildApprovalCard(request)));
  }
  if (!state.decisionRequest) return;
  const current = requests.find((candidate) => candidate.request_id === state.decisionRequest);
  // A refresh that shows the picked request already decided retires the decision pane;
  // one filtered out of view leaves the drafted reason and the panel untouched.
  if (!current) return;
  if (current.status !== "pending") {
    resetDecisionPanel();
    return;
  }
  renderDecisionPanel(current);
}

function renderDecisionPanel(request) {
  const requestId = request.request_id;
  const reasonId = `decision-reason-${requestId}`;
  const reason = node("input", {
    attrs: { id: reasonId, type: "text", autocomplete: "off", spellcheck: "false", maxlength: "512", placeholder: "Reason (required to refuse)" },
  });
  reason.value = state.approvalDrafts.get(requestId) || "";
  reason.addEventListener("input", () => {
    if (reason.value === "") state.approvalDrafts.delete(requestId);
    else state.approvalDrafts.set(requestId, reason.value);
  });
  const approve = node("button", { className: "secondary-action", text: "Approve", attrs: { type: "button" } });
  const refuse = node("button", { className: "danger-action", text: "Refuse", attrs: { type: "button" } });
  approve.addEventListener("click", () => reviewDecision(request, true, reason.value.trim()));
  refuse.addEventListener("click", () => reviewDecision(request, false, reason.value.trim()));
  el.decisionPanel.replaceChildren(node("article", { className: "approval-card" }, [
    node("h4", { text: pickString(request, "application_id") || requestId }),
    approvalFacts(request),
    node("div", { className: "approval-actions" }, [
      node("div", { className: "field" }, [
        node("label", { text: "Reason", attrs: { for: reasonId } }),
        reason,
      ]),
      approve,
      refuse,
    ]),
  ]));
}

function openDecision(request) {
  state.decisionRequest = typeof request.request_id === "string" ? request.request_id : null;
  if (!state.decisionRequest) return;
  renderDecisionPanel(request);
  markDone("decide.queue");
  markDone("decide.decide");
  goToStep("decide", "decide.decide");
}

function decisionOutcomeUnknown(result) {
  return result.kind === "network"
    || result.kind === "protocol"
    || result.status === 408
    || result.status === 429
    || (Number.isInteger(result.status) && result.status >= 500);
}

function registrationRecord(result) {
  return result && result.data && result.data.result ? result.data.result : (result ? result.data : null);
}

function appendDecisionRecovery(pending, checked = false) {
  const actions = node("div", { className: "result-action" });
  const check = node("button", {
    className: "secondary-action small-action",
    text: "Check registration record",
    attrs: { type: "button", "aria-label": `Check registration record ${pending.requestId}` },
  });
  const retry = node("button", {
    className: "primary-action small-action",
    text: "Retry same decision",
    attrs: { type: "button" },
  });
  retry.disabled = !checked;
  check.addEventListener("click", async () => {
    check.disabled = true;
    const lookup = await lookupRegistration(pending.requestId, check);
    if (!lookup || !lookup.ok) {
      // lookupRegistration has rendered the typed lookup failure. Keep the
      // original key and require a successful record check before retrying.
      appendDecisionRecovery(pending, false);
      return;
    }
    const record = registrationRecord(lookup);
    const status = pickString(record, "status", "decision");
    const normalizedStatus = status ? status.toLowerCase() : null;
    const resolvedStatus = new Set(["approved", "refused", "approve", "refuse", "rejected", "denied"]);
    if (normalizedStatus && resolvedStatus.has(normalizedStatus)) {
      state.pendingDecision = null;
      renderResult(el.decisionRecord, "ok", "Decision already recorded", [
        ["Request", pending.requestId],
        ["Status", status],
        ["Decision", pickString(record, "decision_operation_id", "operation_id") || "not reported"],
        ["Retry", "No retry was sent after the record check."],
      ], lookup.data);
      return;
    }
    if (status !== "pending") {
      renderResult(el.decisionRecord, "degraded", "Record needs review", [
        ["Request", pending.requestId],
        ["Status", status || "not reported"],
        ["Retry", "The same decision remains retained; retry is disabled until the record is explicitly pending."],
      ], lookup.data);
      appendDecisionRecovery(pending, false);
      return;
    }
    pending.recordChecked = true;
    renderResult(el.decisionRecord, "degraded", "Decision outcome still pending", [
      ["Request", pending.requestId],
      ["Decision", pending.approve ? "approve" : "refuse"],
      ["Idempotency key", pending.key],
      ["Record", "pending; the exact key is safe to retry"],
    ], lookup.data);
    appendDecisionRecovery(pending, true);
  });
  retry.addEventListener("click", () => {
    if (state.pendingDecision !== pending || !pending.recordChecked) return;
    pending.recordChecked = false;
    void submitDecision(pending);
  });
  actions.append(check, retry);
  el.decisionRecord.appendChild(actions);
}

function renderUnknownDecision(pending, result) {
  const detail = result.kind === "network"
    ? "No response was received. The decision may have committed. Check the registration record before retrying."
    : "The decision response was unreadable or retryable. Check the registration record before retrying the exact same key.";
  renderResult(el.decisionRecord, "degraded", "Decision outcome unknown", [
    ["Application", pending.applicationId],
    ["Decision", pending.approve ? "approve" : "refuse"],
    ["Idempotency key", pending.key],
    ["Detail", detail],
  ]);
  appendDecisionRecovery(pending, false);
}

function reviewDecision(request, approve, reason) {
  const requestId = request.request_id;
  if (!approve && reason === "") {
    renderResult(el.approvalsResult, "refused", "Not sent", [["Reason", "A refusal must record a reason."]]);
    return;
  }
  const normalizedReason = reason === "" ? null : reason;
  const existing = state.pendingDecision;
  const sameDecision = existing
    && existing.requestId === requestId
    && existing.approve === approve
    && existing.reason === normalizedReason;
  state.pendingDecision = sameDecision
    ? existing
    : { requestId, applicationId: request.application_id, approve, reason: normalizedReason, key: randomKey(), recordChecked: false };
  state.pendingDecision.recordChecked = false;
  el.confirmHeading.textContent = approve ? "Confirm registration approval" : "Confirm registration refusal";
  el.confirmAccept.textContent = approve ? "Approve request" : "Refuse request";
  factList(el.confirmFacts, [
    ["Action", `POST /operator/registration-requests/${requestId}/${approve ? "approve" : "refuse"}`],
    ["Application", request.application_id],
    ["Key", pickString(request, "key_id")],
    ["Subjects", Array.isArray(request.subjects) ? request.subjects.join(", ") : ""],
    ["Reason", reason === "" ? "(none)" : reason],
    ["Idempotency key", state.pendingDecision.key],
    ["Target", "management origin (server-side)"],
  ]);
  el.confirmDialog.returnValue = "";
  el.confirmDialog.showModal();
}

async function submitDecision(pending) {
  renderResult(el.approvalsResult, "degraded", "Submitting…", [
    ["Application", pending.applicationId],
    ["Decision", pending.approve ? "approve" : "refuse"],
    ["Key", pending.key],
  ]);
  const result = await api(`/operator/registration-requests/${pending.requestId}/${pending.approve ? "approve" : "refuse"}`, {
    method: "POST",
    body: { idempotency_key: pending.key, reason: pending.reason },
  });
  const reaction = await gateReaction(result);
  if (reaction === "unauthorized") {
    lock("The session ended. Log in again.");
    return;
  }
  if (reaction === "absent") {
    showView("absent", "The operator role disappeared while you were working.");
    return;
  }
  if (result.ok) {
    const inner = (result.data && result.data.result) || {};
    renderResult(el.decisionRecord, "ok", "Decision recorded", [
      ["Application", pending.applicationId],
      ["Decision", pickString(inner, "decision") || (pending.approve ? "approved" : "refused")],
      ["Client", pickString(inner, "client_id") || "none (refused)"],
      ["Operation", pickString(inner, "operation_id") || "not reported"],
      ["Request", result.requestId],
    ], result.data);
    state.pendingDecision = null;
    resetDecisionPanel();
    markDone("decide.decide");
    markDone("decide.result");
    goToStep("decide", "decide.result");
  } else if (decisionOutcomeUnknown(result)) {
    // Keep this object and its key alive. A missing, malformed, throttled,
    // or 5xx response cannot prove that the management write did not commit.
    pending.recordChecked = false;
    renderUnknownDecision(pending, result);
    goToStep("decide", "decide.result");
  } else {
    state.pendingDecision = null;
    renderProblemResult(el.approvalsResult, "Decision refused", result);
  }
  if (result.ok || !decisionOutcomeUnknown(result)) {
    await refreshApprovals();
    await refreshOperations();
    await refreshActivity();
  }
}

// ---------------------------------------------------------------- Polling

function setSampleLabel(tone, text) {
  el.sampleState.className = `console-status${tone ? ` is-${tone}` : ""}`;
  el.sampleLabel.textContent = text;
}

function refreshSampleLabel() {
  if (state.view !== "live") return;
  if (state.paused) {
    setSampleLabel("degraded", state.lastGoodAt ? `paused · last ${ago(state.lastGoodAt)}` : "paused");
    return;
  }
  if (state.lastProblem === "backoff") {
    setSampleLabel("degraded", `backing off ${Math.round(state.backoffMs / 1000)}s · last ${ago(state.lastGoodAt)}`);
    return;
  }
  if (state.lastProblem) {
    setSampleLabel("refused", `${state.lastProblem} · stale since ${utcTime(state.lastGoodAt)}`);
    return;
  }
  setSampleLabel(null, state.lastGoodAt ? `sampled ${ago(state.lastGoodAt)}` : "sampling…");
}

async function refreshOperations() {
  const result = await api("/operator/operations");
  if (result.ok) {
    state.operations = result.data;
    renderOperations();
  }
  return result;
}

async function refreshActivity() {
  const query = state.latestSeq > 0 ? `?after=${state.latestSeq}&limit=500` : "?limit=500";
  let result = await api(`/operator/activity${query}`);
  if (result.ok) {
    mergeActivity(result.data);
    if (state.feedRestarted) {
      state.feedRestarted = false;
      result = await api("/operator/activity?limit=500");
      if (result.ok) mergeActivity(result.data);
    }
  }
  return result;
}

async function refreshStatus() {
  const result = await api("/operator/status");
  if (result.ok) {
    state.status = result.data;
    renderRoster();
  }
  return result;
}

// One poll: the shell caches upstream samples for two seconds, so these share one probe.
async function pollOnce() {
  if (state.inFlight) return;
  state.inFlight = true;
  try {
    const wantStatus = state.status === null || state.tick % STATUS_EVERY === 0;
    const wantOperations = state.operations === null || state.tick % OPERATIONS_EVERY === 0;
    const calls = [
      api("/operator/readiness"),
      api("/operator/alerts"),
      api("/operator/traffic"),
      refreshActivity(),
      wantStatus ? refreshStatus() : Promise.resolve({ ok: true, skipped: true }),
      wantOperations ? refreshOperations() : Promise.resolve({ ok: true, skipped: true }),
    ];
    const [readiness, alerts, traffic, ...rest] = await Promise.all(calls);
    const all = [readiness, alerts, traffic, ...rest];
    const reactions = all.map(classify);

    if (reactions.includes("unauthorized")) {
      lock("The session ended. Log in again.");
      return;
    }
    if (reactions.includes("absent")) {
      stopPolling();
      state.csrf = null;
      showView("absent", "The operator routes answered 404: the role is not enabled on this shell.");
      return;
    }

    if (readiness.ok) state.readiness = readiness.data;
    if (alerts.ok) state.alerts = alerts.data;
    if (traffic.ok) state.traffic = traffic.data;

    const failed = reactions.find((r) => r !== "ok");
    if (!failed) {
      state.lastGoodAt = Date.now();
      state.lastProblem = null;
      state.backoffMs = 0;
    } else if (failed === "backoff") {
      state.lastProblem = "backoff";
      state.backoffMs = Math.min(MAX_BACKOFF_MS, state.backoffMs ? state.backoffMs * 2 : POLL_MS * 2);
    } else {
      state.lastProblem = failed === "unreachable" ? "shell unreachable" : failed === "protocol" ? "unreadable response" : "refused";
    }
    el.live.classList.toggle("is-stale", Boolean(state.lastProblem) && state.lastProblem !== "backoff");

    renderAttention();
    renderOverview();
    renderAlerts();
    renderTraffic();
    refreshSampleLabel();
    state.tick += 1;
  } finally {
    state.inFlight = false;
  }
}

function schedule(delay) {
  clearTimeout(state.timer);
  if (state.paused || state.view !== "live" || document.hidden) return;
  state.timer = setTimeout(async () => {
    await pollOnce();
    schedule(state.backoffMs || POLL_MS);
  }, delay);
}

function stopPolling() {
  clearTimeout(state.timer);
  state.timer = null;
}

function setPaused(paused) {
  state.paused = paused;
  el.pollToggle.setAttribute("aria-pressed", String(paused));
  el.pollToggle.querySelector("use").setAttribute("href", paused ? "#i-play" : "#i-pause");
  el.pollToggle.querySelector("span").textContent = paused ? "Resume" : "Pause";
  refreshSampleLabel();
  if (paused) stopPolling();
  else schedule(0);
}

// ---------------------------------------------------------------- Unlock

function unlockProblem(result, reaction) {
  const messages = {
    unauthorized: "The shell refused this token (401 invalid-token).",
    unreachable: "The shell could not be reached. Check the network, then try again.",
    backoff: "The shell is busy (HTTP 429/503). Wait a few seconds, then try again.",
    protocol: "The shell sent a response this console cannot read.",
    refused: `The shell refused the request (HTTP ${result.status}${result.problem ? ` ${result.problem.code}` : ""}).`,
  };
  showView("locked", messages[reaction] || "Unlock failed.");
  goToStep(state.journey.intent, CREDENTIAL_STEP);
}

async function enterLive(status) {
  state.status = status;
  showView("live");
  renderRoster();
  renderAttention();
  el.onboardKey.value = el.onboardKey.value || randomKey();
  el.lifecycleKey.value = el.lifecycleKey.value || randomKey();
  syncLifecycleKeyFields();
  markDone(CREDENTIAL_STEP);
  showPane(false);
  await pollOnce();
  // Load operator-owned data on entry and on every successful session resume.
  // These calls only replace their result regions, so form drafts and focus stay intact.
  await Promise.allSettled([refreshApprovals(), warmRegistrationIndex(), refreshClients(), loadHistory(), refreshIdentity()]);
  schedule(state.backoffMs || POLL_MS);
}

async function unlock(token) {
  const login = await api("/operator/session", { method: "POST", body: { token } });
  const reaction = classify(login);
  if (reaction === "absent") {
    showView("absent", "The operator routes answered 404: the role is not enabled on this shell.");
    return;
  }
  const loginBody = login.data !== null && typeof login.data === "object" ? login.data : null;
  if (!login.ok || loginBody === null || typeof loginBody.csrf_token !== "string" || loginBody.csrf_token === "") {
    unlockProblem(login, reaction);
    return;
  }
  state.csrf = loginBody.csrf_token;
  const status = await api("/operator/status");
  if (!status.ok) {
    state.csrf = null;
    unlockProblem(status, classify(status));
    return;
  }
  await enterLive(status.data);
}

async function resume() {
  const session = await api("/operator/session");
  const reaction = classify(session);
  if (reaction === "absent") {
    showView("absent", "The operator routes answered 404: the role is not enabled on this shell.");
    return;
  }
  const sessionBody = session.data !== null && typeof session.data === "object" ? session.data : null;
  if (!session.ok || sessionBody === null || typeof sessionBody.csrf_token !== "string" || sessionBody.csrf_token === "") {
    state.csrf = null;
    state.ssoAvailable = sessionBody !== null && sessionBody.sso_available === true;
    showView("locked");
    return;
  }
  state.csrf = sessionBody.csrf_token;
  const status = await api("/operator/status");
  if (!status.ok) {
    state.csrf = null;
    showView("locked");
    return;
  }
  await enterLive(status.data);
}

// ---------------------------------------------------------------- Events

el.gateForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const token = el.gateToken.value.trim();
  if (token.length < 16) {
    el.gateMessage.textContent = "An operator token is at least 16 bytes.";
    el.gateToken.focus();
    return;
  }
  el.gateSubmit.disabled = true;
  el.gateMessage.textContent = "";
  void unlock(token).finally(() => {
    el.gateSubmit.disabled = false;
  });
});

el.lockButton.addEventListener("click", () => {
  logout();
});

el.pollToggle.addEventListener("click", () => setPaused(!state.paused));

for (const button of el.feedFilters) {
  button.addEventListener("click", () => {
    state.filter = button.dataset.filter;
    for (const other of el.feedFilters) {
      other.setAttribute("aria-pressed", String(other === button));
    }
    rebuildFeed();
  });
}

el.onboardKeyRegen.addEventListener("click", () => {
  el.onboardKey.value = randomKey();
});

el.onboardForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const applicationId = el.onboardApp.value.trim();
  const key = el.onboardKey.value.trim();
  if (applicationId === "") {
    renderResult(el.onboardResult, "refused", "Not sent", [["Reason", "Enter the preapproved application ID."]]);
    el.onboardApp.focus();
    return;
  }
  if (!/^[A-Za-z0-9_-]{22,128}$/.test(key)) {
    renderResult(el.onboardResult, "refused", "Not sent", [["Reason", "Idempotency key must be 22–128 characters of A–Z, a–z, 0–9, - or _."]]);
    el.onboardKey.focus();
    return;
  }
  state.pendingOnboard = { applicationId, key };
  el.confirmHeading.textContent = "Confirm onboarding";
  el.confirmAccept.textContent = "Onboard application";
  factList(el.confirmFacts, [
    ["Action", "POST /operator/applications"],
    ["Application", applicationId],
    ["Idempotency key", key],
    ["Target", "management origin (server-side)"],
  ]);
  el.confirmDialog.returnValue = "";
  el.confirmDialog.showModal();
});

el.confirmDialog.addEventListener("close", () => {
  const onboard = state.pendingOnboard;
  const lifecycle = state.pendingLifecycle;
  const decision = state.pendingDecision;
  state.pendingOnboard = null;
  state.pendingLifecycle = null;
  if (el.confirmDialog.returnValue !== "confirm") {
    state.pendingDecision = null;
    if (decision) {
      const reason = el.decisionPanel.querySelector("input");
      (reason || el.decisionPanel).focus();
    } else {
      (lifecycle ? el.lifecycleSubmit : el.onboardSubmit).focus();
    }
    return;
  }
  el.approvalsResult.replaceChildren();
  if (onboard) void submitOnboard(onboard.applicationId, onboard.key);
  if (lifecycle) void submitLifecycle(lifecycle);
  if (decision) void submitDecision(decision);
});

el.disputeToLifecycle.addEventListener("click", () => {
  markDone("dispute.decide");
  selectIntent("lifecycle");
});

el.lookupForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void lookupOperation();
});

function lifecycleAction() {
  const checked = document.querySelector('input[name="lifecycle-action"]:checked');
  return checked ? checked.value : "rotate-key";
}

function syncLifecycleKeyFields() {
  el.lifecycleKeyFields.hidden = lifecycleAction() !== "rotate-key";
}

for (const radio of document.querySelectorAll('input[name="lifecycle-action"]')) {
  radio.addEventListener("change", syncLifecycleKeyFields);
}

el.lifecycleKeyRegen.addEventListener("click", () => {
  el.lifecycleKey.value = randomKey();
  el.lifecycleCreated.value = "";
});

function readEpoch(input, label) {
  const raw = input.value.trim();
  if (!/^[0-9]{1,19}$/.test(raw)) {
    renderResult(el.lifecycleResult, "refused", "Not sent", [["Reason", `${label} epoch must be a non-negative integer.`]]);
    input.focus();
    return null;
  }
  const value = Number(raw);
  if (!Number.isSafeInteger(value) || value < 0) {
    renderResult(el.lifecycleResult, "refused", "Not sent", [["Reason", `${label} epoch must be a safe non-negative integer.`]]);
    input.focus();
    return null;
  }
  return value;
}

el.lifecycleForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const clientId = el.lifecycleClient.value.trim();
  const key = el.lifecycleKey.value.trim();
  const action = lifecycleAction();
  if (clientId === "") {
    renderResult(el.lifecycleResult, "refused", "Not sent", [["Reason", "Enter the client ID."]]);
    el.lifecycleClient.focus();
    return;
  }
  const clientEpoch = readEpoch(el.lifecycleEpochClient, "Client");
  if (clientEpoch === null) return;
  const keyEpoch = readEpoch(el.lifecycleEpochKey, "Key");
  if (keyEpoch === null) return;
  const grantEpoch = readEpoch(el.lifecycleEpochGrant, "Grant");
  if (grantEpoch === null) return;
  if (!/^[A-Za-z0-9_-]{22,128}$/.test(key)) {
    renderResult(el.lifecycleResult, "refused", "Not sent", [["Reason", "Idempotency key must be 22–128 characters of A–Z, a–z, 0–9, - or _."]]);
    el.lifecycleKey.focus();
    return;
  }
  // Minted once per logical submission and kept across retries, like the key: a replay
  // must be byte-identical, and created_at is part of the fingerprinted body.
  if (el.lifecycleCreated.value === "") {
    el.lifecycleCreated.value = String(Math.floor(Date.now() / 1000));
  }
  const pending = {
    clientId,
    action,
    idempotencyKey: key,
    created: Number(el.lifecycleCreated.value),
    epochs: { client: clientEpoch, key: keyEpoch, grant: grantEpoch },
  };
  const facts = [
    ["Action", `POST /operator/clients/${clientId}/lifecycle`],
    ["Lifecycle action", action],
    ["Client", clientId],
    ["Expected epochs", `client ${clientEpoch} · key ${keyEpoch} · grant ${grantEpoch}`],
  ];
  // Rotating or disabling this shell's own workload client severs the credential the
  // console itself runs on; flag it in the confirm rather than letting it surprise you.
  if (state.status && clientId === state.status.client_id) {
    facts.push(["Warning", "This client is the shell's own workload identity; the change severs the credential this console signs with until the shell is reconfigured."]);
  }
  if (action === "rotate-key") {
    const keyId = el.lifecycleKeyId.value.trim();
    const verifyingKey = el.lifecycleVerifying.value.trim();
    if (keyId === "") {
      renderResult(el.lifecycleResult, "refused", "Not sent", [["Reason", "Enter the new key ID."]]);
      el.lifecycleKeyId.focus();
      return;
    }
    if (!/^[A-Za-z0-9_-]{43}$/.test(verifyingKey)) {
      renderResult(el.lifecycleResult, "refused", "Not sent", [["Reason", "Verifying key must be 43 unpadded base64url characters."]]);
      el.lifecycleVerifying.focus();
      return;
    }
    pending.keyId = keyId;
    pending.verifyingKey = verifyingKey;
    facts.push(["New key ID", keyId]);
  }
  facts.push(["Idempotency key", key], ["Target", "management origin (server-side)"]);
  state.pendingLifecycle = pending;
  el.confirmHeading.textContent = "Confirm lifecycle change";
  el.confirmAccept.textContent = "Send lifecycle change";
  factList(el.confirmFacts, facts);
  el.confirmDialog.returnValue = "";
  el.confirmDialog.showModal();
});

el.lifecycleLookupForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void lookupLifecycleOperation();
});

el.disputeForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void lookupDispute();
});

el.approvalsFilterForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void refreshApprovals();
});

el.clientsRefresh?.addEventListener("click", () => void refreshClients());

el.historyFilterForm?.addEventListener("submit", (event) => {
  event.preventDefault();
  void loadHistory({ reset: true });
});

el.historyClear?.addEventListener("click", () => {
  el.historyKind.value = "";
  el.historyState.value = "";
  el.historyIdentifier.value = "";
  el.historyFrom.value = "";
  el.historyTo.value = "";
  el.historyLimit.value = "50";
  state.history.cursor = null;
  state.history.nextCursor = null;
  state.history.filters = null;
  el.historyBody.replaceChildren();
  el.historyDetail.replaceChildren();
  el.historyMeta.textContent = "Not loaded";
  el.historyPage.textContent = "No page loaded.";
  el.historyNext.disabled = true;
  setPanelMessage(el.historyStateMessage, "", "Choose filters, then load the first page.");
  journeyDone.delete("reconcile.load");
  journeyDone.delete("reconcile.detail");
  updateRail();
});

el.historyNext?.addEventListener("click", () => {
  if (state.history.nextCursor && !state.history.loading) {
    void loadHistory({ reset: false, cursor: state.history.nextCursor });
  }
});

document.addEventListener("visibilitychange", () => {
  if (state.view !== "live") return;
  if (document.hidden) stopPolling();
  else {
    void refreshApprovals();
    void refreshClients();
    schedule(0);
  }
});

// Relative times age in place without refetching.
setInterval(() => {
  refreshSampleLabel();
  if (state.view === "live" && state.readiness) renderOverview();
}, 1_000);

// ---------------------------------------------------------------- Boot

(function boot() {
  wireJourney();
  showPane(false);
  void resume();
})();

// ---------------------------------------------------------------- Identity adjudication
//
// Present only when the shell holds its own adjudicator credential: GET /operator/identity is
// 404 otherwise and the section stays hidden. Every write goes through api() (CSRF header) with
// an idempotency key that is kept per action until that action succeeds, so a retry after a
// lost response is the same operation.

const identity = {
  section: $("identity"),
  adjudicator: $("identity-adjudicator"),
  subject: $("identity-subject"),
  reason: $("identity-reason"),
  personForm: $("identity-person-form"),
  canonicalize: $("identity-canonicalize"),
  compromise: $("identity-compromise"),
  caseForm: $("identity-case-form"),
  caseId: $("identity-case"),
  decision: $("identity-decision"),
  closeCase: $("identity-close-case"),
  personResult: $("identity-person-result"),
  proposeForm: $("identity-propose-form"),
  proposalKind: $("identity-proposal-kind"),
  proposalBody: $("identity-proposal-body"),
  decideForm: $("identity-decide-form"),
  proposalId: $("identity-proposal-id"),
  expectedDigest: $("identity-expected-digest"),
  approve: $("identity-approve"),
  withdraw: $("identity-withdraw"),
  refuse: $("identity-refuse"),
  proposalResult: $("identity-proposal-result"),
  confirmDialog: $("identity-confirm-dialog"),
  confirmFacts: $("identity-confirm-facts"),
  keys: new Map(),
};

const IDENTITY_TEMPLATES = {
  merge: { case: "", continuing: "", duplicate: "", rebind: [], reason_class: "" },
  split: { case: "", merge_case: "", assignments: {}, reason_class: "" },
};

function identityKey(action) {
  if (!identity.keys.has(action)) identity.keys.set(action, randomKey());
  return identity.keys.get(action);
}

function identityCaseId() {
  return `case-${randomKey().slice(0, 12)}`;
}

function identityTemplate() {
  identity.proposalBody.value = JSON.stringify(IDENTITY_TEMPLATES[identity.proposalKind.value], null, 2);
}

async function refreshIdentity() {
  const result = await api("/operator/identity");
  if (!result.ok) {
    identity.section.hidden = true;
    return;
  }
  identity.adjudicator.textContent = pickString(result.data, "adjudicator_client_id") || "unknown";
  identity.section.hidden = false;
  if (identity.caseId.value === "") identity.caseId.value = identityCaseId();
  if (identity.proposalBody.value === "") identityTemplate();
}

/// Handle the gate reactions every identity call shares. Returns true when the caller stops.
async function identityGate(result) {
  const reaction = await gateReaction(result);
  if (reaction === "unauthorized") {
    lock("The session ended. Log in again.");
    return true;
  }
  if (reaction === "absent") {
    identity.section.hidden = true;
    return true;
  }
  return false;
}

function personFacts(data) {
  return [
    ["Person", pickString(data, "subject")],
    ["Disposition", pickString(data, "disposition")],
    ["Control", pickString(data, "control")],
    ["Resolution", pickString(data, "resolution")],
    ["Uncertainty", pickString(data, "uncertainty") || "none"],
    ["Open case", pickString(data, "open_case") || "none"],
    ["Person epoch", data && data.person_epoch !== undefined ? String(data.person_epoch) : null],
  ];
}

function requireField(input, message, target) {
  const value = input.value.trim();
  if (value === "") {
    renderResult(target, "refused", message, []);
    input.focus();
    return null;
  }
  return value;
}

async function identityWrite(action, path, body, target, heading) {
  const key = identityKey(action);
  renderResult(target, "degraded", "Submitting…", [["Action", action], ["Idempotency key", key]]);
  const result = await api(path, { method: "POST", body: { ...body, idempotency_key: key } });
  if (await identityGate(result)) return null;
  if (!result.ok) {
    renderProblemResult(target, `${heading} refused`, result);
    return null;
  }
  identity.keys.delete(action);
  const outcome = result.data && result.data.result ? result.data.result : result.data;
  return { outcome, result };
}

async function readPerson() {
  const subject = requireField(identity.subject, "Enter a canonical person id.", identity.personResult);
  if (subject === null) return;
  const result = await api(`/operator/identity/persons/${encodeURIComponent(subject)}`);
  if (await identityGate(result)) return;
  if (!result.ok) {
    renderProblemResult(identity.personResult, "Person state unavailable", result);
    return;
  }
  renderResult(identity.personResult, "ok", "Person state", personFacts(result.data), result.data);
}

async function personWrite(action, suffix, heading) {
  const subject = requireField(identity.subject, "Enter a canonical person id.", identity.personResult);
  const reason = subject === null ? null : requireField(identity.reason, "Enter a reason class.", identity.personResult);
  if (reason === null) return;
  const written = await identityWrite(
    action,
    `/operator/identity/persons/${encodeURIComponent(subject)}/${suffix}`,
    { reason_class: reason },
    identity.personResult,
    heading,
  );
  if (written) {
    renderResult(identity.personResult, "ok", `${heading} recorded`, [
      ...personFacts(written.outcome),
      ["Operation", pickString(written.outcome, "operation_id")],
      ["Request", written.result.requestId],
    ], written.result.data);
  }
}

async function caseWrite(open) {
  const subject = requireField(identity.subject, "Enter a canonical person id.", identity.personResult);
  const reason = subject === null ? null : requireField(identity.reason, "Enter a reason class.", identity.personResult);
  const caseId = reason === null ? null : requireField(identity.caseId, "Enter a case id.", identity.personResult);
  if (caseId === null) return;
  const base = `/operator/identity/persons/${encodeURIComponent(subject)}/resolution-cases`;
  const written = open
    ? await identityWrite("identity-case-open", base, { case: caseId, decision: identity.decision.value, reason_class: reason }, identity.personResult, "Open case")
    : await identityWrite("identity-case-close", `${base}/${encodeURIComponent(caseId)}/close`, { reason_class: reason }, identity.personResult, "Close case");
  if (written) {
    renderResult(identity.personResult, "ok", open ? "Case opened" : "Case closed", [
      ...personFacts(written.outcome),
      ["Case", caseId],
      ["Operation", pickString(written.outcome, "operation_id")],
    ], written.result.data);
    if (!open) identity.caseId.value = identityCaseId();
  }
}

function proposalFacts(proposal) {
  return [
    ["Proposal", pickString(proposal, "proposal_id")],
    ["Kind", pickString(proposal, "kind")],
    ["Case", pickString(proposal, "case")],
    ["State", pickString(proposal, "state")],
    ["Proposer", pickString(proposal, "proposer_client_id")],
    ["Proposer reason", pickString(proposal, "proposer_reason_class")],
    ["Decided by", pickString(proposal, "decided_by_client_id")],
    ["Payload digest", pickString(proposal, "payload_digest")],
  ];
}

function showProposal(proposal, heading, raw) {
  const id = pickString(proposal, "proposal_id");
  if (id) identity.proposalId.value = id;
  const digest = pickString(proposal, "payload_digest");
  if (digest) identity.expectedDigest.value = digest;
  renderResult(identity.proposalResult, "ok", heading, proposalFacts(proposal), raw);
}

async function propose() {
  let body;
  try {
    body = JSON.parse(identity.proposalBody.value);
  } catch {
    renderResult(identity.proposalResult, "refused", "The proposal is not valid JSON.", []);
    return;
  }
  if (body === null || typeof body !== "object" || Array.isArray(body)) {
    renderResult(identity.proposalResult, "refused", "The proposal must be a JSON object.", []);
    return;
  }
  const kind = identity.proposalKind.value;
  const written = await identityWrite(`identity-${kind}-propose`, `/operator/identity/${kind}-proposals`, body, identity.proposalResult, "Proposal");
  if (written) showProposal(written.outcome.proposal, "Proposal filed: a different adjudicator must approve it", written.result.data);
}

function proposalPath() {
  const id = identity.proposalId.value.trim();
  if (!/^[0-9a-f]{64}$/.test(id)) {
    renderResult(identity.proposalResult, "refused", "A proposal id is 64 lowercase hexadecimal characters.", []);
    identity.proposalId.focus();
    return null;
  }
  return `/operator/identity/${identity.proposalKind.value}-proposals/${id}`;
}

async function readProposal() {
  const path = proposalPath();
  if (path === null) return;
  const result = await api(path);
  if (await identityGate(result)) return;
  if (!result.ok) {
    renderProblemResult(identity.proposalResult, "Proposal unavailable", result);
    return;
  }
  showProposal(result.data, "Proposal", result.data);
}

async function decideProposal(decision) {
  const path = proposalPath();
  const reason = path === null ? null : requireField(identity.reason, "Enter a reason class.", identity.proposalResult);
  if (reason === null) return;
  const body = { reason_class: reason };
  const digest = identity.expectedDigest.value.trim();
  if (digest !== "") body.expected_payload_digest = digest;
  const written = await identityWrite(`identity-${identity.proposalKind.value}-${decision}`, `${path}/${decision}`, body, identity.proposalResult, `Proposal ${decision}`);
  if (written) showProposal(written.outcome.proposal, `Proposal ${written.outcome.proposal ? written.outcome.proposal.state : decision}`, written.result.data);
}

identity.personForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void readPerson();
});
identity.canonicalize.addEventListener("click", () => {
  void personWrite("identity-person-canonicalize", "canonicalize", "Canonicalize");
});
identity.compromise.addEventListener("click", () => {
  const subject = identity.subject.value.trim();
  const reason = identity.reason.value.trim();
  if (subject === "" || reason === "") {
    renderResult(identity.personResult, "refused", "Enter a canonical person id and a reason class.", []);
    return;
  }
  factList(identity.confirmFacts, [
    ["Person", subject],
    ["Reason", reason],
    ["Idempotency key", identityKey("identity-person-compromise")],
  ]);
  identity.confirmDialog.returnValue = "";
  identity.confirmDialog.showModal();
});
identity.confirmDialog.addEventListener("close", () => {
  if (identity.confirmDialog.returnValue === "confirm") {
    void personWrite("identity-person-compromise", "compromise", "Compromise");
  }
});
identity.caseForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void caseWrite(true);
});
identity.closeCase.addEventListener("click", () => {
  void caseWrite(false);
});
identity.proposalKind.addEventListener("change", () => {
  identityTemplate();
  identity.expectedDigest.value = "";
});
identity.proposeForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void propose();
});
identity.decideForm.addEventListener("submit", (event) => {
  event.preventDefault();
  void readProposal();
});
identity.approve.addEventListener("click", () => {
  void decideProposal("approve");
});
identity.withdraw.addEventListener("click", () => {
  void decideProposal("withdraw");
});
identity.refuse.addEventListener("click", () => {
  void decideProposal("refuse");
});
