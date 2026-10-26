// The end-person surface. It talks only to /api/v1/subject/* on this origin with the
// browser's own host-only session cookie. It holds no credential, never calls an operator or
// management route, and never sends a bearer credential.
"use strict";
(() => {
  const $ = (id) => document.getElementById(id);
  const params = new URLSearchParams(window.location.search);
  const outcomes = {
    ok: "Signed in.",
    redeemed: "Invitation redeemed. Sign in once more to open your session.",
    failed: "Sign-in could not be completed.",
  };
  const outcome = params.get("signin");
  if (outcome && Object.hasOwn(outcomes, outcome)) {
    $("me-outcome").textContent = outcomes[outcome];
  }
  // Never prefilled from the URL: a crafted link must not choose which application's provider
  // the person is sent to. Only the person's own earlier entry is remembered.
  const application = window.localStorage.getItem("ratahq-me-application") || "";
  $("me-application").value = application;
  let csrf = null;

  async function start(path, body) {
    const response = await fetch(path, {
      method: "POST",
      credentials: "same-origin",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    });
    if (!response.ok) {
      $("me-outcome").textContent = outcomes.failed;
      return;
    }
    const started = await response.json();
    window.location.assign(started.authorization_url);
  }

  function coordinates() {
    const value = { application: $("me-application").value.trim(), route: $("me-route-id").value.trim() };
    window.localStorage.setItem("ratahq-me-application", value.application);
    return value;
  }

  $("me-route").addEventListener("submit", (event) => {
    event.preventDefault();
    start("/api/v1/subject/login", coordinates());
  });
  $("me-redeem").addEventListener("submit", (event) => {
    event.preventDefault();
    const invitation = $("me-invitation").value.trim();
    $("me-invitation").value = "";
    start("/api/v1/subject/invitations/redeem", { ...coordinates(), invitation });
  });

  async function refresh() {
    const response = await fetch("/api/v1/subject/session", { credentials: "same-origin" });
    if (!response.ok) {
      $("me-session").hidden = true;
      $("me-logout").hidden = true;
      csrf = null;
      return;
    }
    const session = await response.json();
    csrf = session.csrf_token;
    $("me-session-application").textContent = session.application;
    $("me-session-handle").textContent = session.membership_handle;
    $("me-session-class").textContent = session.class;
    $("me-session-expires").textContent = new Date(session.absolute_expires_at_unix_seconds * 1000).toISOString();
    $("me-session").hidden = false;
    $("me-logout").hidden = false;
  }

  $("me-logout").addEventListener("click", async () => {
    if (!csrf) return;
    await fetch("/api/v1/subject/logout", {
      method: "POST",
      credentials: "same-origin",
      headers: { "x-csrf-token": csrf },
    });
    await refresh();
  });

  refresh();
})();
