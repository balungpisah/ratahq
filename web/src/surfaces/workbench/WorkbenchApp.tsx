import React, { useState } from "react";
import { SurfaceNav } from "../../components/SurfaceNav";
import { AgentStatusPill } from "../../lib/agent-bridge";
import { apiFetch, formatProblemSummary } from "../../lib/api";
import {
  newIdempotencyKey,
  randomHex,
  resolveBootstrapBindings,
} from "../../crypto/signing";
import {
  Badge,
  Button,
  Field,
  FieldDescription,
  FieldLabel,
  Input,
  Notice,
  SimpleSelect,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
  Textarea,
} from "../../lib/ui";

const LIFECYCLE_KINDS = [
  { value: "Dispute", label: "Dispute" },
  { value: "Withdrawal", label: "Withdrawal" },
  { value: "Correction", label: "Correction" },
  { value: "Supersession", label: "Supersession" },
  { value: "Revocation", label: "Revocation" },
  { value: "Expiry", label: "Expiry" },
  { value: "Finality", label: "Finality" },
];

const EXAMPLE_OPTIONS = [
  { value: "community", label: "Community appreciation (human reaction)" },
  { value: "collaboration", label: "Collaboration task completed (app observation)" },
  { value: "marketplace", label: "Marketplace delivery review (negative reaction)" },
  { value: "learning", label: "Learning self-declared skill" },
  { value: "credential", label: "Platform-issued course credential" },
  { value: "inference", label: "Declared inference pattern" },
];

const PURPOSE_OPTIONS = [
  { value: "living_record", label: "living_record" },
  { value: "standing_evidence", label: "standing_evidence" },
  { value: "safety", label: "safety" },
];

function buildExampleClaim(kind: string, subject: string, contextRef: string): Record<string, unknown> {
  const suffix = randomHex(8);
  const now = new Date(Date.now() - 60_000);
  const statementTime = now.toISOString();
  const dayStart = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate());
  const common = {
    intended_use: "living_record",
    subject,
    recorded_at: statementTime,
    receipt: `receipt-demo-${suffix}`,
    context_ref: contextRef || "context-local-demo",
    contest_path: subject ? `demo://subjects/${subject}/cases/${suffix}` : "",
    sensitivity: "member-visible",
    period: {
      from: new Date(dayStart).toISOString(),
      to: new Date(dayStart + 86_399_000).toISOString(),
    },
  };

  switch (kind) {
    case "collaboration":
      return {
        ...common,
        signal_type: "collaboration:task-completed/v1",
        category: "observation",
        authority: "app",
        actor: subject,
        claim: "Accessibility review checklist completed for release candidate 14.",
        value: { checklist_revision: "14", completed_items: 17, reopened_items: 2 },
        evidence: ["demo://collaboration/release-14/checklist"],
        entitlement: "workspace activity recorded by the collaboration platform",
        vantage: "witnessed",
        known_gaps: "offline review and uncaptured assistance are not observed",
        observed_at: statementTime,
      };
    case "marketplace":
      return {
        ...common,
        signal_type: "marketplace:delivery-review/v1",
        category: "reaction",
        authority: "human",
        actor: subject,
        claim: "The delivery arrived, but two accessibility labels did not match the listing.",
        value: { sentiment: "negative", delivery_received: true, issue: "accessibility labels" },
        evidence: ["demo://marketplace/orders/804/review"],
        entitlement: "recipient of the cited delivery",
        vantage: "direct",
        known_gaps: "the reviewer did not observe packing or transit",
        claimed_at: statementTime,
      };
    case "learning":
      return {
        ...common,
        signal_type: "learning:self-declared-skill/v1",
        category: "self_declaration",
        authority: "human",
        actor: subject,
        claim: "I can facilitate a structured incident retrospective.",
        value: { skill: "incident retrospective facilitation", confidence: "practised-with-support" },
        evidence: ["demo://learning/reflections/retrospective-03"],
        entitlement: "subject describing their own learning",
        vantage: "direct",
        known_gaps: "no independent assessor verified this declaration",
        claimed_at: statementTime,
      };
    case "credential":
      return {
        ...common,
        signal_type: "learning:course-credential/v1",
        category: "credential",
        authority: "app",
        actor: subject,
        claim: "Learning Lab issued completion for the practical incident review course.",
        value: { course_revision: "2026.3", assessment: "completed" },
        evidence: ["demo://learning/credentials/incident-review-2026"],
        entitlement: "platform that issued the cited course credential",
        vantage: "witnessed",
        known_gaps: "RataHQ has not independently verified the issuer or course quality",
        observed_at: statementTime,
      };
    case "inference":
      return {
        ...common,
        signal_type: "inference:follow-through-pattern/v1",
        category: "interpretation",
        authority: "app",
        actor: subject,
        claim: "Three cited collaboration records match the declared follow-through rule.",
        value: { matched_records: 3, rule_revision: "follow-through/v1" },
        evidence: ["demo://collaboration/releases/11", "demo://collaboration/releases/14"],
        entitlement: "application of a disclosed method to records in this workspace",
        vantage: "inferred",
        basis: "three cited task observations in the authorized period",
        criteria: "a task is counted only when closed and not later revoked",
        known_gaps: "the small sample excludes off-platform work and task difficulty",
        claimed_at: statementTime,
      };
    default:
      return {
        ...common,
        signal_type: "community:appreciation/v1",
        category: "reaction",
        authority: "human",
        actor: subject,
        claim: "Alex's context note helped me make a safer decision.",
        value: { sentiment: "positive", response: "appreciation" },
        evidence: ["demo://community/decision-notes/42"],
        entitlement: "member who used the cited note",
        vantage: "direct",
        known_gaps: "the response describes one member's experience",
        claimed_at: statementTime,
      };
  }
}

