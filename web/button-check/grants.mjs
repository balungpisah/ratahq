#!/usr/bin/env node
// Creates two presentation grants on the built /me page, one by a person's press and one by an
// agent's, against the real service and sign-in rules. The button check next to this one uses a
// stand-in API; this check fails when the page and the service disagree about what creating a
// grant needs.
//
//   npm run check:grants                        builds the service's tests first; the account-page
//                                               gate in scripts/production-consumer runs it
//   RATAHQ_API_TESTS=/path npm run check:grants   uses a test binary that is already built

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { dirname, resolve } from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { createCoverage } from "./inventory.mjs";
import { cookieHeader, keepCookies, openPage } from "./page.mjs";

const engine = resolve(dirname(fileURLToPath(import.meta.url)), "../../engine");
const SERVER = "subject_http_tests::actions::served_page::serve_the_account_page_when_asked";
const subject = "/api/v1/subject";
const refresh = [
  "session",
  "passkeys",
  "accounts",
  "record",
  "grants",
  "bindings",
  "open-leaves",
].map((name) => `GET ${subject}/${name}`);

function testBinary() {
  if (process.env.RATAHQ_API_TESTS) return process.env.RATAHQ_API_TESTS;
  const output = execFileSync(
    "cargo",
    ["test", "--locked", "-p", "ratahq-api", "--lib", "--no-run", "--message-format=json"],
    { cwd: engine, encoding: "utf8", maxBuffer: 1 << 28 },
  );
  const built = output
    .split("\n")
    .filter((line) => line.startsWith("{"))
    .map((line) => JSON.parse(line))
    .find((message) => message.executable && message.target?.name === "ratahq_api");
  if (!built) throw new Error("cargo did not report the ratahq-api test binary");
  return built.executable;
}

const child = spawn(testBinary(), ["--exact", SERVER, "--nocapture"], {
  env: { ...process.env, RATAHQ_SERVE_ACCOUNT_PAGE: "1" },
  stdio: ["pipe", "pipe", "pipe"],
});
let log = "";
child.stderr.on("data", (chunk) => {
  log += chunk;
});

async function serving() {
  for await (const line of createInterface({ input: child.stdout })) {
    if (line.startsWith("serving ")) return JSON.parse(line.slice("serving ".length));
  }
  throw new Error("the service did not start");
}

try {
  const service = await serving();
  const cookies = new Map();
  const coverage = createCoverage();

  const visit = async (url) => {
    const response = await fetch(url, { redirect: "manual", headers: cookieHeader(cookies) });
    keepCookies(cookies, response);
    return response.headers.get("location");
  };
  /** What a browser does once it is sent to the provider: sign in there and come back. */
  const signInAtProvider = async (authorizationUrl) => {
    const back = await visit(authorizationUrl);
    assert.ok(back?.startsWith(service.callback), `the provider refused: ${back}`);
    return visit(service.origin + back.slice(new URL(service.callback).origin.length));
  };
  const start = async (path, more) => {
    const { application, route } = service;
    const response = await fetch(`${service.origin}${subject}/${path}`, {
      method: "POST",
      headers: { "content-type": "application/json", ...cookieHeader(cookies) },
      body: JSON.stringify({ application, route, ...more }),
    });
    keepCookies(cookies, response);
    return signInAtProvider((await response.json()).authorization_url);
  };
  const grantIds = async () => {
    const headers = cookieHeader(cookies);
    const listed = await (await fetch(`${service.origin}${subject}/grants`, { headers })).json();
    return listed.grants.map((grant) => grant.grant_id).sort();
  };

  /** The page as it is after each full load, with the grant form filled in. */
  const openGrants = async (id) => {
    const page = await openPage(service.origin, "/me", coverage, cookies);
    const pageFetch = page.window.fetch;
    page.posts = [];
    page.window.fetch = async (target, init) => {
      const response = await pageFetch(target, init);
      if (init?.method === "POST") {
        const answer = response.clone().json();
        page.posts.push({ path: target, body: JSON.parse(init.body ?? "null"), answer });
      }
      return response;
    };
    await page.tab("Presentation Grants");
    await page.fill("Grant ID", id);
    await page.fill("Recipient", "recipient-reader");
    return page;
  };

  const CREATE = "Create presentation grant";
  const byPerson = (page, expected) => page.press(CREATE, expected);
  const byAgent = async (page, expected) => {
    const step = { ref: CREATE, action: "press" };
    void page.window.__ratahqAgent.act({ steps: [step] });
    const asked = () => page.document.querySelector('[role="alertdialog"] pre');
    for (let waited = 0; waited < 100 && !asked(); waited += 1) await page.settle();
    assert.ok(asked(), "the person was not asked about the agent's press");
    const [line, ...body] = asked().textContent.split("\n");
    await page.press("Approve action", expected);
    // What the person approved is what was sent.
    assert.deepEqual(
      page.posts.map((post) => [`POST ${post.path}`, post.body]),
      [[line, JSON.parse(body.join("\n"))]],
    );
  };
  const finish = (page) => {
    page.close();
    assert.deepEqual(page.pageErrors, []);
    assert.deepEqual(coverage.failures, []);
  };

  const { invitation } = service;
  assert.equal(await start("invitations/redeem", { invitation }), "/me?signin=redeemed");
  assert.equal(await start("login", {}), "/me?signin=ok");

  const created = [];
  for (const [who, press] of Object.entries({ agent: byAgent, person: byPerson })) {
    const id = `owner-grant-by-${who}-0001`;
    let page = await openGrants(id);
    await press(page, [`POST ${subject}/step-up`]);
    finish(page);
    const { authorization_url: authorizationUrl } = await page.posts[0].answer;
    assert.match(await signInAtProvider(authorizationUrl), /^\/me\?/);
    assert.deepEqual(await grantIds(), created);

    page = await openGrants(id);
    await press(page, [`POST ${subject}/grants`, ...refresh]);
    finish(page);
    created.push(id);
    assert.deepEqual(await grantIds(), created);
  }
  console.log(`Grant check: ${created.length} grants confirmed and created on /me.`);
} catch (error) {
  console.error(log);
  throw error;
} finally {
  child.stdin.end();
}
