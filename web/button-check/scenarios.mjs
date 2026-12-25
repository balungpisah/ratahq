// How a person uses each page: fill the fields, press every button. The keys are the directories
// in src/surfaces; run.mjs fails when one is missing or a control was never pressed.

import { randomBytes } from "node:crypto";
import { readFileSync } from "node:fs";
import { CLIENT, EVENT, GRANT, HANDLE, PROPOSAL } from "./stand-in-api.mjs";

const json = (value) => JSON.stringify(value, null, 2);
const now = () => Math.floor(Date.now() / 1000);
const VERIFYING_KEY = "A".repeat(43);
const PERIOD = { start: "1700000000", end: String(now() + 86_400) };

const REQUEST_CODE = `rr1_${"A".repeat(43)}`;

/** File a return with every choice, then take one from its notice to its end. */
async function accountReturn(page, api) {
  const read = async () => {
    await page.fill("Person whose account comes back", "");
    await page.fill("Person whose account comes back", "subject-demo-alex");
    await page.press("Read what can come back", ["GET /operator/identity/persons/*/return"]);
    await page.fill("Request code from the person", REQUEST_CODE);
  };
  const file = async (label, option) => {
    page.context = option;
    await read();
    await page.choose(/^app-alpha, membership /, "Comes back");
    await page.choose(label, option);
    await page.press("File the return", ["POST /operator/identity/return-proposals"]);
  };
  await read();
  await page.press("File the return", ["POST /operator/identity/return-proposals"]);
  await read();
  for (const label of [
    /^app-alpha, membership /,
    "How the person can be told",
    "How I checked the person",
    "Go on although the last return was stopped",
  ]) {
    for (const option of await page.options(label)) {
      page.context = option;
      await page.choose(label, option);
      await page.fill("Request code from the person", REQUEST_CODE);
      await page.press("File the return", ["POST /operator/identity/return-proposals"]);
    }
  }
  for (const option of ["Stays", "Ends with the return"]) await file(/^State "suspended" of /, option);
  page.context = "";

  const path = "/operator/identity/returns/*";
  await page.fill("Return ID", PROPOSAL);
  api.state.accountReturn = "notice-due";
  await page.press("Read return", [`GET ${path}`]);
  await page.press("Make the notice", [`POST ${path}/notice`, `GET ${path}`]);
  if (!page.text().includes("Objection code for the notice")) page.missing("the objection code");
  await page.press("Record that the person was told", [
    `POST ${path}/notice/recorded`,
    `GET ${path}`,
  ]);
  await page.press("Stop this return", [`POST ${path}/stop`, `GET ${path}`]);
  api.state.accountReturn = "expired";
  await page.press("Read return", [`GET ${path}`]);
  await page.press("Close the expired return", [`POST ${path}/stop`, `GET ${path}`]);
}

async function inspectAgent(page) {
  await page.press("Agent Ready WebMCP inspector");
  await page.press("Refresh snapshot");
  await page.press("Close inspector");
}

const LIFECYCLE_REPLACEMENT = "claim-2";
const lifecycleEvent = (kind) => ({
  event: {
    event_id: `event-${kind.toLowerCase()}`,
    target_claim_id: "claim-1",
    kind,
    actor: HANDLE,
    reason: "subject requested review",
    occurred_at_unix_seconds: 1700000000,
    replacement_claim_id: kind === "Supersession" ? LIFECYCLE_REPLACEMENT : null,
  },
});

async function landing({ open }) {
  const page = await open("/");
  await inspectAgent(page);
  for (const language of ["Python", "Elixir", "Rust", "TypeScript"]) {
    await page.press(language, [], { kind: "radio" });
  }
  await page.press("Copy skill command");
  await page.press("Copied skill command");
  await page.press("Copy agent prompt");
  await page.press("Copied prompt");
}

