import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { OperatorApp } from "../surfaces/operator/OperatorApp";

const DIGEST = `sha256:${"a".repeat(64)}`;
const PROPOSAL = "b".repeat(64);
const OTHER = "e".repeat(64);
const LEFT_OUT = "c".repeat(64);
const CLIENT = {
  client_id: "client-one",
  application_id: "app-alpha",
  key_id: "key-one",
  client_epoch: 4,
  key_epoch: 7,
  grant_epoch: 5,
  enabled: true,
  access_ends_at_unix_seconds: 1_800_000_000,
  renewal_due: false,
};

let refusals: Array<{ target: string; status: number; body?: unknown }>;
let writes: Array<{ path: string; body: Record<string, unknown> }>;

const REPLIES: Record<string, unknown> = {
  "/operator/session": { csrf_token: "csrf", authenticated: true },
  "/operator/clients": { clients: [CLIENT] },
  "/operator/registration-requests": {
    requests: [{ request_id: "11111111aa", application_id: "app-alpha", status: "pending" }],
  },
  "/operator/operations": {
    operations: [
      { action: "client-lifecycle", application_id: "client-one", operation_id: "0123456789ab" },
    ],
  },
  [`/operator/identity/merge-proposals/${PROPOSAL}`]: {
    proposal_id: PROPOSAL,
    payload_digest: DIGEST,
  },
  [`/operator/identity/merge-proposals/${OTHER}`]: {
    proposal_id: PROPOSAL,
    payload_digest: DIGEST,
  },
  [`/operator/identity/merge-proposals/${LEFT_OUT}`]: {
    proposal_id: LEFT_OUT,
    payload_digest: DIGEST,
    sign_ins_left_out: ["binding-0001"],
  },
  [`/operator/identity/split-proposals/${LEFT_OUT}`]: {
    proposal_id: LEFT_OUT,
    payload_digest: DIGEST,
    sign_ins_given_back: ["binding-0002"],
    kept_closed_by_link: ["mem-linked"],
  },
  [`/operator/identity/split-proposals/${OTHER}`]: {
    proposal_id: OTHER,
    payload_digest: DIGEST,
    not_restored: "subject-sam",
    payload: {
      kind: "split",
      payload: {
        assignments: {
          "mem-owner": { assignment: "ambiguous" },
          "mem-kept": { assignment: "remains-with", subject: "subject-alex" },
          "mem-merged": { assignment: "ambiguous" },
        },
      },
    },
  },
  [`/operator/identity/split-proposals/${PROPOSAL}`]: {
    proposal_id: PROPOSAL,
    payload_digest: DIGEST,
    left_without_sign_in: ["subject-sam"],
    returned_since_merge: ["subject-kim"],
  },
};

