import { useState } from "react";
import { SurfaceNav } from "../../components/SurfaceNav";
import { AgentStatusPill } from "../../lib/agent-bridge";
import {
  Badge,
  Button,
  SegmentedControl,
  SegmentedControlItem,
} from "../../lib/ui";

type SdkLanguage = "typescript" | "python" | "elixir" | "rust";

const SDK_PROMPTS: Record<SdkLanguage, { label: string; install: string; prompt: string }> = {
  typescript: {
    label: "TypeScript / Node 22+",
    install: "npx skills add balungpisah/ratahq --skill ratahq",
    prompt: `Read /llms-full.txt on this RataHQ instance (or install the skill with \`npx skills add balungpisah/ratahq --skill ratahq\`).
Integrate our Node.js 22+ TypeScript backend using RataHQ's zero-dependency SDK (\`sdk/typescript\`):
1. Load our 0600 Ed25519 workload credential via \`Credential.load(path)\` (never log or commit the seed).
2. Create \`RatahqClient\` pointing at \`/api/v1\` and enrol users via \`POST /api/v1/memberships\` with a CSPRNG \`Idempotency-Key\` header.
3. Sign canonical evidence records with \`signEvidenceRecord\` and submit to \`POST /api/v1/evidence/records\`.
4. Read contextual trust opinions via \`client.getTrustOpinion(...)\` — always inspect \`abstentions\` before reading numeric fields and never render withheld values as 0.`,
  },
  python: {
    label: "Python 3.12+",
    install: "npx skills add balungpisah/ratahq --skill ratahq",
    prompt: `Read /llms-full.txt on this RataHQ instance (or install the skill with \`npx skills add balungpisah/ratahq --skill ratahq\`).
Integrate our Python 3.12+ service using \`sdk/python\`:
1. Load our 0600 Ed25519 workload credential with \`Credential.load(path)\`.
2. Initialize \`RatahqClient\` against \`/api/v1\` and submit typed claims / lifecycle events using exact PascalCase kinds (\`Withdrawal | Correction | Supersession | Dispute | Revocation | Expiry | Finality\`) and CSPRNG \`Idempotency-Key\` headers.
3. Sign canonical platform evidence via \`sign_evidence_record\` / \`sign_evidence_transition\`.
4. Query \`client.get_trust_opinion(...)\`, checking \`abstentions\` first so absent fields stay absent.`,
  },
  elixir: {
    label: "Elixir / OTP",
    install: "npx skills add balungpisah/ratahq --skill ratahq",
    prompt: `Read /llms-full.txt on this RataHQ instance (or install the skill with \`npx skills add balungpisah/ratahq --skill ratahq\`).
Integrate our Elixir/Phoenix application using \`sdk/elixir\`:
1. Start \`RatahqConsumer.Session\` with our 0600 Ed25519 credential file.
2. Submit typed claims via \`Session.submit_typed_claim/2\` and lifecycle transitions via \`Session.submit_lifecycle_event/2\`.
3. Submit canonical signed evidence via \`Session.submit_evidence_record/2\` and read contextual opinions with \`Session.get_trust_opinion/2\`.
4. Handle \`abstentions\` explicitly — never coerce withheld values to 0 or merge opinions into a universal score.`,
  },
  rust: {
    label: "Rust · ratahq-consumer-client",
    install: "npx skills add balungpisah/ratahq --skill ratahq",
    prompt: `Read /llms-full.txt on this RataHQ instance (or install the skill with \`npx skills add balungpisah/ratahq --skill ratahq\`).
Integrate our Rust service using \`engine/ratahq-consumer-client\`:
1. Load our 0600 Ed25519 credential via \`Credential::from_file(path)\` and construct \`ConsumerClient\`.
2. Call \`submit_typed_claim\`, \`submit_lifecycle_event\`, \`get_passport_projection\`, and \`submit_evidence_record\` with canonical signing (\`sign_evidence_content\`).
3. Call \`get_trust_opinion\` and render \`abstentions\` before any numeric value; preserve \`is_platform\` and cross-application \`sources\` lineage.`,
  },
};