async function join({ open, credential }) {
  const page = await open("/join");
  await inspectAgent(page);
  await page.fill("Application ID", "app-applicant");
  await page.fill("Key ID", "key-v1");
  await page.fill("Operator contact", "ops@example.org");
  await page.fill("Initial subject aliases (1–8)", "subject-one, subject-two");
  await page.press("Generate Ed25519 keypair locally");
  await page.press("Download credential file");
  await page.press("Download credential file again");
  await page.press("File registration request", ["POST /join/requests"]);
  await page.tab("Check Application Status");
  await page.fill("Credential JSON file", json(credential("client-app-applicant")));
  await page.press("Check application status", [
    "POST /join/status/challenge",
    "POST /join/status",
  ]);
  await page.tab("Request Workload Credential");
}

async function workbench({ open }) {
  const page = await open("/workbench");
  await inspectAgent(page);
  const summary = json({
    demo_subject_handle: HANDLE,
    demo_context_ref: "context-local-demo",
    owner_presentation_grant_id: GRANT,
    expected_participation_epoch: 1,
    demo_purpose: "living_record",
    demo_recipient: "context-local-demo",
    demo_period_starts_at_unix_seconds: 1700000000,
    demo_period_ends_at_unix_seconds: now() + 86_400,
  });
  await page.fill("Or paste bootstrap-summary JSON", summary);
  await page.press("Apply pasted summary");

  for (const example of await page.options("Claim example template")) {
    await page.choose("Claim example template", example);
    await page.press("Regenerate template");
    await page.press("Submit typed claim", ["POST /demo/contribution/typed-claims"]);
  }

  await page.tab("Lifecycle & Dispute");
  for (const kind of await page.options("Lifecycle transition kind")) {
    await page.choose("Lifecycle transition kind", kind);
    // Only the replacement claim is left for the person to type.
    if (kind === "Supersession") await page.fill("Lifecycle event JSON", json(lifecycleEvent(kind)));
    await page.press("Submit lifecycle event", ["POST /demo/contribution/lifecycle-events"]);
  }
  await page.fill("Target claim ID", "claim-1");
  await page.press("Read dispute state", ["GET /demo/contribution/claims/*/dispute-state"]);

  await page.tab("Passport Projection");
  const projection = ["GET /demo/passport/subjects/*/projection"];
  for (const purpose of await page.options("Passport purpose")) {
    await page.choose("Passport purpose", purpose);
    await page.press("Query Passport projection", projection);
  }
  await page.press("Next page →", projection);
  await page.tab("Typed Claim");
}