function buildLifecycleTemplate(targetClaimId: string, kind: string, actor: string) {
  const suffix = randomHex(8);
  return {
    event: {
      event_id: `event-demo-${kind.toLowerCase()}-${suffix}`,
      target_claim_id: targetClaimId,
      kind,
      actor,
      reason: `Demo ${kind} transition`,
      occurred_at_unix_seconds: Math.floor((Date.now() - 60_000) / 1000),
      replacement_claim_id: kind === "Supersession" ? "" : null,
    },
  };
}

interface ExchangeRecord {
  operation: string;
  method: string;
  path: string;
  status: number | null;
  ok: boolean;
  requestId: string | null;
  idempotencyKey: string | null;
  requestBody: unknown;
  responseBody: unknown;
}

export function WorkbenchApp() {
  // Provisioning bindings
  const [subjectHandle, setSubjectHandle] = useState("");
  const [contextRef, setContextRef] = useState("context-local-demo");
  const [grantId, setGrantId] = useState("owner-grant-local-demo");
  const [epoch, setEpoch] = useState("1");
  const [bindingsNote, setBindingsNote] = useState(
    "Upload or paste a provisioning bootstrap-summary.json to prefill deployment bindings.",
  );
  const [summaryPaste, setSummaryPaste] = useState("");

  // Typed claim composer
  const [exampleKind, setExampleKind] = useState("community");
  const [claimJson, setClaimJson] = useState(() =>
    JSON.stringify(buildExampleClaim("community", "", "context-local-demo"), null, 2),
  );
  const [claimIdemKey, setClaimIdemKey] = useState(() => newIdempotencyKey());
  const [claimNotice, setClaimNotice] = useState<{ tone: "ok" | "danger" | "info"; text: string } | null>(
    null,
  );

  // Lifecycle & dispute
  const [lifecycleKind, setLifecycleKind] = useState("Dispute");
  const [disputeClaimId, setDisputeClaimId] = useState("");
  const [lifecycleJson, setLifecycleJson] = useState(() =>
    JSON.stringify(buildLifecycleTemplate("", "Dispute", ""), null, 2),
  );
  const [lifecycleIdemKey, setLifecycleIdemKey] = useState(() => newIdempotencyKey());
  const [lifecycleNotice, setLifecycleNotice] = useState<{
    tone: "ok" | "danger" | "info";
    text: string;
  } | null>(null);
  const [disputeSummary, setDisputeSummary] = useState("");

  // Passport projection
  const [passportPurpose, setPassportPurpose] = useState("living_record");
  const [passportRecipient, setPassportRecipient] = useState("context-local-demo");
  const [passportStart, setPassportStart] = useState("1700000000");
  const [passportEnd, setPassportEnd] = useState(() =>
    String(Math.floor(Date.now() / 1000) + 86_400),
  );
  const [passportCursor, setPassportCursor] = useState("");
  const [passportLimit, setPassportLimit] = useState("20");
  const [passportData, setPassportData] = useState<Record<string, unknown> | null>(null);
  const [passportError, setPassportError] = useState("");

  // Wire exchange inspector
  const [exchange, setExchange] = useState<ExchangeRecord | null>(null);
  const [busy, setBusy] = useState(false);

  const applySummaryObject = (rawText: string) => {
    try {
      const parsed = JSON.parse(rawText);
      const resolved = resolveBootstrapBindings(parsed);
      if (resolved.subjectHandle) setSubjectHandle(resolved.subjectHandle);
      if (resolved.contextRef) setContextRef(resolved.contextRef);
      if (resolved.ownerPresentationGrantId) setGrantId(resolved.ownerPresentationGrantId);
      if (resolved.expectedParticipationEpoch !== null) {
        setEpoch(String(resolved.expectedParticipationEpoch));
      }
      if (resolved.purpose) setPassportPurpose(resolved.purpose);
      if (resolved.recipient) setPassportRecipient(resolved.recipient);
      if (resolved.periodStartsAtUnixSeconds !== null) {
        setPassportStart(String(resolved.periodStartsAtUnixSeconds));
      }
      if (resolved.periodEndsAtUnixSeconds !== null) {
        setPassportEnd(String(resolved.periodEndsAtUnixSeconds));
      }
      setBindingsNote(resolved.note);
      // Sync claim JSON subject & context_ref
      try {
        const draft = JSON.parse(claimJson) as Record<string, unknown>;
        if (resolved.subjectHandle) {
          draft.subject = resolved.subjectHandle;
          draft.actor = resolved.subjectHandle;
          draft.contest_path = `demo://subjects/${resolved.subjectHandle}/cases/${randomHex(6)}`;
        }
        if (resolved.contextRef) draft.context_ref = resolved.contextRef;
        setClaimJson(JSON.stringify(draft, null, 2));
      } catch {
        // leave user's invalid JSON untouched
      }
    } catch (err) {
      setBindingsNote(
        err instanceof Error ? `Invalid bootstrap summary: ${err.message}` : "Invalid JSON.",
      );
    }
  };

  const handleLoadSummaryFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const text = await file.text();
    setSummaryPaste(text);
    applySummaryObject(text);
  };

  const handleSubmitClaim = async () => {
    let parsedClaim: Record<string, unknown>;
    try {
      parsedClaim = JSON.parse(claimJson) as Record<string, unknown>;
    } catch {
      setClaimNotice({ tone: "danger", text: "Claim JSON is not valid JSON." });
      return;
    }
    const epochNum = Number.parseInt(epoch, 10);
    if (!Number.isSafeInteger(epochNum) || epochNum < 1) {
      setClaimNotice({ tone: "danger", text: "Expected participation epoch must be >= 1." });
      return;
    }
    const key = claimIdemKey.trim() || newIdempotencyKey();
    setClaimIdemKey(key);
    const body = {
      claim: parsedClaim,
      expected_participation_epoch: epochNum,
      owner_presentation_grant_id: grantId.trim(),
      idempotency_key: key,
    };
    setBusy(true);
    const res = await apiFetch<Record<string, unknown>>("/demo/contribution/typed-claims", {
      method: "POST",
      body,
    });
    setBusy(false);
    setExchange({
      operation: "Submit typed claim",
      method: "POST",
      path: "/demo/contribution/typed-claims",
      status: res.status,
      ok: res.ok,
      requestId: res.requestId,
      idempotencyKey: res.idempotencyKey ?? key,
      requestBody: body,
      responseBody: res.data ?? res.problem,
    });
    if (!res.ok) {
      setClaimNotice({ tone: "danger", text: formatProblemSummary(res) });
      return;
    }
    const inner = (res.data?.result ?? res.data) as Record<string, unknown> | undefined;
    const cid = typeof inner?.claim_id === "string" ? inner.claim_id : "";
    if (cid) {
      setDisputeClaimId(cid);
      setLifecycleJson(
        JSON.stringify(buildLifecycleTemplate(cid, lifecycleKind, subjectHandle.trim()), null, 2),
      );
    }
    if (typeof inner?.participation_epoch === "number") {
      setEpoch(String(inner.participation_epoch));
    }
    setClaimIdemKey(newIdempotencyKey());
    setClaimNotice({
      tone: "ok",
      text: `Claim admitted${cid ? ` (${cid})` : ""}${inner?.state ? ` · state ${String(inner.state)}` : ""}.`,
    });
  };

  const handleSubmitLifecycle = async () => {
    let parsedEvent: Record<string, unknown>;
    try {
      parsedEvent = JSON.parse(lifecycleJson) as Record<string, unknown>;
    } catch {
      setLifecycleNotice({ tone: "danger", text: "Lifecycle JSON is not valid JSON." });
      return;
    }
    const epochNum = Number.parseInt(epoch, 10);
    if (!Number.isSafeInteger(epochNum) || epochNum < 1) {
      setLifecycleNotice({ tone: "danger", text: "Expected participation epoch must be >= 1." });
      return;
    }
    const key = lifecycleIdemKey.trim() || newIdempotencyKey();
    setLifecycleIdemKey(key);
    const body = {
      event: parsedEvent,
      expected_participation_epoch: epochNum,
      idempotency_key: key,
    };
    setBusy(true);
    const res = await apiFetch<Record<string, unknown>>("/demo/contribution/lifecycle-events", {
      method: "POST",
      body,
    });
    setBusy(false);
    setExchange({
      operation: "Submit lifecycle event",
      method: "POST",
      path: "/demo/contribution/lifecycle-events",
      status: res.status,
      ok: res.ok,
      requestId: res.requestId,
      idempotencyKey: res.idempotencyKey ?? key,
      requestBody: body,
      responseBody: res.data ?? res.problem,
    });
    if (!res.ok) {
      setLifecycleNotice({ tone: "danger", text: formatProblemSummary(res) });
      return;
    }
    const inner = (res.data?.result ?? res.data) as Record<string, unknown> | undefined;
    if (typeof inner?.participation_epoch === "number") {
      setEpoch(String(inner.participation_epoch));
    }
    setLifecycleIdemKey(newIdempotencyKey());
    setLifecycleNotice({
      tone: "ok",
      text: `Lifecycle event admitted · claim ${String(inner?.claim_id ?? disputeClaimId)} is now ${String(inner?.state ?? "updated")}.`,
    });
  };

  const handleCheckDispute = async () => {
    const cid = disputeClaimId.trim();
    if (!cid) {
      setDisputeSummary("Enter a claim ID first.");
      return;
    }
    const path = `/demo/contribution/claims/${encodeURIComponent(cid)}/dispute-state`;
    setBusy(true);
    const res = await apiFetch<Record<string, unknown>>(path);
    setBusy(false);
    setExchange({
      operation: "Read dispute state",
      method: "GET",
      path,
      status: res.status,
      ok: res.ok,
      requestId: res.requestId,
      idempotencyKey: null,
      requestBody: null,
      responseBody: res.data ?? res.problem,
    });
    if (!res.ok || !res.data) {
      setDisputeSummary(formatProblemSummary(res));
      return;
    }
    setDisputeSummary(
      `Claim ${String(res.data.claim_id ?? cid)} is ${String(res.data.state ?? "unknown")} · epoch ${String(res.data.participation_epoch ?? "n/a")}.`,
    );
  };

  const handleQueryPassport = async (cursorOverride?: string) => {
    // An answer belongs to the question it was given for, so it goes when the next one is asked.
    setPassportData(null);
    setPassportError("");
    const sub = subjectHandle.trim();
    if (!sub) {
      setPassportError("Supply a 32-hex membership handle before querying Passport projection.");
      return;
    }
    const qs = new URLSearchParams({
      owner_presentation_grant_id: grantId.trim(),
      purpose: passportPurpose,
      recipient: passportRecipient.trim(),
      period_starts_at_unix_seconds: passportStart.trim(),
      period_ends_at_unix_seconds: passportEnd.trim(),
    });
    const cur = cursorOverride !== undefined ? cursorOverride : passportCursor.trim();
    if (cur) qs.set("after_claim_id", cur);
    if (passportLimit.trim()) qs.set("limit", passportLimit.trim());
    const path = `/demo/passport/subjects/${encodeURIComponent(sub)}/projection?${qs.toString()}`;
    setBusy(true);
    const res = await apiFetch<Record<string, unknown>>(path);
    setBusy(false);
    setExchange({
      operation: "Query Passport projection",
      method: "GET",
      path,
      status: res.status,
      ok: res.ok,
      requestId: res.requestId,
      idempotencyKey: null,
      requestBody: null,
      responseBody: res.data ?? res.problem,
    });
    if (res.ok && res.data) {
      setPassportData(res.data);
    } else {
      setPassportError(formatProblemSummary(res));
    }
  };

  return (
    <div className="app-shell">
      <SurfaceNav current="Workbench" rightSlot={<AgentStatusPill />} />
      <main className="main-container stack-lg">
        <div className="page-header">
          <p className="page-eyebrow">Interactive Demo Sandbox</p>
          <h1 className="page-title">RataHQ Workbench</h1>
          <p className="page-lead">
            Load deployment bindings, submit typed contribution claims, apply lifecycle transitions,
            and inspect Passport projections with live wire JSON.
          </p>
        </div>

        <section className="card stack-md" aria-label="Deployment bindings">
          <div className="row-between">
            <h2 className="card-title">Deployment Bindings (bootstrap-summary.json)</h2>
            <Badge tone="accent">Demo Workload</Badge>
          </div>
          <Notice tone="info">{bindingsNote}</Notice>
          <div className="grid-2">
            <div className="field">
              <label className="field-label" htmlFor="workbench-summary-file">
                Load bootstrap-summary.json file
              </label>
              <input
                id="workbench-summary-file"
                type="file"
                accept="application/json,.json"
                className="input"
                onChange={(e) => void handleLoadSummaryFile(e)}
              />
            </div>
            <Field>
              <FieldLabel>Or paste bootstrap-summary JSON</FieldLabel>
              <Input
                value={summaryPaste}
                onValueChange={setSummaryPaste}
                placeholder='{"demo_subject_handle":"...","owner_presentation_grant_id":"..."}'
              />
            </Field>
          </div>
          <div className="row">
            <Button size="sm" onPress={() => applySummaryObject(summaryPaste)}>
              Apply pasted summary
            </Button>
          </div>
          <div className="grid-4">
            <Field>
              <FieldLabel>Membership handle (32-hex)</FieldLabel>
              <Input
                value={subjectHandle}
                onValueChange={setSubjectHandle}
                placeholder="32-hex handle from provisioning"
              />
            </Field>
            <Field>
              <FieldLabel>Context reference</FieldLabel>
              <Input value={contextRef} onValueChange={setContextRef} />
            </Field>
            <Field>
              <FieldLabel>Owner presentation grant ID</FieldLabel>
              <Input value={grantId} onValueChange={setGrantId} />
            </Field>
            <Field>
              <FieldLabel>Expected participation epoch</FieldLabel>
              <Input value={epoch} onValueChange={setEpoch} />
            </Field>
          </div>
        </section>

        <div className="grid-2">
          <section className="card stack-md">
            <Tabs defaultValue="claim">
              <TabsList aria-label="Workbench operations">
                <TabsTab value="claim">Typed Claim</TabsTab>
                <TabsTab value="lifecycle">Lifecycle &amp; Dispute</TabsTab>
                <TabsTab value="passport">Passport Projection</TabsTab>
              </TabsList>

              <TabsPanel value="claim" className="stack-md">
                <div className="row-between">
                  <SimpleSelect
                    label="Claim example template"
                    value={exampleKind}
                    options={EXAMPLE_OPTIONS}
                    onValueChange={(next) => {
                      setExampleKind(next);
                      setClaimJson(
                        JSON.stringify(
                          buildExampleClaim(next, subjectHandle.trim(), contextRef.trim()),
                          null,
                          2,
                        ),
                      );
                    }}
                  />
                </div>
                <Field>
                  <FieldLabel>Claim JSON payload</FieldLabel>
                  <Textarea value={claimJson} onValueChange={setClaimJson} rows={12} />
                </Field>
                <Field>
                  <FieldLabel>Idempotency key</FieldLabel>
                  <Input value={claimIdemKey} onValueChange={setClaimIdemKey} />
                  <FieldDescription>
                    Sent as <code>Idempotency-Key</code> upstream; rotated automatically after
                    commit.
                  </FieldDescription>
                </Field>
                <div className="row">
                  <Button
                    variant="primary"
                    disabled={busy}
                    onPress={() => void handleSubmitClaim()}
                  >
                    Submit typed claim
                  </Button>
                  <Button
                    size="sm"
                    onPress={() =>
                      setClaimJson(
                        JSON.stringify(
                          buildExampleClaim(exampleKind, subjectHandle.trim(), contextRef.trim()),
                          null,
                          2,
                        ),
                      )
                    }
                  >
                    Regenerate template
                  </Button>
                </div>
                {claimNotice ? <Notice tone={claimNotice.tone}>{claimNotice.text}</Notice> : null}
              </TabsPanel>

              <TabsPanel value="lifecycle" className="stack-md">
                <SimpleSelect
                  label="Lifecycle transition kind"
                  value={lifecycleKind}
                  options={LIFECYCLE_KINDS}
                  onValueChange={(next) => {
                    setLifecycleKind(next);
                    setLifecycleJson(
                      JSON.stringify(
                        buildLifecycleTemplate(
                          disputeClaimId.trim(),
                          next,
                          subjectHandle.trim(),
                        ),
                        null,
                        2,
                      ),
                    );
                  }}
                />
                <Field>
                  <FieldLabel>Lifecycle event JSON</FieldLabel>
                  <Textarea value={lifecycleJson} onValueChange={setLifecycleJson} rows={10} />
                </Field>
                <Field>
                  <FieldLabel>Lifecycle idempotency key</FieldLabel>
                  <Input value={lifecycleIdemKey} onValueChange={setLifecycleIdemKey} />
                </Field>
                <Button
                  variant="primary"
                  disabled={busy}
                  onPress={() => void handleSubmitLifecycle()}
                >
                  Submit lifecycle event
                </Button>
                {lifecycleNotice ? (
                  <Notice tone={lifecycleNotice.tone}>{lifecycleNotice.text}</Notice>
                ) : null}

                <div className="card-subtle stack-sm">
                  <h3 className="card-title">Inspect Dispute State</h3>
                  <Field>
                    <FieldLabel>Target claim ID</FieldLabel>
                    <Input
                      value={disputeClaimId}
                      onValueChange={setDisputeClaimId}
                      placeholder="claim-..."
                    />
                  </Field>
                  <Button size="sm" disabled={busy} onPress={() => void handleCheckDispute()}>
                    Read dispute state
                  </Button>
                  {disputeSummary ? <p className="field-description">{disputeSummary}</p> : null}
                </div>
              </TabsPanel>

              <TabsPanel value="passport" className="stack-md">
                <div className="grid-2">
                  <SimpleSelect
                    label="Passport purpose"
                    value={passportPurpose}
                    options={PURPOSE_OPTIONS}
                    onValueChange={setPassportPurpose}
                  />
                  <Field>
                    <FieldLabel>Recipient</FieldLabel>
                    <Input value={passportRecipient} onValueChange={setPassportRecipient} />
                  </Field>
                  <Field>
                    <FieldLabel>Period start (Unix)</FieldLabel>
                    <Input value={passportStart} onValueChange={setPassportStart} />
                  </Field>
                  <Field>
                    <FieldLabel>Period end (Unix)</FieldLabel>
                    <Input value={passportEnd} onValueChange={setPassportEnd} />
                  </Field>
                  <Field>
                    <FieldLabel>Cursor (after_claim_id)</FieldLabel>
                    <Input value={passportCursor} onValueChange={setPassportCursor} />
                  </Field>
                  <Field>
                    <FieldLabel>Page limit</FieldLabel>
                    <Input value={passportLimit} onValueChange={setPassportLimit} />
                  </Field>
                </div>
                <div className="row">
                  <Button
                    variant="primary"
                    disabled={busy}
                    onPress={() => void handleQueryPassport()}
                  >
                    Query Passport projection
                  </Button>
                  {typeof passportData?.next_cursor === "string" ? (
                    <Button
                      size="sm"
                      disabled={busy}
                      onPress={() => {
                        const next = String(passportData.next_cursor);
                        setPassportCursor(next);
                        void handleQueryPassport(next);
                      }}
                    >
                      Next page →
                    </Button>
                  ) : null}
                </div>
                {passportError ? <Notice tone="danger">{passportError}</Notice> : null}
                {passportData ? (
                  <div className="card-subtle stack-xs">
                    <div className="row-between">
                      <strong>Projection Summary</strong>
                      <Badge tone="ok">
                        {Array.isArray(passportData.signals) ? passportData.signals.length : 0}{" "}
                        signals
                      </Badge>
                    </div>
                    <pre>{JSON.stringify(passportData, null, 2)}</pre>
                  </div>
                ) : null}
              </TabsPanel>
            </Tabs>
          </section>

          <section className="card stack-md" aria-label="Live Wire Exchange Inspector">
            <div className="row-between">
              <h2 className="card-title">Wire Exchange Inspector</h2>
              {exchange ? (
                <Badge tone={exchange.ok ? "ok" : "danger"}>
                  {exchange.method} · HTTP {exchange.status ?? "err"}
                </Badge>
              ) : (
                <Badge tone="neutral">Idle</Badge>
              )}
            </div>
            {exchange ? (
              <div className="stack-sm">
                <dl className="kv-list">
                  <dt>Operation</dt>
                  <dd>{exchange.operation}</dd>
                  <dt>Endpoint</dt>
                  <dd>
                    <code>{exchange.path}</code>
                  </dd>
                  <dt>x-request-id</dt>
                  <dd>
                    <code>{exchange.requestId ?? "n/a"}</code>
                  </dd>
                  {exchange.idempotencyKey ? (
                    <>
                      <dt>Idempotency-Key</dt>
                      <dd>
                        <code>{exchange.idempotencyKey}</code>
                      </dd>
                    </>
                  ) : null}
                </dl>
                {exchange.requestBody ? (
                  <div className="stack-xs">
                    <span className="field-label">Request JSON</span>
                    <pre>{JSON.stringify(exchange.requestBody, null, 2)}</pre>
                  </div>
                ) : null}
                <div className="stack-xs">
                  <span className="field-label">Response JSON</span>
                  <pre>{JSON.stringify(exchange.responseBody, null, 2)}</pre>
                </div>
              </div>
            ) : (
              <p className="card-subtitle">
                Run any claim, lifecycle, dispute, or Passport request on the left to inspect the
                exact wire envelope, HTTP status, and <code>x-request-id</code>.
              </p>
            )}
          </section>
        </div>
      </main>
    </div>
  );
}
