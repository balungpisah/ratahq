import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { MeApp } from "../surfaces/me/MeApp";

const SUBJECT = "/api/v1/subject";
const OWN = "0".repeat(32);
const SHOP = "1".repeat(32);
const CLUB = "2".repeat(32);

const permission = (grant_id: string, recipient: string) => ({
  grant_id,
  subject: SHOP,
  purpose: "living_record",
  recipient,
  period_starts_at_unix_seconds: 1,
  period_ends_at_unix_seconds: 2,
  registered_at_unix_seconds: 1,
});
const account = (application: string, membership_handle: string) => ({
  application,
  membership_handle,
  state: "active",
  current_session: membership_handle === OWN,
  linked: membership_handle !== OWN,
  permissions: [] as unknown[],
  permissions_elsewhere: [] as unknown[],
});

let accounts: ReturnType<typeof account>[];
let session: Record<string, unknown>;
let writes: Array<{ path: string; body: Record<string, unknown> | undefined }>;
let reads: string[];
/** The leaves that a returned person found begun. */
let leaves: Array<{ application: string; membership_handle: string }>;
/** The account whose record the last confirmation opened. */
let opened: string | null;
let refusal: Record<string, unknown> | null;
/** More claims about the person's own account. */
let more: Array<Record<string, unknown>>;
/** How long a confirmation holds, in seconds. */
let holds: number;
/** The sign-in methods of the session's account. */
let methods: Array<Record<string, unknown>>;
/** What the service says now that unlinking the account at shop ends. */
let preview: Record<string, unknown>;

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });

function read(path: string): Response {
  reads.push(path);
  const url = new URL(path, "https://me.example");
  const about = url.searchParams.get("account");
  if (url.pathname === `${SUBJECT}/session`) return json(session);
  if (url.pathname === `${SUBJECT}/accounts`) return json({ accounts });
  if (url.pathname === `${SUBJECT}/bindings`) return json({ bindings: methods });
  if (url.pathname === `${SUBJECT}/open-leaves`) return json({ leaves });
  if (url.pathname === `${SUBJECT}/passkeys`) {
    const phone = { passkey: "p-1", name: "Phone", added_at_unix_seconds: 1, synced: true };
    return json({ passkeys: [{ ...phone, manages_from_unix_seconds: 1 }] });
  }
  if (url.pathname === `${SUBJECT}/record`) {
    if (about && about !== opened) return json({ code: "subject-step-up-required" }, 401);
    const claim = {
      claim_id: `claim-${about ?? "own"}`,
      signal_type: "test:affirmation/v1",
      state: "active",
      contest_path: "contest",
    };
    return json({
      memberships: [
        {
          application: about ? "shop" : "ratahq",
          membership_handle: about ?? OWN,
          state: "active",
          projection: { claims: about ? [claim] : [claim, ...more] },
        },
      ],
    });
  }
  if (url.pathname.endsWith("/unlink")) {
    return "code" in preview ? json(preview, 409) : json(preview);
  }
  return json({});
}

function write(path: string, init: RequestInit): Response {
  const body = init.body ? JSON.parse(String(init.body)) : undefined;
  writes.push({ path, body });
  if (path.endsWith("/confirmation/start")) {
    session.step_up_action = body.action;
    session.step_up_account = body.account;
    session.step_up_expires_at_unix_seconds = Math.floor(Date.now() / 1000) + holds;
    if (body.action === "open-account") opened = body.account;
    return json({ ceremony: "c-1", options: { publicKey: { challenge: "AQ" } } });
  }
  if (refusal && !path.includes("/passkeys/")) return json(refusal, 409);
  return json({ result: {} });
}