async function consumer({ open, contract, credential }) {
  const page = await open("/consumer");
  await inspectAgent(page);
  await page.fill("Or paste credential JSON", json(credential("client-console")));
  await page.press("Unlock & verify credential", [
    "GET /consumer/config",
    "POST /consumer/verify",
    "POST /consumer/access",
  ]);

  await page.fill("Owner presentation grant ID", GRANT);
  await page.fill(
    "Typed claim JSON",
    json(contract.fixture("../boundary/typed-claim-request-context-utf8-512")),
  );
  await page.press("Submit typed claim", ["POST /consumer/typed-claims"]);
  for (const kind of await page.options("Lifecycle kind")) {
    await page.choose("Lifecycle kind", kind);
    await page.fill("Lifecycle event JSON", json(lifecycleEvent(kind)));
    await page.press("Submit lifecycle event", ["POST /consumer/lifecycle-events"]);
  }
  await page.fill("Inspect dispute state (claim ID)", "claim-1");
  await page.press("Read dispute state", ["POST /consumer/dispute-state"]);

  await page.tab("Evidence Intake");
  await page.press("Fetch platform handle", ["POST /consumer/evidence/platform-handle"]);
  const fixtures = {
    event: "-event",
    assessment: "",
    outcome: "-outcome",
    resolution: "-resolution",
    "boundary-action": "-boundary-action",
    "safety-report": "-safety-report",
    "portable-claim": "-portable-claim",
  };
  for (const option of await page.options("Evidence record kind")) {
    const kind = option.split(" ")[0];
    await page.choose("Evidence record kind", option);
    const { record, signature_hex: _signature, ...draft } = contract.fixture(
      `evidence-record-request${fixtures[kind]}`,
    );
    // A person may write the members in any order.
    const content = Object.fromEntries(Object.entries(record.wire.content).reverse());
    await page.fill("Evidence record draft JSON", json({ content, ...draft }));
    await page.press("Sign & submit evidence record", ["POST /consumer/evidence/records"]);
  }
  const { transition, provenance } = contract.fixture("evidence-transition-request");
  await page.fill(
    "Evidence transition draft JSON",
    json({ content: transition.content, provenance }),
  );
  await page.press("Sign & submit evidence transition", ["POST /consumer/evidence/transitions"]);

  await page.tab("Passport & Trust Opinion");
  await page.fill("Subject membership handle", HANDLE);
  await page.fill("Grant ID", GRANT);
  await page.fill("Recipient", "example://member/one");
  await page.fill("Period start (Unix)", PERIOD.start);
  await page.fill("Period end (Unix)", PERIOD.end);
  await page.fill("Trust opinion context_id", "context-delivery");
  for (const purpose of await page.options("Grant purpose")) {
    await page.choose("Grant purpose", purpose);
    page.context = purpose;
    await page.press("Query Passport projection", ["POST /consumer/projection"]);
    await page.press("Read trust opinion", ["POST /consumer/passport/trust-opinion"]);
  }
  for (const view of await page.options("Trust opinion view")) {
    await page.choose("Trust opinion view", view);
    page.context = view;
    if (view === "personal") await page.fill("Viewer handle (personal view)", HANDLE);
    await page.press("Read trust opinion", ["POST /consumer/passport/trust-opinion"]);
  }
  page.context = "";
  await page.fill(
    "Grant registration body JSON",
    json({
      subject: HANDLE,
      purpose: "living_record",
      recipient: "example://member/one",
      period_starts_at_unix_seconds: 1700000000,
      period_ends_at_unix_seconds: 1800000000,
      expected_consent_revision: 0,
    }),
  );
  await page.press("Register grant", ["POST /consumer/passport/grants"]);

  await page.tab("Memberships");
  await page.fill("Account reference (account_ref)", "local-user-1");
  await page.press("Enrol membership", ["POST /consumer/memberships"]);
  await page.fill("Membership handle", HANDLE);
  await page.press("Inspect membership", ["POST /consumer/memberships/inspect"]);

  await page.tab("History & Reconcile");
  await page.press("Load business history", ["POST /consumer/history"]);
  await page.press("Load more history", ["POST /consumer/history"]);
  await page.press(`Inspect ${EVENT.slice(0, 8)}`, ["POST /consumer/history/detail"]);
  await page.press("Load event detail", ["POST /consumer/history/detail"]);
  await page.tab("Claims & Lifecycle");
  await page.press("Lock & wipe seed");
}

const ONBOARDING = [
  "GET /operator/registration-requests",
  "GET /operator/clients",
  "GET /operator/operations",
];

async function unlockOperator(page, secret) {
  await page.fill("Operator bearer secret", secret);
  await page.press("Unlock operator session", ["POST /operator/session"]);
}