const HOW_IT_WORKS = [
  {
    step: "01",
    title: "Enrol & Claim",
    body: "Platforms enrol local accounts as scoped membership handles. End-subjects claim and link memberships on /me via two-sided claim tokens — never silently tracked across apps.",
  },
  {
    step: "02",
    title: "Signed Claims & Evidence",
    body: "Workloads authenticate with short-lived Ed25519 private_key_jwt assertions, CSPRNG Idempotency-Key headers, and append-only lifecycle events or canonical evidence records.",
  },
  {
    step: "03",
    title: "Exact-Rational Contextual Opinion",
    body: "Query community or personal trust opinions per (member, context, view). Abstentions withhold values explicitly instead of emitting misleading zeros.",
  },
  {
    step: "04",
    title: "Governor-Gated Tuning",
    body: "Operators run offline adversarial suites and shadow-diff evaluations before any continuity-governor-signed trust release is published.",
  },
];

const SURFACES = [
  {
    title: "Demo Workbench",
    href: "/workbench",
    badge: "Zero setup",
    description:
      "Load a provisioning bootstrap-summary.json, compose typed claims, apply lifecycle transitions, and inspect live Passport projections and wire JSON.",
  },
  {
    title: "Workload Registration",
    href: "/join",
    badge: "Local Ed25519",
    description:
      "Generate an Ed25519 keypair in browser memory, download your 0600 credential file, submit a registration request, and verify approval status with zero-seed proofs.",
  },
  {
    title: "Developer Console",
    href: "/consumer",
    badge: "Live API",
    description:
      "Unlock your approved workload credential to submit claims, sign canonical evidence, inspect contextual trust opinions, manage memberships, and reconcile history.",
  },
  {
    title: "Operator Console",
    href: "/operator",
    badge: "Authority",
    description:
      "Monitor system readiness, adjudicate registrations and identity recovery, and run the offline LLM Parameter Advisor & Adversarial Simulation Lab.",
  },
];

