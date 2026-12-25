import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MeApp } from "../surfaces/me/MeApp";

const SUBJECT = "/api/v1/subject";
const PHONE = {
  passkey: "passkey-1",
  name: "Phone",
  added_at_unix_seconds: 1_799_000_000,
  synced: true,
  manages_from_unix_seconds: 1_799_259_200,
};
const LAPTOP = { ...PHONE, passkey: "passkey-2", name: "Laptop", synced: false };

let session: Record<string, unknown>;
let replacementAfterRecovery: boolean;
let passkeys: Record<string, unknown>[] | null;
let writes: Array<{ path: string; body: unknown; csrf: string | null }>;
let deviceError: string | null;
let codesSaved: boolean;
let confirming: string;
/** What listing the passkeys answers when the session has none. */
let listStatus: number;
let refusal: string | null;
/** Whether the person already has an account in the application of a claim link. */
let alreadyHeld: boolean;
let sessionStatus: number;
/** What the record answers, by the claim it is asked to continue after. */
let record: Record<string, unknown>;
/** Holds back the passkey list until it is called. */
let holdPasskeys: Promise<void> | null;

class FakeCredential {
  toJSON() {
    return { id: "AQ", rawId: "AQ", type: "public-key", response: {} };
  }
  static parseRequestOptionsFromJSON(options: { challenge?: string }) {
    if (!options.challenge) throw new TypeError("these are not passkey options");
    return options;
  }
  static parseCreationOptionsFromJSON = this.parseRequestOptionsFromJSON;
}

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });

function answer(path: string, init?: RequestInit): Response {
  if (init?.method !== "POST") {
    if (path === `${SUBJECT}/session`) {
      return sessionStatus === 200 ? json(session) : json({ code: "refused" }, sessionStatus);
    }
    if (path.startsWith(`${SUBJECT}/record`)) {
      const after = new URL(path, "https://me.example").searchParams.get("after_claim_id") ?? "";
      return json(record[after] ?? {});
    }
    if (path === `${SUBJECT}/passkeys`) {
      return passkeys ? json({ passkeys, replacement_after_recovery: replacementAfterRecovery }) : json({ code: "no-passkeys-here" }, listStatus);
    }
    if (path === `${SUBJECT}/bindings`) {
      const unlink_consequence = "sign-in-method-removed";
      return json({
        bindings: [{ binding_ref: "b-1", issuer: "https://idp.example", unlink_consequence }],
      });
    }
    return json({});
  }
  const body = init.body ? JSON.parse(String(init.body)) : undefined;
  writes.push({ path, body, csrf: new Headers(init.headers).get("x-csrf-token") });
  if (refusal && [`${SUBJECT}/passkeys/confirmation`, `${SUBJECT}/step-up`].includes(path)) {
    return json({ code: refusal, detail: "refused" }, 422);
  }
  if (path === `${SUBJECT}/passkeys/confirmation`) {
    // The service rotates the session: a new token, and the confirmed action.
    session = {
      ...session,
      csrf_token: "csrf-2",
      step_up_action: confirming,
      step_up_expires_at_unix_seconds: Math.floor(Date.now() / 1000) + 300,
    };
    return json({ action: confirming });
  }
  if (alreadyHeld && [`${SUBJECT}/claims/preview`, `${SUBJECT}/passkeys/confirmation/start`].includes(path)) {
    return json({ code: "subject-account-already-held", detail: "held" }, 409);
  }
  if (path === `${SUBJECT}/claims/preview`) {
    return json({
      application: "product-one",
      recovery_codes_saved: codesSaved,
      expires_at_unix_seconds: 1_900_000_000,
    });
  }
  if (path.endsWith("/start")) {
    if (body?.action) confirming = body.action;
    return json({ ceremony: "ceremony-1", options: { publicKey: { challenge: "AQ" } } });
  }
  return json({ result: {} });
}

