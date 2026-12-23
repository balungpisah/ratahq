import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import {
  operationCheckPath,
  ShadowDiffView,
  SimulationSuiteView,
  type OperationRecord,
  type ShadowDiffReport,
  type SimulationReport,
} from "../surfaces/operator/OperatorApp";

afterEach(() => {
  cleanup();
});

const SIX_SCENARIOS: SimulationReport = {
  parameter_digest: "sha256:abcdef0123456789",
  fairness_score_summary: "6/6 scenarios passed within exact-rational bounds",
  all_bounds_held: true,
  scenarios: [
    {
      name: "honest_newcomer_growth",
      category: "fairness",
      passed: true,
      metrics: { final_band: "established" },
      summary: "Honest newcomer grows steadily under sustained evidence.",
    },
    {
      name: "sybil_ring_attack",
      category: "attack-resistance",
      passed: true,
      metrics: { max_ring_trust: "0.00" },
      summary: "Isolated sybil ring gains zero community trust.",
    },
    {
      name: "sleeper_agent_activation",
      category: "attack-resistance",
      passed: true,
      metrics: { post_defection_drop: "bounded" },
      summary: "Dormant defection is bounded by decay and counter-evidence.",
    },
    {
      name: "reciprocal_collusion",
      category: "attack-resistance",
      passed: true,
      metrics: { mutual_cap: "enforced" },
      summary: "Reciprocal mutual boosting is capped.",
    },
    {
      name: "anchor_capture_bound",
      category: "attack-resistance",
      passed: true,
      metrics: { single_anchor_ceiling: "enforced" },
      summary: "Compromised single anchor cannot unilaterally dominate.",
    },
    {
      name: "cross_app_bootstrap_transition",
      category: "fairness",
      passed: true,
      metrics: { borrowed_factor_progression: "1/2 -> 1/4 -> 1/10" },
      summary: "Founding Law 8 borrowed trust decays as direct evidence accumulates.",
    },
  ],
};

const SAMPLE_SHADOW_DIFF: ShadowDiffReport = {
  schema_version: "ratahq-trust-shadow-diff/1",
  proposal_id: "proposal-2026-12-06",
  base_parameter_digest: "sha256:1111",
  proposed_parameter_digest: "sha256:2222",
  subject_impact: { shifted_subjects: 2, total_subjects: 10 },
  adversarial_regression_detected: false,
  governance_gate: {
    requires_governor_signature: true,
    target_artifact: "ratahq-trust-release/1",
    auto_apply_permitted: false,
  },
};

describe("Operator Advisor Lab & operation lookup routes", () => {
  it("renders all 6 canonical adversarial & fairness simulation scenario cards", () => {
    render(<SimulationSuiteView report={SIX_SCENARIOS} />);

    expect(screen.getByText("All 6 Bounds Held")).toBeTruthy();
    for (const s of SIX_SCENARIOS.scenarios) {
      expect(screen.getByText(s.name)).toBeTruthy();
    }
    expect(screen.getByText("1/2 -> 1/4 -> 1/10")).toBeTruthy();
  });

  it("renders non-bypassable GovernanceGate banner with auto_apply_permitted: false", () => {
    render(<ShadowDiffView report={SAMPLE_SHADOW_DIFF} />);

    const banner = screen.getByRole("status");
    expect(banner.textContent).toContain("auto_apply_permitted: false");
    expect(banner.textContent).toContain("requires_governor_signature: true");
    expect(banner.textContent).toContain("ratahq-trust-release/1");
    expect(screen.getByText("No Adversarial Regression")).toBeTruthy();
  });

  it("looks each kind of operation up on its own route", () => {
    const cases: Array<[OperationRecord, string | null]> = [
      [{ action: "onboard", operation_id: "op-1" }, "/operator/operations/op-1"],
      [
        { action: "client-lifecycle", operation_id: "op-2" },
        "/operator/client-lifecycle-operations/op-2",
      ],
      [
        { action: "registration-approve", operation_id: "op-3", request_id_param: "req-1" },
        "/operator/registration-requests/req-1",
      ],
      [
        { action: "registration-refuse", operation_id: "op-4", request_id_param: "req-2" },
        "/operator/registration-requests/req-2",
      ],
      [{ action: "registration-approve", operation_id: "op-5", request_id_param: null }, null],
      [{ action: "identity-merge-propose", operation_id: "op-6" }, null],
      [{ action: "identity-recovery-complete", operation_id: null }, null],
      [{ action: "onboard", operation_id: "" }, null],
    ];

    for (const [operation, path] of cases) expect(operationCheckPath(operation)).toBe(path);
  });
});
