#!/usr/bin/env node
// Presses every button of the built pages against the real shell binary and the published
// contract. No live host: the shell runs here, in front of a stand-in API that refuses what the
// contract refuses.
//
//   npm run check:buttons                          builds the shell first; part of `npm test`
//   RATAHQ_SHELL_BIN=/path npm run check:buttons   uses a shell that is already built

import { execFileSync, spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { loadContract } from "./contract.mjs";
import { createCoverage, listControls } from "./inventory.mjs";
import { KNOWN_FAILURES } from "./known-failures.mjs";
import { openPage } from "./page.mjs";
import { SCENARIOS, credential } from "./scenarios.mjs";
import { createStandInApi } from "./stand-in-api.mjs";

const webRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = resolve(webRoot, "..");
const LOOPBACK = "127.0.0.1";

function shellBinary() {
  if (process.env.RATAHQ_SHELL_BIN) return process.env.RATAHQ_SHELL_BIN;
  const output = execFileSync(
    "cargo",
    ["build", "--locked", "-p", "ratahq-shell", "--bin", "ratahq-shell", "--message-format=json"],
    { cwd: resolve(repoRoot, "engine"), encoding: "utf8", maxBuffer: 1 << 28 },
  );
  const built = output
    .split("\n")
    .filter((line) => line.startsWith("{"))
    .map((line) => JSON.parse(line))
    .find((message) => message.executable && message.target?.name === "ratahq-shell");
  if (!built) throw new Error("cargo did not report the ratahq-shell binary");
  return built.executable;
}

const listen = (server) =>
  new Promise((done) => server.listen(0, LOOPBACK, () => done(server.address().port)));

async function freePort() {
  const probe = createServer();
  const port = await listen(probe);
  await new Promise((done) => probe.close(done));
  return port;
}

/** The shell embeds the pages; refuse to test a binary built from other files. */
async function requireCurrentPages(shell) {
  for (const file of ["operator.js", "consumer.js", "workbench.js", "join.js", "runtime.js"]) {
    const served = await (await fetch(`${shell}/static/${file}`)).text();
    const built = readFileSync(resolve(repoRoot, "engine/ratahq-shell/static", file), "utf8");
    if (served !== built) throw new Error(`the shell binary serves an older ${file}; rebuild it`);
  }
}

async function main() {
  const binary = shellBinary();
  const contract = loadContract(resolve(repoRoot, "api/production-consumer-v1"));
  const api = createStandInApi(contract, resolve(repoRoot, "engine/ratahq-api/static"));
  const apiOrigin = `http://${LOOPBACK}:${await listen(api.server)}`;
  const files = mkdtempSync(resolve(tmpdir(), "ratahq-button-check-"));
  const secretFile = (name, content) => {
    const path = resolve(files, name);
    writeFileSync(path, content, { mode: 0o600 });
    return path;
  };
  const operatorSecret = randomBytes(32).toString("base64url");
  const environment = {
    PATH: process.env.PATH,
    RATAHQ_SHELL_BASE_URL: apiOrigin,
    RATAHQ_SHELL_TOKEN_AUDIENCE: "https://ratahq.internal/api/v1/token",
    RATAHQ_SHELL_CREDENTIAL: secretFile("shell.json", JSON.stringify(credential("client-shell"))),
    RATAHQ_SHELL_TRUSTED_PROXY: LOOPBACK,
  };
  // The shell refuses to serve the demo workbench and the operator console from one process.
  const shells = [];
  const startShell = async (extra) => {
    const port = await freePort();
    const origin = `http://${LOOPBACK}:${port}`;
    const child = spawn(binary, [], {
      env: { ...environment, RATAHQ_SHELL_LISTEN: `${LOOPBACK}:${port}`, ...extra },
      stdio: ["ignore", "ignore", "pipe"],
    });
    shells.push(child);
    let log = "";
    child.stderr.on("data", (chunk) => {
      log += chunk;
    });
    for (let attempt = 0; ; attempt += 1) {
      const up = await fetch(`${origin}/healthz`).catch(() => null);
      if (up?.ok) break;
      if (attempt > 200 || child.exitCode !== null) {
        throw new Error(`the shell did not start:\n${log}`);
      }
      await new Promise((done) => setTimeout(done, 50));
    }
    return origin;
  };

  const coverage = createCoverage();
  const broken = [];
  try {
    const demo = await startShell({ RATAHQ_SHELL_DEMO_ROUTES: "enabled" });
    // This one serves every page script; the console below runs the same binary.
    await requireCurrentPages(demo);
    const managed = await startShell({
      RATAHQ_SHELL_DEMO_ROUTES: "disabled",
      RATAHQ_SHELL_MANAGEMENT_BASE_URL: apiOrigin,
      RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE: secretFile(
        "adjudicator.json",
        JSON.stringify(credential("client-adjudicator")),
      ),
      RATAHQ_SHELL_OPERATOR_TOKEN_FILE: secretFile("operator-token", operatorSecret),
    });
    const origins = { me: apiOrigin, operator: managed };

    for (const [surface, { path, run }] of Object.entries(SCENARIOS)) {
      const pages = [];
      const open = async (target) => {
        const page = await openPage(origins[surface] ?? demo, target, coverage);
        pages.push(page);
        return page;
      };
      try {
        await run({ open, api, contract, credential, operatorSecret, repoRoot });
      } catch (error) {
        broken.push(`${path}: the scenario stopped: ${error.message}`);
      }
      for (const page of pages) {
        broken.push(...page.pageErrors.map((error) => `${path}: ${error}`));
        page.close();
      }
    }
  } finally {
    for (const child of shells) child.kill();
    api.server.close();
    api.server.closeAllConnections();
    rmSync(files, { recursive: true, force: true });
  }

  const surfacePaths = Object.fromEntries(
    Object.entries(SCENARIOS).map(([surface, { path }]) => [surface, path]),
  );
  broken.push(...api.crashes, ...coverage.gaps(listControls(webRoot), surfacePaths));

  // A refused request also stops the ones after it; every other problem must be the known one.
  const isKnown = (failure, known) => {
    const own = failure.problems.filter((p) => !/^(never sent|sent an unexpected) /.test(p));
    return (
      known.control.test(failure.control) &&
      own.length > 0 &&
      own.every((problem) => known.problem.test(problem))
    );
  };
  const unknown = coverage.failures.filter(
    (failure) => !KNOWN_FAILURES.some((known) => isKnown(failure, known)),
  );
  for (const known of KNOWN_FAILURES) {
    if (!coverage.failures.some((failure) => isKnown(failure, known))) {
      broken.push(`known-failures.mjs: ${known.control} works now; remove the entry`);
    }
  }

  for (const { control, problems } of unknown) {
    console.error(`FAIL ${control}`);
    for (const problem of problems) console.error(`     ${problem}`);
  }
  for (const problem of [...new Set(broken)]) console.error(`GAP  ${problem}`);
  const known = coverage.failures.length - unknown.length;
  console.log(
    `Button check: ${coverage.presses()} presses, ${unknown.length} failures, ` +
      `${known} known failures, ${new Set(broken).size} gaps.`,
  );
  if (unknown.length > 0 || broken.length > 0) process.exitCode = 1;
}

await main();
