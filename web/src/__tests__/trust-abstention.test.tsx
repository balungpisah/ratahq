import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { TrustOpinionView } from "../surfaces/consumer/ConsumerApp";

afterEach(() => {
  cleanup();
});

/** The published example replies, not invented ones. */
const reply = (name: string) =>
  JSON.parse(
    readFileSync(
      resolve(
        process.cwd(),
        `../api/production-consumer-v1/fixtures/positive/trust-opinion-${name}.json`,
      ),
      "utf8",
    ),
  );
const valueOf = (label: string) => screen.getByText(label).nextElementSibling?.textContent;
const VALUES = [
  "Expected trust",
  "Careful lower bound",
  "Uncertainty",
  "Favourable evidence",
  "Unfavourable evidence",
  "Total evidence",
  "Strength band",
];
const WITHHELD = "withheld (no answer)";

describe("TrustOpinionView abstention and lineage invariants", () => {
  it.each(["no-platform-attestation", "release-unavailable", "viewer-control-unknown"])(
    "names every value as withheld on %s, never as 0",
    (reason) => {
      render(<TrustOpinionView data={reply(`response-${reason}`)} />);

      const status = screen.getByRole("status");
      expect(status.textContent).toContain(reason);
      expect(status.textContent).toContain("never treat an abstention as 0");
      for (const label of VALUES) expect(valueOf(label)).toBe(WITHHELD);
      expect(screen.queryByText("Abstentions: none")).toBeNull();
    },
  );

  it("withholds only the value an abstention is about", () => {
    render(<TrustOpinionView data={reply("response-arithmetic-unavailable")} />);
    expect(valueOf("Careful lower bound")).toBe(WITHHELD);
    expect(valueOf("Expected trust")).toBe("0.5624");
  });

  it("shows the published numbers, exactly as sent, and where they came from", () => {
    render(<TrustOpinionView data={reply("response-default")} />);

    expect(screen.getByText("Abstentions: none")).toBeTruthy();
    expect(VALUES.map(valueOf)).toEqual([
      "0.6716",
      "0.3294",
      "0.6369",
      "1.1093",
      "0.0313",
      "1.1406",
      "weak",
    ]);
    expect(valueOf("Contributing referees")).toBe("2");
    expect(valueOf("Context")).toBe("context-delivery");
    expect(valueOf("Rules")).toBe("default: ratahq-trust-defaults/1");
  });

  it("names a platform referee when the explanation has one", () => {
    const data = reply("response-default");
    data.result.explanation.referees[0].is_platform = true;
    render(<TrustOpinionView data={data} />);
    expect(screen.getByText(/Platform-attested/)).toBeTruthy();
  });
});