beforeEach(() => {
  replacementAfterRecovery = false;
  writes = [];
  deviceError = null;
  codesSaved = true;
  listStatus = 403;
  refusal = null;
  alreadyHeld = false;
  sessionStatus = 200;
  record = {};
  holdPasskeys = null;
  passkeys = [PHONE, LAPTOP];
  session = {
    application: "ratahq",
    membership_handle: "0123456789abcdef0123456789abcdef",
    class: "ordinary",
    csrf_token: "csrf-1",
    absolute_expires_at_unix_seconds: 1_900_000_000,
  };
  // jsdom has no animations, which the tab panels wait for.
  Element.prototype.getAnimations = () => [];
  vi.stubGlobal("fetch", async (path: string, init?: RequestInit) => {
    if (path === `${SUBJECT}/passkeys` && init?.method !== "POST") await holdPasskeys;
    return answer(path, init);
  });
  vi.stubGlobal("PublicKeyCredential", FakeCredential);
  const device = async () => {
    if (deviceError) throw new DOMException("no passkey", deviceError);
    return new FakeCredential();
  };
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
const paths = () => writes.map((write) => write.path);

async function openTab(name: RegExp) {
  render(<MeApp />);
  await screen.findByText("Signed in");
  fireEvent.click(screen.getByRole("tab", { name }));
}

describe("Passkeys on the person's page", () => {
  it("offers a replacement by sign-in only after recovery", async () => {
    passkeys = [];
    await openTab(/Memberships/);
    await screen.findByText(/This account has no passkey/);
    expect(screen.queryByRole("button", { name: /add a new passkey/i })).toBeNull();
    cleanup();
    replacementAfterRecovery = true;
    await openTab(/Memberships/);
    await screen.findByText(/old passkeys no longer work/i);
    const button = screen.getByRole("button", { name: "Sign in to add a new passkey" });
    button.focus();
    expect(document.activeElement).toBe(button);
    fireEvent.click(button);
    await waitFor(() => expect(paths()).toEqual([`${SUBJECT}/step-up`]));
    expect(writes[0].body).toMatchObject({ action: "add-passkey" });
  });

  it("creates the replacement after signing in again", async () => {
    passkeys = [];
    replacementAfterRecovery = true;
    session = { ...session, step_up_action: "add-passkey",
      step_up_expires_at_unix_seconds: Math.floor(Date.now() / 1000) + 300 };
    await openTab(/Memberships/);
    fireEvent.input(await screen.findByLabelText("Name of the new passkey"), {
      target: { value: "Replacement" },
    });
    press("Create passkey");
    await screen.findByText("Passkey Replacement was added.");
    expect(paths()).toEqual([`${SUBJECT}/passkeys/start`, `${SUBJECT}/passkeys`]);
  });

  it.each([
    ["remove-passkey", "Remove Laptop", "/removal"],
    ["cancel-passkey-removal", "Keep Laptop", "/removal/cancel"],
    ["add-passkey", "Create passkey", ""],
  ])("sends %s only once on a double press", async (action, label, suffix) => {
    session = {
      ...session,
      step_up_action: action,
      step_up_expires_at_unix_seconds: Math.floor(Date.now() / 1000) + 300,
    };
    if (action === "cancel-passkey-removal") {
      passkeys = [PHONE, { ...LAPTOP, removal_effective_at_unix_seconds: 1_900_000_000 }];
    }
    await openTab(/Memberships/);
    await screen.findByText("Laptop");
    if (action === "add-passkey") {
      fireEvent.input(await screen.findByLabelText("Name of the new passkey"), {
        target: { value: "Tablet" },
      });
    }
    press(label);
    press(label);
    const path = `${SUBJECT}/passkeys${suffix ? "/passkey-2" + suffix : ""}`;
    await waitFor(() => expect(paths().filter((p) => p === path)).toHaveLength(1));
    expect(paths().filter((p) => p.endsWith("/start"))).toHaveLength(suffix ? 0 : 1);
  });

  it("removes a passkey after confirming with a passkey", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Laptop");
    press("Confirm to remove Laptop");
    await screen.findByText(/You can now remove a passkey/);
    expect(paths()).toEqual([
      `${SUBJECT}/passkeys/confirmation/start`,
      `${SUBJECT}/passkeys/confirmation`,
    ]);
    expect(writes[0].body).toEqual({ action: "remove-passkey" });
    press("Remove Laptop");
    await screen.findByText(/will be removed in 72 hours/);
    expect(writes[2].path).toBe(`${SUBJECT}/passkeys/passkey-2/removal`);
    expect(writes[2].csrf).toBe("csrf-2");
  });

  it("adds another passkey under the name the person gives", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Laptop");
    press("Confirm to add another passkey");
    fireEvent.input(await screen.findByLabelText("Name of the new passkey"), {
      target: { value: " Tablet " },
    });
    press("Create passkey");
    await screen.findByText("Passkey Tablet was added.");
    expect(writes[3]).toMatchObject({
      path: `${SUBJECT}/passkeys`,
      body: { ceremony: "ceremony-1", name: "Tablet" },
    });
  });

  it("confirms recovery codes with the passkey, and says so when the device gave no answer", async () => {
    deviceError = "NotAllowedError";
    await openTab(/Recovery Codes/);
    press("Generate recovery codes");
    await screen.findByText("The passkey was not used. Nothing was changed.");
    expect(paths()).toEqual([`${SUBJECT}/passkeys/confirmation/start`]);
  });

  it.each([
    [/Memberships/, "Link another account", "link"],
    [/Memberships/, "Remove https://idp.example", "unlink"],
    [/Presentation Grants/, "Create presentation grant", "create-grant"],
    [/Recovery Codes/, "Generate recovery codes", "recovery-codes"],
    [/Recovery Codes/, "Leave this membership", "leave"],
  ])("confirms with the passkey: %s %s", async (tab, button, action) => {
    await openTab(tab);
    await waitFor(() => press(button));
    await screen.findByText(/^Confirmed/);
    expect(paths()).toEqual([
      `${SUBJECT}/passkeys/confirmation/start`,
      `${SUBJECT}/passkeys/confirmation`,
    ]);
    expect(writes[0].body).toEqual({ action });
  });

  it("asks again when the confirmation is about passkeys or has run out", async () => {
    const soon = Math.floor(Date.now() / 1000) + 300;
    for (const [action, expires] of [
      ["add-passkey", soon],
      ["link", soon - 600],
    ]) {
      session = { ...session, step_up_action: action, step_up_expires_at_unix_seconds: expires };
      writes = [];
      await openTab(/Presentation Grants/);
      press("Create presentation grant");
      await waitFor(() => expect(paths()).toContain(`${SUBJECT}/passkeys/confirmation/start`));
      await screen.findByText(/^Confirmed/);
      cleanup();
    }
  });

  it("closes a departure with the provider sign-in and shows no passkeys", async () => {
    session = { ...session, class: "departure" };
    await openTab(/Recovery Codes/);
    press("Close departure permanently");
    await waitFor(() => expect(paths()).toEqual([`${SUBJECT}/step-up`]));
  });

  it("drops the passkeys when the session turns into a departure", async () => {
    await openTab(/Recovery Codes/);
    const soon = Math.floor(Date.now() / 1000) + 300;
    press("Leave this membership");
    await screen.findByText(/^Confirmed/);
    session = { ...session, class: "departure", step_up_expires_at_unix_seconds: soon };
    press("Leave this membership");
    await screen.findByRole("button", { name: "Close departure permanently" });
    fireEvent.click(screen.getByRole("tab", { name: /Memberships/ }));
    await screen.findByText("Connected Sign-In Methods");
    expect(screen.queryByText("Passkeys")).toBeNull();
  });

  it("says why the service refused", async () => {
    refusal = "passkey-refused";
    await openTab(/Recovery Codes/);
    press("Generate recovery codes");
    await screen.findByText(/passkey-refused/);
  });

  it("does not offer to remove the last passkey that stays", async () => {
    passkeys = [PHONE, { ...LAPTOP, removal_effective_at_unix_seconds: 1_900_000_000 }];
    await openTab(/Memberships/);
    await screen.findByText("Phone");
    expect(screen.queryByRole("button", { name: /remove phone/i })).toBeNull();
  });

  it("asks for a name the service accepts before the device makes a passkey", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Laptop");
    press("Confirm to add another passkey");
    const field = await screen.findByLabelText("Name of the new passkey");
    const create = () => screen.getByRole<HTMLButtonElement>("button", { name: "Create passkey" });
    for (const [name, accepted] of [
      ["😀".repeat(64), true],
      ["a".repeat(65), false],
      ["a\tb", false],
      ["  ", false],
    ] as const) {
      fireEvent.input(field, { target: { value: name } });
      await waitFor(() => expect(create().disabled).toBe(!accepted));
    }
  });

  it("says that the device already has a passkey", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Laptop");
    press("Confirm to add another passkey");
    fireEvent.input(await screen.findByLabelText("Name of the new passkey"), {
      target: { value: "Again" },
    });
    deviceError = "InvalidStateError";
    press("Create passkey");
    await screen.findByText(/This device already has a passkey/);
  });

  it("says that a browser cannot use passkeys", async () => {
    vi.stubGlobal("PublicKeyCredential", undefined);
    await openTab(/Recovery Codes/);
    press("Generate recovery codes");
    await screen.findByText(/This browser cannot use passkeys/);
    expect(paths()).toEqual([]);
  });

  it("does not mistake a failed read for an account without passkeys", async () => {
    passkeys = null;
    listStatus = 503;
    await openTab(/Memberships/);
    await screen.findByText(/Your passkeys could not be read/);
    press("Link another account");
    await waitFor(() => expect(screen.getAllByText(/could not be read/)).toHaveLength(2));
    expect(paths()).toEqual([]);
  });

  it("keeps a passkey by signing in, not with a passkey", async () => {
    passkeys = [PHONE, { ...LAPTOP, removal_effective_at_unix_seconds: 1_900_000_000 }];
    await openTab(/Memberships/);
    await screen.findByText(/Will be removed on/);
    press("Sign in to keep Laptop");
    await waitFor(() => expect(paths()).toEqual([`${SUBJECT}/step-up`]));
    expect(writes[0].body).toMatchObject({ action: "cancel-passkey-removal" });
  });

  it("shows no passkeys to a product sign-in and confirms with the provider", async () => {
    passkeys = null;
    await openTab(/Recovery Codes/);
    press("Generate recovery codes");
    await waitFor(() => expect(paths()).toEqual([`${SUBJECT}/step-up`]));
    fireEvent.click(screen.getByRole("tab", { name: /Memberships/ }));
    await screen.findByText("Connected Sign-In Methods");
    expect(screen.queryByText("Passkeys")).toBeNull();
  });

  it("asks again for a passkey action whose confirmation has run out", async () => {
    session = {
      ...session,
      step_up_action: "remove-passkey",
      step_up_expires_at_unix_seconds: Math.floor(Date.now() / 1000) - 1,
    };
    await openTab(/Memberships/);
    await screen.findByText("Laptop");
    press("Confirm to remove Laptop");
    await screen.findByText(/You can now remove a passkey/);
    expect(paths()).toEqual([
      `${SUBJECT}/passkeys/confirmation/start`,
      `${SUBJECT}/passkeys/confirmation`,
    ]);
  });

  it("offers nothing to confirm before it knows whether there are passkeys", async () => {
    let release = () => {};
    holdPasskeys = new Promise((resolve) => {
      release = resolve;
    });
    render(<MeApp />);
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(screen.queryByText("Signed in")).toBeNull();
    release();
    await screen.findByText("Signed in");
    fireEvent.click(screen.getByRole("tab", { name: /Recovery Codes/ }));
    press("Generate recovery codes");
    await screen.findByText(/^Confirmed/);
    expect(paths()[0]).toBe(`${SUBJECT}/passkeys/confirmation/start`);
  });

  it("sends a person with passkeys to RataHQ when another sign-in cannot confirm", async () => {
    passkeys = null;
    refusal = "passkey-refused";
    await openTab(/Recovery Codes/);
    press("Generate recovery codes");
    await screen.findByText("Your account has a passkey. Sign in to RataHQ to confirm this.");
  });
});

