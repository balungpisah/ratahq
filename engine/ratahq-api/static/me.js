// The end-person surface. It talks only to /api/v1/subject/* on this origin with the
// browser's own host-only session cookie. It holds no credential, never calls an operator or
// management route, and never sends a bearer credential. Every value from the server is
// rendered as text; nothing is parsed as markup.
"use strict";
(() => {
  const $ = (id) => document.getElementById(id);
  const params = new URLSearchParams(window.location.search);
  const outcomes = {
    signin: {
      ok: "Signed in.",
      redeemed: "Invitation redeemed. Sign in once more to open your session.",
      failed: "Sign-in could not be completed.",
    },
    stepup: {
      leave: "Confirmed. You can now leave (for five minutes).",
      link: "Confirmed. Now sign in with the account you want to link.",
      unlink: "Confirmed. You can now remove a sign-in method (for five minutes).",
      "recovery-codes": "Confirmed. You can now create recovery codes (for five minutes).",
      failed: "Confirmation could not be completed. Nothing was changed.",
    },
    link: {
      ok: "The account is linked.",
      conflict: "That account is already linked elsewhere. Nothing was changed.",
      failed: "Linking could not be completed. Nothing was changed.",
    },
  };
  for (const [flow, messages] of Object.entries(outcomes)) {
    const outcome = params.get(flow);
    if (outcome && Object.hasOwn(messages, outcome)) {
      $("me-outcome").textContent = messages[outcome];
    }
  }
  const consequences = {
    "removes-last-sign-in": "This is your only sign-in method: after removing it you cannot sign in to this membership until your application gives you a new invitation.",
    "ends-this-session": "You signed in with this method: removing it ends this session. Your other methods keep working.",
    "removes-one-sign-in": "This method stops working. This session and your other methods keep working.",
  };
  // Never prefilled from the URL: a crafted link must not choose which application's provider
  // the person is sent to. Only the person's own earlier entry is remembered.
  $("me-application").value = window.localStorage.getItem("ratahq-me-application") || "";
  $("me-route-id").value = window.localStorage.getItem("ratahq-me-route") || "primary";
  let session = null;
  let pending = null;
  let grantsConsentRevision = 0;
  let nextRecordCursor = null;

  function say(message) {
    $("me-outcome").textContent = message;
  }

  function idempotencyKey() {
    const bytes = new Uint8Array(24);
    window.crypto.getRandomValues(bytes);
    return btoa(String.fromCharCode(...bytes)).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
  }

  function route() {
    return $("me-route-id").value.trim();
  }

  async function begin(path, body, headers) {
    const response = await fetch(path, {
      method: "POST",
      credentials: "same-origin",
      headers: { "content-type": "application/json", ...headers },
      body: JSON.stringify(body),
    });
    if (!response.ok) {
      const problem = await response.json().catch(() => ({}));
      say(problem.code === "subject-step-up-required"
        ? "Please confirm it's you first."
        : "That could not be started.");
      return;
    }
    const started = await response.json();
    window.location.assign(started.authorization_url);
  }

  function coordinates() {
    const value = { application: $("me-application").value.trim(), route: route() };
    window.localStorage.setItem("ratahq-me-application", value.application);
    window.localStorage.setItem("ratahq-me-route", value.route);
    return value;
  }

  $("me-recover").addEventListener("submit", async (event) => {
    event.preventDefault();
    const code = $("me-recovery-code").value.trim();
    $("me-recovery-code").value = "";
    const response = await fetch("/api/v1/subject/recovery/attempts", {
      method: "POST",
      credentials: "same-origin",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ application: coordinates().application, code }),
    });
    say(response.ok
      ? "Recovery has begun. An adjudicator can complete it after the waiting period."
      : "That recovery code could not be used.");
    await refresh();
  });

  $("me-route").addEventListener("submit", (event) => {
    event.preventDefault();
    begin("/api/v1/subject/login", coordinates(), {});
  });
  $("me-redeem").addEventListener("submit", (event) => {
    event.preventDefault();
    const invitation = $("me-invitation").value.trim();
    $("me-invitation").value = "";
    begin("/api/v1/subject/invitations/redeem", { ...coordinates(), invitation }, {});
  });

  function stepUp(action) {
    begin("/api/v1/subject/step-up", { route: route(), action }, { "x-csrf-token": session.csrf_token });
  }

  function steppedUpFor(action) {
    return session && session.step_up_action === action
      && session.step_up_expires_at_unix_seconds * 1000 > Date.now();
  }

  function steppedUpAny() {
    return session && Boolean(session.step_up_action)
      && session.step_up_expires_at_unix_seconds * 1000 > Date.now();
  }

  async function act(path, body) {
    const init = {
      method: "POST",
      credentials: "same-origin",
      headers: { "x-csrf-token": session.csrf_token, "idempotency-key": idempotencyKey() },
    };
    if (body) {
      init.headers["content-type"] = "application/json";
      init.body = JSON.stringify(body);
    }
    const response = await fetch(path, init);
    const answer = await response.json().catch(() => ({}));
    if (!response.ok) {
      const messages = {
        "subject-step-up-required": "Please confirm it's you again first.",
        "subject-confirmation-required": "What this does has changed. Review it and confirm again.",
        "subject-session-class-insufficient": "This session cannot do that.",
      };
      say(messages[answer.code] || "That could not be completed. Nothing was changed.");
    }
    await refresh();
    return response.ok ? answer : null;
  }

  function confirm(textMessage, run) {
    pending = run;
    $("me-confirm-text").textContent = textMessage;
    $("me-confirm-check").checked = false;
    $("me-confirm").hidden = false;
  }
  $("me-confirm-cancel").addEventListener("click", () => {
    pending = null;
    $("me-confirm").hidden = true;
  });
  $("me-confirm-go").addEventListener("click", async () => {
    if (!pending || !$("me-confirm-check").checked) return;
    const run = pending;
    pending = null;
    $("me-confirm").hidden = true;
    await run();
  });

  function text(tag, content) {
    const node = document.createElement(tag);
    node.textContent = content;
    return node;
  }

  function renderRecord(record, append) {
    const container = $("me-record");
    if (!append) container.replaceChildren();
    nextRecordCursor = null;
    for (const membership of record.memberships) {
      const block = document.createElement("article");
      block.append(text("h3", `${membership.application}${membership.current_session ? " (this session)" : ""}`));
      block.append(text("p", `Membership ${membership.membership_handle}: ${membership.state}`));
      if (!membership.projection) {
        block.append(text("p", "Ended: no live record is shown."));
      } else if (membership.projection.claims.length === 0) {
        block.append(text("p", "Nothing recorded yet."));
      } else {
        const list = document.createElement("ul");
        for (const claim of membership.projection.claims) {
          const item = document.createElement("li");
          item.append(text("span", `${claim.signal_type} · ${claim.state}${claim.finalized ? " (final)" : ""}${claim.confidential ? " · confidential (only you see this)" : ""} · `));
          if (/^https:\/\//.test(claim.contest_path)) {
            const contest = document.createElement("a");
            contest.href = claim.contest_path;
            contest.rel = "noopener noreferrer";
            contest.textContent = "contest at platform";
            item.append(contest);
          } else {
            item.append(text("span", `contest at: ${claim.contest_path}`));
          }
          if (!claim.finalized && claim.state !== "disputed") {
            item.append(text("span", " · "));
            const directContest = text("button", "Contest directly");
            directContest.type = "button";
            directContest.addEventListener("click", () => {
              confirm(`Record a dispute directly on claim ${claim.claim_id}?`, async () => {
                const answer = await act(
                  `/api/v1/subject/claims/${encodeURIComponent(claim.claim_id)}/contest`,
                  { reason: "subject-direct-contestation" },
                );
                if (answer) say(`Dispute recorded for claim ${claim.claim_id}.`);
              });
            });
            item.append(directContest);
          }
          list.append(item);
        }
        block.append(list);
        if (membership.projection.truncated && membership.projection.next_cursor) {
          nextRecordCursor = membership.projection.next_cursor;
          block.append(text("p", "More records exist than are shown here."));
        }
      }
      container.append(block);
    }
    $("me-record-pagination").hidden = !nextRecordCursor;
  }

  function renderGrants(view) {
    grantsConsentRevision = view.consent_revision || 0;
    $("me-grants-revision").textContent = `Consent revision: ${grantsConsentRevision}`;
    const list = $("me-grants-list");
    list.replaceChildren();
    if (!view.grants || view.grants.length === 0) {
      list.append(text("li", "No active presentation grants."));
      return;
    }
    for (const grant of view.grants) {
      const item = document.createElement("li");
      item.append(text(
        "span",
        `${grant.grant_id} · ${grant.purpose} · recipient ${grant.recipient} · ${grant.period_starts_at_unix_seconds}..${grant.period_ends_at_unix_seconds} `,
      ));
      const withdraw = text("button", "Withdraw");
      withdraw.type = "button";
      withdraw.addEventListener("click", () => {
        confirm(`Withdraw presentation grant ${grant.grant_id}?`, async () => {
          const answer = await act(
            `/api/v1/subject/grants/${encodeURIComponent(grant.grant_id)}/withdraw`,
            { expected_consent_revision: grantsConsentRevision },
          );
          if (answer) say(`Withdrew grant ${grant.grant_id}.`);
        });
      });
      item.append(withdraw);
      list.append(item);
    }
  }

  function renderBindings(view) {
    const list = $("me-bindings");
    list.replaceChildren();
    for (const binding of view.bindings) {
      const item = document.createElement("li");
      item.append(text("span", `${binding.issuer}${binding.current_session ? " (this session)" : ""} `));
      const remove = text("button", "Remove");
      remove.type = "button";
      remove.addEventListener("click", () => {
        if (!steppedUpFor("unlink")) {
          stepUp("unlink");
          return;
        }
        confirm(consequences[binding.unlink_consequence] || binding.unlink_consequence, () =>
          act("/api/v1/subject/bindings/unlink", {
            binding_ref: binding.binding_ref,
            acknowledged_consequence: binding.unlink_consequence,
          }));
      });
      item.append(remove);
      list.append(item);
    }
  }

  $("me-record-next").addEventListener("click", async () => {
    if (!nextRecordCursor) return;
    const response = await fetch(
      `/api/v1/subject/record?after_claim_id=${encodeURIComponent(nextRecordCursor)}`,
      { credentials: "same-origin" },
    );
    if (response.ok) renderRecord(await response.json(), true);
  });

  $("me-claim-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const token = $("me-claim-token").value.trim();
    $("me-claim-token").value = "";
    if (!token) return;
    const answer = await act("/api/v1/subject/claims/accept", { claim_token: token });
    if (answer) say("Membership claimed.");
  });

  $("me-grant-create").addEventListener("submit", async (event) => {
    event.preventDefault();
    if (!steppedUpAny()) {
      stepUp("link");
      return;
    }
    const grantId = $("me-grant-id").value.trim();
    const recipient = $("me-grant-recipient").value.trim();
    const purpose = $("me-grant-purpose").value;
    const start = Number.parseInt($("me-grant-start").value, 10);
    const end = Number.parseInt($("me-grant-end").value, 10);
    const answer = await act("/api/v1/subject/grants", {
      owner_presentation_grant_id: grantId,
      purpose,
      recipient,
      period: { starts_at_unix_seconds: start, ends_at_unix_seconds: end },
      expected_consent_revision: grantsConsentRevision,
    });
    if (answer) {
      $("me-grant-id").value = "";
      $("me-grant-recipient").value = "";
      say(`Created presentation grant ${grantId}.`);
    }
  });

  $("me-link").addEventListener("click", () => stepUp("link"));
  $("me-codes").addEventListener("click", async () => {
    if (!steppedUpFor("recovery-codes")) {
      stepUp("recovery-codes");
      return;
    }
    const answer = await act("/api/v1/subject/recovery-codes", null);
    const list = $("me-codes-list");
    list.replaceChildren();
    for (const code of (answer && answer.result && answer.result.codes) || []) {
      list.append(text("li", code));
    }
  });
  $("me-contest").addEventListener("click", () => {
    confirm("Stopping this recovery means it can never complete. Do this only if you did not start it.", () =>
      act("/api/v1/subject/recovery/contest", null));
  });
  $("me-link-continue").addEventListener("click", () => {
    begin("/api/v1/subject/bindings/link", { route: route() }, { "x-csrf-token": session.csrf_token });
  });
  $("me-leave").addEventListener("click", () => {
    if (!steppedUpFor("leave")) {
      stepUp("leave");
      return;
    }
    confirm("Leaving ends every session and sign-in method of this membership.", () =>
      act("/api/v1/subject/memberships/current/leave", null));
  });
  $("me-close").addEventListener("click", () => {
    if (!steppedUpFor("leave")) {
      stepUp("leave");
      return;
    }
    confirm("Closing makes this membership terminated. It cannot be undone.", () =>
      act("/api/v1/subject/memberships/current/close-departure", null));
  });

  function hideAll() {
    for (const id of [
      "me-session",
      "me-logout",
      "me-record-panel",
      "me-claim-panel",
      "me-grants-panel",
      "me-signins-panel",
      "me-leave-panel",
      "me-departure-panel",
      "me-recovery-panel",
      "me-codes-panel",
    ]) {
      $(id).hidden = true;
    }
  }

  async function refresh() {
    const response = await fetch("/api/v1/subject/session", { credentials: "same-origin" });
    if (!response.ok) {
      hideAll();
      session = null;
      return;
    }
    session = await response.json();
    $("me-session-application").textContent = session.application;
    $("me-session-handle").textContent = session.membership_handle;
    $("me-session-class").textContent = session.class;
    $("me-session-expires").textContent = new Date(session.absolute_expires_at_unix_seconds * 1000).toISOString();
    $("me-session-stepup").textContent = session.step_up_action
      ? `${session.step_up_action} until ${new Date(session.step_up_expires_at_unix_seconds * 1000).toISOString()}`
      : "nothing yet";
    $("me-session").hidden = false;
    $("me-logout").hidden = false;
    const ordinary = session.class === "ordinary";
    $("me-claim-panel").hidden = !ordinary;
    $("me-signins-panel").hidden = !ordinary;
    $("me-leave-panel").hidden = !ordinary;
    $("me-departure-panel").hidden = session.class !== "departure";
    $("me-codes-panel").hidden = !ordinary;
    if (session.recovery) {
      const until = new Date(session.recovery.quarantine_until_unix_seconds * 1000).toISOString();
      $("me-recovery-text").textContent = session.recovery.contested
        ? "A recovery of your account was stopped."
        : `A recovery of your account is waiting until ${until}.`;
      $("me-contest").hidden = session.recovery.contested || session.recovery_code_session === true;
      $("me-recovery-panel").hidden = false;
    } else {
      $("me-recovery-panel").hidden = true;
    }
    $("me-link-continue").hidden = !steppedUpFor("link");
    if (ordinary || session.class === "rights-recovery") {
      const record = await fetch("/api/v1/subject/record", { credentials: "same-origin" });
      if (record.ok) {
        renderRecord(await record.json(), false);
        $("me-record-panel").hidden = false;
      }
      const grants = await fetch("/api/v1/subject/grants", { credentials: "same-origin" });
      if (grants.ok) {
        renderGrants(await grants.json());
        $("me-grants-panel").hidden = false;
      }
    } else {
      $("me-record-panel").hidden = true;
      $("me-grants-panel").hidden = true;
    }
    if (ordinary) {
      const bindings = await fetch("/api/v1/subject/bindings", { credentials: "same-origin" });
      if (bindings.ok) renderBindings(await bindings.json());
    }
  }

  $("me-logout").addEventListener("click", async () => {
    if (!session) return;
    await fetch("/api/v1/subject/logout", {
      method: "POST",
      credentials: "same-origin",
      headers: { "x-csrf-token": session.csrf_token },
    });
    await refresh();
  });

  refresh();
})();