async function operator({ open, operatorSecret, repoRoot, api }) {
  const page = await open("/operator");
  await inspectAgent(page);
  await unlockOperator(page, operatorSecret);
  await page.press("Refresh system overview", [
    "GET /operator/status",
    "GET /operator/readiness",
    "GET /operator/alerts",
    "GET /operator/activity",
  ]);

  await page.tab("Onboarding & Clients");
  await page.press("Refresh registrations, clients & operations", ONBOARDING);
  const registration = "/operator/registration-requests/*";
  await page.press("Approve 11111111", [`POST ${registration}/approve`, ...ONBOARDING]);
  await page.fill(/^Decision reason/, "duplicate of an existing customer");
  await page.press("Approve 11111111", [`POST ${registration}/approve`, ...ONBOARDING]);
  await page.press("Refuse 11111111", [`POST ${registration}/refuse`, ...ONBOARDING]);
  await page.fill("Application ID", "app-beta");
  await page.press("Onboard application", ["POST /operator/applications", ...ONBOARDING]);

  const lifecycle = ["POST /operator/clients/*/lifecycle", ...ONBOARDING];
  await page.press(`Renew access of ${CLIENT}`, lifecycle);
  const suspension = ["POST /operator/applications/*/lifecycle", ...ONBOARDING];
  await page.press("Suspend app-alpha", suspension);
  await page.press("Reactivate app-alpha", suspension);
  await page.fill("Client ID", CLIENT);
  const actions = await page.options("Lifecycle action");
  if (!actions.includes("disable-authority")) {
    page.missing("the lifecycle action disable-authority");
  }
  for (const action of actions) {
    await page.choose("Lifecycle action", action);
    page.context = action;
    if (action === "rotate-key") {
      await page.fill("New Key ID (for rotate-key)", "key-two");
      await page.fill("New Verifying Key (base64url)", VERIFYING_KEY);
      await page.press("Apply client lifecycle action", lifecycle);
      // A second rotation needs the epoch the first one produced.
      page.context = "rotate-key again";
    }
    await page.press("Apply client lifecycle action", lifecycle);
  }
  page.context = "";
  for (const { label, row } of page.rows(/^Check [0-9a-f]{8}$/)) {
    const route = /^client-lifecycle/.test(row)
      ? "/operator/client-lifecycle-operations/*"
      : /^registration-/.test(row)
        ? "/operator/registration-requests/*"
        : "/operator/operations/*";
    page.context = row.split(" ")[0];
    await page.press(label, [`GET ${route}`]);
  }
  page.context = "";

  await page.tab("Ledger & Disputes");
  await page.press("Load operator history", ["GET /operator/history"]);
  await page.press("Load more history", ["GET /operator/history"]);
  await page.press(`Detail ${EVENT.slice(0, 8)}`, ["GET /operator/history/*"]);
  await page.fill("Application ID", "app-alpha");
  await page.fill("Claim ID", "claim-1");
  await page.press("Inspect dispute state", [
    "GET /operator/applications/*/claims/*/dispute-state",
  ]);

  await page.tab("Identity & Recovery");
  await page.press("Check adjudicator status", ["GET /operator/identity"]);
  await page.fill("Canonical person ID", "subject-demo-alex");
  await page.fill("Reason class", "same-human-evidence");
  await page.press("Look up person", ["GET /operator/identity/persons/*"]);
  await page.press("Complete recovery", ["POST /operator/identity/persons/*/recovery/complete"]);
  for (const option of await page.options("Proposal type")) {
    await page.choose("Proposal type", option);
    const proposal = `/operator/identity/${option.split(" ")[0].toLowerCase()}-proposals/*`;
    page.context = option;
    await page.fill("Proposal ID", PROPOSAL);
    if (page.has("Read proposal") && !page.isDisabled("Approve proposal")) {
      page.missing("the evidence digest: approval is possible before the proposal was read");
    }
    await page.press("Read proposal", [`GET ${proposal}`]);
    if (option === "Return proposal") {
      if (!page.isDisabled("Approve proposal")) {
        page.missing("the request code: approval is possible without the one from the person");
      }
      await page.fill("Request code from the person", REQUEST_CODE);
    }
    api.calls.length = 0;
    await page.press("Approve proposal", [`POST ${proposal}/approve`]);
    if (!api.calls.every((call) => call.body?.expected_payload_digest)) {
      page.missing("the evidence digest in the approval request");
    }
    await page.press("Refuse proposal", [`POST ${proposal}/refuse`]);
    if (option !== "Return proposal") continue;
    for (const check of await page.options("How I checked the person")) {
      page.context = check;
      await page.press("Read proposal", [`GET ${proposal}`]);
      await page.fill("Request code from the person", REQUEST_CODE);
      await page.choose("How I checked the person", check);
      await page.press("Approve proposal", [`POST ${proposal}/approve`]);
    }
  }
  page.context = "";
  await page.choose("Proposal type", "Merge proposal");
  await page.press("Read proposal", ["GET /operator/identity/merge-proposals/*"]);
  await accountReturn(page, api);

  await page.tab("LLM Advisor & Simulation Lab");
  await page.press("Run 6-scenario adversarial suite", ["POST /operator/trust-advisor/simulate"]);
  const vector = JSON.parse(
    readFileSync(`${repoRoot}/engine/ratahq-cli/tests/fixtures/trust-worked-vector.json`, "utf8"),
  );
  await page.fill("Area TrustRequest JSON", json(vector));
  await page.press("Analyze area health", ["POST /operator/trust-advisor/health"]);
  await page.press("Copy Snapshot for LLM");
  await page.press("Copied snapshot");
  await page.fill(
    "Candidate TrustParameterProposal JSON (ratahq-trust-proposal/1)",
    json({
      schema_version: "ratahq-trust-proposal/1",
      proposal_id: "proposal-one",
      advisor_identity: "advisor-one",
      created_at_unix_seconds: 1000,
      base_parameter_digest: /"parameter_digest": "(sha256:[0-9a-f]{64})"/.exec(page.text())?.[1],
      proposed_parameters: vector.parameters,
      observed_anomalies: [],
      rationale: "unchanged parameters",
      expected_fairness_impact: "none",
      expected_security_impact: "none",
      risk_notes: [],
    }),
  );
  await page.press("Evaluate proposal shadow-diff", ["POST /operator/trust-advisor/shadow-diff"]);
  await page.tab("System Overview");
  await page.press("Sign out operator", ["DELETE /operator/session", "GET /operator/session"]);

  // The same button pressed by a browser agent waits for the person's answer.
  const agentPage = await open("/operator");
  await unlockOperator(agentPage, operatorSecret);
  await agentPage.tab("Onboarding & Clients");
  await agentPage.fill("Application ID", "app-gamma");
  const closed = (answer) => {
    if (agentPage.text().includes("Confirm agent action")) {
      agentPage.missing(`a confirmation box that closes after ${answer}`);
    }
  };
  const step = { steps: [{ ref: "Onboard application", action: "press" }] };
  const cancelled = agentPage.window.__ratahqAgent.act(step);
  await agentPage.settle();
  await agentPage.press("Cancel");
  await cancelled;
  closed("Cancel");
  const approved = agentPage.window.__ratahqAgent.act(step);
  await agentPage.settle();
  await agentPage.press("Approve action", ["POST /operator/applications", ...ONBOARDING]);
  await approved;
  closed("Approve action");
}

