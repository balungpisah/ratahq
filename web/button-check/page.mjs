// Drives one BUILT page: loads the HTML and scripts exactly as served, presses its controls,
// and records every request each press sends.

import { webcrypto } from "node:crypto";
import { build } from "esbuild";
import { JSDOM, VirtualConsole } from "jsdom";

const CONTROLS =
  'button, input[type="submit"], input[type="button"], [role="button"], [role="tab"], [role="switch"], [role="radio"], [role="combobox"]';

/** Bundle a served module and its served imports into one classic script jsdom can run. */
async function bundleServed(origin, src) {
  const result = await build({
    entryPoints: [new URL(src, origin).href],
    bundle: true,
    write: false,
    format: "iife",
    logLevel: "silent",
    plugins: [
      {
        name: "served",
        setup(plugin) {
          plugin.onResolve({ filter: /.*/ }, (args) => ({
            path: new URL(args.path, args.importer || origin).href,
            namespace: "served",
          }));
          plugin.onLoad({ filter: /.*/, namespace: "served" }, async (args) => {
            const response = await fetch(args.path);
            if (!response.ok) throw new Error(`${args.path} answered ${response.status}`);
            return { contents: await response.text(), loader: "js" };
          });
        },
      },
    ],
  });
  return result.outputFiles[0].text;
}

const is = (actual, wanted) =>
  typeof wanted === "string" ? actual === wanted : wanted.test(actual);
const matches = (request, wanted) => {
  const [method, pattern] = wanted.split(" ");
  const segments = pattern.split("/");
  const actual = request.path.split("/");
  return (
    request.method === method &&
    segments.length === actual.length &&
    segments.every((segment, index) => segment === "*" || segment === actual[index])
  );
};
const text = (element) => (element?.textContent ?? "").replace(/\s+/g, " ").trim();

/** Keeps the cookies one browser would hold. */
export function keepCookies(cookies, response) {
  for (const issued of response.headers.getSetCookie()) {
    const [pair, ...attributes] = issued.split(";");
    const at = pair.indexOf("=");
    const ended = attributes.some((attribute) => /^\s*max-age=0\s*$/i.test(attribute));
    if (ended) cookies.delete(pair.slice(0, at));
    else cookies.set(pair.slice(0, at), pair.slice(at + 1));
  }
}
export const cookieHeader = (cookies) =>
  cookies.size > 0
    ? { cookie: [...cookies].map(([name, value]) => `${name}=${value}`).join("; ") }
    : {};