beforeEach(() => {
  writes = [];
  refusals = [];
  // jsdom has no animations, which the tab panels wait for.
  Element.prototype.getAnimations = () => [];
  vi.stubGlobal("fetch", async (target: string, init?: RequestInit) => {
    if (init?.method === "POST") {
      writes.push({ path: target, body: JSON.parse(String(init.body)) });
    }
    // The first refusal for this path answers once.
    const refused = refusals.findIndex((refusal) => refusal.target === target);
    if (refused >= 0) {
      const [{ status, body }] = refusals.splice(refused, 1);
      return new Response(JSON.stringify(body ?? {}), { status });
    }
    return new Response(JSON.stringify(REPLIES[target] ?? {}), {
      status: 200,
      headers: { "content-type": "application/json" },
    });
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const isDisabled = (name: string) =>
  button(name).disabled || button(name).getAttribute("aria-disabled") === "true";
const press = (name: string) => fireEvent.click(button(name));
const type = (label: string | RegExp, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });

async function openTab(name: string) {
  render(<OperatorApp />);
  await screen.findByText("Session active");
  fireEvent.click(screen.getByRole("tab", { name }));
}

async function choose(label: string, option: string) {
  fireEvent.click(screen.getByRole("combobox", { name: label }));
  fireEvent.click(await screen.findByRole("option", { name: option }));
}

describe("identity decisions", () => {
  const approvalHint = () =>
    document.getElementById(button("Approve proposal").getAttribute("aria-describedby") ?? "")
      ?.textContent;

  it("approves a proposal only after it was read", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", PROPOSAL);
    // Neither without a digest nor with the right one from elsewhere.
    for (const digest of ["", DIGEST]) {
      type("Expected payload digest", digest);
      expect(isDisabled("Approve proposal")).toBe(true);
      expect(approvalHint()).toContain("read the proposal first");
      press("Approve proposal");
    }
    // It can still be reached with the keyboard, which reads out why.
    button("Approve proposal").focus();
    expect(document.activeElement).toBe(button("Approve proposal"));
    expect(writes).toEqual([]);

    press("Read proposal");
    await waitFor(() => expect(isDisabled("Approve proposal")).toBe(false));
    expect(approvalHint()).toContain("can be approved");
    expect(button("Approve proposal").getAttribute("data-agent-confirm")).toContain(PROPOSAL);
    press("Approve proposal");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toMatchObject({
      path: `/operator/identity/merge-proposals/${PROPOSAL}/approve`,
      body: { reason_class: "same-human-evidence", expected_payload_digest: DIGEST },
    });
  });

  it("needs the proposal read again after its digest changed", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", PROPOSAL);
    press("Read proposal");
    await waitFor(() => expect(isDisabled("Approve proposal")).toBe(false));
    // Putting the same digest back is not reading it.
    for (const digest of [`sha256:${"d".repeat(64)}`, DIGEST]) {
      type("Expected payload digest", digest);
      expect(isDisabled("Approve proposal")).toBe(true);
      expect(approvalHint()).toContain("read it again");
      press("Approve proposal");
    }
    expect(writes).toEqual([]);
    press("Read proposal");
    await waitFor(() => expect(isDisabled("Approve proposal")).toBe(false));
  });

  it("does not approve what was read before when reading it again fails", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", PROPOSAL);
    press("Read proposal");
    await waitFor(() => expect(isDisabled("Approve proposal")).toBe(false));
    refusals = [{ target: `/operator/identity/merge-proposals/${PROPOSAL}`, status: 503 }];
    press("Read proposal");
    await waitFor(() => expect(refusals).toHaveLength(0));
    await waitFor(() => expect(isDisabled("Read proposal")).toBe(false));
    expect(isDisabled("Approve proposal")).toBe(true);
    expect(approvalHint()).toContain("read the proposal first");
    press("Approve proposal");
    expect(writes).toEqual([]);
  });

  it("does not approve when the answer names another proposal", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", OTHER);
    press("Read proposal");
    await screen.findByText(new RegExp(PROPOSAL));
    expect(isDisabled("Approve proposal")).toBe(true);
  });

  it("forgets the digest when another proposal is named", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", PROPOSAL);
    press("Read proposal");
    await waitFor(() => expect(isDisabled("Approve proposal")).toBe(false));
    type("Proposal ID", "c".repeat(64));
    expect(isDisabled("Approve proposal")).toBe(true);

    type("Proposal ID", PROPOSAL);
    press("Read proposal");
    await waitFor(() => expect(isDisabled("Approve proposal")).toBe(false));
    await choose("Proposal type", "Split proposal");
    expect(isDisabled("Approve proposal")).toBe(true);
  });

  it("tells who a split leaves without a sign-in before it can be approved", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", PROPOSAL);
    press("Read proposal");
    await waitFor(() => expect(isDisabled("Approve proposal")).toBe(false));
    expect(screen.queryByText(/without any sign-in/)).toBeNull();
    expect(button("Approve proposal").getAttribute("data-agent-confirm")).not.toContain("sign-in");

    await choose("Proposal type", "Split proposal");
    press("Read proposal");
    const notice = await screen.findByText(/without any sign-in/);
    expect(notice.parentElement?.textContent).toContain("subject-sam");
    expect(button("Approve proposal").getAttribute("data-agent-confirm")).toContain(
      "leaving subject-sam without any sign-in",
    );
  });

  it("tells who came back since the merge that a split repairs", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    await choose("Proposal type", "Split proposal");
    type("Proposal ID", PROPOSAL);
    press("Read proposal");
    const notice = (await screen.findByText(/came back since this merge/)).parentElement;
    expect(notice?.textContent).toContain("subject-kim");
    expect(button("Approve proposal").getAttribute("data-agent-confirm")).toContain(
      "after a return of subject-kim",
    );
  });

  it("tells what a split gives back and what a link keeps closed", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    await choose("Proposal type", "Split proposal");
    type("Proposal ID", LEFT_OUT);
    press("Read proposal");
    const back = (await screen.findByText(/work again after this split/)).parentElement;
    expect(back?.textContent).toContain("binding-0002");
    const closed = screen.getByText(/own sign-in stays ended for/).parentElement;
    expect(closed?.textContent).toContain("mem-linked");
    expect(closed?.textContent).toContain("stays out");
    const confirm = button("Approve proposal").getAttribute("data-agent-confirm");
    expect(confirm).toContain("giving back binding-0002");
    expect(confirm).toContain("keeping the application's sign-in ended for mem-linked");
  });

  it("tells which sign-ins a merge leaves out", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", LEFT_OUT);
    press("Read proposal");
    const notice = (await screen.findByText(/leaves out sign-ins/)).parentElement;
    expect(notice?.textContent).toContain("binding-0001");
    expect(notice?.textContent).toContain("stay closed");
    expect(button("Approve proposal").getAttribute("data-agent-confirm")).toContain(
      "leaving out binding-0001",
    );
  });

  it("tells who gets no account back and which memberships stay undecided", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    await choose("Proposal type", "Split proposal");
    type("Proposal ID", OTHER);
    press("Read proposal");
    const lost = (await screen.findByText(/does not get their account back/)).parentElement;
    expect(lost?.textContent).toContain("subject-sam");
    expect(lost?.textContent).toContain("cannot be undone again");
    const held = screen.getByText(/marked ambiguous/).parentElement;
    expect(held?.textContent).toContain("mem-owner, mem-merged.");
    expect(held?.textContent).toContain("its sign-ins are held");
    expect(screen.queryByText(/without any sign-in/)).toBeNull();
    const confirm = button("Approve proposal").getAttribute("data-agent-confirm");
    expect(confirm).toContain("giving subject-sam no account back for good");
    expect(confirm).toContain("leaving the owner of mem-owner, mem-merged undecided");
  });

  it("drops the digest of a proposal that is no longer named when it arrives", async () => {
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", PROPOSAL);
    let arrive = () => {};
    const answer = fetch;
    vi.stubGlobal("fetch", async (target: string, init?: RequestInit) => {
      await new Promise<void>((resolve) => {
        arrive = resolve;
      });
      return answer(target, init);
    });
    press("Read proposal");
    type("Proposal ID", "c".repeat(64));
    arrive();
    await waitFor(() => expect(isDisabled("Read proposal")).toBe(false));
    expect(screen.getByLabelText<HTMLInputElement>("Expected payload digest").value).toBe("");
    expect(isDisabled("Approve proposal")).toBe(true);
  });

  it("needs a reason to refuse a proposal or complete a recovery, and sends it", async () => {
    await openTab("Identity & Recovery");
    type("Proposal ID", PROPOSAL);
    type("Canonical person ID", "subject-one");
    expect(isDisabled("Refuse proposal")).toBe(true);
    expect(isDisabled("Complete recovery")).toBe(true);
    type("Reason class", "insufficient-evidence");
    press("Refuse proposal");
    await waitFor(() => expect(writes).toHaveLength(1));
    await waitFor(() => expect(isDisabled("Complete recovery")).toBe(false));
    expect(button("Complete recovery").hasAttribute("data-agent-confirm")).toBe(true);
    press("Complete recovery");
    await waitFor(() => expect(writes).toHaveLength(2));
    for (const { body } of writes) expect(body.reason_class).toBe("insufficient-evidence");
  });
});

