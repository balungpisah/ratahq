import { readFileSync } from "node:fs";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AgentConfirmDialog, pageAgent } from "../lib/agent-bridge";
import { MADE_WHEN_SENT } from "../lib/confirmed-request";
import { Button } from "../lib/ui";
import { ConsumerApp } from "../surfaces/consumer/ConsumerApp";
import { MeApp } from "../surfaces/me/MeApp";
import { OperatorApp } from "../surfaces/operator/OperatorApp";

const SEED = "A".repeat(43);
const GRANT = "owner-grant-one";
const example = (name: string) =>
  JSON.parse(
    readFileSync(`../api/production-consumer-v1/fixtures/positive/${name}.json`, "utf8"),
  );
const { content: recordContent } = example("evidence-record-request-event").record.wire;
const { content: transitionContent } = example("evidence-transition-request").transition;
const event = (kind: string, more: Record<string, string> = {}) =>
  JSON.stringify({ event: { kind, target_claim_id: "claim-7", ...more } });

let writes: Array<{ path: string; body: Record<string, unknown> }>;
let replies: Record<string, unknown>;

beforeEach(() => {
  writes = [];
  replies = {
    "/consumer/config": { token_audience: "https://api.example/api/v1/token" },
    "/consumer/verify": { scope: [] },
  };
  // jsdom has no animations, which the tab panels and the dialog wait for.
  Element.prototype.getAnimations = () => [];
  vi.stubGlobal("nobleEd25519", { sign: async () => new Uint8Array(64) });
  vi.stubGlobal("fetch", async (target: string, init?: RequestInit) => {
    if (init?.method === "POST") {
      writes.push({ path: target, body: JSON.parse(String(init.body ?? "null")) });
    }
    return new Response(JSON.stringify(replies[target] ?? {}), {
      status: 200,
      headers: { "content-type": "application/json" },
    });
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const type = (label: string, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });
const openTab = (name: string) => fireEvent.click(screen.getByRole("tab", { name }));

/** An agent presses `name`; resolves once the person is asked. */
async function agentPresses(name: string) {
  act(() => {
    void pageAgent.act({ steps: [{ ref: name, action: "press" }] });
  });
  return question();
}

async function question() {
  const dialog = await screen.findByRole("alertdialog");
  const shown = dialog.querySelector("pre")?.textContent ?? "";
  const [line, ...body] = shown.split("\n");
  return {
    text: dialog.textContent ?? "",
    path: line.replace("POST ", ""),
    body: body.length > 0 ? JSON.parse(body.join("\n")) : null,
    answer: (button: "Approve action" | "Cancel") =>
      fireEvent.click(within(dialog).getByRole("button", { name: button })),
  };
}

function expectSent(sent: unknown, shown: unknown) {
  if (shown === MADE_WHEN_SENT) {
    expect(sent).toMatch(/./);
  } else if (shown !== null && typeof shown === "object") {
    const fields = shown as Record<string, unknown>;
    expect(Object.keys(sent as object).sort()).toEqual(Object.keys(fields).sort());
    for (const key of Object.keys(fields)) {
      expectSent((sent as Record<string, unknown>)[key], fields[key]);
    }
  } else {
    expect(sent).toBe(shown);
  }
}

async function unlockConsumer() {
  render(<ConsumerApp />);
  type(
    "Or paste credential JSON",
    JSON.stringify({ client_id: "client-one", key_id: "key-one", seed: SEED }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Unlock & verify credential" }));
  await screen.findByText("Unlocked · client-one");
  writes = [];
}

describe("consumer console", () => {
  it("names the lifecycle kind that is sent", async () => {
    await unlockConsumer();
    type("Lifecycle event JSON", event("Revocation"));
    const asked = await agentPresses("Submit lifecycle event");
    expect(asked.text).toContain("Revocation");
    expect(asked.text).toContain("claim-7");
    expect(asked.text).not.toContain("Dispute");
    asked.answer("Approve action");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0].body.event).toEqual({
      event: { kind: "Revocation", target_claim_id: "claim-7" },
    });
  });

  it("writes the chosen lifecycle kind into the event that is sent", async () => {
    await unlockConsumer();
    type("Lifecycle event JSON", event("Dispute"));
    fireEvent.click(screen.getByRole("combobox", { name: "Lifecycle kind" }));
    fireEvent.click(await screen.findByRole("option", { name: "Withdrawal" }));
    fireEvent.click(screen.getByRole("button", { name: "Submit lifecycle event" }));
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0].body.event).toEqual({
      event: { kind: "Withdrawal", target_claim_id: "claim-7" },
    });
  });

  it("sends what was shown when the page changes before the answer", async () => {
    await unlockConsumer();
    type("Lifecycle event JSON", event("Dispute", { reason: "shown" }));
    const asked = await agentPresses("Submit lifecycle event");
    type("Lifecycle event JSON", event("Dispute", { reason: "changed later" }));
    asked.answer("Approve action");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0].body.event).toEqual(asked.body.event);
    expect(JSON.stringify(writes[0].body)).toContain("shown");

    // The next press is the person's own, and sends what the page holds now.
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    fireEvent.click(await screen.findByRole("button", { name: "Submit lifecycle event" }));
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(JSON.stringify(writes[1].body)).toContain("changed later");
  });

  it("asks again when the action itself changes before the answer", async () => {
    await unlockConsumer();
    type("Lifecycle event JSON", event("Dispute"));
    const first = await agentPresses("Submit lifecycle event");
    type("Lifecycle event JSON", event("Revocation"));
    first.answer("Approve action");
    await screen.findByText(/^Submits a "Revocation" lifecycle event/, { selector: "p, div" });
    expect(writes).toEqual([]);
    const second = await question();
    second.answer("Approve action");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0].body.event).toEqual(second.body.event);
  });

  it.each([
    ["Submit typed claim", null, "Typed claim JSON", { signal_type: "sig/v1", subject: "s-1" }],
    ["Submit lifecycle event", null, "Lifecycle event JSON", JSON.parse(event("Expiry"))],
    ["Sign & submit evidence record", "Evidence Intake", "Evidence record draft JSON", { content: recordContent }],
    [
      "Sign & submit evidence record",
      "Evidence Intake",
      "Evidence record draft JSON",
      { signature_hex: "00", record: { kind: "outcome", wire: {} } },
    ],
    ["Sign & submit evidence transition", "Evidence Intake", "Evidence transition draft JSON", { content: transitionContent }],
    ["Register grant", "Passport & Trust Opinion", "Grant registration body JSON", { recipient: "r-1" }],
    ["Enrol membership", "Memberships", "Account reference (account_ref)", "local-user-1"],
  ])("shows the person the request behind %s", async (name, tab, field, input) => {
    await unlockConsumer();
    if (tab) openTab(tab);
    if (name === "Register grant") type("Grant ID", GRANT);
    type(field, typeof input === "string" ? input : JSON.stringify(input));
    const asked = await agentPresses(name);
    asked.answer("Approve action");
    await waitFor(() => expect(writes).toHaveLength(1));
    const [{ path, body }] = writes;
    expect(asked.path).toBe(path);

    // Signatures and digests are made while sending; everything else must be what was shown.
    expectSent(body, asked.body);
    expect(JSON.stringify(body)).not.toContain(MADE_WHEN_SENT);
    if (name.includes("record") && "signature_hex" in (input as object)) {
      expect(asked.text).toContain('kind "outcome"');
    }
  });
});

