import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render } from "@testing-library/react";
import { createAgent } from "@ui-sdk/react/agent";
import { LandingApp } from "../surfaces/landing/LandingApp";
import { MeApp } from "../surfaces/me/MeApp";
import { JoinApp } from "../surfaces/join/JoinApp";
import { WorkbenchApp } from "../surfaces/workbench/WorkbenchApp";
import { ConsumerApp } from "../surfaces/consumer/ConsumerApp";
import { OperatorApp } from "../surfaces/operator/OperatorApp";
import { Button, Field, FieldLabel, Input } from "../lib/ui";

const SURFACES = [
  { name: "LandingApp", Component: LandingApp },
  { name: "MeApp", Component: MeApp },
  { name: "JoinApp", Component: JoinApp },
  { name: "WorkbenchApp", Component: WorkbenchApp },
  { name: "ConsumerApp", Component: ConsumerApp },
  { name: "OperatorApp", Component: OperatorApp },
] as const;

beforeEach(() => {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () =>
      new Response(JSON.stringify({ code: "invalid-token" }), {
        status: 401,
        headers: { "content-type": "application/problem+json" },
      }),
    ),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("Agent readiness across all 6 RataHQ surfaces", () => {
  for (const { name, Component } of SURFACES) {
    it(`${name}: every rendered control in snapshot() has a non-empty accessible label`, () => {
      const agent = createAgent({ allow: () => false });
      render(<Component />);
      const snap = agent
        .snapshot()
        .filter((c) => c.component !== "closed" && c.component !== "more" && !c.offPage);

      expect(snap.length).toBeGreaterThan(0);
      for (const control of snap) {
        expect(
          typeof control.label === "string" && control.label.trim().length > 0,
          `${name}: control ${control.ref} (${control.component}) is missing an accessible label`,
        ).toBe(true);
      }
    });
  }

  it("LandingApp: agent.act() switches SDK language via SegmentedControl", async () => {
    const agent = createAgent({ allow: () => true });
    render(<LandingApp />);

    const result = await agent.act({
      steps: [{ ref: "Choose SDK language", action: "setValue", args: ["rust"] }],
    });
    expect(result.ok).toBe(true);
    const seg = agent.snapshot().find((c) => c.label === "Choose SDK language");
    expect(seg?.value).toBe("rust");
  });

  it("data-agent-confirm: refused when unapproved, executes when approved", async () => {
    const onConfirm = vi.fn();
    let approved = false;
    const agent = createAgent({
      allow: (step) => (step.confirm ? approved : true),
    });

    render(
      <Button
        variant="danger"
        data-agent-confirm="Files a formal dispute on this claim"
        onPress={onConfirm}
      >
        File formal dispute
      </Button>,
    );

    const refused = await agent.act({
      steps: [{ ref: "File formal dispute", action: "press" }],
    });
    expect(refused.ok).toBe(false);
    expect(onConfirm).not.toHaveBeenCalled();

    approved = true;
    const allowed = await agent.act({
      steps: [{ ref: "File formal dispute", action: "press" }],
    });
    expect(allowed.ok).toBe(true);
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });

  it("data-agent-secret redacts input values and data-agent-hidden hides sensitive regions", () => {
    const agent = createAgent({ allow: () => true });
    render(
      <div>
        <Field>
          <FieldLabel>Operator bearer secret</FieldLabel>
          <Input data-agent-secret="" defaultValue="super-secret-seed-value" />
        </Field>
        <div data-agent-hidden="">
          <Button>Hidden recovery button</Button>
          <span>RECOVERY-CODE-9999</span>
        </div>
      </div>,
    );

    const snap = agent.snapshot();
    const serialized = JSON.stringify(snap);
    expect(serialized).not.toContain("super-secret-seed-value");
    expect(serialized).not.toContain("Hidden recovery button");
    expect(serialized).not.toContain("RECOVERY-CODE-9999");

    const secretInput = snap.find((c) => c.label === "Operator bearer secret");
    expect(secretInput).toBeDefined();
    expect(secretInput?.value).toBe("[redacted]");
  });
});
