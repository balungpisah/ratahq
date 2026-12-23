import { webcrypto } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { ConsumerApp } from "../surfaces/consumer/ConsumerApp";

type Reply = { status?: number; body: unknown } | "lost";
let replies: Record<string, Reply[]>;
let sent: Array<{ path: string; body: Record<string, unknown> }>;

const opinion = JSON.parse(
  readFileSync(
    resolve(
      process.cwd(),
      "../api/production-consumer-v1/fixtures/positive/trust-opinion-response-default.json",
    ),
    "utf8",
  ),
);

beforeEach(() => {
  sent = [];
  replies = {
    "/consumer/config": [{ body: { token_audience: "https://api.example/api/v1/token" } }],
  };
  Element.prototype.getAnimations = () => [];
  vi.stubGlobal("crypto", webcrypto);
  vi.stubGlobal("nobleEd25519", { sign: async () => new Uint8Array(64) });
  vi.stubGlobal("fetch", async (path: string, init?: RequestInit) => {
    if (init?.body) sent.push({ path, body: JSON.parse(String(init.body)) });
    const queue = replies[path] ?? [];
    const reply = (queue.length > 1 ? queue.shift() : queue[0]) ?? { body: {} };
    if (reply === "lost") throw new TypeError("connection lost");
    return new Response(JSON.stringify(reply.body), {
      status: reply.status ?? 200,
      headers: { "content-type": "application/json" },
    });
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const ready = (name: string) =>
  waitFor(() => {
    expect(button(name).disabled || button(name).getAttribute("aria-disabled") === "true").toBe(
      false,
    );
  });
const press = async (name: string) => {
  await ready(name);
  fireEvent.click(button(name));
};
const type = (label: string, value: string) =>
  fireEvent.input(screen.getByLabelText(label), { target: { value } });
const to = (path: string) => sent.filter((call) => call.path === path);

async function unlock() {
  render(<ConsumerApp />);
  type(
    "Or paste credential JSON",
    JSON.stringify({ client_id: "client-one", key_id: "key-one", seed: "A".repeat(43) }),
  );
  await press("Unlock & verify credential");
}

async function openTab(name: string) {
  await unlock();
  await screen.findByText("Unlocked · client-one");
  fireEvent.click(screen.getByRole("tab", { name }));
}

describe("consumer console", () => {
  it.each([
    [true, 1],
    [false, 0],
  ])("shows when access ends, and warns only while renewal is due (%s)", async (due, warnings) => {
    replies["/consumer/access"] = [
      { body: { result: { access_ends_at_unix_seconds: 1_800_000_000, renewal_due: due } } },
    ];
    await unlock();
    await screen.findByText(/Access ends on 2027-01-15 \(UTC\)\./);
    expect(screen.queryAllByText(/Ask the RataHQ operator to renew it/)).toHaveLength(warnings);
    expect(to("/consumer/access")).toHaveLength(1);
    // Every assertion is used once.
    expect(to("/consumer/access")[0].body.client_assertion).not.toBe(
      to("/consumer/verify")[0].body.client_assertion,
    );
    fireEvent.click(button("Lock & wipe seed"));
    await waitFor(() => expect(screen.queryByText(/Access ends on/)).toBeNull());
  });

  it("unlocks and says so when the end of access cannot be read", async () => {
    replies["/consumer/access"] = [
      { status: 503, body: { code: "dependency-unavailable", title: "Unavailable" } },
    ];
    await unlock();
    await screen.findByText("Unlocked · client-one");
    expect(screen.getByText(/When access ends could not be read/)).toBeTruthy();
  });

  it("repeats a write with the same key after a lost answer, and only then", async () => {
    replies["/consumer/memberships"] = [
      "lost",
      { status: 503, body: { code: "dependency-unavailable" } },
      { body: { result: { membership_handle: "handle" } } },
    ];
    await openTab("Memberships");
    type("Account reference (account_ref)", "local-user-1");
    for (let count = 1; count <= 4; count += 1) {
      await press("Enrol membership");
      await waitFor(() => expect(to("/consumer/memberships")).toHaveLength(count));
      await ready("Enrol membership");
    }
    const keys = to("/consumer/memberships").map(({ body }) => body.idempotency_key);
    expect(keys[1]).toBe(keys[0]);
    expect(keys[2]).toBe(keys[0]);
    // The third attempt was answered, so the fourth is a new write.
    expect(keys[3]).not.toBe(keys[0]);
  });

  it("uses a new key once the input has changed", async () => {
    replies["/consumer/memberships"] = ["lost"];
    await openTab("Memberships");
    for (const account of ["local-user-1", "local-user-2"]) {
      type("Account reference (account_ref)", account);
      await press("Enrol membership");
      await ready("Enrol membership");
    }
    const [first, second] = to("/consumer/memberships");
    expect(second.body.idempotency_key).not.toBe(first.body.idempotency_key);
  });

  it("sends no claim for an epoch that is not a number", async () => {
    await openTab("Claims & Lifecycle");
    type("Expected participation epoch", "");
    await press("Submit typed claim");
    await screen.findByText("Expected participation epoch must be a whole number of at least 1.");
    expect(to("/consumer/typed-claims")).toEqual([]);
  });

  it("does not keep the opinion of an earlier question beside a refusal", async () => {
    replies["/consumer/passport/trust-opinion"] = [
      { body: opinion },
      { status: 403, body: { code: "grant-refused", detail: "no such grant" } },
    ];
    await openTab("Passport & Trust Opinion");
    await press("Read trust opinion");
    await screen.findByLabelText("Trust opinion result");
    type("Subject membership handle", "someone-else");
    await press("Read trust opinion");
    await screen.findByText("[grant-refused] no such grant");
    expect(screen.queryByLabelText("Trust opinion result")).toBeNull();
  });

  it("does not sign for a guessed audience", async () => {
    replies["/consumer/config"] = [{ status: 503, body: { code: "dependency-unavailable" } }];
    await unlock();
    await screen.findByText("[dependency-unavailable] HTTP 503");
    expect(to("/consumer/verify")).toEqual([]);
  });

  it("loads the next page of history below the first", async () => {
    const page = (id: string, next: string | null) => ({
      body: { events: [{ event_id: id, kind: "claim-submitted" }], next_cursor: next },
    });
    replies["/consumer/history"] = [page("event-one", "cursor-1"), page("other-two", null)];
    await openTab("History & Reconcile");
    await press("Load business history");
    await press("Load more history");
    await screen.findByText("other-two");
    expect(screen.getByText("event-one")).toBeTruthy();
    expect(to("/consumer/history").map(({ body }) => body.cursor)).toEqual([undefined, "cursor-1"]);
    expect(screen.queryByRole("button", { name: "Load more history" })).toBeNull();
  });
});
