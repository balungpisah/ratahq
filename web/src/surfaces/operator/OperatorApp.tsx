import { useCallback, useEffect, useRef, useState } from "react";
import { SurfaceNav } from "../../components/SurfaceNav";
import { AgentStatusPill } from "../../lib/agent-bridge";
import { type ApiResponse, apiFetch, formatProblemSummary } from "../../lib/api";
import {
  named,
  pathSegment,
  type PreparedRequest,
  type PrepareRequest,
  type UnpreparedRequest,
} from "../../lib/confirmed-request";
import { accessEnd } from "../../lib/access-end";
import { usePendingWrites } from "../../lib/pending-write";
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
import {
  AccountReturn,
  NOT_YET,
  OVERRULING_CLOSES,
  type ReturnCandidate,
  ReturnConfirmation,
} from "./AccountReturn";

export interface OperationRecord {
  action?: string;
  operation_id?: string | null;
  /** The application or client the write was about. */
  application_id?: string;
  /** The registration request a decision was about. */
  request_id_param?: string | null;
  [key: string]: unknown;
}

/**
 * Where an operator `/operator/operations` row is looked up, or null when it has no `Check`
 * button. Each kind of write has its own route; `identity-*` and
 * `application-lifecycle` writes have none.
 */
export function operationCheckPath(op: OperationRecord): string | null {
  const operationId = op.operation_id?.trim();
  if (!operationId) return null;
  switch (op.action) {
    case "onboard":
      return `/operator/operations/${encodeURIComponent(operationId)}`;
    case "client-lifecycle":
      return `/operator/client-lifecycle-operations/${encodeURIComponent(operationId)}`;
    case "registration-approve":
    case "registration-refuse":
      return op.request_id_param
        ? `/operator/registration-requests/${encodeURIComponent(op.request_id_param)}`
        : null;
    default:
      return null;
  }
}

export interface ScenarioOutcome {
  name: string;
  category: string;
  passed: boolean;
  metrics: Record<string, string>;
  summary: string;
}

export interface SimulationReport {
  parameter_digest: string;
  scenarios: ScenarioOutcome[];
  fairness_score_summary: string;
  all_bounds_held: boolean;
}

export interface GovernanceGate {
  requires_governor_signature: boolean;
  target_artifact: string;
  auto_apply_permitted: boolean;
}

type ProposalKind = "merge" | "split" | "return";

/** The parts of an identity proposal this page acts on; it shows the whole answer. */
interface IdentityProposal {
  proposal_id?: string;
  payload_digest?: string;
  left_without_sign_in?: string[];
  not_restored?: string;
  sign_ins_left_out?: string[];
  returned_since_merge?: string[];
  sign_ins_given_back?: string[];
  kept_closed_by_link?: string[];
  payload?: {
    payload?: {
      assignments?: Record<string, { assignment?: string }>;
      overrules?: string | null;
      memberships?: string[];
    };
  };
  account?: Pick<ReturnCandidate, "returnable">;
}

export interface ShadowDiffReport {
  schema_version: string;
  proposal_id: string;
  base_parameter_digest: string;
  proposed_parameter_digest: string;
  subject_impact?: Record<string, unknown>;
  adversarial_regression_detected: boolean;
  governance_gate: GovernanceGate;
  [key: string]: unknown;
}

export function SimulationSuiteView({ report }: { report: SimulationReport }) {
  return (
    <div className="stack-md" aria-label="Adversarial simulation results">
      <div className="row-between">
        <div className="row">
          <Badge tone={report.all_bounds_held ? "ok" : "danger"}>
            {report.all_bounds_held ? "All 6 Bounds Held" : "Bound Violation Detected"}
          </Badge>
          <span className="field-description">
            Digest: <code>{report.parameter_digest}</code>
          </span>
        </div>
        <span className="field-description">{report.fairness_score_summary}</span>
      </div>
      <div className="scenario-grid">
        {report.scenarios.map((scenario) => (
          <article key={scenario.name} className="card-subtle stack-xs scenario-card">
            <div className="row-between">
              <strong className="mono break-anywhere">{scenario.name}</strong>
              <Badge tone={scenario.passed ? "ok" : "danger"}>
                {scenario.passed ? "PASS" : "FAIL"}
              </Badge>
            </div>
            <div>
              <Badge tone="neutral">{scenario.category}</Badge>
            </div>
            <p className="field-description">{scenario.summary}</p>
            <dl className="metric-list">
              {Object.entries(scenario.metrics).map(([k, v]) => (
                <div key={k} className="metric-row">
                  <dt className="break-anywhere">{k}</dt>
                  <dd className="num break-anywhere">
                    <code>{v}</code>
                  </dd>
                </div>
              ))}
            </dl>
          </article>
        ))}
      </div>
    </div>
  );
}

export function ShadowDiffView({ report }: { report: ShadowDiffReport }) {
  const gate = report.governance_gate;
  return (
    <div className="stack-md" aria-label="Shadow diff evaluation results">
      <Notice tone="warn" role="status">
        <strong>Governance Gate (Continuity Governor Signature Required):</strong>{" "}
        <code>auto_apply_permitted: {String(gate.auto_apply_permitted)}</code> ·{" "}
        <code>requires_governor_signature: {String(gate.requires_governor_signature)}</code> ·
        Target artifact: <code>{gate.target_artifact}</code>. Candidate parameters cannot be
        auto-applied; publish only via a continuity-governor-signed release.
      </Notice>

      <div className="row-between">
        <Badge tone={report.adversarial_regression_detected ? "danger" : "ok"}>
          {report.adversarial_regression_detected
            ? "Adversarial Regression Detected"
            : "No Adversarial Regression"}
        </Badge>
        <span className="field-description">
          Proposal: <code>{report.proposal_id}</code>
        </span>
      </div>

      <dl className="kv-list">
        <dt>Base parameter digest</dt>
        <dd>
          <code>{report.base_parameter_digest}</code>
        </dd>
        <dt>Proposed parameter digest</dt>
        <dd>
          <code>{report.proposed_parameter_digest}</code>
        </dd>
      </dl>

      {report.subject_impact ? (
        <div className="stack-xs">
          <span className="field-label">Subject Opinion Impact</span>
          <pre>{JSON.stringify(report.subject_impact, null, 2)}</pre>
        </div>
      ) : null}

      <div className="card-subtle stack-xs">
        <span className="field-label">Governor Signing Command (Offline CLI)</span>
        <pre>
          {`ratahq-cli trust-shadow-diff --request area-request.json --proposal proposal.json\n# After governor review, sign and publish ${gate.target_artifact} with the continuity governor key.`}
        </pre>
      </div>
    </div>
  );
}