async function me({ open, api }) {
  const signIn = async (session) => {
    api.state.session = session && { ...session };
    return open("/me");
  };
  const steppedUp = (action, extra = {}) => ({
    class: "ordinary",
    step_up_action: action,
    step_up_expires_at_unix_seconds: now() + 300,
    ...extra,
  });
  const subject = "/api/v1/subject";
  const session = `GET ${subject}/session`;
  const refresh = [
    session,
    `GET ${subject}/record`,
    `GET ${subject}/grants`,
    `GET ${subject}/bindings`,
    `GET ${subject}/accounts`,
    `GET ${subject}/passkeys`,
    `GET ${subject}/open-leaves`,
  ];
  const stepUp = [`POST ${subject}/step-up`];

  let page = await signIn(null);
  await inspectAgent(page);
  await page.fill("Application ID", "app-alpha");
  await page.fill("Provider route", "primary");
  await page.press("Sign in with OIDC", [`POST ${subject}/login`]);
  await page.fill("Invitation token", `inv1_${"A".repeat(43)}`);
  await page.press("Redeem invitation", [`POST ${subject}/invitations/redeem`]);
  await page.fill("One-time recovery code", `rc1_${"A".repeat(22)}_${"B".repeat(22)}`);
  await page.press("Start recovery", [`POST ${subject}/recovery/attempts`, session]);

  await page.press("Sign in for a request code", [`POST ${subject}/returns/request`]);
  await page.press("Finish the return", [`POST ${subject}/returns/complete`]);
  await page.fill("Objection code", `ob1_${"A".repeat(43)}`);
  await page.press("Stop the return with this code", [`POST ${subject}/returns/object`]);
  page = await open("/me?return=code");
  if (!page.text().includes("Your request code:")) page.missing("the request code");
  page = await open("/me?return=no-code");
  if (!page.text().includes("You got no request code.")) page.missing("what to do without a code");

  // Signed in, nothing confirmed yet: protected actions first ask for a fresh confirmation.
  page = await signIn({ class: "ordinary" });
  await page.press("Load older records", [`GET ${subject}/record`]);
  await page.press("Contest claim claim-2", [`POST ${subject}/claims/*/contest`, ...refresh]);
  await page.tab("Memberships & Claim Link");
  await page.fill("Claim link token", "claim-token-one");
  await page.press("Check claim link", [`POST ${subject}/claims/preview`, ...refresh]);
  await page.press("Link another account", stepUp);
  await page.press("Remove https://idp.example", stepUp);
  await page.tab("Presentation Grants");
  await page.press("Create presentation grant", stepUp);
  await page.tab("Contest a Record");
  await page.fill("Claim ID to contest", "claim-2");
  await page.press("File direct dispute", [`POST ${subject}/claims/*/contest`, ...refresh]);
  await page.tab("Recovery Codes");
  await page.press("Generate recovery codes", stepUp);
  await page.press("Leave this membership", stepUp);
  await page.tab("My Record");

  page = await signIn(steppedUp("link"));
  await page.tab("Memberships & Claim Link");
  await page.press("Continue account link", [`POST ${subject}/bindings/link`]);

  page = await signIn(steppedUp("create-grant"));
  await page.tab("Presentation Grants");
  for (const purpose of await page.options("Purpose")) {
    await page.choose("Purpose", purpose);
    page.context = purpose;
    const id = `owner-grant-${purpose.replaceAll("_", "-")}-0001`;
    await page.fill("Grant ID", id);
    await page.fill("Recipient", "example://member/one");
    await page.press("Create presentation grant", [`POST ${subject}/grants`, ...refresh]);
    if (page.has(`Revoke ${id}`)) {
      await page.press(`Revoke ${id}`, [`POST ${subject}/grants/*/withdraw`, ...refresh]);
    }
  }

  page = await signIn(steppedUp("unlink"));
  await page.tab("Memberships & Claim Link");
  const unlink = [`POST ${subject}/bindings/unlink`, ...refresh];
  await page.press("Remove https://idp.example", unlink);
  await page.press("Remove https://idp-two.example", unlink);

  page = await signIn(steppedUp("recovery-codes"));
  await page.tab("Recovery Codes");
  await page.press("Generate recovery codes", [`POST ${subject}/recovery-codes`, ...refresh]);

  page = await signIn(steppedUp("leave"));
  await page.tab("Recovery Codes");
  await page.press("Leave this membership", [
    `POST ${subject}/memberships/current/leave`,
    ...refresh,
  ]);

  page = await signIn(steppedUp("leave", { class: "departure" }));
  await page.tab("Recovery Codes");
  await page.press("Close departure permanently", [
    `POST ${subject}/memberships/current/close-departure`,
    session,
    `GET ${subject}/accounts`,
  ]);

  // An account with passkeys: one of them confirms. The page uses the sign-in to keep one being removed.
  const passkeys = `${subject}/passkeys`;
  const confirmed = [`POST ${passkeys}/confirmation/start`, `POST ${passkeys}/confirmation`];
  api.state.replacementAfterRecovery = true;
  page = await signIn({ class: "ordinary" });
  await page.press("Sign in to add a new passkey", stepUp);
  page = await signIn(steppedUp("add-passkey"));
  await page.fill("Name of the new passkey", "Replacement");
  await page.press("Create passkey", [`POST ${passkeys}/start`, `POST ${passkeys}`, ...refresh]);
  api.state.replacementAfterRecovery = false;
  api.state.passkeys = api.contract.fixture("subject-passkeys-response").passkeys;
  page = await signIn({ class: "ordinary" });
  await page.tab("Memberships & Claim Link");
  await page.press("Sign in to keep Laptop", stepUp);
  await page.press("Confirm to remove Laptop", [...confirmed, ...refresh]);
  await page.press("Remove Laptop", [`POST ${passkeys}/*/removal`, ...refresh]);
  await page.press("Confirm to add another passkey", [...confirmed, ...refresh]);
  await page.fill("Name of the new passkey", "Tablet");
  await page.press("Create passkey", [`POST ${passkeys}/start`, `POST ${passkeys}`, ...refresh]);
  // The last passkey that stays cannot be removed, so first there are two.
  const [
    phone,
    {
      removal_effective_at_unix_seconds: _pending,
      removal_requested_at_unix_seconds: _requested,
      ...laptop
    },
  ] = api.state.passkeys;
  const pending = api.state.passkeys;
  api.state.passkeys = [phone, laptop];
  page = await signIn({ class: "ordinary" });
  await page.tab("Memberships & Claim Link");
  await page.press("Confirm to remove Phone", [...confirmed, ...refresh]);
  await page.press("Remove Phone", [`POST ${passkeys}/*/removal`, ...refresh]);
  for (const [tab, buttons] of [
    ["Memberships & Claim Link", ["Link another account", "Remove https://idp.example"]],
    ["Presentation Grants", ["Create presentation grant"]],
    ["Recovery Codes", ["Generate recovery codes", "Leave this membership"]],
  ]) {
    for (const button of buttons) {
      page = await signIn({ class: "ordinary" });
      await page.tab(tab);
      await page.press(button, [...confirmed, ...refresh]);
    }
  }
  page = await signIn({ class: "ordinary" });
  await page.tab("Memberships & Claim Link");
  await page.fill("Claim link token", "claim-token-one");
  await page.press("Check claim link", [`POST ${subject}/claims/preview`, ...refresh]);
  await page.press("Link this account", [...confirmed, ...refresh]);
  await page.press("Link this account", [`POST ${subject}/claims/accept`, ...refresh]);

  // From RataHQ: the linked accounts, one of which is being left.
  const [linked] = api.contract.fixture("subject-accounts-response").accounts;
  const own = {
    application: "app-ratahq",
    membership_handle: "f".repeat(32),
    state: "active",
    current_session: true,
    linked: false,
    permissions: [],
    permissions_elsewhere: [],
  };
  api.state.accounts = [
    own,
    linked,
    { ...linked, application: "app-beta", membership_handle: "e".repeat(32), state: "leaving" },
  ];
  const accounts = `${subject}/accounts`;
  page = await signIn({ class: "ordinary", membership_handle: own.membership_handle });
  await page.tab("Memberships & Claim Link");
  const consequences = `GET ${accounts}/*/unlink`;
  await page.press("See what unlinking app-alpha ends", [consequences]);
  await page.press("Unlink app-alpha", [...confirmed, ...refresh]);
  await page.press("Unlink app-alpha", [
    `POST ${accounts}/*/unlink`,
    ...refresh,
    consequences,
  ]);
  await page.press("See what leaving app-alpha ends", []);
  await page.press("Leave app-alpha", [...confirmed, ...refresh]);
  await page.press("Leave app-alpha", [
    `POST ${accounts}/*/leave`,
    ...refresh,
    consequences,
  ]);
  await page.press("Finish leaving app-beta", [...confirmed, ...refresh]);
  await page.press("Finish leaving app-beta", [
    `POST ${accounts}/*/close-departure`,
    ...refresh,
    consequences,
  ]);
  await page.press("Open app-alpha", [...confirmed, ...refresh]);
  await page.press("Show app-ratahq", refresh);
  await page.press("Open app-alpha", [...confirmed, ...refresh]);
  await page.press(/^Back to /, refresh);
  await page.tab("Recovery Codes");
  const alpha = "Your account at app-alpha";
  // Only the confirmation goes out before the decision.
  await page.choose(alpha, "Leave it too");
  await page.choose(alpha, "Choose");
  await page.press("Leave this membership", [...confirmed, ...refresh]);
  await page.choose(alpha, "Leave it too");
  await page.press("Leave this membership", [
    `POST ${subject}/memberships/current/leave`,
    ...refresh,
    consequences,
  ]);
  page = await signIn({ class: "ordinary", membership_handle: own.membership_handle });
  await page.tab("Recovery Codes");
  await page.choose(alpha, "Unlink it first");
  await page.press("Leave this membership", [...confirmed, ...refresh]);
  await page.press("Leave this membership", [
    `POST ${subject}/memberships/current/leave`,
    ...refresh,
    consequences,
  ]);
  api.state.accounts = [];
  api.state.passkeys = pending;
  page = await signIn(steppedUp("cancel-passkey-removal"));
  await page.tab("Memberships & Claim Link");
  await page.press("Keep Laptop", [`POST ${passkeys}/*/removal/cancel`, ...refresh]);
  api.state.passkeys = [];

  page = await signIn({
    class: "ordinary",
    recovery: { quarantine_until_unix_seconds: now() + 3600, contested: false },
  });
  await page.press("Stop recovery", [`POST ${subject}/recovery/contest`, ...refresh]);
  page = await signIn({
    class: "ordinary",
    account_return: { state: "waiting", wait_until_unix_seconds: now() + 3600 },
  });
  await page.press("Stop the return", [`POST ${subject}/recovery/contest`, ...refresh]);

  // After a return: new codes, and the leaves that somebody began before it.
  page = await signIn({ class: "ordinary", account_returned: true });
  await page.press("Confirm to make new codes", stepUp);
  page = await signIn(steppedUp("recovery-codes", { account_returned: true }));
  await page.press("Make new codes", [`POST ${subject}/recovery-codes`, ...refresh]);
  api.state.openLeaves = api.contract.fixture("subject-open-leaves-response").leaves;
  page = await signIn({ class: "ordinary" });
  await page.press("Confirm to stay in app-alpha", stepUp);
  await page.press("Confirm to leave app-alpha", stepUp);
  page = await signIn(steppedUp("leave"));
  const decide = [`POST ${subject}/open-leaves/*/decision`, ...refresh];
  await page.press("Stay in app-alpha", decide);
  await page.press("Leave app-alpha", decide);
  api.state.openLeaves = [];
  page = await signIn({ class: "ordinary" });
  // Somebody else's notice can be answered from here, too.
  await page.fill("Objection code", `ob1_${"A".repeat(43)}`);
  await page.press("Stop the return with this code", [`POST ${subject}/returns/object`]);
  await page.press("Sign out", [`POST ${subject}/logout`, session]);
}

export const SCENARIOS = {
  landing: { path: "/", run: landing },
  join: { path: "/join", run: join },
  workbench: { path: "/workbench", run: workbench },
  consumer: { path: "/consumer", run: consumer },
  operator: { path: "/operator", run: operator },
  me: { path: "/me", run: me },
};

export const credential = (clientId) => ({
  client_id: clientId,
  key_id: "key-v1",
  seed: randomBytes(32).toString("base64url"),
});