export async function openPage(origin, path, coverage, cookies = new Map()) {
  const documentResponse = await fetch(new URL(path, origin));
  if (!documentResponse.ok) throw new Error(`${path} answered ${documentResponse.status}`);
  const pageErrors = [];
  const virtualConsole = new VirtualConsole();
  virtualConsole.on("jsdomError", (error) => {
    // Leaving for the sign-in provider and downloading a file are the two things jsdom cannot do.
    if (!/Not implemented: navigation/.test(error.message)) pageErrors.push(error.message);
  });
  // React reports a page that failed to draw here.
  virtualConsole.on("error", (error) => pageErrors.push(String(error?.stack ?? error)));
  const dom = new JSDOM(await documentResponse.text(), {
    url: new URL(path, origin).href,
    pretendToBeVisual: true,
    runScripts: "outside-only",
    virtualConsole,
  });
  const { window } = dom;
  const { document } = window;

  // Browser features jsdom lacks. Byte arrays must belong to the page's own realm.
  const own = (bytes) => window.Uint8Array.from(bytes);
  window.TextEncoder = class {
    encode(value) {
      return own(new TextEncoder().encode(value));
    }
  };
  window.TextDecoder = TextDecoder;
  const crypto = {
    getRandomValues(array) {
      array.set(webcrypto.getRandomValues(new Uint8Array(array.length)));
      return array;
    },
    subtle: {
      digest: async (algorithm, data) =>
        own(new Uint8Array(await webcrypto.subtle.digest(algorithm, Uint8Array.from(data)))).buffer,
    },
  };
  Object.defineProperty(window, "crypto", { value: crypto });
  Object.defineProperty(window.navigator, "clipboard", { value: { writeText: async () => {} } });
  // A device that always confirms.
  window.PublicKeyCredential = class {
    static parseRequestOptionsFromJSON(options) {
      if (!options.challenge) throw new TypeError("these are not passkey options");
      return options;
    }
    static parseCreationOptionsFromJSON = this.parseRequestOptionsFromJSON;
    constructor(response) {
      this.response = response;
    }
    toJSON() {
      const id = "AQEBAQEBAQEBAQEBAQEBAQ";
      return { id, rawId: id, type: "public-key", response: this.response };
    }
  };
  const credential = async (response) =>
    new window.PublicKeyCredential({ clientDataJSON: "e30", ...response });
  Object.defineProperty(window.navigator, "credentials", {
    value: {
      create: () => credential({ attestationObject: "oA" }),
      get: () => credential({ authenticatorData: "AA", signature: "AA" }),
    },
  });
  window.URL.createObjectURL = () => "blob:stand-in";
  window.URL.revokeObjectURL = () => {};
  window.matchMedia ??= () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  });
  window.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  window.performance.getEntriesByType ??= () => [];
  window.Element.prototype.getAnimations ??= () => [];
  window.Element.prototype.scrollIntoView ??= () => {};

  let inFlight = 0;
  let requests = [];
  window.fetch = async (target, init = {}) => {
    const url = new URL(target, window.location.href);
    if (url.origin !== window.location.origin) throw new Error(`cross-origin request to ${url}`);
    const { signal: _signal, credentials: _credentials, ...rest } = init;
    const record = {
      method: init.method ?? "GET",
      path: url.pathname,
      status: 0,
      detail: "",
    };
    requests.push(record);
    inFlight += 1;
    try {
      const response = await fetch(url, {
        ...rest,
        headers: {
          ...init.headers,
          ...cookieHeader(cookies),
          "x-forwarded-for": coverage.nextClientAddress(),
        },
      });
      keepCookies(cookies, response);
      record.status = response.status;
      if (!response.ok) {
        const { code, detail } = await response.clone().json().catch(() => ({}));
        record.detail = `${code}: ${detail}`;
      }
      return response;
    } finally {
      inFlight -= 1;
    }
  };

  // "Nobody is signed in" is an answer to the session question, not a refusal.
  const refusals = (sent) =>
    sent
      .filter((request) => request.status < 200 || request.status >= 300)
      .filter((request) => !(request.status === 401 && /\/session$/.test(request.path)))
      // Only a session signed in to RataHQ itself has passkeys; any other is told so.
      .filter((request) => !(request.status === 403 && /\/subject\/passkeys$/.test(request.path)))
      .map(
        (request) =>
          `${request.method} ${request.path} answered ${request.status} ${request.detail}`,
      );
  // Requests no button press sent: on opening the page, a tab or a list.
  const checkOwnRequests = () => {
    const problems = refusals(requests);
    requests = [];
    if (problems.length > 0) {
      coverage.failed({ key: `${surface} without a press` }, problems, page.context);
    }
  };

  const settle = async () => {
    for (let quiet = 0; quiet < 3; ) {
      await new Promise((done) => setTimeout(done, 8));
      quiet = inFlight === 0 ? quiet + 1 : 0;
    }
  };

  const visible = (element) => !element.closest('[hidden], [inert], [aria-hidden="true"]');
  const labelOf = (element) => {
    const by = element.getAttribute("aria-labelledby");
    const labelled = by ? by.split(/\s+/).map((id) => text(document.getElementById(id))) : [];
    return (
      element.getAttribute("aria-label") || labelled.join(" ").trim() || text(element) || "(none)"
    );
  };
  const kindOf = (element) => {
    const role = element.getAttribute("role");
    if (["tab", "switch", "radio", "combobox"].includes(role)) return role;
    if (element.getAttribute("aria-haspopup") === "listbox") return "combobox";
    return "button";
  };
  const headingOf = (element) => {
    for (let node = element.parentElement; node; node = node.parentElement) {
      const heading = node.querySelector("h1, h2, h3");
      if (heading) return text(heading);
    }
    return "";
  };
  const surface = path.split("?")[0];
  const describe = (element) => {
    const kind = kindOf(element);
    const label = labelOf(element);
    // The nearest heading of a tab is inside whichever panel is open.
    const place = kind === "tab" ? [surface, label] : [surface, headingOf(element), label];
    return { surface, kind, label, key: place.join(" › ") };
  };
  const controls = (kind) =>
    [...document.querySelectorAll(CONTROLS)].filter(
      (element) => visible(element) && (!kind || kindOf(element) === kind),
    );
  const disabled = (element) =>
    element.disabled || element.getAttribute("aria-disabled") === "true";
  const observe = () => {
    for (const element of controls()) if (!disabled(element)) coverage.seen(describe(element));
  };

  // The page lacks something a person needs here. Recorded, so the rest of the page still runs.
  const missing = (problem) =>
    coverage.failed({ key: surface }, [`missing: ${problem}`], page.context);

  const one = (kind, label, within) => {
    const matches = controls(kind).filter(
      (element) =>
        is(labelOf(element), label) && (!within || headingOf(element) === within),
    );
    if (matches.length === 1) return matches[0];
    missing(`${matches.length} controls (${kind}) are labelled ${label}`);
    return null;
  };

  /**
   * Whether an agent's press on a marked control asks the person, who then says no. It asks only
   * when exactly one registered request stands behind the mark.
   */
  const agentAsks = async (element) => {
    const mark = element.getAttribute("data-agent-confirm").trim().slice(0, 200);
    const agent = window.__ratahqAgent;
    const ref = agent.snapshot().find((item) => item.confirm === mark)?.ref ?? labelOf(element);
    let answer = null;
    const acting = agent.act({ steps: [{ ref, action: "press" }] }).then((result) => {
      answer = result;
    });
    const question = () => document.querySelector('[role="alertdialog"]');
    for (let waited = 0; waited < 100 && !answer && !question(); waited += 1) await settle();
    const asked = question();
    if (!asked) return false;
    [...asked.querySelectorAll("button")].find((button) => text(button) === "Cancel").click();
    await acting;
    await settle();
    return true;
  };

  const rowText = (row) => [...row.cells].map(text).join(" ");

  const page = {
    window,
    document,
    settle,
    pageErrors,
    context: "",
    missing,
    text: () => text(document.body),

    async tab(label) {
      const element = one("tab", label);
      if (!element) return;
      coverage.pressed(describe(element));
      element.click();
      await settle();
      observe();
    },

    /** Fill the visible field with this label. */
    async fill(label, value, within) {
      const matches = [...document.querySelectorAll("label")].filter(
        (element) =>
          is(text(element), label) &&
          visible(element) &&
          (!within || headingOf(element) === within),
      );
      if (matches.length !== 1) {
        missing(`${matches.length} fields are labelled ${label}`);
        return;
      }
      const input = document.getElementById(matches[0].htmlFor);
      if (input.type === "file") {
        const file = new window.File([value], "input.json", { type: "application/json" });
        file.text = async () => value;
        Object.defineProperty(input, "files", { configurable: true, value: [file] });
        input.dispatchEvent(new window.Event("change", { bubbles: true }));
      } else {
        const prototype =
          input.tagName === "TEXTAREA"
            ? window.HTMLTextAreaElement.prototype
            : window.HTMLInputElement.prototype;
        Object.getOwnPropertyDescriptor(prototype, "value").set.call(input, value);
        input.dispatchEvent(new window.Event("input", { bubbles: true }));
      }
      await settle();
      observe();
    },

    async options(label) {
      const trigger = one("combobox", label);
      if (!trigger) return [];
      trigger.click();
      await settle();
      const found = [...document.querySelectorAll('[role="option"]')].filter(visible).map(text);
      coverage.options(describe(trigger), found);
      trigger.click();
      await settle();
      return found;
    },

    async choose(label, option) {
      const trigger = one("combobox", label);
      if (!trigger) return;
      coverage.pressed(describe(trigger));
      trigger.click();
      await settle();
      const items = [...document.querySelectorAll('[role="option"]')].filter(visible);
      coverage.options(describe(trigger), items.map(text));
      const item = items.find((element) => text(element) === option);
      if (!item) throw new Error(`${surface}: ${label} does not offer ${option}`);
      item.click();
      await settle();
      coverage.chosen(describe(trigger), option);
      observe();
    },

    /**
     * Press one button. `expected` lists the requests it must send, as "METHOD /path" with `*`
     * for one path segment; an empty list means the button works without a request.
     */
    async press(label, expected = [], { kind = "button", within } = {}) {
      observe();
      const element = one(kind, label, within);
      if (!element) return;
      const control = describe(element);
      const wasDisabled = disabled(element);
      checkOwnRequests();
      const problems = [];
      if (!wasDisabled && element.hasAttribute("data-agent-confirm")) {
        if (!(await agentAsks(element))) {
          problems.push("it is marked for confirmation, but an agent's press asks nobody");
        }
        if (requests.length > 0) problems.push("an agent's refused press sent a request");
        requests = [];
      }
      element.click();
      await settle();
      // A slow machine may still be signing; a refusal or a dead button ends the wait early.
      const answered = () =>
        wasDisabled ||
        requests.some((request) => request.status >= 400) ||
        expected.every((wanted) => requests.some((request) => matches(request, wanted)));
      for (let waited = 0; waited < 100 && !answered(); waited += 1) await settle();
      const sent = requests;
      requests = [];
      coverage.pressed(control);
      if (sent.length > 0) coverage.sent(surface);
      problems.push(...refusals(sent));
      for (const wanted of expected) {
        if (!sent.some((request) => matches(request, wanted))) problems.push(`never sent ${wanted}`);
      }
      for (const request of sent) {
        if (!expected.some((wanted) => matches(request, wanted))) {
          problems.push(`sent an unexpected ${request.method} ${request.path}`);
        }
      }
      if (wasDisabled) problems.push("the button is disabled although every field is filled");
      if (problems.length > 0) coverage.failed(control, problems, page.context);
      observe();
    },

    /** The buttons in table rows, with the text of their row. */
    rows: (label) =>
      controls("button")
        .filter((element) => element.closest("tr") && is(labelOf(element), label))
        .map((element) => ({ label: labelOf(element), row: rowText(element.closest("tr")) })),

    isDisabled(label) {
      const element = one("button", label);
      return !element || disabled(element);
    },
    has: (label) => controls("button").some((element) => is(labelOf(element), label)),
    close() {
      checkOwnRequests();
      window.close();
    },
  };

  for (const script of document.querySelectorAll("script[src]")) {
    const src = script.getAttribute("src");
    window.eval(
      script.type === "module"
        ? await bundleServed(origin, src)
        : await (await fetch(new URL(src, origin))).text(),
    );
  }
  await settle();
  observe();
  return page;
}
