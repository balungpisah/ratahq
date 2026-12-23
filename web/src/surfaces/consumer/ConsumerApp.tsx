import React, { useState } from "react";
import { SurfaceNav } from "../../components/SurfaceNav";
import { AgentStatusPill } from "../../lib/agent-bridge";
import { type ApiResponse, apiFetch, formatProblemSummary } from "../../lib/api";
import { usePendingWrites } from "../../lib/pending-write";
import { wholeNumber } from "../../lib/whole-number";
import {
  base64urlDecode,
  signCanonicalEvidenceRecord,
  signCanonicalEvidenceTransition,
  signClientAssertion,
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
  { value: "Withdrawal", label: "Withdrawal" },
  { value: "Correction", label: "Correction" },
  { value: "Supersession", label: "Supersession" },
  { value: "Dispute", label: "Dispute" },
  { value: "Revocation", label: "Revocation" },
  { value: "Expiry", label: "Expiry" },
  { value: "Finality", label: "Finality" },
];

const EVIDENCE_KINDS = [
  { value: "event", label: "event (ratahq-typed-interaction-event/1)" },
  { value: "assessment", label: "assessment (ratahq-assessment/1)" },
  { value: "outcome", label: "outcome (ratahq-outcome/1)" },
  { value: "resolution", label: "resolution (ratahq-resolution/1)" },
  { value: "boundary-action", label: "boundary-action (ratahq-boundary-action/1)" },
  { value: "safety-report", label: "safety-report (ratahq-safety-report/1)" },
  { value: "portable-claim", label: "portable-claim (ratahq-portable-claim/1)" },
];

const PURPOSE_OPTIONS = [
  { value: "living_record", label: "living_record" },
  { value: "standing_evidence", label: "standing_evidence" },
  { value: "safety", label: "safety" },
];

const VIEW_OPTIONS = [
  { value: "community", label: "community" },
  { value: "personal", label: "personal" },
];

export interface TrustOpinionResult {
  subject?: string;
  area?: string;
  view?: string;
  viewer?: string;
  favourable?: string;
  unfavourable?: string;
  evidence?: string;
  expected?: string;
  lower_bound?: string;
  uncertainty?: string;
  band?: string;
  contributing_referees?: number;
  distinct_dependencies?: number;
  disputed_excluded?: number;
  abstentions?: string[];
  lineage?: {
    parameter_source?: string;
    parameter_set_id?: string;
    release_digest?: string;
  };
  explanation?: { referees?: Array<{ is_platform?: boolean }> };
}

/** The values an abstention can withhold. */
const OPINION_VALUES = [
  ["expected", "Expected trust"],
  ["lower_bound", "Careful lower bound"],
  ["uncertainty", "Uncertainty"],
  ["favourable", "Favourable evidence"],
  ["unfavourable", "Unfavourable evidence"],
  ["evidence", "Total evidence"],
  ["band", "Strength band"],
] as const;

const OPINION_DETAILS = [
  ["contributing_referees", "Contributing referees"],
  ["distinct_dependencies", "Distinct dependencies"],
  ["disputed_excluded", "Disputed records left out"],
] as const;

/**
 * Renders a contextual trust opinion strictly adhering to RataHQ's rules:
 * 1. `abstentions` is rendered prominently BEFORE any numeric field.
 * 2. A value the answer leaves out is named as withheld — NEVER rendered as `0` or distrust.
 * 3. Numbers are shown exactly as sent, with the rules and referees they came from.
 */
