import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { AgentAction } from "@ui-sdk/react/agent";
import { AgentConfirmDialog, requestHumanConfirmation } from "../lib/agent-bridge";

const ACTION = { ref: "b1", label: "Revoke grant", action: "press" } as unknown as AgentAction;

beforeEach(() => {
  // jsdom has no animations, which the dialog waits for.
  Element.prototype.getAnimations = () => [];
});
afterEach(() => cleanup());

function ask(message: string, signal?: AbortSignal) {
  let answer!: Promise<boolean>;
  act(() => {
    answer = requestHumanConfirmation(message, ACTION, { signal });
  });
  return answer;
}

const isClosed = (message: string) =>
  waitFor(() => expect(screen.queryByText(message)).toBeNull());

describe("agent confirmation dialog", () => {
  it.each([
    ["Cancel", false],
    ["Approve action", true],
  ])("closes after %s and gives that answer", async (button, approved) => {
    render(<AgentConfirmDialog />);
    const message = `Revokes a grant (${button})`;
    const answer = ask(message);
    fireEvent.click(await screen.findByRole("button", { name: button }));
    expect(await answer).toBe(approved);
    await isClosed(message);
  });

  it("closes as refused when the agent gives up", async () => {
    render(<AgentConfirmDialog />);
    const controller = new AbortController();
    const answer = ask("Revokes a grant (abort)", controller.signal);
    await screen.findByText("Revokes a grant (abort)");
    act(() => controller.abort());
    expect(await answer).toBe(false);
    await isClosed("Revokes a grant (abort)");
  });

  it("keeps a newer question open when an older one ends", async () => {
    render(<AgentConfirmDialog />);
    const controller = new AbortController();
    const older = ask("Older question", controller.signal);
    const newer = ask("Newer question");
    await screen.findByText("Newer question");
    act(() => controller.abort());
    expect(await older).toBe(false);
    expect(screen.getByText("Newer question")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await newer).toBe(false);
    await isClosed("Newer question");
  });
});
