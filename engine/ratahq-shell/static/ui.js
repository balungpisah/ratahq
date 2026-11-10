// Shared browser UI for the shell's pages: the journey rail, result panels, UTC date inputs,
// copy/download, and the identifier grammars the pages check before sending. Page-specific
// transport (each page's fetch wrapper) stays with its page.

"use strict";

(() => {
  // The contract's grammars (ratahq-contract valid_consumer_identifier, valid_idempotency_key).
  const IDENTIFIER = /^[A-Za-z0-9](?:[A-Za-z0-9._-]*[A-Za-z0-9])?$/;
  const IDEMPOTENCY_KEY = /^[A-Za-z0-9_-]{22,128}$/;

  function validIdentifier(value, max = 128) {
    return typeof value === "string" && value.length >= 1 && value.length <= max && IDENTIFIER.test(value);
  }

  // A result panel: a toned heading and a definition list; rows with an empty value are omitted.
  function renderResult(node, tone, title, rows = []) {
    if (node === null || node === undefined) return;
    node.className = `result-panel is-${tone}`;
    node.replaceChildren();
    const heading = document.createElement("p");
    heading.className = "result-head";
    const dot = document.createElement("span");
    dot.className = `status-dot is-${tone}`;
    dot.setAttribute("aria-hidden", "true");
    const text = document.createElement("span");
    text.textContent = title;
    heading.append(dot, text);
    node.appendChild(heading);
    const shown = Array.isArray(rows) ? rows.filter(([, value]) => value !== undefined && value !== null && value !== "") : [];
    if (shown.length === 0) return;
    const list = document.createElement("dl");
    list.className = "result-facts";
    for (const [term, value] of shown) {
      const dt = document.createElement("dt");
      dt.textContent = String(term);
      const dd = document.createElement("dd");
      dd.textContent = String(value);
      list.append(dt, dd);
    }
    node.appendChild(list);
  }

  // `YYYY-MM-DD` (UTC) to Unix seconds at the start, or with `endOfDay` the last second, of
  // that day; null for anything that is not a real calendar date.
  function dateToUnixSeconds(value, endOfDay = false) {
    if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return null;
    const [year, month, day] = value.split("-").map(Number);
    const millis = Date.UTC(year, month - 1, day, endOfDay ? 23 : 0, endOfDay ? 59 : 0, endOfDay ? 59 : 0);
    const date = new Date(millis);
    if (
      date.getUTCFullYear() !== year
      || date.getUTCMonth() !== month - 1
      || date.getUTCDate() !== day
      || !Number.isSafeInteger(millis / 1000)
    ) return null;
    return millis / 1000;
  }

  function todayUTC(offsetDays = 0) {
    const now = new Date(Date.now());
    const start = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate()) + offsetDays * 86_400_000;
    return new Date(start).toISOString().slice(0, 10);
  }

  // Copy `text` to the clipboard, falling back to a hidden textarea; true when it was copied.
  async function copyText(text) {
    try {
      if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch {
      // Try the textarea fallback below.
    }
    try {
      const area = document.createElement("textarea");
      area.value = text;
      area.setAttribute("readonly", "");
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.select();
      const copied = document.execCommand?.("copy") === true;
      area.remove();
      return copied;
    } catch {
      return false;
    }
  }

  // Save `text` as a local file; true when the download was started.
  function downloadText(filename, text, type = "application/json;charset=utf-8") {
    try {
      const url = URL.createObjectURL(new Blob([text], { type }));
      const link = document.createElement("a");
      link.href = url;
      link.download = filename;
      document.body.appendChild(link);
      link.click();
      link.remove();
      setTimeout(() => URL.revokeObjectURL(url), 0);
      return true;
    } catch {
      return false;
    }
  }

  // The journey rail: one step pane at a time, every rail step marked todo/current/done/locked.
  //   intents         the page's intent names
  //   position()      the page's mutable { intent, step }
  //   done            the page's Set of completed step keys
  //   isLocked(key)   whether a step needs an unlock first (default: never)
  //   fallback        where a locked or exhausted journey lands
  //   lockedTitle     tooltip on a locked step
  //   scrollWhenSilent  whether a refresh without focus still scrolls the pane into view
  function createJourney({
    intents,
    position,
    done,
    isLocked = () => false,
    fallback = "chooser",
    lockedTitle = "",
    scrollWhenSilent = true,
  }) {
    // Every rail query goes through one helper so the controller is a no-op without a DOM.
    const nodes = (selector) => (typeof document.querySelectorAll === "function" ? [...document.querySelectorAll(selector)] : []);
    const intentSteps = (intent) => nodes(`.rail-step[data-intent="${intent}"]`).map((button) => button.dataset.goto || "");

    function updateRail() {
      for (const button of nodes(".rail-step")) {
        const key = button.dataset.goto || "";
        const locked = isLocked(key);
        const isDone = !locked && done.has(key);
        const current = !locked && !isDone && position().step === key;
        button.classList.toggle("is-done", isDone);
        button.classList.toggle("is-current", current);
        button.classList.toggle("is-locked", locked);
        button.classList.toggle("is-todo", !locked && !isDone && !current);
        if (current) button.setAttribute("aria-current", "step");
        else button.removeAttribute("aria-current");
        if (locked) button.setAttribute("aria-disabled", "true");
        else button.removeAttribute("aria-disabled");
        const status = button.querySelector(".rail-step-status");
        if (status) status.textContent = locked ? "🔒" : isDone ? "✓" : "";
        button.title = locked ? lockedTitle : "";
      }
      for (const item of nodes(".rail-intent")) {
        const intent = item.dataset.intent || "";
        const expanded = intent === position().intent;
        item.classList.toggle("is-active", expanded);
        const header = item.querySelector(".rail-intent-button");
        if (header) header.setAttribute("aria-expanded", expanded ? "true" : "false");
        const list = item.querySelector(".rail-steps");
        if (list) list.hidden = !expanded;
        const note = item.querySelector(".rail-lock-note");
        if (note) note.hidden = !(expanded && intentSteps(intent).some(isLocked));
      }
    }

    function showPane(focus = true) {
      const key = position().step;
      let pane = null;
      for (const section of nodes(".journey-step")) {
        const active = section.dataset.step === key;
        section.hidden = !active;
        if (active) pane = section;
      }
      updateRail();
      if (!pane) return;
      if (focus || scrollWhenSilent) pane.scrollIntoView({ behavior: "smooth", block: "start" });
      if (focus) {
        const heading = pane.querySelector("h2");
        if (heading && typeof heading.focus === "function") heading.focus();
      }
    }

    function goToStep(intent, key) {
      if (intent === null || intents.has(intent)) position().intent = intent;
      position().step = isLocked(key) ? fallback : key;
      showPane();
    }

    function selectIntent(intent, focus = true) {
      if (!intents.has(intent)) return;
      position().intent = intent;
      const steps = intentSteps(intent);
      position().step = steps.some(isLocked)
        ? fallback
        : steps.find((key) => key !== fallback && !done.has(key)) || steps[steps.length - 1] || fallback;
      showPane(focus);
    }

    function markDone(key) {
      if (done.has(key)) return;
      done.add(key);
      updateRail();
    }

    function wire() {
      for (const button of nodes(".rail-step")) {
        button.addEventListener("click", () => goToStep(button.dataset.intent || null, button.dataset.goto || "chooser"));
      }
      for (const button of nodes(".rail-intent-button")) {
        button.addEventListener("click", () => {
          const intent = button.closest(".rail-intent")?.dataset.intent || "";
          selectIntent(intent);
        });
      }
      for (const button of nodes("[data-intent-pick]")) {
        button.addEventListener("click", () => selectIntent(button.dataset.intentPick));
      }
    }

    return Object.freeze({ updateRail, showPane, goToStep, selectIntent, markDone, wire });
  }

  const api = Object.freeze({
    IDENTIFIER,
    IDEMPOTENCY_KEY,
    validIdentifier,
    renderResult,
    dateToUnixSeconds,
    todayUTC,
    copyText,
    downloadText,
    createJourney,
  });
  globalThis.ratahqUi = api;
  if (globalThis.window) globalThis.window.ratahqUi = api;
})();