export function LandingApp() {
  const [sdk, setSdk] = useState<SdkLanguage>("typescript");
  const [copiedPrompt, setCopiedPrompt] = useState(false);
  const [copiedSkill, setCopiedSkill] = useState(false);

  const selected = SDK_PROMPTS[sdk];

  const copyText = async (text: string, which: "prompt" | "skill") => {
    try {
      await navigator.clipboard.writeText(text);
      if (which === "prompt") {
        setCopiedPrompt(true);
        window.setTimeout(() => setCopiedPrompt(false), 2000);
      } else {
        setCopiedSkill(true);
        window.setTimeout(() => setCopiedSkill(false), 2000);
      }
    } catch {
      // Clipboard unavailable in non-secure contexts
    }
  };

  return (
    <div className="app-shell">
      <SurfaceNav current="Home" rightSlot={<AgentStatusPill />} />
      <main className="main-container stack-lg">
        <section className="card stack-md">
          <div className="stack-xs">
            <p className="page-eyebrow">Typed Trust-Ledger Service</p>
            <h1 className="page-title">
              Scoped contribution records and contextual trust opinions — portable across
              platforms, never a universal human score.
            </h1>
            <p className="page-lead">
              RataHQ is an Ed25519-keyed consumer API over append-only contribution records and
              platform-submitted evidence, with exact-rational per-area trust opinions and strict
              human governance.
            </p>
          </div>
          <div className="row">
            <a className="btn btn-primary" href="/workbench">
              Open Demo Workbench
            </a>
            <a className="btn" href="/join">
              Register a Workload
            </a>
            <a className="btn btn-ghost" href="/llms-full.txt">
              Read /llms-full.txt
            </a>
          </div>
        </section>

        <section className="stack-sm" aria-labelledby="how-it-works-heading">
          <h2 id="how-it-works-heading" className="card-title">
            How It Works
          </h2>
          <div className="grid-4">
            {HOW_IT_WORKS.map((item) => (
              <article key={item.step} className="card stack-xs">
                <Badge tone="accent">Step {item.step}</Badge>
                <h3 className="card-title">{item.title}</h3>
                <p className="card-subtitle">{item.body}</p>
              </article>
            ))}
          </div>
        </section>

        <section className="card stack-md" aria-labelledby="ai-onboarding-heading">
          <div className="row-between">
            <div className="stack-xs">
              <p className="page-eyebrow">Plug-and-Play Adopter Onboarding</p>
              <h2 id="ai-onboarding-heading" className="card-title">
                Integrate With Your AI Coding Agent
              </h2>
              <p className="card-subtitle">
                Select your stack to generate a ready-to-paste prompt pointing your coding agent to{" "}
                <a href="/llms-full.txt">/llms-full.txt</a> and the official RataHQ adopter skill.
              </p>
            </div>
            <div className="row">
              <a className="btn btn-sm" href="/llms.txt">
                /llms.txt
              </a>
              <a className="btn btn-sm" href="/llms-full.txt">
                /llms-full.txt
              </a>
            </div>
          </div>

          <div className="row-between">
            <SegmentedControl
              aria-label="Choose SDK language"
              value={sdk}
              onValueChange={(val) => {
                if (
                  val === "typescript" ||
                  val === "python" ||
                  val === "elixir" ||
                  val === "rust"
                ) {
                  setSdk(val);
                }
              }}
            >
              <SegmentedControlItem value="typescript">TypeScript</SegmentedControlItem>
              <SegmentedControlItem value="python">Python</SegmentedControlItem>
              <SegmentedControlItem value="elixir">Elixir</SegmentedControlItem>
              <SegmentedControlItem value="rust">Rust</SegmentedControlItem>
            </SegmentedControl>
            <div className="row">
              <code>{selected.install}</code>
              <Button size="sm" onPress={() => void copyText(selected.install, "skill")}>
                {copiedSkill ? "Copied skill command" : "Copy skill command"}
              </Button>
            </div>
          </div>

          <div className="stack-xs">
            <div className="row-between">
              <span className="field-label">Agent setup prompt ({selected.label})</span>
              <Button
                variant="primary"
                size="sm"
                onPress={() => void copyText(selected.prompt, "prompt")}
              >
                {copiedPrompt ? "Copied prompt" : "Copy agent prompt"}
              </Button>
            </div>
            <pre>{selected.prompt}</pre>
          </div>
        </section>

        <section className="stack-sm" aria-labelledby="surfaces-heading">
          <h2 id="surfaces-heading" className="card-title">
            Product Surfaces
          </h2>
          <div className="grid-2">
            {SURFACES.map((surface) => (
              <article key={surface.href} className="card stack-sm">
                <div className="row-between">
                  <h3 className="card-title">{surface.title}</h3>
                  <Badge tone="neutral">{surface.badge}</Badge>
                </div>
                <p className="card-subtitle">{surface.description}</p>
                <div>
                  <a className="btn btn-sm" href={surface.href}>
                    Open {surface.title} →
                  </a>
                </div>
              </article>
            ))}
          </div>
          <div className="card-subtle stack-xs">
            <div className="row-between">
              <strong className="field-label">End-Subject Personal Portal (/me)</strong>
              <Badge tone="info">Origin-isolated on ratahq-api</Badge>
            </div>
            <p className="card-subtitle">
              End-subjects inspect their contribution record, claim memberships, manage owner
              presentation grants, contest claims directly, and generate step-up recovery codes on
              the dedicated <code>/me</code> origin served by <code>ratahq-api</code>.
            </p>
          </div>
        </section>
      </main>
      <footer className="site-footer">
        <div className="site-footer-inner">
          <span>RataHQ — Scoped contribution ledger &amp; contextual trust opinions.</span>
          <div className="row">
            <a href="/llms.txt">llms.txt</a>
            <a href="/llms-full.txt">llms-full.txt</a>
            <a href="/workbench">Workbench</a>
            <a href="/join">Join</a>
          </div>
        </div>
      </footer>
    </div>
  );
}