describe("client lifecycle", () => {
  it("sends the epochs of the listed client and no key when disabling authority", async () => {
    await openTab("Onboarding & Clients");
    type("Client ID", "client-one");
    expect(isDisabled("Apply client lifecycle action")).toBe(true);
    press("Refresh registrations, clients & operations");
    await screen.findByText("Current epochs: client 4, key 7, grant 5.");
    type("New Key ID (for rotate-key)", "key-two");
    type("New Verifying Key (base64url)", "A".repeat(43));
    await waitFor(() => expect(isDisabled("Apply client lifecycle action")).toBe(false));
    press("Apply client lifecycle action");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0].body).toMatchObject({
      action: "rotate-key",
      expected_client_epoch: 4,
      expected_key_epoch: 7,
      expected_grant_epoch: 5,
      key_id: "key-two",
    });

    await choose("Lifecycle action", "disable-authority");
    await waitFor(() => expect(isDisabled("Apply client lifecycle action")).toBe(false));
    expect(button("Apply client lifecycle action").getAttribute("data-agent-confirm")).toBe(
      "Applies client lifecycle action disable-authority on client-one",
    );
    press("Apply client lifecycle action");
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[1].body.action).toBe("disable-authority");
    expect(writes[1].body).not.toHaveProperty("key_id");
    expect(writes[1].body).not.toHaveProperty("verifying_key");
  });
});

