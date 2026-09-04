"use strict";
const bodyEl = document.getElementById("body");
const keyEl = document.getElementById("key");
const grantEl = document.getElementById("grant");
const statusEl = document.getElementById("status");
const problemEl = document.getElementById("problem");
let lastClaimId = null;

function showStatus(text) {
  statusEl.textContent = text;
}

function showProblem(value, status) {
  if (value === null) {
    problemEl.textContent = "(none)";
    return;
  }
  problemEl.textContent = "HTTP " + status + "\n" + JSON.stringify(value, null, 2);
}

async function readJson(response) {
  const text = await response.text();
  try {
    return JSON.parse(text);
  } catch (e) {
    return { raw: text };
  }
}

document.getElementById("submit").addEventListener("click", async () => {
  showStatus("submitting…");
  showProblem(null);
  let claim;
  try {
    claim = JSON.parse(bodyEl.value);
  } catch (e) {
    showStatus("local error: body is not valid JSON");
    return;
  }
  const payload = {
    claim,
    expected_participation_epoch: 1,
    owner_presentation_grant_id: grantEl.value.trim(),
  };
  if (keyEl.value.trim() !== "") {
    payload.idempotency_key = keyEl.value.trim();
  }
  let response;
  try {
    response = await fetch("/demo/contribution/typed-claims", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(payload),
    });
  } catch (e) {
    showStatus("network error: " + e);
    return;
  }
  const data = await readJson(response);
  const returnedKey = response.headers.get("idempotency-key");
  if (returnedKey && keyEl.value.trim() === "") {
    keyEl.value = returnedKey;
  }
  if (response.ok) {
    const id = data && data.result && data.result.claim_id;
    lastClaimId = typeof id === "string" ? id : null;
    showStatus("submitted. claim_id=" + lastClaimId);
  } else {
    showStatus("refused: HTTP " + response.status);
    showProblem(data, response.status);
  }
});

document.getElementById("poll").addEventListener("click", async () => {
  if (!lastClaimId) {
    showStatus("no claim to inspect yet — submit first");
    return;
  }
  showStatus("reading dispute state for " + lastClaimId + "…");
  let response;
  try {
    response = await fetch(
      "/demo/contribution/claims/" + encodeURIComponent(lastClaimId) + "/dispute-state",
    );
  } catch (e) {
    showStatus("network error: " + e);
    return;
  }
  const data = await readJson(response);
  if (response.ok) {
    showStatus(JSON.stringify(data, null, 2));
  } else {
    showStatus("refused: HTTP " + response.status);
    showProblem(data, response.status);
  }
});