export function TrustOpinionView({ data }: { data: { result?: TrustOpinionResult } }) {
  const opinion = data.result ?? {};
  const abstentions = opinion.abstentions ?? [];
  const lineage = opinion.lineage ?? {};
  const rules = lineage.parameter_set_id ?? lineage.release_digest;

  return (
    <div className="card-subtle stack-sm" aria-label="Trust opinion result">
      {abstentions.length > 0 ? (
        <Notice tone="warn" role="status">
          <strong>Abstentions active ({abstentions.join(", ")}):</strong> Withheld values are
          absent — never treat an abstention as 0 or as distrust.
        </Notice>
      ) : null}
      <div className="row">
        {opinion.abstentions?.length === 0 ? <Badge tone="ok">Abstentions: none</Badge> : null}
        {opinion.explanation?.referees?.some((referee) => referee.is_platform) ? (
          <Badge tone="accent">Platform-attested (is_platform: true)</Badge>
        ) : null}
      </div>

      <dl className="kv-list">
        {opinion.subject ? (
          <>
            <dt>Subject</dt>
            <dd>
              <code>{opinion.subject}</code>
            </dd>
          </>
        ) : null}
        {opinion.area ? (
          <>
            <dt>Context</dt>
            <dd>
              <code>{opinion.area}</code>
            </dd>
          </>
        ) : null}
        {opinion.view ? (
          <>
            <dt>View</dt>
            <dd>
              {opinion.view}
              {opinion.viewer ? (
                <>
                  {" "}
                  of <code>{opinion.viewer}</code>
                </>
              ) : null}
            </dd>
          </>
        ) : null}
        {OPINION_VALUES.map(([key, label]) => (
          <React.Fragment key={key}>
            <dt>{label}</dt>
            <dd className="num">{opinion[key] ?? "withheld (no answer)"}</dd>
          </React.Fragment>
        ))}
        {OPINION_DETAILS.map(([key, label]) =>
          opinion[key] === undefined ? null : (
            <React.Fragment key={key}>
              <dt>{label}</dt>
              <dd className="num">{opinion[key]}</dd>
            </React.Fragment>
          ),
        )}
        {rules ? (
          <>
            <dt>Rules</dt>
            <dd>
              {lineage.parameter_source}: <code>{rules}</code>
            </dd>
          </>
        ) : null}
      </dl>
    </div>
  );
}

interface UnlockedCredential {
  clientId: string;
  keyId: string;
  seed: Uint8Array;
  audience: string;
  scope?: string[];
  expiresAt?: number;
}

