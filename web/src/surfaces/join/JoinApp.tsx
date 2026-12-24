import React, { useRef, useState } from "react";
import { SurfaceNav } from "../../components/SurfaceNav";
import { useWorkbenchServed } from "../../lib/workbench";
import { AgentStatusPill } from "../../lib/agent-bridge";
import { apiFetch, formatProblemSummary } from "../../lib/api";
import { named, type PrepareRequest } from "../../lib/confirmed-request";
import {
  base64urlDecode,
  base64urlEncode,
  generateApplicantCredential,
  newIdempotencyKey,
  signStatusProof,
  STATUS_PROOF_TYPE,
  type GeneratedApplicantCredential,
} from "../../crypto/signing";
import {
  Badge,
  Button,
  Field,
  FieldDescription,
  FieldError,
  FieldLabel,
  Input,
  Notice,
  Tabs,
  TabsList,
  TabsPanel,
  TabsTab,
} from "../../lib/ui";

const IDENTIFIER_RE = /^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$/;
const CLIENT_ID_RE = /^client-[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$/;

function validIdentifier(value: string, maxLen: number): boolean {
  return value.length >= 1 && value.length <= maxLen && IDENTIFIER_RE.test(value);
}

function parseSubjects(raw: string): string[] | null {
  const parts = raw
    .split(/[\s,]+/)
    .map((p) => p.trim())
    .filter(Boolean);
  const seen = new Set<string>();
  for (const part of parts) {
    if (!validIdentifier(part, 128) || seen.has(part)) return null;
    seen.add(part);
  }
  return parts.length >= 1 && parts.length <= 8 ? parts : null;
}

interface FilingSnapshot {
  idempotency_key: string;
  application_id: string;
  key_id: string;
  verifying_key: string;
  contact: string;
  subjects: string[];
}

interface LoadedStatusCredential {
  clientId: string;
  keyId: string;
  verifyingKeyB64u: string;
  seed: Uint8Array;
}

interface StatusView {
  status: string;
  requestId?: string | null;
  applicationId?: string | null;
  reason?: string | null;
  expiresAt?: number | null;
  decidedAt?: number | null;
}

function unwrapObj(value: unknown): Record<string, unknown> | null {
  if (!value || typeof value !== "object") return null;
  const rec = value as Record<string, unknown>;
  if (rec.result && typeof rec.result === "object") {
    return rec.result as Record<string, unknown>;
  }
  return rec;
}

export function JoinApp() {
  const workbench = useWorkbenchServed();
  // Tab 1: Registration request state
  const [applicationId, setApplicationId] = useState("");
  const [keyId, setKeyId] = useState("key-v1");
  const [contact, setContact] = useState("");
  const [subjectsInput, setSubjectsInput] = useState("");
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});

  const [generated, setGenerated] = useState<GeneratedApplicantCredential | null>(null);
  const [downloaded, setDownloaded] = useState(false);
  const [filingKey, setFilingKey] = useState<string | null>(null);
  const [snapshot, setSnapshot] = useState<FilingSnapshot | null>(null);
  const [phase, setPhase] = useState<
    "draft" | "generated" | "downloaded" | "submitting" | "uncertain" | "filed" | "refused"
  >("draft");
  const [filingNotice, setFilingNotice] = useState<{
    tone: "info" | "ok" | "warn" | "danger";
    text: string;
  } | null>(null);
  const [filingReceipt, setFilingReceipt] = useState<Record<string, unknown> | null>(null);

  // Tab 2: Status check state
  const [statusCred, setStatusCred] = useState<LoadedStatusCredential | null>(null);
  const [statusFileError, setStatusFileError] = useState("");
  const [statusBusy, setStatusBusy] = useState(false);
  const [statusResult, setStatusResult] = useState<StatusView | null>(null);
  const [statusError, setStatusError] = useState("");
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const frozen =
    snapshot !== null || phase === "submitting" || phase === "uncertain" || phase === "filed";

  const checkDraft = () => {
    const app = applicationId.trim();
    const kid = keyId.trim();
    const ct = contact.trim();
    const subs = parseSubjects(subjectsInput);
    const errs: Record<string, string> = {};
    if (!validIdentifier(app, 64)) {
      errs.applicationId =
        "Use 1–64 letters, digits, dot, underscore, or hyphen; start and end with a letter or digit.";
    }
    if (!validIdentifier(kid, 128)) {
      errs.keyId =
        "Use 1–128 letters, digits, dot, underscore, or hyphen; start and end with a letter or digit.";
    }
    if (ct.length < 1 || ct.length > 256 || /[\0-\x1f\x7f]/.test(ct)) {
      errs.contact = "Use 1–256 printable characters without control characters.";
    }
    if (!subs) {
      errs.subjects = "Enter 1–8 unique canonical subject identifiers (comma or space separated).";
    }
    const valid = Object.keys(errs).length > 0 || !subs ? null : { app, kid, ct, subs };
    return { errs, valid };
  };

  const validateDraft = () => {
    const { errs, valid } = checkDraft();
    setFieldErrors(errs);
    return valid;
  };

  // The credential file names both identifiers, so a changed one needs a new key.
  const renameCredential = (set: (value: string) => void) => (value: string) => {
    set(value);
    if (!generated) return;
    setGenerated(null);
    setDownloaded(false);
    setPhase("draft");
    setFilingNotice({
      tone: "warn",
      text: `The key generated for ${generated.clientId} (${generated.keyId}) was dropped. Generate a new one and discard its file.`,
    });
  };

  const handleGenerateKey = async () => {
    if (frozen) return;
    const valid = validateDraft();
    if (!valid) return;
    try {
      const cred = await generateApplicantCredential({
        applicationId: valid.app,
        keyId: valid.kid,
      });
      setGenerated(cred);
      setDownloaded(false);
      setFilingKey(newIdempotencyKey());
      setSnapshot(null);
      setPhase("generated");
      setFilingNotice({
        tone: "info",
        text: `Ed25519 keypair generated locally for ${cred.clientId}. Download the 0600 credential file before filing.`,
      });
    } catch (err) {
      setFilingNotice({
        tone: "danger",
        text: err instanceof Error ? err.message : "Ed25519 key generation failed.",
      });
    }
  };

  const handleDownloadCredential = () => {
    if (!generated) return;
    const blob = new Blob([generated.credentialJson], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `credential-${generated.applicationId}.json`;
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 5000);
    setDownloaded(true);
    if (phase === "generated" || phase === "draft") {
      setPhase("downloaded");
      setFilingNotice({
        tone: "ok",
        text: "Credential file downloaded. Remember to set chmod 0600 on disk. You can now file the registration request.",
      });
    }
  };

  const filingRequest: PrepareRequest = () => {
    let payload = snapshot;
    if (!payload) {
      const { valid } = checkDraft();
      if (!generated || !valid) {
        return { problem: "Correct the marked fields first.", show: () => void validateDraft() };
      }
      payload = Object.freeze({
        idempotency_key: filingKey || newIdempotencyKey(),
        application_id: generated.applicationId,
        key_id: generated.keyId,
        verifying_key: generated.verifyingKeyB64u,
        contact: valid.ct,
        subjects: [...valid.subs],
      });
    }
    const filing = payload;
    return {
      summary: `Files the registration request of application ${named(filing.application_id)} for operator review`,
      path: "/join/requests",
      body: filing,
      send: () => submitRegistration(filing),
    };
  };

  const submitRegistration = async (payload: FilingSnapshot) => {
    setFieldErrors({});
    setFilingKey(payload.idempotency_key);
    setSnapshot(payload);
    setPhase("submitting");
    setFilingNotice({ tone: "info", text: "Submitting immutable registration request…" });

    const res = await apiFetch<Record<string, unknown>>("/join/requests", {
      method: "POST",
      body: payload,
    });

    if (res.networkError || res.status >= 500) {
      setPhase("uncertain");
      setFilingNotice({
        tone: "warn",
        text: "Filing outcome unknown. Retry safely with the same request identity — do not generate a second key.",
      });
      return;
    }

    if (res.status === 429) {
      setPhase("uncertain");
      setFilingNotice({
        tone: "warn",
        text: `Filing temporarily rate limited. Retry in ~${res.retryAfterSeconds ?? 60}s with the same request.`,
      });
      return;
    }

    const inner = unwrapObj(res.data);
    if (res.ok && inner && typeof inner.status === "string") {
      setFilingReceipt(inner);
      setPhase("filed");
      setFilingNotice({
        tone: inner.status === "refused" ? "danger" : "ok",
        text:
          inner.status === "pending"
            ? "Request filed — pending operator review. Use your downloaded credential file in the Check Status tab."
            : `Request filed — status: ${inner.status}.`,
      });
      return;
    }

    setSnapshot(null);
    setPhase("refused");
    setFilingNotice({
      tone: "danger",
      text: `Filing refused: ${formatProblemSummary(res)}`,
    });
  };

  const handleLoadStatusFile = async (event: React.ChangeEvent<HTMLInputElement>) => {
    setStatusFileError("");
    setStatusError("");
    setStatusResult(null);
    if (statusCred) {
      statusCred.seed.fill(0);
      setStatusCred(null);
    }
    const file = event.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const parsed = JSON.parse(text) as Record<string, unknown>;
      if (
        typeof parsed.client_id !== "string" ||
        !CLIENT_ID_RE.test(parsed.client_id) ||
        typeof parsed.key_id !== "string" ||
        !validIdentifier(parsed.key_id, 128) ||
        typeof parsed.seed !== "string"
      ) {
        throw new Error("Credential JSON must contain valid client_id, key_id, and seed.");
      }
      const seed = base64urlDecode(parsed.seed);
      if (seed.length !== 32) {
        seed.fill(0);
        throw new Error("Credential seed must be exactly 32 bytes.");
      }
      const ed = globalThis.nobleEd25519;
      if (!ed || typeof ed.getPublicKey !== "function") {
        seed.fill(0);
        throw new Error("Ed25519 library is not loaded.");
      }
      const pub = new Uint8Array(await ed.getPublicKey(seed));
      setStatusCred({
        clientId: parsed.client_id,
        keyId: parsed.key_id,
        verifyingKeyB64u: base64urlEncode(pub),
        seed,
      });
    } catch (err) {
      setStatusFileError(
        err instanceof Error ? err.message : "Could not parse credential JSON file.",
      );
    }
  };

  const handleCheckStatus = async () => {
    if (!statusCred || statusBusy) return;
    setStatusBusy(true);
    setStatusError("");
    try {
      const challengeRes = await apiFetch<Record<string, unknown>>("/join/status/challenge", {
        method: "POST",
        body: {
          application_id: statusCred.clientId.slice("client-".length),
          key_id: statusCred.keyId,
          verifying_key: statusCred.verifyingKeyB64u,
        },
      });
      if (!challengeRes.ok || !challengeRes.data) {
        setStatusError(formatProblemSummary(challengeRes));
        return;
      }
      const ch = unwrapObj(challengeRes.data);
      const challengeId = String(ch?.challenge_id ?? ch?.challengeId ?? ch?.id ?? "");
      const nonce = String(ch?.nonce ?? ch?.challenge_nonce ?? "");
      const audience = String(ch?.proof_audience ?? ch?.audience ?? ch?.status_audience ?? "");
      const proofType = String(ch?.proof_type ?? ch?.type ?? "");
      const expiresAt = Number(ch?.expires_at_unix_seconds ?? ch?.expires_at ?? ch?.exp ?? 0);
      if (!challengeId || !nonce || !audience || proofType !== STATUS_PROOF_TYPE || !expiresAt) {
        setStatusError("Status challenge response was incomplete.");
        return;
      }

      const proof = await signStatusProof({
        challengeId,
        nonce,
        audience,
        proofType,
        expiresAtUnixSeconds: expiresAt,
        clientId: statusCred.clientId,
        keyId: statusCred.keyId,
        verifyingKeyB64u: statusCred.verifyingKeyB64u,
        seed: statusCred.seed,
      });

      const statusRes = await apiFetch<Record<string, unknown>>("/join/status", {
        method: "POST",
        body: {
          challenge_id: challengeId,
          proof,
        },
      });
      if (!statusRes.ok || !statusRes.data) {
        setStatusError(formatProblemSummary(statusRes));
        return;
      }
      const st = unwrapObj(statusRes.data);
      const status = String(st?.status ?? st?.decision ?? st?.state ?? "");
      if (!status) {
        setStatusError("Status response was incomplete.");
        return;
      }
      setStatusResult({
        status,
        requestId: typeof st?.request_id === "string" ? st.request_id : null,
        applicationId: typeof st?.application_id === "string" ? st.application_id : null,
        reason:
          typeof st?.reason === "string"
            ? st.reason
            : typeof st?.decision_reason === "string"
              ? st.decision_reason
              : null,
        expiresAt:
          typeof st?.expires_at_unix_seconds === "number" ? st.expires_at_unix_seconds : null,
        decidedAt:
          typeof st?.decided_at_unix_seconds === "number" ? st.decided_at_unix_seconds : null,
      });
    } catch (err) {
      setStatusError(err instanceof Error ? err.message : "Status verification failed.");
    } finally {
      setStatusBusy(false);
    }
  };

  return (
    <div className="app-shell">
      <SurfaceNav current="Join" workbench={workbench} rightSlot={<AgentStatusPill />} />
      <main className="main-container is-narrow stack-lg">
        <div className="page-header">
          <p className="page-eyebrow">Workload Registration</p>
          <h1 className="page-title">Request a Workload Credential</h1>
          <p className="page-lead">
            Generate an Ed25519 keypair locally in your browser, download the private seed once,
            and file only your public verifying key for operator approval.
          </p>
        </div>

        <Tabs defaultValue="request">
          <TabsList aria-label="Registration workflows">
            <TabsTab value="request">Request Workload Credential</TabsTab>
            <TabsTab value="status">Check Application Status</TabsTab>
          </TabsList>

          <TabsPanel value="request" className="stack-md">
            {filingNotice ? <Notice tone={filingNotice.tone}>{filingNotice.text}</Notice> : null}

            <section className="card stack-md">
              <div className="row-between">
                <h2 className="card-title">1. Describe Your Workload</h2>
                <Badge tone={phase === "filed" ? "ok" : "neutral"}>Phase: {phase}</Badge>
              </div>
              <div className="grid-2">
                <Field invalid={Boolean(fieldErrors.applicationId)}>
                  <FieldLabel>Application ID</FieldLabel>
                  <Input
                    disabled={frozen}
                    value={applicationId}
                    onValueChange={renameCredential(setApplicationId)}
                    placeholder="e.g. acme-community"
                  />
                  <FieldDescription>
                    Approved client ID will be <code>client-{applicationId.trim() || "<app>"}</code>
                  </FieldDescription>
                  {fieldErrors.applicationId ? (
                    <FieldError>{fieldErrors.applicationId}</FieldError>
                  ) : null}
                </Field>

                <Field invalid={Boolean(fieldErrors.keyId)}>
                  <FieldLabel>Key ID</FieldLabel>
                  <Input
                    disabled={frozen}
                    value={keyId}
                    onValueChange={renameCredential(setKeyId)}
                    placeholder="key-v1"
                  />
                  {fieldErrors.keyId ? <FieldError>{fieldErrors.keyId}</FieldError> : null}
                </Field>

                <Field invalid={Boolean(fieldErrors.contact)}>
                  <FieldLabel>Operator contact</FieldLabel>
                  <Input
                    disabled={frozen}
                    value={contact}
                    onValueChange={setContact}
                    placeholder="ops@example.org"
                  />
                  {fieldErrors.contact ? <FieldError>{fieldErrors.contact}</FieldError> : null}
                </Field>

                <Field invalid={Boolean(fieldErrors.subjects)}>
                  <FieldLabel>Initial subject aliases (1–8)</FieldLabel>
                  <Input
                    disabled={frozen}
                    value={subjectsInput}
                    onValueChange={setSubjectsInput}
                    placeholder="subject-demo-1, subject-demo-2"
                  />
                  {fieldErrors.subjects ? <FieldError>{fieldErrors.subjects}</FieldError> : null}
                </Field>
              </div>

              <div>
                <Button
                  variant="primary"
                  disabled={frozen}
                  onPress={() => void handleGenerateKey()}
                >
                  Generate Ed25519 keypair locally
                </Button>
              </div>
            </section>

            {generated ? (
              <section className="card stack-md">
                <div className="row-between">
                  <h2 className="card-title">2. Download 0600 Credential File</h2>
                  <Badge tone={downloaded ? "ok" : "warn"}>
                    {downloaded ? "Downloaded" : "Download required"}
                  </Badge>
                </div>
                <dl className="kv-list">
                  <dt>Client ID on approval</dt>
                  <dd>
                    <code>{generated.clientId}</code>
                  </dd>
                  <dt>Public verifying key</dt>
                  <dd>
                    <code>{generated.verifyingKeyB64u}</code>
                  </dd>
                </dl>
                <div data-agent-hidden="" className="card-subtle stack-xs">
                  <span className="field-label">
                    Private seed custody (hidden from browser agents)
                  </span>
                  <p className="field-description">
                    The 32-byte Ed25519 seed stays in browser memory only until you download it and
                    is never transmitted to RataHQ.
                  </p>
                  <div>
                    <Button variant="primary" onPress={handleDownloadCredential}>
                      {downloaded ? "Download credential file again" : "Download credential file"}
                    </Button>
                  </div>
                </div>
              </section>
            ) : null}

            {generated && downloaded ? (
              <section className="card stack-md">
                <h2 className="card-title">3. Review &amp; File Public Request</h2>
                <p className="card-subtitle">
                  Only the public verifying key and metadata below are sent to{" "}
                  <code>POST /join/requests</code>.
                </p>
                <pre>
                  {JSON.stringify(
                    snapshot ?? {
                      idempotency_key: filingKey,
                      application_id: generated.applicationId,
                      key_id: generated.keyId,
                      verifying_key: generated.verifyingKeyB64u,
                      contact: contact.trim(),
                      subjects: parseSubjects(subjectsInput) ?? [],
                    },
                    null,
                    2,
                  )}
                </pre>
                <div className="row">
                  <Button
                    variant="primary"
                    disabled={phase === "submitting" || phase === "filed"}
                    request={filingRequest}
                  >
                    {phase === "uncertain"
                      ? "Retry filing with same request"
                      : phase === "filed"
                        ? "Request filed"
                        : "File registration request"}
                  </Button>
                </div>
                {filingReceipt ? (
                  <div className="card-subtle stack-xs">
                    <span className="field-label">Filing Receipt</span>
                    <pre>{JSON.stringify(filingReceipt, null, 2)}</pre>
                  </div>
                ) : null}
              </section>
            ) : null}
          </TabsPanel>

          <TabsPanel value="status" className="stack-md">
            <section className="card stack-md">
              <h2 className="card-title">Zero-Seed Challenge-Response Status Check</h2>
              <p className="card-subtitle">
                Load your downloaded credential JSON locally. The browser signs a short-lived
                challenge proof without ever sending your seed.
              </p>

              <div data-agent-secret="" className="field">
                <label className="field-label" htmlFor="join-status-credential-file">
                  Credential JSON file
                </label>
                <input
                  ref={fileInputRef}
                  id="join-status-credential-file"
                  type="file"
                  accept="application/json,.json"
                  className="input"
                  onChange={(e) => void handleLoadStatusFile(e)}
                />
                {statusFileError ? <span className="field-error">{statusFileError}</span> : null}
              </div>

              {statusCred ? (
                <Notice tone="ok">
                  Loaded <code>{statusCred.clientId}</code> · key <code>{statusCred.keyId}</code>.
                </Notice>
              ) : null}

              <div>
                <Button
                  variant="primary"
                  disabled={!statusCred || statusBusy}
                  onPress={() => void handleCheckStatus()}
                >
                  {statusBusy ? "Checking status…" : "Check application status"}
                </Button>
              </div>

              {statusError ? <Notice tone="danger">{statusError}</Notice> : null}

              {statusResult ? (
                <div className="card-subtle stack-sm">
                  <div className="row-between">
                    <strong>Registration Decision</strong>
                    <Badge
                      tone={
                        statusResult.status === "approved"
                          ? "ok"
                          : statusResult.status === "refused"
                            ? "danger"
                            : "warn"
                      }
                    >
                      {statusResult.status}
                    </Badge>
                  </div>
                  <dl className="kv-list">
                    {statusResult.requestId ? (
                      <>
                        <dt>Request ID</dt>
                        <dd>
                          <code>{statusResult.requestId}</code>
                        </dd>
                      </>
                    ) : null}
                    {statusResult.applicationId ? (
                      <>
                        <dt>Application</dt>
                        <dd>{statusResult.applicationId}</dd>
                      </>
                    ) : null}
                    {statusResult.reason ? (
                      <>
                        <dt>Reason</dt>
                        <dd>{statusResult.reason}</dd>
                      </>
                    ) : null}
                  </dl>
                  {statusResult.status === "approved" ? (
                    <div>
                      <a className="btn btn-primary btn-sm" href="/consumer">
                        Open Developer Console →
                      </a>
                    </div>
                  ) : null}
                </div>
              ) : null}
            </section>
          </TabsPanel>
        </Tabs>
      </main>
    </div>
  );
}
