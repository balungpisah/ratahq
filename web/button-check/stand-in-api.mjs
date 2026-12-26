// The API behind the pages, for this check only. It refuses exactly what the published contract
// refuses, keeps the little state a second click depends on (key epochs, grants, sessions), and
// refuses to run with a reply the contract would not allow.

import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { resolve } from "node:path";

const hex = (digit, length) => digit.repeat(length);
export const HANDLE = "00112233445566778899aabbccddeeff";
export const GRANT = "owner-grant-example-0001";
export const PROPOSAL = hex("b", 64);
export const EVENT = "event-0001-claim";
export const CLIENT = "client-one";

export function createStandInApi(contract, meStatic) {
  const violations = [];
  const calls = [];
  const state = {
    client: { client_epoch: 4, key_epoch: 7, grant_epoch: 5, enabled: true },
    renewed: false,
    application: "active",
    applicationVersion: 0,
    session: null,
    passkeys: [],
    accounts: [],
    replacementAfterRecovery: false,
    confirming: null,
    grants: [],
    revision: 2,
    accountReturn: "notice-due",
    lastReturn: "stopped",
    openLeaves: [],
  };

  const problem = (status, code, detail) => ({ status, body: { code, detail } });
  // Every write gets its own operation id, readable only on the route that belongs to it.
  const operations = new Map();
  const newOperation = (kind) => {
    const id = (operations.size + 1).toString(16).padStart(8, "0") + hex("a", 56);
    operations.set(id, kind);
    return id;
  };
  const readOperation = (kind, reply) => ({ params }) =>
    operations.get(params.operation_id) === kind
      ? reply(params.operation_id)
      : problem(404, "operation-not-found", `no ${kind} operation has this id`);
  const now = () => Math.floor(Date.now() / 1000);

  const event = (workload) => ({
    event_id: EVENT,
    schema_version: 1,
    scope: workload
      ? {
          kind: "workload",
          client_id: CLIENT,
          application_id: "app-alpha",
          tenant_id: "tenant-one",
        }
      : { kind: "tenant", tenant_id: "tenant-one" },
    actor_client_id: CLIENT,
    kind: "claim-submitted",
    target: { resource_type: "claim", resource_id: "claim-1" },
    recorded_at_unix_seconds: 1793000000,
    result_state: "active",
    summary: { label: "claim-1" },
    provenance: "atomic-operation",
    coverage_revision: 1,
    service_revision: 1,
    event_position: 1,
  });
  // A page may be empty; the one after the first is, so every control keeps its own name.
  const history = (workload, cursor) => ({
    events: cursor ? [] : [event(workload)],
    next_cursor: cursor ? null : "cursor-1",
    upper_revision: 1,
    has_more: !cursor,
  });
  const registration = {
    request_id: hex("1", 64),
    application_id: "app-applicant",
    key_id: "key-v1",
    verifying_key: hex("A", 43),
    contact: "ops@example.org",
    subjects: ["subject-one"],
    status: "pending",
    filed_by_client_id: "client-shell",
    filed_at_unix_seconds: 1793000000,
    decided_by_client_id: null,
    decided_at_unix_seconds: null,
    decision_operation_id: null,
    approved_client_id: null,
    approved_workload_id: null,
    tenant_id: null,
    reason: null,
  };
  const dispute = (claim) => ({
    claim_id: claim,
    participation_epoch: 1,
    state: "active",
    disputed: true,
    lifecycle_event_ids: [],
  });
  const lifecycle = (id) => ({
    result: {
      operation_id: id,
      client_id: CLIENT,
      tenant_id: "tenant-one",
      ...state.client,
    },
  });
  const onboarding = (id) => {
    const reply = contract.fixture("onboarding-operation-response");
    reply.result.operation_id = id;
    return reply;
  };
  const decision = (decided) => ({
    result: {
      ...contract.fixture("registration-decision-operation-response").result,
      operation_id: newOperation("registration"),
      decision: decided,
    },
  });
  // How a return is after a step; the person's notice and each stop change it.
  const returnStep = (next) => ({ params }) => {
    state.accountReturn = next;
    const reply = contract.fixture("identity-return-operation-response");
    Object.assign(reply.result, { return_id: params.return_id, state: next });
    return reply;
  };
  const proposalDecision = ({ body, params }) => {
    const proposal = contract.fixture("identity-proposal-response");
    if (body.expected_payload_digest && body.expected_payload_digest !== proposal.payload_digest) {
      return problem(409, "identity-proposal-digest-mismatch", "digest differs");
    }
    const reply = contract.fixture("identity-proposal-operation-response");
    reply.result.proposal.proposal_id = params.proposal_id;
    return reply;
  };
  const grantReply = (id, grant) => {
    state.revision += 1;
    return {
      result: {
        operation_id: newOperation("workload"),
        owner_presentation_grant_id: id,
        subject: HANDLE,
        consent_revision: state.revision,
        ...grant,
      },
    };
  };

  // One reply per operation a page can reach. A page that reaches another one fails the check.
  const replies = {
    exchangeWorkloadToken: () => ({
      access_token: `rt1_${hex("a", 64)}`,
      token_type: "Bearer",
      expires_at: now() + 600,
      scope: ["contribution-read"],
    }),
    // Operator console
    getManagementBusinessHistory: ({ query }) => history(false, query.get("cursor")),
    getManagementBusinessHistoryDetail: () => ({ event: event(false), detail: { label: "claim" } }),
    getManagementClientInventory: () => ({
      observed_at_unix_seconds: now(),
      clients: [
        {
          client_id: CLIENT,
          application_id: "app-alpha",
          tenant_id: "tenant-one",
          workload_id: "workload-one",
          key_id: "key-one",
          registration_status: "approved",
          application_state: state.application,
          application_lifecycle_version: String(state.applicationVersion),
          access_ends_at_unix_seconds: now() + (state.renewed ? 365 : 30) * 24 * 60 * 60,
          renewal_due:
            !state.renewed && state.client.enabled && state.application === "active",
          ...state.client,
        },
      ],
    }),
    onboardApplicationWorkload: () => onboarding(newOperation("onboarding")),
    getManagementOperation: readOperation("onboarding", onboarding),
    getManagementContributionDisputeState: ({ params }) => dispute(params.claim_id),
    manageClientLifecycle: ({ body }) => {
      for (const epoch of ["client_epoch", "key_epoch", "grant_epoch"]) {
        if (body[`expected_${epoch}`] !== state.client[epoch]) {
          return problem(409, "client-lifecycle-stale", `${epoch} is ${state.client[epoch]}`);
        }
      }
      if (body.action.action === "renew-access") {
        if (state.renewed) return problem(422, "access-renewal-refused", "renewal is not due");
        state.renewed = true;
      } else if (body.action.action === "rotate-key") state.client.key_epoch += 1;
      else state.client = { ...state.client, client_epoch: 5, grant_epoch: 6, enabled: false };
      return lifecycle(newOperation("client-lifecycle"));
    },
    manageApplicationLifecycle: ({ params, body }) => {
      const next = body.action === "suspend" ? "suspended" : "active";
      if (state.application === next) {
        return problem(409, "application-lifecycle-conflict", `the application is ${next}`);
      }
      state.application = next;
      state.applicationVersion += 1;
      const reply = contract.fixture("application-lifecycle-operation-response");
      Object.assign(reply.result, { application_id: params.application_id, state: next });
      return reply;
    },
    getClientLifecycleOperation: readOperation("client-lifecycle", lifecycle),
    listRegistrationRequests: () => ({ requests: [registration] }),
    getRegistrationRequest: () => registration,
    approveRegistrationRequest: () => decision("approved"),
    refuseRegistrationRequest: () => {
      const reply = decision("refused");
      reply.result = { ...reply.result, client_id: null, workload_id: null, tenant_id: null };
      return reply;
    },
    getIdentityPersonState: () => contract.fixture("identity-person-state-response"),
    completeIdentityRecovery: () => contract.fixture("identity-adjudication-operation-response"),
    getMergeProposal: () => contract.fixture("identity-proposal-response"),
    getSplitProposal: () => contract.fixture("identity-proposal-response-split"),
    approveMergeProposal: proposalDecision,
    refuseMergeProposal: proposalDecision,
    approveSplitProposal: proposalDecision,
    refuseSplitProposal: proposalDecision,
    getReturnProposal: () => contract.fixture("identity-proposal-response-return"),
    approveReturnProposal: proposalDecision,
    refuseReturnProposal: proposalDecision,
    getIdentityReturnCandidate: () => {
      const reply = contract.fixture("identity-return-candidate-response-stopped");
      if (state.lastReturn === "none") reply.last_stopped = null;
      return reply;
    },
    proposeReturn: () => contract.fixture("identity-proposal-operation-response"),
    getIdentityReturn: ({ params }) => {
      const over = state.accountReturn === "stopped";
      const reply = contract.fixture(
        over ? "identity-return-response-stopped" : "identity-return-response",
      );
      Object.assign(reply, { return_id: params.return_id, state: state.accountReturn });
      return reply;
    },
    makeIdentityReturnNotice: ({ params }) => {
      const reply = contract.fixture("identity-return-notice-response");
      reply.result.return_id = params.return_id;
      return reply;
    },
    recordIdentityReturnNotice: returnStep("waiting"),
    stopIdentityReturn: returnStep("stopped"),
    // Join
    fileRegistrationRequest: () => contract.fixture("registration-filing-operation-response"),
    issueRegistrationStatusChallenge: () => ({
      challenge_id: "challenge-1",
      nonce: hex("A", 43),
      expires_at_unix_seconds: now() + 60,
      proof_audience: "ratahq-registration-status",
      proof_type: "ratahq-registration-status+jwt",
    }),
    checkRegistrationStatus: () => ({
      request_id: registration.request_id,
      application_id: registration.application_id,
      status: "pending",
      filed_at_unix_seconds: 1793000000,
      expires_at_unix_seconds: 1794000000,
      reason: null,
      approved_client_id: null,
      approved_workload_id: null,
      tenant_id: null,
    }),
    // Workbench and consumer console
    submitTypedContributionClaim: () => ({
      result: {
        operation_id: newOperation("workload"),
        claim_id: "claim-1",
        participation_epoch: 1,
        state: "active",
      },
    }),
    submitContributionLifecycleEvent: ({ body }) => ({
      result: {
        operation_id: newOperation("workload"),
        event_id: body.event.event_id,
        claim_id: body.event.target_claim_id,
        participation_epoch: 1,
        state: "disputed",
      },
    }),
    getContributionDisputeState: ({ params }) => dispute(params.claim_id),
    getOwnerPresentedPassportProjection: ({ params, query }) => ({
      subject: params.subject,
      owner_presentation_grant_id: query.get("owner_presentation_grant_id"),
      purpose: query.get("purpose"),
      recipient: query.get("recipient"),
      period: {
        starts_at_unix_seconds: Number(query.get("period_starts_at_unix_seconds")),
        ends_at_unix_seconds: Number(query.get("period_ends_at_unix_seconds")),
      },
      signals: [],
      counts_by_type: {},
      next_cursor: query.get("after_claim_id") ? null : "cursor-1",
      coverage_states: ["unknown"],
    }),
    registerOwnerPresentationGrant: ({ body, headers }) =>
      grantReply(headers["owner-presentation-grant-id"], {
        purpose: body.purpose,
        recipient: body.recipient,
        period: {
          starts_at_unix_seconds: body.period_starts_at_unix_seconds,
          ends_at_unix_seconds: body.period_ends_at_unix_seconds,
        },
      }),
    getPassportTrustOpinion: ({ body }) => {
      const reply = contract.fixture("trust-opinion-response-default");
      reply.result.view = body.view;
      if (body.viewer) reply.result.viewer = body.viewer;
      if (!body.explain) delete reply.result.explanation;
      return reply;
    },
    enrolMembership: () => contract.fixture("membership-enrolment-response"),
    getMembership: () => contract.fixture("membership-response"),
    getWorkloadAccess: () => contract.fixture("access-response-due"),
    getEvidencePlatformHandle: () => contract.fixture("platform-handle-response"),
    submitEvidenceRecord: () => contract.fixture("evidence-record-response"),
    submitEvidenceTransition: () => contract.fixture("evidence-transition-response"),
    getConsumerBusinessHistory: ({ body }) => history(true, body.cursor),
    getConsumerBusinessHistoryDetail: () => ({ event: event(true), detail: { label: "claim" } }),
    // The person's page
    getSubjectSession: () =>
      state.session
        ? { ...contract.fixture("subject-session-response"), ...state.session }
        : problem(401, "invalid-token", "no session"),
    beginSubjectLogin: () => contract.fixture("subject-login-start-response"),
    beginInvitationRedemption: () => contract.fixture("subject-login-start-response"),
    // An account with a passkey confirms with it; the sign-in only cancels a removal.
    beginSubjectStepUp: ({ body }) =>
      state.passkeys.length > 0 && body.action !== "cancel-passkey-removal"
        ? problem(422, "passkey-refused", "confirm this action with a passkey")
        : contract.fixture("subject-login-start-response"),
    beginSubjectLink: () => contract.fixture("subject-login-start-response"),
    beginSubjectRecovery: () => contract.fixture("subject-recovery-attempt-response"),
    beginSubjectReturnRequest: () => contract.fixture("subject-login-start-response"),
    beginSubjectReturnCompletion: () => contract.fixture("subject-login-start-response"),
    getSubjectReturnRequestCode: () => contract.fixture("subject-return-code-response"),
    objectToReturn: () => contract.fixture("subject-return-objection-response"),
    listSubjectOpenLeaves: () => ({ leaves: state.openLeaves }),
    decideSubjectOpenLeave: () => contract.fixture("subject-open-leave-decision-response"),
    contestSubjectRecovery: () => contract.fixture("subject-action-operation-response"),
    getSubjectRecord: ({ query }) => {
      const reply = contract.fixture("subject-record-response");
      const { projection } = reply.memberships[0];
      if (query.has("after_claim_id")) projection.claims = [];
      else Object.assign(projection, { truncated: true, next_cursor: "cursor-1" });
      return reply;
    },
    getSubjectBindings: () => {
      const reply = contract.fixture("subject-bindings-response");
      reply.bindings[1].issuer = "https://idp-two.example";
      return reply;
    },
    listSubjectPasskeys: () => ({
      passkeys: state.passkeys,
      replacement_after_recovery: state.replacementAfterRecovery,
    }),
    startSubjectPasskeyConfirmation: ({ body }) => {
      state.confirming = body.action;
      state.confirmingFor = body.account ?? state.session.membership_handle;
      return contract.fixture("subject-passkey-start-response");
    },
    confirmSubjectPasskey: () => {
      Object.assign(state.session, {
        step_up_action: state.confirming,
        step_up_account: state.confirmingFor,
        step_up_expires_at_unix_seconds: now() + 300,
      });
      return { action: state.confirming };
    },
    startSubjectPasskeyAddition: () => contract.fixture("subject-passkey-start-response"),
    addSubjectPasskey: () => contract.fixture("subject-passkey-operation-response"),
    requestSubjectPasskeyRemoval: () => contract.fixture("subject-passkey-operation-response"),
    cancelSubjectPasskeyRemoval: () => contract.fixture("subject-passkey-operation-response"),
    unlinkSubjectBinding: () => contract.fixture("subject-unlink-response"),
    subjectLogout: () => {
      state.session = null;
      return null;
    },
    listSubjectAccounts: () => ({ accounts: state.accounts }),
    previewSubjectAccountUnlink: () => contract.fixture("subject-account-unlink-preview-response"),
    unlinkSubjectAccount: () => contract.fixture("subject-action-operation-response"),
    leaveSubjectAccount: () => contract.fixture("subject-action-operation-response"),
    closeSubjectAccountDeparture: () => contract.fixture("subject-action-operation-response"),
    leaveSubjectMembership: () => contract.fixture("subject-action-operation-response"),
    closeSubjectDeparture: () => contract.fixture("subject-action-operation-response"),
    enrollSubjectRecoveryCodes: () => contract.fixture("subject-recovery-codes-response"),
    previewSubjectClaimLink: () => contract.fixture("subject-claim-preview-response"),
    acceptSubjectClaimLink: () => ({
      result: {
        operation_id: newOperation("workload"),
        application: "app-alpha",
        membership_handle: HANDLE,
        state: "claimed",
        ceremony_id: `claim-${hex("c", 16)}`,
      },
    }),
    contestSubjectClaim: ({ params }) => ({
      result: {
        operation_id: newOperation("workload"),
        event_id: "event-0002-dispute",
        claim_id: params.claim_id,
        participation_epoch: 1,
        state: "disputed",
      },
    }),
    listSubjectGrants: () => ({ grants: state.grants, consent_revision: state.revision }),
    createSubjectGrant: ({ body }) => {
      if (body.expected_consent_revision !== state.revision) {
        return problem(409, "owner-presentation-revision", `revision is ${state.revision}`);
      }
      state.grants.push({
        grant_id: body.owner_presentation_grant_id,
        subject: HANDLE,
        purpose: body.purpose,
        recipient: body.recipient,
        period_starts_at_unix_seconds: body.period.starts_at_unix_seconds,
        period_ends_at_unix_seconds: body.period.ends_at_unix_seconds,
        registered_at_unix_seconds: now(),
      });
      const { purpose, recipient, period } = body;
      return grantReply(body.owner_presentation_grant_id, { purpose, recipient, period });
    },
    withdrawSubjectGrant: ({ params, body }) => {
      if (body.expected_consent_revision !== state.revision) {
        return problem(409, "owner-presentation-revision", `revision is ${state.revision}`);
      }
      state.grants = state.grants.filter((grant) => grant.grant_id !== params.grant_id);
      return grantReply(params.grant_id, {});
    },
  };

  function answer(method, url, headers, text) {
    const path = url.pathname.replace(/^\/api\/v1/, "");
    const found = url.pathname.startsWith("/api/v1/") ? contract.find(method, path) : null;
    if (!found) {
      const detail = `${method} ${url.pathname} is not in the published contract`;
      violations.push(detail);
      return problem(404, "not-found", detail);
    }
    let body;
    if (text !== "") {
      try {
        body = JSON.parse(text);
      } catch {
        return problem(400, "malformed-request", "body is not JSON");
      }
    }
    const { operation, params } = found;
    const request = { query: url.searchParams, headers, body };
    calls.push({ operation: operation.id, body });
    const problems = contract.requestProblems(found, request);
    if (problems.length > 0) {
      const detail = `${operation.id}: ${problems.join("; ")}`;
      violations.push(detail);
      return problem(400, "malformed-request", detail);
    }
    const reply = replies[operation.id];
    if (!reply) throw new Error(`the stand-in API has no reply for ${operation.id}`);
    const result = reply({ params, ...request });
    if (result?.status && result.body?.code) return result;
    const unreal = contract.replyProblems(operation, result);
    if (unreal.length > 0) {
      throw new Error(`the stand-in reply for ${operation.id} is not real: ${unreal.join("; ")}`);
    }
    return { status: operation.success, body: result };
  }

  const crashes = [];
  const server = createServer(async (request, response) => {
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    const url = new URL(request.url, "http://stand-in");
    if (["/healthz", "/readyz", "/metrics"].includes(url.pathname)) {
      response.writeHead(200, { "content-type": "application/json" }).end("{}");
      return;
    }
    const page = { "/me": "me.html", "/static/me.js": "me.js", "/static/me.css": "me.css" }[
      url.pathname
    ];
    if (page) {
      response.writeHead(200).end(readFileSync(resolve(meStatic, page)));
      return;
    }
    let result;
    try {
      result = answer(
        request.method,
        url,
        request.headers,
        Buffer.concat(chunks).toString("utf8"),
      );
    } catch (error) {
      crashes.push(error.message);
      result = problem(500, "internal-error", error.message);
    }
    const ok = result.status < 400;
    response.writeHead(result.status, {
      "content-type": ok ? "application/json" : "application/problem+json",
      "x-request-id": "stand-in",
    });
    if (result.status === 204) response.end();
    else {
      response.end(
        JSON.stringify(
          ok
            ? result.body
            : {
                type: `https://ratahq.dev/problems/${result.body.code}`,
                title: result.body.code,
                status: result.status,
                ...result.body,
              },
        ),
      );
    }
  });

  return { server, state, contract, calls, violations, crashes };
}