export function ConsumerApp() {
  // Credential unlock state (seed stays in memory only)
  const [credentialJsonInput, setCredentialJsonInput] = useState("");
  const [credential, setCredential] = useState<UnlockedCredential | null>(null);
  const [unlockNotice, setUnlockNotice] = useState<{
    tone: "info" | "ok" | "warn" | "danger";
    text: string;
  } | null>(null);
  const [busy, setBusy] = useState(false);

  // Tab 1: Claims & Lifecycle
  const [claimJson, setClaimJson] = useState(
    '{\n  "intended_use": "living_record",\n  "signal_type": "community:appreciation/v1",\n  "category": "reaction",\n  "authority": "human",\n  "subject": "",\n  "actor": "",\n  "claim": "",\n  "context_ref": "",\n  "contest_path": "",\n  "sensitivity": "member-visible"\n}',
  );
  const [claimEpoch, setClaimEpoch] = useState("1");
  const [claimGrant, setClaimGrant] = useState("");
  const [lifecycleKind, setLifecycleKind] = useState("Dispute");
  const [lifecycleJson, setLifecycleJson] = useState(
    '{\n  "event": {\n    "event_id": "event-1",\n    "target_claim_id": "",\n    "kind": "Dispute",\n    "actor": "",\n    "reason": "subject requested review",\n    "occurred_at_unix_seconds": 1700000000,\n    "replacement_claim_id": null\n  }\n}',
  );
  const [disputeClaimId, setDisputeClaimId] = useState("");
  const [claimOutput, setClaimOutput] = useState<unknown>(null);

  // Tab 2: Evidence Intake
  const [platformHandle, setPlatformHandle] = useState<string | null>(null);
  const [evidenceKind, setEvidenceKind] = useState("event");
  const [evidenceDraftJson, setEvidenceDraftJson] = useState(
    '{\n  "content": {},\n  "provenance": {},\n  "authority": {},\n  "protected_references": [],\n  "retention": "retained-until-expiry"\n}',
  );
  const [transitionDraftJson, setTransitionDraftJson] = useState(
    '{\n  "content": {},\n  "provenance": {}\n}',
  );
  const [evidenceOutput, setEvidenceOutput] = useState<unknown>(null);

  // Tab 3: Contextual Passport & Trust Opinion
  const [passportSubject, setPassportSubject] = useState("");
  const [passportGrant, setPassportGrant] = useState("");
  const [passportPurpose, setPassportPurpose] = useState("living_record");
  const [passportRecipient, setPassportRecipient] = useState("");
  const [passportStart, setPassportStart] = useState("1700000000");
  const [passportEnd, setPassportEnd] = useState(() =>
    String(Math.floor(Date.now() / 1000) + 86_400),
  );
  const [opinionContextId, setOpinionContextId] = useState("");
  const [opinionView, setOpinionView] = useState("community");
  const [opinionViewer, setOpinionViewer] = useState("");
  const [grantBodyJson, setGrantBodyJson] = useState("{}");
  const [passportOutput, setPassportOutput] = useState<unknown>(null);
  const [trustOpinionData, setTrustOpinionData] = useState<{ result?: TrustOpinionResult } | null>(null);

  // Tab 4: Memberships & Invitations
  const [accountRef, setAccountRef] = useState("");
  const [inspectHandle, setInspectHandle] = useState("");
  const [memberOutput, setMemberOutput] = useState<unknown>(null);

  // Tab 5: Business History & Reconcile
  const [historyLimit, setHistoryLimit] = useState("25");
  const [historyEventId, setHistoryEventId] = useState("");
  const [historyRows, setHistoryRows] = useState<Array<Record<string, unknown>>>([]);
  const [historyDetail, setHistoryDetail] = useState<unknown>(null);

  const [historyCursor, setHistoryCursor] = useState<string | null>(null);

  const [lastError, setLastError] = useState("");
  const writes = usePendingWrites();

  const signFreshAssertion = async (cred: UnlockedCredential) =>
    signClientAssertion({
      clientId: cred.clientId,
      keyId: cred.keyId,
      audience: cred.audience,
      seed: cred.seed,
    });

  const handleLoadCredentialFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    setCredentialJsonInput(await file.text());
  };

  const handleUnlock = async () => {
    setLastError("");
    setUnlockNotice({ tone: "info", text: "Verifying workload credential…" });
    try {
      const parsed = JSON.parse(credentialJsonInput) as Record<string, unknown>;
      if (
        typeof parsed.client_id !== "string" ||
        typeof parsed.key_id !== "string" ||
        typeof parsed.seed !== "string"
      ) {
        throw new Error("Credential JSON must contain client_id, key_id, and seed.");
      }
      const seed = base64urlDecode(parsed.seed);
      if (seed.length !== 32) {
        seed.fill(0);
        throw new Error("Credential seed must be exactly 32 bytes.");
      }
      const cfgRes = await apiFetch<{ token_audience?: string }>("/consumer/config");
      const audience = cfgRes.data?.token_audience;
      if (!audience) {
        seed.fill(0);
        setUnlockNotice({
          tone: "danger",
          text: cfgRes.ok
            ? "This console did not name the token audience to sign for."
            : formatProblemSummary(cfgRes),
        });
        return;
      }
      const assertion = await signClientAssertion({
        clientId: parsed.client_id,
        keyId: parsed.key_id,
        audience,
        seed,
      });
      const verifyRes = await apiFetch<{ expires_at?: number; scope?: string[] }>(
        "/consumer/verify",
        {
          method: "POST",
          body: { client_id: parsed.client_id, client_assertion: assertion },
        },
      );
      if (!verifyRes.ok) {
        seed.fill(0);
        setUnlockNotice({ tone: "danger", text: formatProblemSummary(verifyRes) });
        return;
      }
      setCredential({
        clientId: parsed.client_id,
        keyId: parsed.key_id,
        seed,
        audience,
        scope: verifyRes.data?.scope,
        expiresAt: verifyRes.data?.expires_at,
      });
      setCredentialJsonInput("");
      setUnlockNotice({
        tone: "ok",
        text: `Unlocked ${parsed.client_id} (key ${parsed.key_id}). Seed is held in memory only.`,
      });
    } catch (err) {
      setUnlockNotice({
        tone: "danger",
        text: err instanceof Error ? err.message : "Failed to unlock credential.",
      });
    }
  };

  const handleLock = () => {
    if (credential) {
      credential.seed.fill(0);
    }
    setCredential(null);
    setUnlockNotice({ tone: "info", text: "Credential locked and seed wiped from memory." });
  };

  const callConsumer = async <T = unknown>(
    path: string,
    extra: Record<string, unknown>,
    onAnswer?: (res: ApiResponse<unknown>) => void,
  ): Promise<T | null> => {
    if (!credential) {
      setLastError("Unlock an approved workload credential first.");
      return null;
    }
    setBusy(true);
    setLastError("");
    try {
      const assertion = await signFreshAssertion(credential);
      const res = await apiFetch<T>(path, {
        method: "POST",
        body: {
          client_id: credential.clientId,
          client_assertion: assertion,
          ...extra,
        },
      });
      onAnswer?.(res);
      if (!res.ok) {
        setLastError(formatProblemSummary(res));
        return null;
      }
      return res.data;
    } catch (err) {
      setLastError(err instanceof Error ? err.message : "Request failed.");
      return null;
    } finally {
      setBusy(false);
    }
  };

  /** A write whose answer was lost is repeated under the same key when it is pressed again. */
  const writeConsumer = (path: string, input: Record<string, unknown>) => {
    const { key } = writes.begin(path, [credential?.clientId, input]);
    return callConsumer(path, { ...input, idempotency_key: key }, (res) =>
      writes.settle(path, res),
    );
  };

  /** What the person typed as JSON, or a message naming the field. */
  const parseJson = (text: string, field: string) => {
    try {
      return JSON.parse(text);
    } catch {
      throw new Error(`${field} JSON is invalid.`);
    }
  };

  /** Shows why a request could not be built from what was typed. */
  const reportInput = (err: unknown) =>
    setLastError(err instanceof Error ? err.message : "The request could not be built.");

  const handleSubmitClaim = async () => {
    try {
      const data = await writeConsumer("/consumer/typed-claims", {
        claim: parseJson(claimJson, "Claim"),
        expected_participation_epoch: wholeNumber(claimEpoch, "Expected participation epoch", 1),
        owner_presentation_grant_id: claimGrant.trim(),
      });
      if (data) setClaimOutput(data);
    } catch (err) {
      reportInput(err);
    }
  };

  const handleSubmitLifecycle = async () => {
    try {
      const data = await writeConsumer("/consumer/lifecycle-events", {
        event: parseJson(lifecycleJson, "Lifecycle"),
        expected_participation_epoch: wholeNumber(claimEpoch, "Expected participation epoch", 1),
      });
      if (data) setClaimOutput(data);
    } catch (err) {
      reportInput(err);
    }
  };

  const handleDisputeState = async () => {
    const data = await callConsumer("/consumer/dispute-state", {
      claim_id: disputeClaimId.trim(),
    });
    if (data) setClaimOutput(data);
  };

  const handleFetchPlatformHandle = async () => {
    const data = await callConsumer<Record<string, unknown>>("/consumer/evidence/platform-handle", {});
    if (data) {
      const inner = (data.result ?? data) as Record<string, unknown>;
      setPlatformHandle(
        typeof inner.platform_handle === "string"
          ? inner.platform_handle
          : JSON.stringify(inner),
      );
      setEvidenceOutput(data);
    }
  };

  const handleSubmitEvidenceRecord = async () => {
    if (!credential) {
      setLastError("Unlock an approved workload credential first.");
      return;
    }
    try {
      const draft = JSON.parse(evidenceDraftJson) as Record<string, unknown>;
      const signed =
        typeof draft.signature_hex === "string"
          ? draft
          : await signCanonicalEvidenceRecord(
              {
                kind: evidenceKind,
                content: (draft.content as Record<string, unknown>) ?? {},
                provenance: (draft.provenance as Record<string, unknown>) ?? {},
                authority: (draft.authority as Record<string, unknown>) ?? {},
                protected_references: Array.isArray(draft.protected_references)
                  ? draft.protected_references
                  : [],
                retention: draft.retention as string | undefined,
              },
              credential.seed,
            );
      const data = await callConsumer("/consumer/evidence/records", { signed });
      if (data) setEvidenceOutput(data);
    } catch (err) {
      setLastError(err instanceof Error ? err.message : "Failed to sign evidence record.");
    }
  };

  const handleSubmitEvidenceTransition = async () => {
    if (!credential) {
      setLastError("Unlock an approved workload credential first.");
      return;
    }
    try {
      const draft = JSON.parse(transitionDraftJson) as Record<string, unknown>;
      const signed =
        typeof draft.signature_hex === "string"
          ? draft
          : await signCanonicalEvidenceTransition(
              {
                content: (draft.content as Record<string, unknown>) ?? {},
                provenance: (draft.provenance as Record<string, unknown>) ?? {},
              },
              credential.seed,
            );
      const data = await callConsumer("/consumer/evidence/transitions", { signed });
      if (data) setEvidenceOutput(data);
    } catch (err) {
      setLastError(err instanceof Error ? err.message : "Failed to sign evidence transition.");
    }
  };

  // An answer belongs to the question it was given for, so it goes when the next one is asked.
  const forgetPassportAnswers = () => {
    setPassportOutput(null);
    setTrustOpinionData(null);
  };

  const handleQueryProjection = async () => {
    forgetPassportAnswers();
    try {
      const data = await callConsumer("/consumer/projection", {
        subject: passportSubject.trim(),
        owner_presentation_grant_id: passportGrant.trim(),
        purpose: passportPurpose,
        recipient: passportRecipient.trim(),
        period_starts_at_unix_seconds: wholeNumber(passportStart, "Period start"),
        period_ends_at_unix_seconds: wholeNumber(passportEnd, "Period end"),
      });
      if (data) setPassportOutput(data);
    } catch (err) {
      reportInput(err);
    }
  };

  const handleRegisterGrant = async () => {
    try {
      const data = await writeConsumer("/consumer/passport/grants", {
        owner_presentation_grant_id: passportGrant.trim(),
        body: parseJson(grantBodyJson, "Grant body"),
      });
      if (data) setPassportOutput(data);
    } catch (err) {
      reportInput(err);
    }
  };

  const handleQueryTrustOpinion = async () => {
    forgetPassportAnswers();
    try {
      const request: Record<string, unknown> = {
        subject: passportSubject.trim(),
        context_id: opinionContextId.trim(),
        view: opinionView,
        owner_presentation_grant_id: passportGrant.trim(),
        purpose: passportPurpose,
        recipient: passportRecipient.trim(),
        period: {
          starts_at_unix_seconds: wholeNumber(passportStart, "Period start"),
          ends_at_unix_seconds: wholeNumber(passportEnd, "Period end"),
        },
        explain: true,
      };
      if (opinionView === "personal" && opinionViewer.trim()) {
        request.viewer = opinionViewer.trim();
      }
      const data = await callConsumer<{ result?: TrustOpinionResult }>(
        "/consumer/passport/trust-opinion",
        { request },
      );
      if (data) {
        setTrustOpinionData(data);
        setPassportOutput(data);
      }
    } catch (err) {
      reportInput(err);
    }
  };

  const handleEnrolMember = async () => {
    const data = await writeConsumer("/consumer/memberships", {
      account_ref: accountRef.trim(),
    });
    if (data) setMemberOutput(data);
  };

  const handleInspectMember = async () => {
    const data = await callConsumer("/consumer/memberships/inspect", {
      membership_handle: inspectHandle.trim(),
    });
    if (data) setMemberOutput(data);
  };

  /** Loads the first page, or the page after `cursor` below the rows already shown. */
  const handleLoadHistory = async (cursor?: string) => {
    try {
      const data = await callConsumer<{
        events?: Array<Record<string, unknown>>;
        next_cursor?: string | null;
      }>("/consumer/history", {
        limit: wholeNumber(historyLimit, "Page size", 1),
        ...(cursor ? { cursor } : {}),
      });
      if (!data) return;
      const events = data.events ?? [];
      setHistoryRows((rows) => (cursor ? [...rows, ...events] : events));
      setHistoryCursor(data.next_cursor ?? null);
    } catch (err) {
      reportInput(err);
    }
  };

  const handleHistoryDetail = async (eventId: string) => {
    const data = await callConsumer("/consumer/history/detail", { event_id: eventId });
    if (data) setHistoryDetail(data);
  };

  return (
    <div className="app-shell">
      <SurfaceNav current="Console" rightSlot={<AgentStatusPill />} />
      <main className="main-container stack-lg">
        <div className="page-header">
          <p className="page-eyebrow">Platform Developer Console</p>
          <h1 className="page-title">RataHQ Consumer Console</h1>
          <p className="page-lead">
            Unlock your 0600 Ed25519 workload credential in browser memory to sign fresh single-use
            assertions for claims, canonical evidence, contextual trust opinions, memberships, and
            reconciliation.
          </p>
        </div>

        <section className="card stack-md" aria-label="Workload credential unlock">
          <div className="row-between">
            <h2 className="card-title">Workload Credential Bar</h2>
            <Badge tone={credential ? "ok" : "warn"}>
              {credential ? `Unlocked · ${credential.clientId}` : "Locked"}
            </Badge>
          </div>
          {unlockNotice ? <Notice tone={unlockNotice.tone}>{unlockNotice.text}</Notice> : null}
          {!credential ? (
            <div className="stack-sm">
              <div className="grid-2">
                <div data-agent-secret="" className="field">
                  <label className="field-label" htmlFor="consumer-cred-file">
                    Load 0600 credential JSON file
                  </label>
                  <input
                    id="consumer-cred-file"
                    type="file"
                    accept="application/json,.json"
                    className="input"
                    onChange={(e) => void handleLoadCredentialFile(e)}
                  />
                </div>
                <Field>
                  <FieldLabel>Or paste credential JSON</FieldLabel>
                  <Input
                    data-agent-secret=""
                    value={credentialJsonInput}
                    onValueChange={setCredentialJsonInput}
                    placeholder='{"client_id":"client-...","key_id":"...","seed":"..."}'
                  />
                </Field>
              </div>
              <div>
                <Button variant="primary" disabled={busy} onPress={() => void handleUnlock()}>
                  Unlock &amp; verify credential
                </Button>
              </div>
            </div>
          ) : (
            <div className="row-between">
              <span className="field-description">
                Key ID: <code>{credential.keyId}</code> · Audience:{" "}
                <code>{credential.audience}</code>
              </span>
              <Button size="sm" variant="danger" onPress={handleLock}>
                Lock &amp; wipe seed
              </Button>
            </div>
          )}
        </section>

        {lastError ? <Notice tone="danger">{lastError}</Notice> : null}

        <Tabs defaultValue="claims">
          <TabsList aria-label="Consumer console workspaces">
            <TabsTab value="claims">Claims &amp; Lifecycle</TabsTab>
            <TabsTab value="evidence">Evidence Intake</TabsTab>
            <TabsTab value="passport">Passport &amp; Trust Opinion</TabsTab>
            <TabsTab value="memberships">Memberships</TabsTab>
            <TabsTab value="history">History &amp; Reconcile</TabsTab>
          </TabsList>

          <TabsPanel value="claims" className="stack-md">
            <div className="grid-2">
              <section className="card stack-sm">
                <h2 className="card-title">Submit Typed Claim</h2>
                <div className="grid-2">
                  <Field>
                    <FieldLabel>Expected participation epoch</FieldLabel>
                    <Input value={claimEpoch} onValueChange={setClaimEpoch} />
                  </Field>
                  <Field>
                    <FieldLabel>Owner presentation grant ID</FieldLabel>
                    <Input value={claimGrant} onValueChange={setClaimGrant} />
                  </Field>
                </div>
                <Field>
                  <FieldLabel>Typed claim JSON</FieldLabel>
                  <Textarea value={claimJson} onValueChange={setClaimJson} rows={10} />
                </Field>
                <Button
                  variant="primary"
                  disabled={!credential || busy}
                  data-agent-confirm="Submits this typed contribution claim to the append-only ledger"
                  onPress={() => void handleSubmitClaim()}
                >
                  Submit typed claim
                </Button>
              </section>

              <section className="card stack-sm">
                <h2 className="card-title">Submit Lifecycle Event &amp; Dispute State</h2>
                <SimpleSelect
                  label="Lifecycle kind"
                  value={lifecycleKind}
                  options={LIFECYCLE_KINDS}
                  onValueChange={setLifecycleKind}
                />
                <Field>
                  <FieldLabel>Lifecycle event JSON</FieldLabel>
                  <Textarea value={lifecycleJson} onValueChange={setLifecycleJson} rows={8} />
                </Field>
                <Button
                  variant="primary"
                  disabled={!credential || busy}
                  data-agent-confirm={`Submits a ${lifecycleKind} lifecycle transition on the target claim`}
                  onPress={() => void handleSubmitLifecycle()}
                >
                  Submit lifecycle event
                </Button>

                <div className="card-subtle stack-xs">
                  <Field>
                    <FieldLabel>Inspect dispute state (claim ID)</FieldLabel>
                    <Input
                      value={disputeClaimId}
                      onValueChange={setDisputeClaimId}
                      placeholder="claim-..."
                    />
                  </Field>
                  <Button
                    size="sm"
                    disabled={!credential || busy}
                    onPress={() => void handleDisputeState()}
                  >
                    Read dispute state
                  </Button>
                </div>
              </section>
            </div>
            {claimOutput ? (
              <section className="card stack-xs">
                <span className="field-label">Claims &amp; Lifecycle Response</span>
                <pre>{JSON.stringify(claimOutput, null, 2)}</pre>
              </section>
            ) : null}
          </TabsPanel>

          <TabsPanel value="evidence" className="stack-md">
            <section className="card stack-sm">
              <div className="row-between">
                <h2 className="card-title">Platform Handle</h2>
                <Button
                  size="sm"
                  disabled={!credential || busy}
                  onPress={() => void handleFetchPlatformHandle()}
                >
                  Fetch platform handle
                </Button>
              </div>
              <p className="field-description">
                {platformHandle ? (
                  <>
                    Platform handle: <code>{platformHandle}</code>
                  </>
                ) : (
                  "Never compute a platform handle by hand — fetch it from /consumer/evidence/platform-handle."
                )}
              </p>
            </section>

            <div className="grid-2">
              <section className="card stack-sm">
                <h2 className="card-title">Sign &amp; Submit Evidence Record</h2>
                <SimpleSelect
                  label="Evidence record kind"
                  value={evidenceKind}
                  options={EVIDENCE_KINDS}
                  onValueChange={setEvidenceKind}
                />
                <Field>
                  <FieldLabel>Evidence record draft JSON</FieldLabel>
                  <Textarea
                    value={evidenceDraftJson}
                    onValueChange={setEvidenceDraftJson}
                    rows={10}
                  />
                  <FieldDescription>
                    Signed canonically in browser memory via Ed25519 before forwarding.
                  </FieldDescription>
                </Field>
                <Button
                  variant="primary"
                  disabled={!credential || busy}
                  data-agent-confirm="Signs canonical evidence bytes and submits this evidence record"
                  onPress={() => void handleSubmitEvidenceRecord()}
                >
                  Sign &amp; submit evidence record
                </Button>
              </section>

              <section className="card stack-sm">
                <h2 className="card-title">Sign &amp; Submit Evidence Transition</h2>
                <Field>
                  <FieldLabel>Evidence transition draft JSON</FieldLabel>
                  <Textarea
                    value={transitionDraftJson}
                    onValueChange={setTransitionDraftJson}
                    rows={10}
                  />
                </Field>
                <Button
                  variant="primary"
                  disabled={!credential || busy}
                  data-agent-confirm="Signs canonical transition bytes and submits this evidence lifecycle transition"
                  onPress={() => void handleSubmitEvidenceTransition()}
                >
                  Sign &amp; submit evidence transition
                </Button>
              </section>
            </div>

            {evidenceOutput ? (
              <section className="card stack-xs">
                <span className="field-label">Evidence Intake Response</span>
                <pre>{JSON.stringify(evidenceOutput, null, 2)}</pre>
              </section>
            ) : null}
          </TabsPanel>

          <TabsPanel value="passport" className="stack-md">
            <section className="card stack-md">
              <h2 className="card-title">Contextual Passport &amp; Trust Opinion</h2>
              <div className="grid-3">
                <Field>
                  <FieldLabel>Subject membership handle</FieldLabel>
                  <Input value={passportSubject} onValueChange={setPassportSubject} />
                </Field>
                <Field>
                  <FieldLabel>Grant ID</FieldLabel>
                  <Input value={passportGrant} onValueChange={setPassportGrant} />
                </Field>
                <SimpleSelect
                  label="Grant purpose"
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
                  <FieldLabel>Trust opinion context_id</FieldLabel>
                  <Input
                    value={opinionContextId}
                    onValueChange={setOpinionContextId}
                    placeholder="area/context identifier"
                  />
                </Field>
                <SimpleSelect
                  label="Trust opinion view"
                  value={opinionView}
                  options={VIEW_OPTIONS}
                  onValueChange={setOpinionView}
                />
                {opinionView === "personal" ? (
                  <Field>
                    <FieldLabel>Viewer handle (personal view)</FieldLabel>
                    <Input value={opinionViewer} onValueChange={setOpinionViewer} />
                  </Field>
                ) : null}
              </div>

              <div className="row">
                <Button
                  variant="primary"
                  disabled={!credential || busy}
                  onPress={() => void handleQueryProjection()}
                >
                  Query Passport projection
                </Button>
                <Button
                  variant="primary"
                  disabled={!credential || busy}
                  onPress={() => void handleQueryTrustOpinion()}
                >
                  Read trust opinion
                </Button>
              </div>

              {trustOpinionData ? <TrustOpinionView data={trustOpinionData} /> : null}

              <div className="card-subtle stack-sm">
                <h3 className="card-title">Register Owner Presentation Grant</h3>
                <Field>
                  <FieldLabel>Grant registration body JSON</FieldLabel>
                  <Textarea value={grantBodyJson} onValueChange={setGrantBodyJson} rows={5} />
                </Field>
                <div>
                  <Button
                    size="sm"
                    disabled={!credential || busy}
                    data-agent-confirm="Registers an owner presentation grant for this workload"
                    onPress={() => void handleRegisterGrant()}
                  >
                    Register grant
                  </Button>
                </div>
              </div>

              {passportOutput ? <pre>{JSON.stringify(passportOutput, null, 2)}</pre> : null}
            </section>
          </TabsPanel>

          <TabsPanel value="memberships" className="stack-md">
            <div className="grid-2">
              <section className="card stack-sm">
                <h2 className="card-title">Enrol Local Account</h2>
                <Field>
                  <FieldLabel>Account reference (account_ref)</FieldLabel>
                  <Input
                    value={accountRef}
                    onValueChange={setAccountRef}
                    placeholder="your-local-user-id"
                  />
                  <FieldDescription>
                    Issues an unclaimed membership handle scoped to this application.
                  </FieldDescription>
                </Field>
                <Button
                  variant="primary"
                  disabled={!credential || busy}
                  data-agent-confirm="Enrols a new unclaimed membership for this local account reference"
                  onPress={() => void handleEnrolMember()}
                >
                  Enrol membership
                </Button>
              </section>

              <section className="card stack-sm">
                <h2 className="card-title">Inspect Membership State</h2>
                <Field>
                  <FieldLabel>Membership handle</FieldLabel>
                  <Input
                    value={inspectHandle}
                    onValueChange={setInspectHandle}
                    placeholder="32-hex membership handle"
                  />
                </Field>
                <Button
                  disabled={!credential || busy}
                  onPress={() => void handleInspectMember()}
                >
                  Inspect membership
                </Button>
              </section>
            </div>
            {memberOutput ? (
              <section className="card stack-xs">
                <span className="field-label">Membership Response</span>
                <pre>{JSON.stringify(memberOutput, null, 2)}</pre>
              </section>
            ) : null}
          </TabsPanel>

          <TabsPanel value="history" className="stack-md">
            <section className="card stack-md">
              <div className="row-between">
                <h2 className="card-title">Business History &amp; Reconciliation</h2>
                <div className="row">
                  <Field>
                    <FieldLabel>Page size</FieldLabel>
                    <Input value={historyLimit} onValueChange={setHistoryLimit} />
                  </Field>
                  <Button
                    variant="primary"
                    disabled={!credential || busy}
                    onPress={() => void handleLoadHistory()}
                  >
                    Load business history
                  </Button>
                </div>
              </div>
              <p className="field-description">
                Note: A <code>claim-submitted</code> row reflects the <strong>State at commit</strong>;
                subsequent lifecycle events may have changed current state.
              </p>

              {historyRows.length > 0 ? (
                <div className="table-wrap">
                  <table className="data-table">
                    <thead>
                      <tr>
                        <th>Event ID</th>
                        <th>Kind</th>
                        <th>State at commit</th>
                        <th>Action</th>
                      </tr>
                    </thead>
                    <tbody>
                      {historyRows.map((row, idx) => {
                        const eid = String(row.event_id ?? `row-${idx}`);
                        return (
                          <tr key={eid}>
                            <td>
                              <code>{eid}</code>
                            </td>
                            <td>{String(row.event_kind ?? row.kind ?? "event")}</td>
                            <td>
                              <Badge tone="neutral">
                                {String(row.state ?? row.outcome ?? "recorded")} at commit
                              </Badge>
                            </td>
                            <td>
                              <Button
                                size="sm"
                                onPress={() => {
                                  setHistoryEventId(eid);
                                  void handleHistoryDetail(eid);
                                }}
                              >
                                Inspect {eid.slice(0, 8)}
                              </Button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              ) : null}
              {historyCursor ? (
                <div>
                  <Button
                    size="sm"
                    disabled={!credential || busy}
                    onPress={() => void handleLoadHistory(historyCursor)}
                  >
                    Load more history
                  </Button>
                </div>
              ) : null}

              <div className="row">
                <Field>
                  <FieldLabel>Inspect history event ID</FieldLabel>
                  <Input
                    value={historyEventId}
                    onValueChange={setHistoryEventId}
                    placeholder="event-..."
                  />
                </Field>
                <Button
                  size="sm"
                  disabled={!credential || busy || !historyEventId.trim()}
                  onPress={() => void handleHistoryDetail(historyEventId.trim())}
                >
                  Load event detail
                </Button>
              </div>
              {historyDetail ? <pre>{JSON.stringify(historyDetail, null, 2)}</pre> : null}
            </section>
          </TabsPanel>
        </Tabs>
      </main>
    </div>
  );
}