const CLIENT_ACTIONS = [
  { value: "rotate-key", label: "rotate-key" },
  { value: "disable-authority", label: "disable-authority" },
];

const PAYLOAD_DIGEST = /^sha256:[0-9a-f]{64}$/;

export function OperatorApp() {
  const [csrfToken, setCsrfToken] = useState<string | null>(null);
  const [unlocked, setUnlocked] = useState(false);
  const [ssoAvailable, setSsoAvailable] = useState(false);
  const [secretInput, setSecretInput] = useState("");
  const [authNotice, setAuthNotice] = useState<{
    tone: "info" | "ok" | "warn" | "danger";
    text: string;
  } | null>(null);
  const [busy, setBusy] = useState(false);
  const [errorMsg, setErrorMsg] = useState("");

  // Tab 1: Overview
  const [statusData, setStatusData] = useState<Record<string, unknown> | null>(null);
  const [readinessData, setReadinessData] = useState<Record<string, unknown> | null>(null);
  const [alertsData, setAlertsData] = useState<unknown>(null);
  const [activityData, setActivityData] = useState<unknown>(null);

  // Tab 2: Onboarding & Clients
  const [registrations, setRegistrations] = useState<Array<Record<string, unknown>>>([]);
  const [clients, setClients] = useState<Array<Record<string, unknown>>>([]);
  const [operations, setOperations] = useState<OperationRecord[]>([]);
  const [checkedOp, setCheckedOp] = useState<unknown>(null);
  const [onboardAppId, setOnboardAppId] = useState("");
  const [lifecycleClientId, setLifecycleClientId] = useState("");
  const [lifecycleAction, setLifecycleAction] = useState("rotate-key");
  const [lifecycleKeyId, setLifecycleKeyId] = useState("");
  const [lifecycleVerifyingKey, setLifecycleVerifyingKey] = useState("");
  const [decisionReason, setDecisionReason] = useState("");

  // Tab 3: Ledger & Disputes
  const [historyRows, setHistoryRows] = useState<Array<Record<string, unknown>>>([]);
  const [historyDetail, setHistoryDetail] = useState<unknown>(null);
  const [historyCursor, setHistoryCursor] = useState<string | null>(null);
  const [disputeAppId, setDisputeAppId] = useState("");
  const [disputeClaimId, setDisputeClaimId] = useState("");
  const [disputeResult, setDisputeResult] = useState<unknown>(null);

  // Tab 4: Identity & Recovery
  const [identityStatus, setIdentityStatus] = useState<unknown>(null);
  const [personSubject, setPersonSubject] = useState("");
  const [personResult, setPersonResult] = useState<unknown>(null);
  const [proposalId, setProposalId] = useState("");
  const [proposalKind, setProposalKind] = useState<ProposalKind>("merge");
  const [reasonClass, setReasonClass] = useState("");
  const [proposalResult, setProposalResult] = useState<IdentityProposal | null>(null);
  const [expectedDigest, setExpectedDigest] = useState("");
  const [returnCode, setReturnCode] = useState("");
  const [returnCheck, setReturnCheck] = useState("");
  const [identityOutput, setIdentityOutput] = useState<unknown>(null);

  // Tab 5: LLM Advisor & Simulation Lab
  const [simParamsJson, setSimParamsJson] = useState("");
  const [simReport, setSimReport] = useState<SimulationReport | null>(null);
  const [healthRequestJson, setHealthRequestJson] = useState("");
  const [healthSnapshot, setHealthSnapshot] = useState<Record<string, unknown> | null>(null);
  const [copiedHealth, setCopiedHealth] = useState(false);
  const [proposalJson, setProposalJson] = useState("");
  const [shadowDiffReport, setShadowDiffReport] = useState<ShadowDiffReport | null>(null);

  const writes = usePendingWrites();

  const checkSession = useCallback(async () => {
    const res = await apiFetch<{ csrf_token?: string; authenticated?: boolean }>(
      "/operator/session",
    );
    if (res.ok && res.data?.csrf_token) {
      setCsrfToken(res.data.csrf_token);
      setUnlocked(true);
    } else {
      setCsrfToken(null);
      setUnlocked(false);
      setSsoAvailable(res.problem?.sso_available === true);
    }
  }, []);

  useEffect(() => {
    void checkSession();
  }, [checkSession]);

  const handleSecretLogin = async () => {
    setErrorMsg("");
    const res = await apiFetch<{ csrf_token?: string }>("/operator/session", {
      method: "POST",
      body: { token: secretInput.trim() },
    });
    setSecretInput("");
    if (!res.ok || !res.data?.csrf_token) {
      setAuthNotice({ tone: "danger", text: formatProblemSummary(res) });
      return;
    }
    setCsrfToken(res.data.csrf_token);
    setUnlocked(true);
    setAuthNotice({ tone: "ok", text: "Operator session unlocked." });
  };

  const handleLogout = async () => {
    const res = await apiFetch("/operator/session", { method: "DELETE" });
    if (!res.ok) {
      setAuthNotice({ tone: "danger", text: formatProblemSummary(res) });
      return;
    }
    await checkSession();
    setAuthNotice({ tone: "info", text: "Operator session closed." });
  };

  /** The answer's data, or its problem shown; a refused session brings the sign-in form back. */
  const opAnswer = async <T,>(res: ApiResponse<T>): Promise<T | null> => {
    setBusy(false);
    if (res.ok) return res.data;
    setErrorMsg(formatProblemSummary(res));
    if (res.status === 401) await checkSession();
    return null;
  };

  const opGet = async <T = unknown>(path: string): Promise<T | null> => {
    setBusy(true);
    setErrorMsg("");
    return opAnswer(await apiFetch<T>(path));
  };

  const postOperator = <T,>(path: string, body: unknown) => {
    setBusy(true);
    setErrorMsg("");
    return apiFetch<T>(path, { method: "POST", body, csrfToken: csrfToken ?? undefined });
  };

  const opPost = async <T = unknown>(path: string, body: unknown): Promise<T | null> =>
    opAnswer(await postOperator<T>(path, body));

  const refreshOverview = async () => {
    const [st, rd, al, ac] = await Promise.all([
      opGet<Record<string, unknown>>("/operator/status"),
      opGet<Record<string, unknown>>("/operator/readiness"),
      opGet("/operator/alerts"),
      opGet("/operator/activity"),
    ]);
    if (st) setStatusData(st);
    if (rd) setReadinessData(rd);
    if (al) setAlertsData(al);
    if (ac) setActivityData(ac);
  };

  const refreshOnboarding = async () => {
    const [regs, cls, ops] = await Promise.all([
      opGet<{ requests?: Array<Record<string, unknown>> }>("/operator/registration-requests"),
      opGet<{ clients?: Array<Record<string, unknown>> }>("/operator/clients"),
      opGet<{ operations?: OperationRecord[] }>("/operator/operations"),
    ]);
    if (regs) setRegistrations(regs.requests ?? []);
    if (cls) setClients(cls.clients ?? []);
    if (ops) setOperations(ops.operations ?? []);
    return cls?.clients;
  };

  const cannotSend = (problem: string): UnpreparedRequest => ({
    problem,
    show: () => setErrorMsg(problem),
  });

  /**
   * One write. When its answer is lost, the same input is prepared again under the same key, and a
   * `dated` one with the same creation time, which the service counts as part of the request.
   */
  const operatorRequest = (
    summary: string,
    path: string,
    input: Record<string, unknown>,
    onDone: (res: unknown) => unknown,
    dated = false,
    observedVersion?: unknown,
  ): PreparedRequest => {
    const write = writes.prepare(path, { input, observedVersion });
    const body = {
      ...input,
      idempotency_key: write.key,
      ...(dated ? { created_at_unix_seconds: write.createdAtUnixSeconds } : {}),
    };
    return {
      summary,
      path,
      body,
      send: async () => {
        setAuthNotice(null);
        writes.sent(write);
        const res = await postOperator<unknown>(path, body);
        writes.settle(write, res);
        const data = await opAnswer(res);
        if (data) await onDone(data);
      },
    };
  };

  const registrationRequest =
    (requestId: string, decision: "approve" | "refuse"): PrepareRequest =>
    () =>
      operatorRequest(
        `${decision === "approve" ? "Approves" : "Refuses"} workload registration request ${requestId}`,
        `/operator/registration-requests/${encodeURIComponent(requestId)}/${decision}`,
        { reason: decisionReason.trim() || undefined },
        () => {
          setAuthNotice({ tone: "ok", text: `Registration ${requestId} ${decision}d.` });
          return refreshOnboarding();
        },
      );

  const onboardRequest: PrepareRequest = () => {
    const applicationId = onboardAppId.trim();
    if (!applicationId) return cannotSend("Enter an application ID.");
    return operatorRequest(
      `Provisions the new application ${named(applicationId)} in RataHQ`,
      "/operator/applications",
      { application_id: applicationId },
      () => {
        setOnboardAppId("");
        setAuthNotice({ tone: "ok", text: "Application onboarding submitted." });
        return refreshOnboarding();
      },
    );
  };

  // The server refuses a change unless it names the client's current epochs.
  const lifecycleClient = clients.find((row) => row.client_id === lifecycleClientId.trim());

  const clientRequest = (
    summary: string,
    client: Record<string, unknown>,
    action: string,
    key: Record<string, string> = {},
  ) =>
    operatorRequest(
      summary,
      `/operator/clients/${encodeURIComponent(String(client.client_id))}/lifecycle`,
      {
        action,
        expected_client_epoch: client.client_epoch,
        expected_key_epoch: client.key_epoch,
        expected_grant_epoch: client.grant_epoch,
        ...key,
      },
      () => {
        setAuthNotice({ tone: "ok", text: `Client lifecycle action (${action}) submitted.` });
        return refreshOnboarding();
      },
      true,
    );

  const applicationRequest = (
    applicationId: string,
    action: "suspend" | "reactivate",
    version: unknown,
  ) =>
    operatorRequest(
      action === "suspend"
        ? `Suspends the application ${applicationId}: RataHQ refuses it until it is reactivated`
        : `Reactivates the application ${applicationId}: its unexpired tokens work again`,
      `/operator/applications/${encodeURIComponent(applicationId)}/lifecycle`,
      { action },
      async () => {
        const rows = await refreshOnboarding();
        const current = rows?.find((row) => row.application_id === applicationId);
        const expected = action === "suspend" ? "suspended" : "active";
        if (current?.application_state !== expected) {
          setAuthNotice({
            tone: "warn",
            text: `Could not confirm that ${applicationId} is ${expected}. Refresh before retrying.`,
          });
        }
      },
      true,
      version,
    );

  const clientLifecycleRequest: PrepareRequest = () => {
    if (!lifecycleClient) return cannotSend("Enter a client ID from the refreshed list.");
    return clientRequest(
      `Applies client lifecycle action ${lifecycleAction} on ${lifecycleClientId.trim()}`,
      lifecycleClient,
      lifecycleAction,
      lifecycleAction === "rotate-key"
        ? { key_id: lifecycleKeyId.trim(), verifying_key: lifecycleVerifyingKey.trim() }
        : {},
    );
  };

  const completeRecoveryRequest: PrepareRequest = () =>
    operatorRequest(
      `Completes identity recovery for person ${named(personSubject.trim())} after quarantine`,
      `/operator/identity/persons/${pathSegment(personSubject.trim())}/recovery/complete`,
      { reason_class: reasonClass.trim() },
      setIdentityOutput,
      true,
    );

  const proposalPath = `/operator/identity/${proposalKind}-proposals/${pathSegment(proposalId.trim())}`;

  const namedProposal = useRef(proposalPath);
  namedProposal.current = proposalPath;

  // A digest belongs to the one proposal it was read from.
  const forgetProposal = () => {
    setProposalResult(null);
    setExpectedDigest("");
    setReturnCode("");
    setReturnCheck("");
  };

  const handleReadProposal = async () => {
    forgetProposal();
    const res = await opGet<IdentityProposal>(proposalPath);
    // Another proposal may have been named while this one was being read.
    if (!res || namedProposal.current !== proposalPath) return;
    setProposalResult(res);
    setExpectedDigest(res.payload_digest ?? "");
  };

  // Only what was read and is still shown can be approved, so nobody misses its warning.
  const proposalShown =
    proposalResult !== null &&
    proposalResult.proposal_id === proposalId.trim() &&
    proposalResult.payload_digest === expectedDigest.trim() &&
    PAYLOAD_DIGEST.test(expectedDigest.trim());
  const ambiguous = Object.entries(proposalResult?.payload?.payload?.assignments ?? {})
    .filter(([, { assignment }]) => assignment === "ambiguous")
    .map(([membership]) => membership);
  const overrules = proposalResult?.payload?.payload?.overrules;
  const linkedAccounts = (proposalResult?.account?.returnable ?? []).filter((one) => one.linked);
  const broughtBack = proposalResult?.payload?.payload?.memberships ?? [];
  const linkedBack = linkedAccounts.filter((one) => broughtBack.includes(one.membership));
  const linkedLeft = linkedAccounts.filter((one) => !broughtBack.includes(one.membership));
  const namesOf = (accounts: typeof linkedAccounts) =>
    accounts.map((one) => `${one.application}, membership ${one.membership}`).join("; ");
  const approvalHint = !proposalShown
    ? "Not available yet: read the proposal first. After a change to its type, ID or digest, read it again."
    : !reasonClass.trim()
      ? "Not available yet: enter a reason class."
      : proposalKind === "return" && !returnCode.trim()
        ? "Not available yet: enter the request code that the person gave you."
      : "The proposal shown above can be approved.";

  const proposalRequest =
    (decision: "approve" | "refuse"): PrepareRequest =>
    () => {
      const digest = expectedDigest.trim();
      if (decision === "approve" && !proposalShown) {
        return cannotSend("Read the proposal first: only the proposal shown can be approved.");
      }
      const separated = proposalResult?.left_without_sign_in ?? [];
      const leftOut = proposalResult?.sign_ins_left_out ?? [];
      const returned = proposalResult?.returned_since_merge ?? [];
      const givenBack = proposalResult?.sign_ins_given_back ?? [];
      const keptClosed = proposalResult?.kept_closed_by_link ?? [];
      const notice = [
        separated.length > 0 && `, leaving ${separated.join(", ")} without any sign-in`,
        proposalResult?.not_restored &&
          `, giving ${proposalResult.not_restored} no account back for good`,
        leftOut.length > 0 && `, leaving out ${leftOut.join(", ")}`,
        returned.length > 0 && `, after a return of ${returned.join(", ")}`,
        givenBack.length > 0 && `, giving back ${givenBack.join(", ")}`,
        keptClosed.length > 0 &&
          `, keeping the application's sign-in ended for ${keptClosed.join(", ")}`,
        overrules &&
          `, although return ${overrules} was stopped; this closes every sign-in the person has left`,
        ambiguous.length > 0 && `, leaving the owner of ${ambiguous.join(", ")} undecided`,
      ];
      return operatorRequest(
        `${decision === "approve" ? "Approves" : "Refuses"} ${proposalKind} proposal ${named(proposalId.trim())}${decision === "approve" ? notice.filter(Boolean).join("") : ""}`,
        `${proposalPath}/${decision}`,
        {
          reason_class: reasonClass.trim(),
          expected_payload_digest: digest || undefined,
          ...(proposalKind === "return" && decision === "approve"
            ? { request_code: returnCode.trim(), person_check: returnCheck || undefined }
            : {}),
        },
        setIdentityOutput,
        true,
      );
    };

  const handleCheckOperation = async (op: OperationRecord) => {
    const path = operationCheckPath(op);
    if (!path) return;
    const res = await opGet(path);
    if (res) setCheckedOp(res);
  };

  /** Loads the first page, or the page after `cursor` below the rows already shown. */
  const handleLoadHistory = async (cursor?: string) => {
    const res = await opGet<{
      events?: Array<Record<string, unknown>>;
      next_cursor?: string | null;
    }>(`/operator/history${cursor ? `?cursor=${encodeURIComponent(cursor)}` : ""}`);
    if (!res) return;
    const events = res.events ?? [];
    setHistoryRows((rows) => (cursor ? [...rows, ...events] : events));
    setHistoryCursor(res.next_cursor ?? null);
  };

  const handleInspectDispute = async () => {
    if (!disputeAppId.trim() || !disputeClaimId.trim()) return;
    const res = await opGet(
      `/operator/applications/${encodeURIComponent(disputeAppId.trim())}/claims/${encodeURIComponent(disputeClaimId.trim())}/dispute-state`,
    );
    if (res) setDisputeResult(res);
  };

  const handleRunSimulation = async () => {
    let body: Record<string, unknown> = {};
    if (simParamsJson.trim()) {
      try {
        body = { parameters: JSON.parse(simParamsJson) };
      } catch {
        setErrorMsg("Custom TrustParameters JSON is invalid.");
        return;
      }
    }
    const res = await opPost<SimulationReport>("/operator/trust-advisor/simulate", body);
    if (res) setSimReport(res);
  };

  const handleRunHealth = async () => {
    try {
      const reqObj = JSON.parse(healthRequestJson);
      const res = await opPost<Record<string, unknown>>("/operator/trust-advisor/health", reqObj);
      if (res) setHealthSnapshot(res);
    } catch {
      setErrorMsg("Area TrustRequest JSON is invalid.");
    }
  };

  const handleRunShadowDiff = async () => {
    try {
      const request = JSON.parse(healthRequestJson);
      const proposal = JSON.parse(proposalJson);
      const res = await opPost<ShadowDiffReport>("/operator/trust-advisor/shadow-diff", {
        request,
        proposal,
      });
      if (res) setShadowDiffReport(res);
    } catch {
      setErrorMsg("Both TrustRequest JSON and TrustParameterProposal JSON must be valid JSON.");
    }
  };

  const handleCopyHealthForLlm = async () => {
    if (!healthSnapshot) return;
    try {
      await navigator.clipboard.writeText(JSON.stringify(healthSnapshot, null, 2));
      setCopiedHealth(true);
      window.setTimeout(() => setCopiedHealth(false), 2000);
    } catch {
      // clipboard unavailable
    }
  };

  return (
    <div className="app-shell">
      <SurfaceNav current="Operator" rightSlot={<AgentStatusPill />} />
      <main className="main-container stack-lg">
        <div className="page-header">
          <p className="page-eyebrow">Authority Management &amp; Governance</p>
          <h1 className="page-title">RataHQ Operator Console</h1>
          <p className="page-lead">
            Monitor readiness, adjudicate workload registrations and identity recovery, inspect
            ledger disputes, and run deterministic offline trust simulations.
          </p>
        </div>

        <section className="card stack-md" aria-label="Operator authentication">
          <div className="row-between">
            <h2 className="card-title">Operator Session</h2>
            <Badge tone={unlocked ? "ok" : "warn"}>
              {unlocked ? "Session active" : "Locked"}
            </Badge>
          </div>
          {authNotice ? <Notice tone={authNotice.tone}>{authNotice.text}</Notice> : null}
          {!unlocked ? (
            <div className="row">
              <Field>
                <FieldLabel>Operator bearer secret</FieldLabel>
                <Input
                  data-agent-secret=""
                  type="password"
                  value={secretInput}
                  onValueChange={setSecretInput}
                  placeholder="Paste operator secret"
                />
              </Field>
              <Button variant="primary" onPress={() => void handleSecretLogin()}>
                Unlock operator session
              </Button>
              {ssoAvailable ? (
                <a className="btn" href="/operator/oidc/login">
                  Sign in with OIDC
                </a>
              ) : null}
            </div>
          ) : (
            <div className="row-between">
              <span className="field-description">
                Authenticated via <code>HttpOnly; SameSite=Strict</code> session cookie with
                per-session CSRF protection.
              </span>
              <Button size="sm" variant="danger" onPress={() => void handleLogout()}>
                Sign out operator
              </Button>
            </div>
          )}
        </section>

        {errorMsg ? <Notice tone="danger">{errorMsg}</Notice> : null}

        <Tabs defaultValue="overview">
          <TabsList aria-label="Operator console workspaces">
            <TabsTab value="overview">System Overview</TabsTab>
            <TabsTab value="onboarding">Onboarding &amp; Clients</TabsTab>
            <TabsTab value="ledger">Ledger &amp; Disputes</TabsTab>
            <TabsTab value="identity">Identity &amp; Recovery</TabsTab>
            <TabsTab value="advisor">LLM Advisor &amp; Simulation Lab</TabsTab>
          </TabsList>

          <TabsPanel value="overview" className="stack-md">
            <section className="card stack-sm">
              <div className="row-between">
                <h2 className="card-title">Live System Telemetry</h2>
                <Button variant="primary" disabled={busy} onPress={() => void refreshOverview()}>
                  Refresh system overview
                </Button>
              </div>
              <div className="grid-2">
                <div className="card-subtle stack-xs">
                  <span className="field-label">Status</span>
                  <pre>{statusData ? JSON.stringify(statusData, null, 2) : "Not loaded yet."}</pre>
                </div>
                <div className="card-subtle stack-xs">
                  <span className="field-label">Readiness</span>
                  <pre>
                    {readinessData ? JSON.stringify(readinessData, null, 2) : "Not loaded yet."}
                  </pre>
                </div>
                <div className="card-subtle stack-xs">
                  <span className="field-label">Alerts</span>
                  <pre>{alertsData ? JSON.stringify(alertsData, null, 2) : "Not loaded yet."}</pre>
                </div>
                <div className="card-subtle stack-xs">
                  <span className="field-label">Recent Activity</span>
                  <pre>
                    {activityData ? JSON.stringify(activityData, null, 2) : "Not loaded yet."}
                  </pre>
                </div>
              </div>
            </section>
          </TabsPanel>

          <TabsPanel value="onboarding" className="stack-md">
            <section className="card stack-md">
              <div className="row-between">
                <h2 className="card-title">Registration Queue &amp; Clients</h2>
                <Button variant="primary" disabled={busy} onPress={() => void refreshOnboarding()}>
                  Refresh registrations, clients &amp; operations
                </Button>
              </div>

              <Field>
                <FieldLabel>Decision reason (required to refuse)</FieldLabel>
                <Input
                  value={decisionReason}
                  onValueChange={setDecisionReason}
                  placeholder="Reason recorded on approve/refuse"
                />
              </Field>

              {registrations.length > 0 ? (
                <div className="stack-xs">
                  {registrations.map((req, idx) => {
                    const rid = String(req.request_id ?? `req-${idx}`);
                    return (
                      <div key={rid} className="card-subtle row-between">
                        <div>
                          <strong>{String(req.application_id ?? "unknown")}</strong> ·{" "}
                          <code>{rid}</code> · <Badge tone="neutral">{String(req.status ?? "")}</Badge>
                        </div>
                        <div className="row">
                          <Button
                            size="sm"
                            variant="primary"
                            request={registrationRequest(rid, "approve")}
                          >
                            Approve {rid.slice(0, 8)}
                          </Button>
                          <Button
                            size="sm"
                            variant="danger"
                            disabled={!decisionReason.trim()}
                            request={registrationRequest(rid, "refuse")}
                          >
                            Refuse {rid.slice(0, 8)}
                          </Button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              ) : (
                <p className="card-subtitle">No registration requests loaded.</p>
              )}

              <div className="grid-2">
                <div className="card-subtle stack-sm">
                  <h3 className="card-title">Onboard Application</h3>
                  <Field>
                    <FieldLabel>Application ID</FieldLabel>
                    <Input value={onboardAppId} onValueChange={setOnboardAppId} />
                  </Field>
                  <Button
                    size="sm"
                    variant="primary"
                    request={onboardRequest}
                  >
                    Onboard application
                  </Button>
                </div>

                <div className="card-subtle stack-sm">
                  <h3 className="card-title">Client Lifecycle &amp; Key Rotation</h3>
                  <Field>
                    <FieldLabel>Client ID</FieldLabel>
                    <Input value={lifecycleClientId} onValueChange={setLifecycleClientId} />
                    <FieldDescription>
                      {lifecycleClient
                        ? `Current epochs: client ${lifecycleClient.client_epoch}, key ${lifecycleClient.key_epoch}, grant ${lifecycleClient.grant_epoch}.`
                        : "Refresh the client list and enter a client ID from it."}
                    </FieldDescription>
                  </Field>
                  <SimpleSelect
                    label="Lifecycle action"
                    value={lifecycleAction}
                    options={CLIENT_ACTIONS}
                    onValueChange={setLifecycleAction}
                  />
                  <Field>
                    <FieldLabel>New Key ID (for rotate-key)</FieldLabel>
                    <Input value={lifecycleKeyId} onValueChange={setLifecycleKeyId} />
                  </Field>
                  <Field>
                    <FieldLabel>New Verifying Key (base64url)</FieldLabel>
                    <Input
                      value={lifecycleVerifyingKey}
                      onValueChange={setLifecycleVerifyingKey}
                    />
                  </Field>
                  <Button
                    size="sm"
                    variant="danger"
                    disabled={
                      busy ||
                      !lifecycleClient ||
                      (lifecycleAction === "rotate-key" &&
                        !(lifecycleKeyId.trim() && lifecycleVerifyingKey.trim()))
                    }
                    request={clientLifecycleRequest}
                  >
                    Apply client lifecycle action
                  </Button>
                </div>
              </div>

              {clients.length > 0 ? (
                <div className="stack-xs">
                  <h3 className="card-title">Client Access</h3>
                  <p className="field-description">
                    Access can be renewed for one more year in its last 60 days. The operator&apos;s
                    own access is renewed on the server. A suspended application keeps its keys and
                    its end date: renew it before that date, because ended access does not come back.
                  </p>
                  {clients.map((client) => {
                    const clientId = String(client.client_id);
                    const applicationId = String(client.application_id);
                    const suspended = client.application_state === "suspended";
                    return (
                      <div key={clientId} className="card-subtle row-between">
                        <span>
                          <code>{clientId}</code> · access ends{" "}
                          {accessEnd(client.access_ends_at_unix_seconds)}
                          {suspended ? " · application suspended" : ""}
                        </span>
                        {client.renewal_due === true ? (
                          <Button
                            size="sm"
                            variant="primary"
                            disabled={busy}
                            request={() =>
                              clientRequest(
                                `Renews the access of ${clientId} for one more year`,
                                client,
                                "renew-access",
                              )
                            }
                          >
                            Renew access of {clientId}
                          </Button>
                        ) : null}
                        {suspended || client.application_state === "active" ? (
                          <Button
                            size="sm"
                            variant={suspended ? "default" : "danger"}
                            disabled={busy}
                            request={() =>
                              applicationRequest(
                                applicationId,
                                suspended ? "reactivate" : "suspend",
                                client.application_lifecycle_version,
                              )
                            }
                          >
                            {suspended ? "Reactivate" : "Suspend"} {applicationId}
                          </Button>
                        ) : null}
                      </div>
                    );
                  })}
                  <pre>{JSON.stringify(clients, null, 2)}</pre>
                </div>
              ) : null}

              <div className="stack-xs">
                <h3 className="card-title">Recent Operations</h3>
                <div className="table-wrap">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>Action</th>
                        <th>Target</th>
                        <th>Operation ID</th>
                        <th>Check</th>
                      </tr>
                    </thead>
                    <tbody>
                      {operations.length === 0 ? (
                        <tr>
                          <td colSpan={4}>No operations recorded yet.</td>
                        </tr>
                      ) : (
                        operations.map((op, idx) => (
                          <tr key={`${op.operation_id ?? "op"}-${idx}`}>
                            <td>
                              <code>{op.action ?? "unknown"}</code>
                            </td>
                            <td>{op.application_id ?? "—"}</td>
                            <td>
                              <code>{op.operation_id ?? "—"}</code>
                            </td>
                            <td>
                              {operationCheckPath(op) ? (
                                <Button
                                  size="sm"
                                  onPress={() => void handleCheckOperation(op)}
                                >
                                  Check {op.operation_id!.slice(0, 8)}
                                </Button>
                              ) : (
                                <span className="field-description">—</span>
                              )}
                            </td>
                          </tr>
                        ))
                      )}
                    </tbody>
                  </table>
                </div>
                {checkedOp ? <pre>{JSON.stringify(checkedOp, null, 2)}</pre> : null}
              </div>
            </section>
          </TabsPanel>

          <TabsPanel value="ledger" className="stack-md">
            <section className="card stack-md">
              <div className="row-between">
                <h2 className="card-title">Ledger History &amp; Dispute Inspection</h2>
                <Button variant="primary" disabled={busy} onPress={() => void handleLoadHistory()}>
                  Load operator history
                </Button>
              </div>
              {historyRows.length > 0 ? (
                <div className="stack-xs">
                  {historyRows.map((row, idx) => {
                    const eid = String(row.event_id ?? `ev-${idx}`);
                    return (
                      <div key={eid} className="card-subtle row-between">
                        <span>
                          <code>{eid}</code> · {String(row.event_kind ?? row.kind ?? "event")}
                        </span>
                        <Button
                          size="sm"
                          onPress={async () => {
                            const detail = await opGet(
                              `/operator/history/${encodeURIComponent(eid)}`,
                            );
                            if (detail) setHistoryDetail(detail);
                          }}
                        >
                          Detail {eid.slice(0, 8)}
                        </Button>
                      </div>
                    );
                  })}
                </div>
              ) : null}
              {historyCursor ? (
                <div>
                  <Button
                    size="sm"
                    disabled={busy}
                    onPress={() => void handleLoadHistory(historyCursor)}
                  >
                    Load more history
                  </Button>
                </div>
              ) : null}
              {historyDetail ? <pre>{JSON.stringify(historyDetail, null, 2)}</pre> : null}

              <div className="card-subtle stack-sm">
                <h3 className="card-title">Inspect Application Claim Dispute State</h3>
                <div className="grid-2">
                  <Field>
                    <FieldLabel>Application ID</FieldLabel>
                    <Input value={disputeAppId} onValueChange={setDisputeAppId} />
                  </Field>
                  <Field>
                    <FieldLabel>Claim ID</FieldLabel>
                    <Input value={disputeClaimId} onValueChange={setDisputeClaimId} />
                  </Field>
                </div>
                <Button size="sm" disabled={busy} onPress={() => void handleInspectDispute()}>
                  Inspect dispute state
                </Button>
                {disputeResult ? <pre>{JSON.stringify(disputeResult, null, 2)}</pre> : null}
              </div>
            </section>
          </TabsPanel>

          <TabsPanel value="identity" className="stack-md">
            <section className="card stack-md">
              <div className="row-between">
                <h2 className="card-title">Identity Adjudication &amp; Recovery</h2>
                <Button
                  size="sm"
                  disabled={busy}
                  onPress={async () => {
                    const st = await opGet("/operator/identity");
                    if (st) setIdentityStatus(st);
                  }}
                >
                  Check adjudicator status
                </Button>
              </div>
              {identityStatus ? <pre>{JSON.stringify(identityStatus, null, 2)}</pre> : null}

              <Field>
                <FieldLabel>Reason class</FieldLabel>
                <Input
                  value={reasonClass}
                  onValueChange={setReasonClass}
                  placeholder="duplicate-signal-review"
                />
                <FieldDescription>
                  Required to complete a recovery, to decide a proposal and for every step of a return.
                </FieldDescription>
              </Field>

              <div className="grid-2">
                <div className="card-subtle stack-sm">
                  <h3 className="card-title">Person Lookup &amp; Recovery Completion</h3>
                  <Field>
                    <FieldLabel>Canonical person ID</FieldLabel>
                    <Input value={personSubject} onValueChange={setPersonSubject} />
                  </Field>
                  <div className="row">
                    <Button
                      size="sm"
                      disabled={busy || !personSubject.trim()}
                      onPress={async () => {
                        const res = await opGet(
                          `/operator/identity/persons/${encodeURIComponent(personSubject.trim())}`,
                        );
                        if (res) setPersonResult(res);
                      }}
                    >
                      Look up person
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      disabled={busy || !personSubject.trim() || !reasonClass.trim()}
                      request={completeRecoveryRequest}
                    >
                      Complete recovery
                    </Button>
                  </div>
                  {personResult ? <pre>{JSON.stringify(personResult, null, 2)}</pre> : null}
                </div>

                <div className="card-subtle stack-sm">
                  <h3 className="card-title">Proposal Decision</h3>
                  <SimpleSelect
                    label="Proposal type"
                    value={proposalKind}
                    options={[
                      { value: "merge", label: "Merge proposal" },
                      { value: "split", label: "Split proposal" },
                      { value: "return", label: "Return proposal" },
                    ]}
                    onValueChange={(v) => {
                      setProposalKind(v === "split" || v === "return" ? v : "merge");
                      forgetProposal();
                    }}
                  />
                  <Field>
                    <FieldLabel>Proposal ID</FieldLabel>
                    <Input
                      value={proposalId}
                      onValueChange={(v) => {
                        setProposalId(v);
                        forgetProposal();
                      }}
                    />
                  </Field>
                  <Button
                    size="sm"
                    disabled={busy || !proposalId.trim()}
                    onPress={() => void handleReadProposal()}
                  >
                    Read proposal
                  </Button>
                  {proposalResult ? <pre>{JSON.stringify(proposalResult, null, 2)}</pre> : null}
                  {proposalResult?.left_without_sign_in?.length ? (
                    <Notice tone="warn" role="status">
                      <strong>This split leaves people without any sign-in:</strong>{" "}
                      <code>{proposalResult.left_without_sign_in.join(", ")}</code>. Afterwards
                      only a return of the account can give one back. {NOT_YET}
                    </Notice>
                  ) : null}
                  {overrules ? (
                    <Notice tone="warn" role="status">
                      <strong>This return goes on although somebody stopped the last one,</strong>{" "}
                      <code>{overrules}</code>. {OVERRULING_CLOSES}
                    </Notice>
                  ) : null}
                  {linkedBack.length ? (
                    <Notice tone="info" role="status">
                      <strong>This return brings back accounts that the person linked:</strong>{" "}
                      <code>{namesOf(linkedBack)}</code>.
                    </Notice>
                  ) : null}
                  {linkedLeft.length ? (
                    <Notice tone="warn" role="status">
                      <strong>This return does not bring back accounts that the person linked:</strong>{" "}
                      <code>{namesOf(linkedLeft)}</code>. The link ended the application's own
                      sign-in, so nobody opens them.
                    </Notice>
                  ) : null}
                  {proposalResult?.not_restored ? (
                    <Notice tone="danger" role="status">
                      <strong>This person does not get their account back:</strong>{" "}
                      <code>{proposalResult.not_restored}</code>. This merge cannot be undone again.
                    </Notice>
                  ) : null}
                  {proposalResult?.sign_ins_left_out?.length ? (
                    <Notice tone="warn" role="status">
                      <strong>This merge leaves out sign-ins:</strong>{" "}
                      <code>{proposalResult.sign_ins_left_out.join(", ")}</code>. A return of the
                      account closed them, or their account was linked to RataHQ. They stay closed.
                    </Notice>
                  ) : null}
                  {proposalResult?.returned_since_merge?.length ? (
                    <Notice tone="warn" role="status">
                      <strong>An account came back since this merge:</strong>{" "}
                      <code>{proposalResult.returned_since_merge.join(", ")}</code>. Check that the
                      assignments still fit the person it was returned to.
                    </Notice>
                  ) : null}
                  {proposalResult?.sign_ins_given_back?.length ? (
                    <Notice tone="warn" role="status">
                      <strong>These sign-ins work again after this split:</strong>{" "}
                      <code>{proposalResult.sign_ins_given_back.join(", ")}</code>. The merge closed
                      them only because the other person had linked an account there.
                    </Notice>
                  ) : null}
                  {proposalResult?.kept_closed_by_link?.length ? (
                    <Notice tone="warn" role="status">
                      <strong>The application's own sign-in stays ended for:</strong>{" "}
                      <code>{proposalResult.kept_closed_by_link.join(", ")}</code>. An account was
                      linked to RataHQ there. Whoever signed in before that stays out, also after an
                      ambiguous membership is settled.
                    </Notice>
                  ) : null}
                  {ambiguous.length > 0 ? (
                    <Notice tone="warn" role="status">
                      <strong>Memberships marked ambiguous:</strong>{" "}
                      <code>{ambiguous.join(", ")}</code>. Each one, or the one the merge made from
                      it, is suspended if it is still open, and its sign-ins are held. After a
                      restore, one that nobody knows who left is closed instead.
                    </Notice>
                  ) : null}
                  {proposalKind === "return" ? (
                    <ReturnConfirmation
                      code={returnCode}
                      onCode={setReturnCode}
                      check={returnCheck}
                      onCheck={setReturnCheck}
                    />
                  ) : null}
                  <Field>
                    <FieldLabel>Expected payload digest</FieldLabel>
                    <Input
                      value={expectedDigest}
                      onValueChange={(v) => {
                        setProposalResult(null);
                        setExpectedDigest(v);
                      }}
                    />
                    <FieldDescription>
                      Filled in from the proposal you read. After a change, read the proposal again.
                    </FieldDescription>
                  </Field>
                  <p id="approval-hint" className="card-subtitle" role="status">
                    {approvalHint}
                  </p>
                  <div className="row">
                    <Button
                      size="sm"
                      variant="primary"
                      focusableWhenDisabled
                      aria-describedby="approval-hint"
                      disabled={
                        busy ||
                        !proposalShown ||
                        !reasonClass.trim() ||
                        (proposalKind === "return" && !returnCode.trim())
                      }
                      request={proposalRequest("approve")}
                    >
                      Approve proposal
                    </Button>
                    <Button
                      size="sm"
                      variant="danger"
                      disabled={busy || !proposalId.trim() || !reasonClass.trim()}
                      request={proposalRequest("refuse")}
                    >
                      Refuse proposal
                    </Button>
                  </div>
                </div>
              </div>
              <AccountReturn
                busy={busy}
                reasonClass={reasonClass}
                get={opGet}
                request={(summary, path, input, onDone) =>
                  operatorRequest(summary, path, input, onDone, true)
                }
                cannotSend={cannotSend}
              />
              {identityOutput ? <pre>{JSON.stringify(identityOutput, null, 2)}</pre> : null}
            </section>
          </TabsPanel>

          <TabsPanel value="advisor" className="stack-md">
            <section className="card stack-md">
              <div className="row-between">
                <div className="stack-xs">
                  <h2 className="card-title">1. Adversarial &amp; Fairness Simulation Suite</h2>
                  <p className="card-subtitle">
                    Runs all 6 exact-rational scenarios (<code>honest_newcomer_growth</code>,{" "}
                    <code>sybil_ring_attack</code>, <code>sleeper_agent_activation</code>,{" "}
                    <code>reciprocal_collusion</code>, <code>anchor_capture_bound</code>,{" "}
                    <code>cross_app_bootstrap_transition</code>) in-process via{" "}
                    <code>ratahq-engine</code>.
                  </p>
                </div>
                <Button variant="primary" disabled={busy} onPress={() => void handleRunSimulation()}>
                  Run 6-scenario adversarial suite
                </Button>
              </div>
              <Field>
                <FieldLabel>Optional custom TrustParameterSet JSON (blank = defaults)</FieldLabel>
                <Textarea
                  value={simParamsJson}
                  onValueChange={setSimParamsJson}
                  rows={4}
                  placeholder="Leave empty to simulate ratahq-trust-defaults/1"
                />
              </Field>
              {simReport ? <SimulationSuiteView report={simReport} /> : null}
            </section>

            <section className="card stack-md">
              <div className="row-between">
                <h2 className="card-title">2. Area Health Diagnostics (PII-Free Snapshot)</h2>
                <div className="row">
                  <Button variant="primary" disabled={busy} onPress={() => void handleRunHealth()}>
                    Analyze area health
                  </Button>
                  {healthSnapshot ? (
                    <Button size="sm" onPress={() => void handleCopyHealthForLlm()}>
                      {copiedHealth ? "Copied snapshot" : "Copy Snapshot for LLM"}
                    </Button>
                  ) : null}
                </div>
              </div>
              <Field>
                <FieldLabel>Area TrustRequest JSON</FieldLabel>
                <Textarea
                  value={healthRequestJson}
                  onValueChange={setHealthRequestJson}
                  rows={6}
                  placeholder="Paste an area TrustRequest JSON payload"
                />
                <FieldDescription>
                  Produces a PII-free <code>ratahq-trust-health/1</code> snapshot safe to share with
                  an external LLM parameter advisor.
                </FieldDescription>
              </Field>
              {healthSnapshot ? <pre>{JSON.stringify(healthSnapshot, null, 2)}</pre> : null}
            </section>

            <section className="card stack-md">
              <div className="row-between">
                <h2 className="card-title">3. Shadow-Diff Proposal Evaluator</h2>
                <Button variant="primary" disabled={busy} onPress={() => void handleRunShadowDiff()}>
                  Evaluate proposal shadow-diff
                </Button>
              </div>
              <Field>
                <FieldLabel>Candidate TrustParameterProposal JSON (ratahq-trust-proposal/1)</FieldLabel>
                <Textarea
                  value={proposalJson}
                  onValueChange={setProposalJson}
                  rows={6}
                  placeholder="Paste an LLM or human TrustParameterProposal JSON"
                />
              </Field>
              {shadowDiffReport ? <ShadowDiffView report={shadowDiffReport} /> : null}
            </section>
          </TabsPanel>
        </Tabs>
      </main>
    </div>
  );
}