describe("client access", () => {
  const list = (renewal_due: boolean) => {
    REPLIES["/operator/clients"] = { clients: [{ ...CLIENT, renewal_due }] };
  };
  afterEach(() => list(false));

  it("shows when access ends and offers to renew it only when that is due", async () => {
    await openTab("Onboarding & Clients");
    press("Refresh registrations, clients & operations");
    await screen.findByText(/access ends 2027-01-15/);
    expect(screen.queryByRole("button", { name: "Renew access of client-one" })).toBeNull();

    list(true);
    await waitFor(() =>
      expect(isDisabled("Refresh registrations, clients & operations")).toBe(false),
    );
    press("Refresh registrations, clients & operations");
    await screen.findByRole("button", { name: "Renew access of client-one" });
    await waitFor(() => expect(isDisabled("Renew access of client-one")).toBe(false));
    press("Renew access of client-one");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toMatchObject({
      path: "/operator/clients/client-one/lifecycle",
      body: {
        action: "renew-access",
        expected_client_epoch: 4,
        expected_key_epoch: 7,
        expected_grant_epoch: 5,
      },
    });
    expect(writes[0].body).not.toHaveProperty("key_id");
  });
});

describe("application lifecycle", () => {
  const list = (application_state: string, application_lifecycle_version = "1") => {
    REPLIES["/operator/clients"] = {
      clients: [{ ...CLIENT, application_state, application_lifecycle_version }],
    };
  };
  afterEach(() => {
    REPLIES["/operator/clients"] = { clients: [CLIENT] };
  });

  it("retries only the observed lifecycle and checks the refreshed state", async () => {
    const target = "/operator/applications/app-alpha/lifecycle";
    refusals = [{ target, status: 503 }, { target, status: 503 }];
    list("active");
    await openTab("Onboarding & Clients");
    const refresh = "Refresh registrations, clients & operations";
    const suspend = "Suspend app-alpha";
    press(refresh);
    await screen.findByRole("button", { name: suspend });
    for (const count of [1, 2]) {
      await waitFor(() => expect(isDisabled(suspend)).toBe(false));
      press(suspend);
      await waitFor(() => expect(writes).toHaveLength(count));
    }
    expect(writes[1].body).toEqual(writes[0].body);

    // Another operator suspended and reactivated it before the next refresh.
    list("active", "3");
    await waitFor(() => expect(isDisabled(refresh)).toBe(false));
    press(refresh);
    await waitFor(() => expect(isDisabled(suspend)).toBe(false));
    press(suspend);
    await waitFor(() => expect(writes).toHaveLength(3));
    expect(writes[2].body.idempotency_key).not.toBe(writes[0].body.idempotency_key);
    await screen.findByText(/Could not confirm that app-alpha is suspended/);
    expect(screen.queryByText(/submitted/)).toBeNull();
  });

  it("suspends an active application and reactivates a suspended one", async () => {
    list("active");
    await openTab("Onboarding & Clients");
    press("Refresh registrations, clients & operations");
    await screen.findByRole("button", { name: "Suspend app-alpha" });
    await waitFor(() => expect(isDisabled("Suspend app-alpha")).toBe(false));
    expect(screen.queryByRole("button", { name: "Reactivate app-alpha" })).toBeNull();
    expect(button("Suspend app-alpha").getAttribute("data-agent-confirm")).toContain("app-alpha");
    list("suspended");
    press("Suspend app-alpha");
    await screen.findByText(/application suspended/);
    await waitFor(() => expect(isDisabled("Reactivate app-alpha")).toBe(false));
    press("Reactivate app-alpha");
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes.map((write) => [write.path, write.body.action])).toEqual([
      ["/operator/applications/app-alpha/lifecycle", "suspend"],
      ["/operator/applications/app-alpha/lifecycle", "reactivate"],
    ]);
    expect(writes[0].body.idempotency_key).not.toBe(writes[1].body.idempotency_key);
    expect(Object.keys(writes[0].body).sort()).toEqual([
      "action",
      "created_at_unix_seconds",
      "idempotency_key",
    ]);
  });
});