beforeEach(() => {
  writes = [];
  reads = [];
  leaves = [];
  opened = null;
  refusal = null;
  more = [];
  holds = 300;
  methods = [];
  preview = {
    application: "shop",
    membership_handle: SHOP,
    application_sign_in_opens: true,
    permissions_end: [
      { application: "shop", membership_handle: SHOP, permission: permission("g-1", "club") },
      { application: "ratahq", membership_handle: OWN, permission: permission("g-2", "shop") },
    ],
    consequence: "seen-1",
  };
  accounts = [account("ratahq", OWN), account("shop", SHOP), account("club", CLUB)];
  session = {
    application: "ratahq",
    membership_handle: OWN,
    class: "ordinary",
    csrf_token: "csrf-1",
    absolute_expires_at_unix_seconds: 1_900_000_000,
  };
  Element.prototype.getAnimations = () => [];
  vi.stubGlobal("fetch", async (path: string, init?: RequestInit) =>
    init?.method === "POST" ? write(path, init) : read(path),
  );
  class FakeCredential {
    toJSON() {
      return { id: "AQ" };
    }
    static parseRequestOptionsFromJSON = (options: unknown) => options;
    static parseCreationOptionsFromJSON = (options: unknown) => options;
  }
  vi.stubGlobal("PublicKeyCredential", FakeCredential);
  const device = async () => new FakeCredential();
  Object.defineProperty(navigator, "credentials", {
    configurable: true,
    value: { get: device, create: device },
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const last = () => writes[writes.length - 1];
const settle = () => new Promise((resolve) => setTimeout(resolve, 60));
async function choose(label: string, option: string) {
  const box = screen.getByRole("combobox", { name: label });
  fireEvent.pointerDown(box);
  fireEvent.mouseDown(box);
  fireEvent.click(box);
  const one = await screen.findByRole("option", { name: option });
  await settle();
  fireEvent.pointerDown(one);
  fireEvent.mouseDown(one);
  fireEvent.pointerUp(one);
  fireEvent.mouseUp(one);
  fireEvent.click(one);
  await settle();
}
async function openTab(name: RegExp) {
  render(<MeApp />);
  await screen.findByText("Signed in");
  fireEvent.click(screen.getByRole("tab", { name }));
}

describe("Linked accounts on the person's page", () => {
  it("shows a product sign-in nothing about other accounts", async () => {
    accounts = [{ ...account("shop", SHOP), current_session: true, linked: false }];
    session = { ...session, application: "shop", membership_handle: SHOP };
    await openTab(/Memberships/);
    await screen.findByText("Connected Sign-In Methods");
    expect(screen.queryByText("Your Accounts")).toBeNull();
  });

  it("offers to contest a final claim and still says what was disputed", async () => {
    const claim = { signal_type: "test:affirmation/v1", contest_path: "contest" };
    more = [
      { ...claim, claim_id: "final-one", state: "final", finalized: true, disputed: false },
      { ...claim, claim_id: "taken-back", state: "withdrawn", finalized: false, disputed: true },
      { ...claim, claim_id: "open-dispute", state: "disputed", finalized: true, disputed: true },
    ];
    await openTab(/My Record/);
    await screen.findByText("final-one");
    press("Contest claim final-on");
    await waitFor(() => expect(last().path).toContain("final-one/contest"));
    expect(screen.queryByRole("button", { name: "Contest claim taken-ba" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Contest claim open-dis" })).toBeNull();
    expect(screen.getAllByText("Was disputed")).toHaveLength(1);
  });

  it("opens the record of one account after a confirmation that names it", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    press("Open shop");
    await screen.findByText(/The record of this account is open/);
    expect(writes[0].body).toEqual({ action: "open-account", account: SHOP });
    fireEvent.click(screen.getByRole("tab", { name: /My Record/ }));
    press(`Contest claim ${`claim-${SHOP}`.slice(0, 8)}`);
    await screen.findByText(/Dispute recorded/);
    expect(last().body).toMatchObject({ account: SHOP });
    press("Back to ratahq");
    await screen.findByText("claim-own");
    press("Contest claim claim-ow");
    await waitFor(() => expect(last().path).toContain("claim-own"));
    expect(last().body).not.toHaveProperty("account");
  });

  it("says before the unlink what ends, and confirms for that account only", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    press("See what unlinking shop ends");
    const said = await screen.findByRole("group", { name: "What unlinking does" });
    for (const text of [/g-1 on your account at shop/, /g-2 on your account at ratahq/]) {
      within(said).getByText(text);
    }
    within(said).getByText(/Whoever has the sign-in of shop can then read them/);
    press("Unlink shop");
    await screen.findByText(/You can now unlink this account/);
    expect(last().path).toBe(`${SUBJECT}/passkeys/confirmation`);
    expect(writes[0].body).toEqual({ action: "unlink-account", account: SHOP });
    press("Unlink shop");
    await screen.findByText("Your account at shop is unlinked.");
    expect(last()).toEqual({
      path: `${SUBJECT}/accounts/${SHOP}/unlink`,
      body: { consequence: "seen-1" },
    });
  });

  it("does not use a confirmation for one account on another", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    press("See what leaving shop ends");
    press("Leave shop");
    await screen.findByText(/^Confirmed/);
    press("See what leaving club ends");
    press("Leave club");
    await waitFor(() => expect(writes).toHaveLength(4));
    expect(writes[2].body).toEqual({ action: "leave", account: CLUB });
    await screen.findByText(/^Confirmed/);
    press("Leave club");
    await screen.findByText(/You left club/);
    expect(last().path).toBe(`${SUBJECT}/accounts/${CLUB}/leave`);
  });

  it("leaves RataHQ only with a decision for every linked account", async () => {
    // The product's own sign-in still opens the one at club, so nothing is asked about it.
    accounts[2].linked = false;
    await openTab(/Recovery Codes/);
    await screen.findByText(/Decide for each one/);
    screen.getByText(/An account you left stays closed/);
    expect(screen.queryByText("Your account at club")).toBeNull();
    press("Leave this membership");
    await screen.findByText(/^Confirmed/);
    const before = writes.length;
    press("Leave this membership");
    await screen.findByText(/Decide first what happens to your account at "shop"/);
    expect(writes).toHaveLength(before);
  });

  it("says before the first step of a leave that it is final and what else ends", async () => {
    accounts[1].permissions_elsewhere = [
      { application: "ratahq", membership_handle: OWN, permission: permission("g-2", "shop") },
    ];
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    expect(screen.queryByRole("button", { name: "Leave shop" })).toBeNull();
    press("See what leaving shop ends");
    const said = await screen.findByRole("group", { name: "What leaving does" });
    within(said).getByText(/closes for good/);
    within(said).getByText(/g-2 on your account at ratahq/);
    within(said).getByText(/unlink it instead/);
    expect(document.activeElement).toBe(said);
    within(said).getByRole("button", { name: "Leave shop" });
    cleanup();
    accounts[1].state = "leaving";
    await openTab(/Memberships/);
    await screen.findByText(/Finishing closes it for good/);
  });

  it("does not offer to leave a suspended account alone", async () => {
    accounts[1].state = "suspended";
    await openTab(/Memberships/);
    await screen.findByText(/is suspended/);
    expect(screen.queryByRole("button", { name: "See what leaving shop ends" })).toBeNull();
    screen.getByRole("button", { name: "See what unlinking shop ends" });
  });

  it("shows again what unlinking ends when that changed", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    press("See what unlinking shop ends");
    const said = await screen.findByRole("group", { name: "What unlinking does" });
    expect(document.activeElement).toBe(said);
    press("Unlink shop");
    await screen.findByText(/You can now unlink/);
    refusal = { code: "subject-confirmation-required" };
    preview = { ...preview, permissions_end: [], consequence: "seen-2" };
    press("Unlink shop");
    await screen.findByText(/Review it and confirm again/);
    await waitFor(() => expect(screen.queryByText(/g-2 on your account/)).toBeNull());
    refusal = null;
    press("Unlink shop");
    await screen.findByText("Your account at shop is unlinked.");
    expect(last().body).toEqual({ consequence: "seen-2" });
  });

  it("knows after a reload that the confirmation was for a linked account", async () => {
    accounts = [account("ratahq", OWN), { ...account("shop", SHOP), state: "leaving" }];
    session.step_up_action = "leave";
    session.step_up_account = SHOP;
    session.step_up_expires_at_unix_seconds = Math.floor(Date.now() / 1000) + 300;
    await openTab(/Recovery Codes/);
    press("Leave this membership");
    await waitFor(() => expect(writes.length).toBeGreaterThan(0));
    expect(writes[0]).toMatchObject({
      path: `${SUBJECT}/passkeys/confirmation/start`,
      body: { action: "leave" },
    });
    expect(writes[0].body).not.toHaveProperty("account");
  });

  it("says what stays only where it stays, and keeps a decision with its text", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    press("See what unlinking shop ends");
    await screen.findByText(/Apart from the permissions above, your RataHQ account/);
    fireEvent.click(screen.getByRole("tab", { name: /Recovery Codes/ }));
    await screen.findByText(/Decide for each one/);
    await choose("Your account at shop", "Unlink it first");
    const asked = () => screen.getByRole("group", { name: "Linked accounts when you leave" });
    within(asked()).getByText(/g-2 on your account at ratahq/);
    expect(within(asked()).queryByText(/stay as they are/)).toBeNull();
    // Another account is unlinked meanwhile: this decision is still there, and so is its text.
    fireEvent.click(screen.getByRole("tab", { name: /Memberships/ }));
    press("See what unlinking club ends");
    await screen.findByRole("button", { name: "Unlink club" });
    press("Unlink club");
    await screen.findByText(/You can now unlink/);
    press("Unlink club");
    await screen.findByText("Your account at club is unlinked.");
    fireEvent.click(screen.getByRole("tab", { name: /Recovery Codes/ }));
    within(asked()).getByText(/g-2 on your account at ratahq/);
    // Where the text cannot be read, nothing is decided.
    preview = { code: "subject-unlink-refused" };
    await choose("Your account at shop", "Leave it too");
    await choose("Your account at shop", "Unlink it first");
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Your account at shop" }).textContent).toContain(
        "Choose",
      ),
    );
  });

  it("puts the focus on the list when the account it was in is gone", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    press("See what unlinking shop ends");
    await screen.findByRole("group", { name: "What unlinking does" });
    press("Unlink shop");
    await screen.findByText(/You can now unlink/);
    accounts = accounts.filter((one) => one.application === "ratahq");
    screen.getByRole("button", { name: "Unlink shop" }).focus();
    press("Unlink shop");
    await screen.findByText("Your account at shop is unlinked.");
    expect(document.activeElement).toBe(screen.getByRole("group", { name: "Accounts and links" }));
  });

  it("only asks for decisions once the person has left RataHQ", async () => {
    session.class = "departure";
    accounts[0].state = "leaving";
    accounts[1].state = "leaving";
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    screen.getByText(/It closes together with your RataHQ account/);
    for (const name of [/^Finish leaving/, /^See what/, /^Open /]) {
      expect(screen.queryByRole("button", { name })).toBeNull();
    }
    fireEvent.click(screen.getByRole("tab", { name: /Recovery Codes/ }));
    await screen.findByRole("combobox", { name: "Your account at club" });
  });

  it("does not put a late answer for one account under another", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    press("Open shop");
    await screen.findByText(/The record of this account is open/);
    const plain = globalThis.fetch;
    let answer = () => {};
    const late = new Promise<void>((resolve) => (answer = resolve));
    vi.stubGlobal("fetch", async (path: string, init?: RequestInit) => {
      const got = await plain(path, init);
      if (path.includes(`/record?account=${SHOP}`)) await late;
      return got;
    });
    fireEvent.click(screen.getByRole("tab", { name: /My Record/ }));
    press(`Contest claim ${`claim-${SHOP}`.slice(0, 8)}`);
    await settle();
    press("Back to ratahq");
    await screen.findByText("claim-own");
    answer();
    await settle();
    expect(screen.queryByText(`claim-${SHOP}`)).toBeNull();
    screen.getByText("claim-own");
  });

  it("closes the record of a linked account when its confirmation ends", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Your Accounts");
    holds = 1;
    press("Open shop");
    await screen.findByText(/The record of this account is open/);
    fireEvent.click(screen.getByRole("tab", { name: /My Record/ }));
    await screen.findByText("Open shop again to see its record.", {}, { timeout: 3000 });
    expect(screen.queryByText(`claim-${SHOP}`)).toBeNull();
  });

  it("asks a returned person about a begun leave in one place only", async () => {
    accounts[1].state = "leaving";
    leaves = [{ application: "shop", membership_handle: SHOP }];
    await openTab(/Memberships/);
    await screen.findByText("Did You Want to Leave?");
    const shop = await screen.findByRole("group", { name: "shop" });
    await within(shop).findByText(/may not have been you/);
    expect(within(shop).queryByText(/You left this account/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Finish leaving shop" })).toBeNull();
    // A confirmation for that account alone is none for this decision.
    session.step_up_action = "leave";
    session.step_up_account = SHOP;
    session.step_up_expires_at_unix_seconds = Math.floor(Date.now() / 1000) + holds;
    cleanup();
    render(<MeApp />);
    await screen.findByRole("button", { name: "Confirm to stay in shop" });
  });

  it("says that a removed sign-in works again after a restore", async () => {
    const method = (binding_ref: string, issuer: string, removed_before_restore: boolean) => ({
      binding_ref,
      issuer,
      current_session: !removed_before_restore,
      removed_before_restore,
      unlink_consequence: "removes-one-sign-in",
    });
    methods = [
      method("b-1", "https://now.example", false),
      method("b-2", "https://removed.example", true),
    ];
    await openTab(/Memberships/);
    await screen.findByRole("button", { name: "Remove https://removed.example" });
    expect(screen.getAllByText("Works again")).toHaveLength(1);
    screen.getByText(/You removed this sign-in method before/);
  });
});
