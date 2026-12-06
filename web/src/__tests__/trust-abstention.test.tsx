import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { TrustOpinionView } from "../surfaces/consumer/ConsumerApp";

afterEach(() => {
  cleanup();
});

describe("TrustOpinionView abstention and lineage invariants", () => {
  it("renders abstentions prominently and never fabricates 0 for withheld values", () => {
    render(
      <TrustOpinionView
        data={{
          subject: "bc1432c1d2cee0edfe4373a48d807a17",
          context_id: "app:context:reviews",
          view: "community",
          rule_set: "ratahq-trust-defaults/1",
          abstentions: ["no-platform-attestation"],
          opinion: null,
        }}
      />,
    );

    const status = screen.getByRole("status");
    expect(status.textContent).toContain("no-platform-attestation");
    expect(status.textContent).toContain("never treat an abstention as 0");
    // No opinion numeric rows should be emitted when opinion is withheld.
    expect(screen.queryByText(/Opinion ·/i)).toBeNull();
  });

  it("renders platform attribution and cross-application sources when no abstentions apply", () => {
    render(
      <TrustOpinionView
        data={{
          subject: "bc1432c1d2cee0edfe4373a48d807a17",
          context_id: "app:context:reviews",
          view: "community",
          rule_set: "ratahq-trust-defaults/1",
          abstentions: [],
          is_platform: true,
          sources: ["app-alpha", "app-beta"],
          opinion: {
            band: "established",
            certainty: "0.74",
          },
        }}
      />,
    );

    expect(screen.getByText("Abstentions: none")).toBeTruthy();
    expect(screen.getByText(/Platform-attested/i)).toBeTruthy();
    expect(screen.getByText("app-alpha, app-beta")).toBeTruthy();
    expect(screen.getByText("established")).toBeTruthy();
    expect(screen.getByText("0.74")).toBeTruthy();
  });
});
