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
let passkeys: Record<string, unknown>[] | null;
let writes: Array<{ path: string; body: unknown; csrf: string | null }>;
let deviceError: string | null;
let confirming: string;
/** What listing the passkeys answers when the session has none. */
let listStatus: number;
let refusal: string | null;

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
    if (path === `${SUBJECT}/session`) return json(session);
    if (path === `${SUBJECT}/passkeys`) {
      return passkeys ? json({ passkeys }) : json({ code: "no-passkeys-here" }, listStatus);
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
  if (refusal && path === `${SUBJECT}/passkeys/confirmation`) {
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
  if (path.endsWith("/start")) {
    if (body?.action) confirming = body.action;
    return json({ ceremony: "ceremony-1", options: { publicKey: { challenge: "AQ" } } });
  }
  return json({ result: {} });
}

beforeEach(() => {
  writes = [];
  deviceError = null;
  listStatus = 403;
  refusal = null;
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
  vi.stubGlobal("fetch", async (path: string, init?: RequestInit) => answer(path, init));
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
  it("removes a passkey after confirming with a passkey", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Laptop");
    press("Remove Laptop");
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
    press("Add another passkey");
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
    expect(screen.queryByRole("button", { name: "Remove Phone" })).toBeNull();
  });

  it("asks for a name the service accepts before the device makes a passkey", async () => {
    await openTab(/Memberships/);
    await screen.findByText("Laptop");
    press("Add another passkey");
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
    press("Add another passkey");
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
    press("Keep Laptop");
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
});