describe("other surfaces", () => {
  it("operator: shows the application and the recovery that are sent", async () => {
    replies["/operator/session"] = { csrf_token: "csrf" };
    render(<OperatorApp />);
    await screen.findByText("Session active");
    openTab("Onboarding & Clients");
    type("Application ID", "app-gamma");
    const onboard = await agentPresses("Onboard application");
    expect(onboard.text).toContain("app-gamma");
    onboard.answer("Approve action");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toEqual({ path: onboard.path, body: onboard.body });
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());

    openTab("Identity & Recovery");
    type("Canonical person ID", "person-one");
    type("Reason class", "verified");
    const recovery = await agentPresses("Complete recovery");
    expect(recovery.text).toContain("person-one");
    recovery.answer("Cancel");
    expect(writes).toHaveLength(1);
  });

  it("operator: names the client whose access is renewed, and sends what was shown", async () => {
    replies["/operator/session"] = { csrf_token: "csrf" };
    replies["/operator/clients"] = {
      clients: ["client-one", "client-two"].map((client_id) => ({
        client_id,
        client_epoch: 4,
        key_epoch: 7,
        grant_epoch: 5,
        access_ends_at_unix_seconds: 1_800_000_000,
        renewal_due: true,
      })),
    };
    render(<OperatorApp />);
    await screen.findByText("Session active");
    openTab("Onboarding & Clients");
    fireEvent.click(
      screen.getByRole("button", { name: "Refresh registrations, clients & operations" }),
    );
    await screen.findByRole("button", { name: "Renew access of client-two" });
    const renewal = await agentPresses("Renew access of client-two");
    expect(renewal.text).toContain("Renews the access of client-two for one more year");
    expect(renewal.path).toBe("/operator/clients/client-two/lifecycle");
    renewal.answer("Approve action");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toEqual({ path: renewal.path, body: renewal.body });
  });

  it("me: says so when a protected action only starts a new sign-in", async () => {
    replies["/api/v1/subject/session"] = {
      class: "ordinary",
      application: "app",
      csrf_token: "csrf",
      absolute_expires_at_unix_seconds: 2_000_000_000,
    };
    replies["/api/v1/subject/bindings"] = {
      // Two accounts at one provider: the question must still say which one.
      bindings: ["b-1", "b-2"].map((binding_ref) => ({
        binding_ref,
        issuer: "https://id.example",
        unlink_consequence: "none",
      })),
    };
    render(<MeApp />);
    await screen.findByText("Signed in");
    openTab("Memberships & Claim Link");
    const { ref } = pageAgent.snapshot().find((item) => item.label === "Remove https://id.example")!;
    const asked = await agentPresses(ref);
    expect(asked.text).toContain("b-1");
    expect(asked.text).toContain("sign in again first");
    expect(asked.path).toBe("/api/v1/subject/step-up");
    asked.answer("Approve action");
    await waitFor(() => expect(writes).toHaveLength(1));
    expect(writes[0]).toEqual({ path: asked.path, body: asked.body });
  });

  it.each([
    [null, "Confirm to remove Phone", /passkey first; it does not yet remove passkey passkey-1, "Phone"/, "passkeys/confirmation/start"],
    ["remove-passkey", "Remove Phone", /^Removes passkey passkey-1, "Phone", in 72 hours/, "passkeys/passkey-1/removal"],
    ["remove-passkey", "Remove Tablet", /^Records your request to remove passkey passkey-3, "Tablet", set to be removed on/, "passkeys/passkey-3/removal"],
    [null, "Sign in to keep Tablet", /sign in again first; it does not yet cancel the removal of passkey passkey-3/, "step-up"],
    ["cancel-passkey-removal", "Keep Tablet", /^Cancels the removal of passkey passkey-3/, "passkeys/passkey-3/removal/cancel"],
    [null, "Confirm to add another passkey", /passkey first; it does not yet add a passkey/, "passkeys/confirmation/start"],
    ["add-passkey", "Create passkey", /^Makes passkey "Watch" on this device/, "passkeys"],
  ])("me: confirmed for %s, %s says what that press does", async (step_up_action, name, says, path) => {
    replies["/api/v1/subject/session"] = {
      class: "ordinary",
      application: "app",
      csrf_token: "csrf",
      absolute_expires_at_unix_seconds: 2_000_000_000,
      step_up_action,
      step_up_expires_at_unix_seconds: 2_000_000_000,
    };
    const passkey = (id: string, called: string, more = {}) => ({
      passkey: id,
      name: called,
      added_at_unix_seconds: 1_700_000_000,
      manages_from_unix_seconds: 1_700_000_000,
      synced: false,
      ...more,
    });
    replies["/api/v1/subject/passkeys"] = {
      passkeys: [
        passkey("passkey-1", "Phone"),
        passkey("passkey-2", "Laptop"),
        passkey("passkey-3", "Tablet", { removal_effective_at_unix_seconds: 1_900_000_000 }),
      ],
    };
    render(<MeApp />);
    await screen.findByText("Signed in");
    openTab("Memberships & Claim Link");
    await screen.findByText("Phone");
    if (name === "Create passkey") type("Name of the new passkey", "Watch");
    const mark = screen.getByRole("button", { name }).getAttribute("data-agent-confirm");
    expect(mark).toMatch(says);
    const asked = await agentPresses(name);
    expect(asked.text).toContain(mark);
    expect(asked.path).toBe(`/api/v1/subject/${path}`);
    asked.answer("Cancel");
    expect(writes).toEqual([]);
  });

  it("me and operator: stay up while an id cannot be encoded", async () => {
    replies["/operator/session"] = { csrf_token: "csrf" };
    render(<MeApp />);
    openTab("Contest a Record");
    type("Claim ID to contest", "claim-\ud800");
    expect(screen.getByLabelText("Claim ID to contest")).toBeTruthy();
    cleanup();
    render(<OperatorApp />);
    await screen.findByText("Session active");
    openTab("Identity & Recovery");
    type("Canonical person ID", "\ud800");
    type("Proposal ID", "\ud800");
    expect(screen.getByLabelText("Proposal ID")).toBeTruthy();
  });

  it("me: keeps the claim token out of what an agent can read", async () => {
    replies["/api/v1/subject/session"] = {
      class: "ordinary",
      application: "app",
      step_up_action: "link-account",
      step_up_expires_at_unix_seconds: 2_000_000_000,
      csrf_token: "csrf",
      absolute_expires_at_unix_seconds: 2_000_000_000,
    };
    replies["/api/v1/subject/passkeys"] = example("subject-passkeys-response");
    replies["/api/v1/subject/claims/preview"] = example("subject-claim-preview-response");
    render(<MeApp />);
    await screen.findByText("Signed in");
    openTab("Memberships & Claim Link");
    type("Claim link token", "token-private");
    fireEvent.click(screen.getByRole("button", { name: "Check claim link" }));
    await screen.findByText(/Linking your account at/);
    writes = [];
    const asked = await agentPresses("Link this account");
    // The page does not know which account that confirmation was for, so it asks again.
    expect(asked.text).toMatch(/Asks for your passkey first; it does not yet link your account at/);
    expect(asked.body).toEqual({ action: "link-account", claim_token: "token-private" });
    expect(JSON.stringify(pageAgent.snapshot())).not.toContain("token-private");
    asked.answer("Cancel");
    expect(writes).toEqual([]);
  });
});

it("refuses an agent when no single request stands behind the mark", async () => {
  const pressed = vi.fn();
  render(
    <>
      <Button data-agent-confirm="Does something" onPress={pressed}>
        Unclear
      </Button>
      <AgentConfirmDialog />
    </>,
  );
  const result = await pageAgent.act({ steps: [{ ref: "Unclear", action: "press" }] });
  expect(result.ok).toBe(false);
  expect(pressed).not.toHaveBeenCalled();
  expect(screen.queryByRole("alertdialog")).toBeNull();
});
