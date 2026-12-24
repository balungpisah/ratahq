import { webcrypto } from "node:crypto";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { SurfaceNav } from "../components/SurfaceNav";
import { ConsumerApp } from "../surfaces/consumer/ConsumerApp";
import { LandingApp } from "../surfaces/landing/LandingApp";
import { JoinApp } from "../surfaces/join/JoinApp";

beforeEach(() => {
  Element.prototype.getAnimations = () => [];
  vi.stubGlobal("crypto", webcrypto);
  vi.stubGlobal("nobleEd25519", {
    utils: { randomPrivateKey: () => new Uint8Array(32) },
    getPublicKey: async () => new Uint8Array(32),
    sign: async () => new Uint8Array(64),
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const links = () =>
  screen.getAllByRole<HTMLAnchorElement>("link").map((link) => link.getAttribute("href"));

describe("navigation", () => {
  it("does not lead from the operator console to pages its process does not serve", () => {
    render(<SurfaceNav current="Operator" />);
    expect(new Set(links())).toEqual(new Set(["/operator"]));
  });

  it("does not lead from the public pages to the operator console", () => {
    render(<SurfaceNav current="Home" />);
    expect(links()).toContain("/consumer");
    expect(links()).not.toContain("/operator");
  });

  it.each([
    ["landing", LandingApp],
    ["join", JoinApp],
    ["console", ConsumerApp],
  ])("links the %s page to the workbench only where it is served", async (_, Page) => {
    const asked = vi.fn(async (_path: string) => new Response("", { status: 404 }));
    vi.stubGlobal("fetch", asked);
    render(<Page />);
    await waitFor(() => expect(asked).toHaveBeenCalledWith("/workbench", expect.anything()));
    await Promise.allSettled(asked.mock.results.map((result) => result.value));
    expect(links()).not.toContain("/workbench");
    expect(links()).toContain("/");
    cleanup();

    asked.mockImplementation(async () => new Response("", { status: 200 }));
    render(<Page />);
    await waitFor(() => expect(links()).toContain("/workbench"));
  });
});

describe("registration", () => {
  it.each(["Application ID", "Key ID"])("drops a generated key when the %s changes", async (label) => {
    render(<JoinApp />);
    const type = (field: string, value: string) =>
      fireEvent.input(screen.getByLabelText(field), { target: { value } });
    type("Application ID", "app-one");
    type("Operator contact", "ops@example.org");
    type("Initial subject aliases (1–8)", "subject-one");
    fireEvent.click(screen.getByRole("button", { name: "Generate Ed25519 keypair locally" }));
    await screen.findByRole("button", { name: "Download credential file" });
    type(label, "another");
    expect(screen.queryByRole("button", { name: "Download credential file" })).toBeNull();
    expect(screen.getByText("Phase: draft")).toBeTruthy();
  });
});