describe("The person's page", () => {
  const membership = (claims: string[], next_cursor: string | null) => ({
    memberships: [
      {
        application: "ratahq",
        membership_handle: "0123456789abcdef0123456789abcdef",
        state: "active",
        projection: {
          claims: claims.map((claim_id) => ({
            claim_id,
            signal_type: `signal ${claim_id}`,
            state: "active",
            contest_path: "platform",
          })),
          truncated: next_cursor !== null,
          next_cursor,
        },
      },
    ],
  });

  it("explains a cancelled leave only when the membership says so", async () => {
    const current = membership([], null).memberships[0]!;
    record = { "": { memberships: [{ ...current, leave_cancelled: true }] } };
    render(<MeApp />);
    await screen.findByText(/account merge was undone.*Leave this membership/);
    cleanup();
    record = { "": membership([], null) };
    render(<MeApp />);
    await screen.findByText("Nothing recorded yet.");
    expect(screen.queryByText(/account merge was undone/)).toBeNull();
  });

  it("adds older records to the account they belong to", async () => {
    record = { "": membership(["claim-2"], "claim-2"), "claim-2": membership(["claim-1"], null) };
    render(<MeApp />);
    await screen.findByText("signal claim-2");
    press("Load older records");
    await screen.findByText("signal claim-1");
    expect(screen.getByText("signal claim-2")).toBeTruthy();
    expect(screen.getAllByRole("article")).toHaveLength(1);
    expect(screen.queryByText(/State at commit/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Load older records" })).toBeNull();
  });

  it("links through the provider route the person names", async () => {
    session = {
      ...session,
      step_up_action: "link",
      step_up_expires_at_unix_seconds: Math.floor(Date.now() / 1000) + 300,
    };
    await openTab(/Memberships/);
    fireEvent.input(await screen.findByLabelText("Provider route of the account to link"), {
      target: { value: " second-provider " },
    });
    press("Continue account link");
    await waitFor(() => expect(paths()).toEqual([`${SUBJECT}/bindings/link`]));
    expect(writes[0].body).toEqual({ route: "second-provider" });
  });

  it("does not call a session it could not read signed out", async () => {
    sessionStatus = 503;
    render(<MeApp />);
    await screen.findByText(/Your session could not be read/);
    expect(screen.queryByRole("button", { name: "Sign in with OIDC" })).toBeNull();
    cleanup();
    sessionStatus = 401;
    render(<MeApp />);
    await screen.findByRole("button", { name: "Sign in with OIDC" });
  });

  it("forgets the account's lists when the session becomes a departure", async () => {
    record = { "": membership(["claim-1"], null) };
    session = {
      ...session,
      step_up_action: "leave",
      step_up_expires_at_unix_seconds: Math.floor(Date.now() / 1000) + 300,
    };
    await openTab(/Recovery Codes/);
    session = { ...session, class: "departure" };
    press("Leave this membership");
    await screen.findByRole("button", { name: "Close departure permanently" });
    fireEvent.click(screen.getByRole("tab", { name: /Memberships/ }));
    await screen.findByText("No sign-in methods loaded.");
    fireEvent.click(screen.getByRole("tab", { name: /My Record/ }));
    await screen.findByText("No contribution records are loaded yet.");
  });

  it("forgets that the passkeys were unreadable once signed out", async () => {
    passkeys = null;
    listStatus = 503;
    await openTab(/Memberships/);
    await screen.findByText(/Your passkeys could not be read/);
    sessionStatus = 401;
    press("Sign out");
    await screen.findByRole("button", { name: "Sign in with OIDC" });
    expect(screen.queryByText(/Your passkeys could not be read/)).toBeNull();
  });

  it("shows restored keys, waiting-again removals, held-back removals, and lets the owner request removal beside a waiting one with the real date", async () => {
    const requestedAt = 1_800_000_000;
    const effectiveAt = 1_800_100_000;
    passkeys = [
      { ...PHONE, split_notice: "restored" },
      {
        ...LAPTOP,
        removal_requested_at_unix_seconds: requestedAt,
        removal_effective_at_unix_seconds: effectiveAt,
        split_notice: "removal-reinstated",
      },
      {
        ...PHONE,
        passkey: "passkey-3",
        name: "Backup",
        removal_held_back: true,
      },
    ];
    await openTab(/Memberships/);
    await screen.findByText(/Works again after a separation/);
    await screen.findByText(/Waiting again after a separation/);
    await screen.findByText(/Removal held back/);
    await screen.findByText(/All your other passkeys are being removed, so this one stays for now\./);
    // Owner can keep the held-back key.
    expect(screen.getByRole("button", { name: "Sign in to keep Backup" })).toBeTruthy();
    // Owner can also add her own removal request beside somebody else's waiting removal on Laptop.
    press("Confirm to remove Laptop");
    await screen.findByText(/You can now remove a passkey/);
    // When the removal response includes a real effective_at date, show that date rather than
    // always saying "in 72 hours".
    vi.stubGlobal("fetch", async (path: string, init?: RequestInit) => {
      if (init?.method === "POST" && path === `${SUBJECT}/passkeys/passkey-2/removal`) {
        writes.push({ path, body: undefined, csrf: new Headers(init.headers).get("x-csrf-token") });
        return json({
          result: {
            passkey: "passkey-2",
            state: "removal-requested",
            removal_requested_at_unix_seconds: requestedAt,
            removal_effective_at_unix_seconds: effectiveAt,
          },
        });
      }
      return answer(path, init);
    });
    press("Remove Laptop");
    const expectedDate = new Date(effectiveAt * 1000).toLocaleString();
    await screen.findByText((text) => text.includes(expectedDate) && /will be removed/i.test(text));
  });

  it("uses exact wording for held-back removals, dropped removals, own waiting requests, and adding while held back", async () => {
    const requestedAt = 1_800_000_000;
    const effectiveAt = 1_800_100_000;
    passkeys = [
      { ...PHONE, split_notice: "removal-dropped" },
      {
        ...LAPTOP,
        removal_requested_at_unix_seconds: requestedAt,
        removal_effective_at_unix_seconds: effectiveAt,
        removal_requested_by_this_sign_in: true,
      },
      {
        ...PHONE,
        passkey: "passkey-3",
        name: "Backup",
        removal_held_back: true,
      },
    ];
    await openTab(/Memberships/);
    // 1. Held-back wording when other passkeys are listed as being removed:
    await screen.findByText(/All your other passkeys are being removed, so this one stays for now\./);
    // 2. Dropped waiting/held-back removal does not claim the key stopped working:
    await screen.findByText(/Removal dropped after a separation/);
    expect(screen.queryByText(/Works again after a separation/)).toBeNull();
    // 3. When this sign-in already requested removal of Laptop, Remove is NOT offered:
    expect(screen.queryByRole("button", { name: /remove Laptop/i })).toBeNull();
    expect(screen.getByRole("button", { name: "Sign in to keep Laptop" })).toBeTruthy();
    await screen.findByText(/Requested from this sign-in/);
    // 4. Adding a key while Backup is held back warns in the confirmation question AND success message:
    session = {
      ...session,
      step_up_action: "add-passkey",
      step_up_expires_at_unix_seconds: Math.floor(Date.now() / 1000) + 300,
    };
    cleanup();
    await openTab(/Memberships/);
    fireEvent.input(await screen.findByLabelText("Name of the new passkey"), {
      target: { value: "Key4" },
    });
    const createBtn = screen.getByRole("button", { name: "Create passkey" });
    expect(createBtn.getAttribute("data-agent-confirm")).toMatch(
      /also starts the held-back 72-hour removal of passkey passkey-3, "Backup"/i,
    );
    fireEvent.click(createBtn);
    await screen.findByText(
      /Passkey Key4 was added\. The held-back removal of passkey passkey-3, "Backup" now waits 72 hours/i,
    );
    // 5. Keeping another key while Backup is held back also warns in question and success message:
    session = {
      ...session,
      step_up_action: "cancel-passkey-removal",
      step_up_expires_at_unix_seconds: Math.floor(Date.now() / 1000) + 300,
    };
    cleanup();
    await openTab(/Memberships/);
    const keepBtn = await screen.findByRole("button", { name: "Keep Laptop" });
    expect(keepBtn.getAttribute("data-agent-confirm")).toMatch(
      /also starts the held-back 72-hour removal of passkey passkey-3, "Backup"/i,
    );
    fireEvent.click(keepBtn);
    await screen.findByText(
      /The passkey stays\. The held-back removal of passkey passkey-3, "Backup" now waits 72 hours/i,
    );
    // 6. Sole held-back key uses exact wording for a single passkey:
    passkeys = [{ ...PHONE, passkey: "passkey-3", name: "Backup", removal_held_back: true }];
    cleanup();
    await openTab(/Memberships/);
    await screen.findByText(/This is your only passkey, so it stays for now\./);
  });
});

describe("Linking an account", () => {
  async function checkLink() {
    await openTab(/Memberships/);
    fireEvent.input(await screen.findByLabelText("Claim link token"), {
      target: { value: " claim-token " },
    });
    press("Check claim link");
    await screen.findByText(/Linking your account at/);
  }

  it("says what ends before the person agrees, then asks for the passkey first", async () => {
    await openTab(/Memberships/);
    await screen.findByLabelText("Claim link token");
    expect(screen.queryByRole("button", { name: "Link this account" })).toBeNull();
    cleanup();

    await checkLink();
    const told = screen.getByRole("group", { name: "What linking does" }).textContent!;
    expect(told).toContain("product-one");
    expect(told).toMatch(/its own sign-in stops working for this account/);
    expect(told).toMatch(/permission to use its facts about you ends/);
    expect(told).toMatch(/sign in through RataHQ from then on/);
    expect(told).toMatch(/cannot see or leave this account from RataHQ yet/);
    expect(writes).toEqual([
      { path: `${SUBJECT}/claims/preview`, body: { claim_token: "claim-token" }, csrf: "csrf-1" },
    ]);

    press("Link this account");
    await screen.findByText(/Confirmed\./);
    const start = `${SUBJECT}/passkeys/confirmation/start`;
    expect(paths().slice(1)).toEqual([start, `${SUBJECT}/passkeys/confirmation`]);
    expect(writes[1].body).toEqual({ action: "link-account", claim_token: "claim-token" });
    const link = screen.getByRole("button", { name: "Link this account" });
    expect(link.getAttribute("data-agent-confirm")).toMatch(/its own sign-in stops working/);

    press("Link this account");
    await screen.findByText(/product-one is linked/);
    expect(writes.at(-1)).toEqual({
      path: `${SUBJECT}/claims/accept`,
      body: { claim_token: "claim-token" },
      csrf: "csrf-2",
    });
    expect(screen.queryByRole("button", { name: "Link this account" })).toBeNull();
  });

  it("says that a passkey which is being removed links nothing", async () => {
    passkeys = [PHONE, LAPTOP];
    await checkLink();
    expect(screen.queryByText(/being removed cannot link/)).toBeNull();
    cleanup();

    passkeys = [PHONE, { ...LAPTOP, removal_effective_at_unix_seconds: 1_900_000_000 }];
    await checkLink();
    screen.getByText(/being removed cannot link/);
  });

  it("asks for the passkey again when another account is to be linked", async () => {
    await checkLink();
    press("Link this account");
    await screen.findByText(/Confirmed\./);
    fireEvent.input(screen.getByLabelText("Claim link token"), { target: { value: "other" } });
    press("Check claim link");
    await screen.findByText(/Linking your account at/);
    writes = [];
    press("Link this account");
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(writes[0].body).toEqual({ action: "link-account", claim_token: "other" });
  });

  it("does not take the confirmation of a new sign-in for one of a link", async () => {
    session = { ...session, step_up_action: "link", step_up_expires_at_unix_seconds: 1_900_000_000 };
    await checkLink();
    writes = [];
    press("Link this account");
    await waitFor(() => expect(writes).toHaveLength(2));
    expect(paths()).not.toContain(`${SUBJECT}/claims/accept`);
  });

  it("says in its own words that the person has an account there", async () => {
    alreadyHeld = true;
    await openTab(/Memberships/);
    fireEvent.input(await screen.findByLabelText("Claim link token"), {
      target: { value: "claim-token" },
    });
    press("Check claim link");
    await screen.findByText(/You already have an account in that application/);
    expect(screen.queryByText(/Linking your account at/)).toBeNull();
    cleanup();

    alreadyHeld = false;
    await checkLink();
    alreadyHeld = true;
    press("Link this account");
    await screen.findByText(/You already have an account in that application/);
  });

  it("asks for recovery codes first", async () => {
    codesSaved = false;
    await checkLink();
    press("Link this account");
    await screen.findByText(/Create your recovery codes first/);
    expect(paths()).toEqual([`${SUBJECT}/claims/preview`]);
  });

  it("asks for a passkey first", async () => {
    passkeys = [];
    await checkLink();
    press("Link this account");
    await screen.findByText(/Linking needs a passkey/);
    expect(paths()).toEqual([`${SUBJECT}/claims/preview`]);
  });

  it("forgets what it said when the token changes", async () => {
    await checkLink();
    fireEvent.input(screen.getByLabelText("Claim link token"), { target: { value: "other" } });
    await waitFor(() => expect(screen.queryByText(/Linking your account at/)).toBeNull());
  });
});