describe("registration decisions", () => {
  it("cannot refuse without a reason", async () => {
    await openTab("Onboarding & Clients");
    press("Refresh registrations, clients & operations");
    await screen.findByRole("button", { name: "Refuse 11111111" });
    expect(isDisabled("Refuse 11111111")).toBe(true);
    type(/^Decision reason/, "duplicate request");
    expect(isDisabled("Refuse 11111111")).toBe(false);
    press("Refuse 11111111");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0].body.reason).toBe("duplicate request");
  });
});

describe("recent operations", () => {
  it("names what each operation was about", async () => {
    await openTab("Onboarding & Clients");
    press("Refresh registrations, clients & operations");
    const row = (await screen.findByRole("button", { name: "Check 01234567" })).closest("tr");
    expect(row?.textContent).toContain("client-one");
  });
});

describe("lost answers", () => {
  it("repeats an approval with the same key and creation time, and only then", async () => {
    const path = `/operator/identity/merge-proposals/${PROPOSAL}/approve`;
    refusals = [{ target: path, status: 503 }];
    await openTab("Identity & Recovery");
    type("Reason class", "same-human-evidence");
    type("Proposal ID", PROPOSAL);
    press("Read proposal");
    for (let count = 1; count <= 3; count += 1) {
      await waitFor(() => expect(isDisabled("Approve proposal")).toBe(false));
      press("Approve proposal");
      await waitFor(() => expect(writes).toHaveLength(count));
      vi.setSystemTime(Date.now() + 5000);
    }
    vi.useRealTimers();
    const [first, again, next] = writes.map(({ body }) => body);
    expect(first.created_at_unix_seconds).toBeTypeOf("number");
    expect(again).toEqual(first);
    expect(next.idempotency_key).not.toBe(first.idempotency_key);
  });
});

describe("operator session", () => {
  const signedOut = (sso: boolean) => ({
    target: "/operator/session",
    status: 401,
    body: { code: "invalid-token", sso_available: sso },
  });

  it("asks to sign in again when the session has ended", async () => {
    render(<OperatorApp />);
    await screen.findByText("Session active");
    refusals = [
      { target: "/operator/status", status: 401, body: { code: "invalid-token" } },
      signedOut(false),
    ];
    press("Refresh system overview");
    await screen.findByRole("button", { name: "Unlock operator session" });
  });

  it.each([true, false])("offers OIDC sign-in only where it is set up (%s)", async (sso) => {
    refusals = [signedOut(sso)];
    render(<OperatorApp />);
    await screen.findByRole("button", { name: "Unlock operator session" });
    if (sso) await screen.findByRole("link", { name: "Sign in with OIDC" });
    else expect(screen.queryByRole("link", { name: "Sign in with OIDC" })).toBeNull();
  });
});
