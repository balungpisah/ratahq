"""Regression probes for workbench and operator mutation safety.

These probes run against the static preview with explicit mocked transport. They
exercise browser state and request bodies; the integrated service journey remains
the authority for backend behavior.
"""

import json
import pathlib
import subprocess
import tempfile
import time


P = pathlib.Path(__file__).resolve().parent
URL = json.loads((P / "evidence/static-preview.json").read_text())["url"]
GC = "/Users/laptopdp/.ghostchrome/bin/ghostchrome"


def gc(*args):
    result = subprocess.run(
        [GC, "-s", "ratahq-frontend-regressions", *args],
        capture_output=True,
        text=True,
        timeout=120,
    )
    if result.returncode:
        raise AssertionError(result.stdout + result.stderr)
    return result.stdout.strip()


def js(expression):
    with tempfile.NamedTemporaryFile("w", suffix=".js", delete=False) as handle:
        handle.write(
            "Promise.resolve(" + expression + ").then(value => "
            "JSON.stringify(value === undefined ? null : value))"
        )
        script = pathlib.Path(handle.name)
    try:
        return json.loads(gc("eval", "--script", str(script), "--raw"))
    finally:
        script.unlink()


def wait_for(expression):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        if js(expression):
            return
        time.sleep(0.1)
    raise AssertionError(f"timed out waiting for {expression}")


def run_workbench():
    gc("goto", URL + "/workbench?frontend-regressions=1")
    result = js(
        r'''(async()=>{
          const json = (data, status = 200) => new Response(JSON.stringify(data), {
            status,
            headers: {"content-type": "application/json"},
          });
          window.captureCalls = [];
          window.fetch = async (path, init = {}) => {
            if (String(path) === "/demo/contribution/typed-claims") {
              window.captureCalls.push({path: String(path), body: init.body});
              if (window.captureCalls.length === 1) throw new Error("capture transport lost");
              return json({result: {claim_id: "claim-regression", state: "active", participation_epoch: 1}});
            }
            return json({result: {event_id: "event-regression", claim_id: "claim-regression", state: "active", participation_epoch: 1}});
          };
          const keyInput = document.getElementById("capture-key");
          keyInput.value = "";
          document.getElementById("capture-submit").click();
          await new Promise(resolve => setTimeout(resolve, 80));
          document.getElementById("capture-submit").click();
          await new Promise(resolve => setTimeout(resolve, 80));
          const firstBodies = window.captureCalls.slice(0, 2).map(call => JSON.parse(call.body));
          const oldKey = firstBodies[0].idempotency_key;
          const draft = JSON.parse(document.getElementById("capture-body").value);
          draft.claim = draft.claim + " (edited)";
          document.getElementById("capture-body").value = JSON.stringify(draft);
          document.getElementById("capture-body").dispatchEvent(new Event("input", {bubbles: true}));
          document.getElementById("capture-submit").click();
          await new Promise(resolve => setTimeout(resolve, 80));
          const edited = JSON.parse(window.captureCalls[2].body);
          const userKey = "UserKey_12345678901234567890";
          keyInput.value = userKey;
          document.getElementById("capture-submit").click();
          await new Promise(resolve => setTimeout(resolve, 80));
          const userKeyBody = JSON.parse(window.captureCalls[3].body);

          window.lifecycleCalls = [];
          window.fetch = async (path, init = {}) => {
            if (String(path) === "/demo/contribution/lifecycle-events") {
              window.lifecycleCalls.push({path: String(path), body: init.body});
              if (window.lifecycleCalls.length === 1) throw new Error("lifecycle transport lost");
              return json({result: {event_id: "event-regression", claim_id: "claim-regression", state: "active", participation_epoch: 1}});
            }
            return json({result: {}});
          };
          const lifecycleKey = document.getElementById("lifecycle-key");
          lifecycleKey.value = "";
          document.getElementById("lifecycle-submit").click();
          await new Promise(resolve => setTimeout(resolve, 80));
          document.getElementById("lifecycle-submit").click();
          await new Promise(resolve => setTimeout(resolve, 80));
          const lifecycleBodies = window.lifecycleCalls.map(call => JSON.parse(call.body));
          return {
            capture: {
              calls: window.captureCalls.slice(0, 3),
              retrySameBody: JSON.stringify(firstBodies[0]) === JSON.stringify(firstBodies[1]),
              generatedKey: typeof oldKey === "string" && /^[A-Za-z0-9_-]{22,128}$/.test(oldKey),
              editedKeyChanged: edited.idempotency_key !== oldKey,
              editedPayloadChanged: edited.claim !== firstBodies[0].claim,
              userKeyExact: userKeyBody.idempotency_key === userKey,
            },
            lifecycle: {
              calls: window.lifecycleCalls,
              retrySameBody: lifecycleBodies.length === 2 && JSON.stringify(lifecycleBodies[0]) === JSON.stringify(lifecycleBodies[1]),
              generatedKey: lifecycleBodies.length === 2 && typeof lifecycleBodies[0].idempotency_key === "string" && /^[A-Za-z0-9_-]{22,128}$/.test(lifecycleBodies[0].idempotency_key),
            },
          };
        })()'''
    )
    assert result["capture"]["retrySameBody"], result
    assert result["capture"]["generatedKey"], result
    assert result["capture"]["editedKeyChanged"], result
    assert result["capture"]["editedPayloadChanged"], result
    assert result["capture"]["userKeyExact"], result
    assert result["lifecycle"]["retrySameBody"], result
    assert result["lifecycle"]["generatedKey"], result
    return result


def run_operator():
    gc("goto", URL + "/operator?frontend-regressions=1")
    result = js(
        r'''(async()=>{
          const request = {request_id: "req-regression", application_id: "app-regression", status: "pending", key_id: "key-regression", subjects: ["subject-regression"]};
          const json = (data, status = 200) => new Response(JSON.stringify(data), {
            status,
            headers: {"content-type": "application/json"},
          });
          window.decisionCalls = [];
          window.recordChecks = 0;
          window.fetch = async (path, init = {}) => {
            const p = String(path);
            const method = init.method || "GET";
            if (p === "/operator/session" && method === "POST") return json({csrf_token: "csrf-regression"});
            if (p === "/operator/status") return json({client_id: "operator-regression", key_id: "key-regression", token_audience: "aud", base_url: "http://edge", management_enabled: true, version: "test"});
            if (p.startsWith("/operator/registration-requests/req-regression/approve") && method === "POST") {
              window.decisionCalls.push(JSON.parse(init.body));
              if (window.decisionCalls.length === 1) throw new Error("decision transport lost");
              return json({result: {decision: "approved", operation_id: "op-regression", client_id: "client-regression"}});
            }
            if (p === "/operator/registration-requests/req-regression" && method === "GET") {
              window.recordChecks += 1;
              return json({result: request});
            }
            if (p.startsWith("/operator/registration-requests?") && method === "GET") return json({requests: [request]});
            if (p === "/operator/readiness") return json({shell: {version: "test", started_at_unix_seconds: 1}, probes: [], process: {version: "test", components: [], clock_drift_seconds: 0, clock_steps: {backward: 0, forward: 0}}});
            if (p === "/operator/alerts") return json({alerts: []});
            if (p === "/operator/traffic") return json({});
            if (p.startsWith("/operator/activity")) return json({events: []});
            if (p.startsWith("/operator/operations")) return json({operations: []});
            if (p === "/operator/clients") return json({clients: []});
            if (p.startsWith("/operator/history")) return json({events: [], next_cursor: null, upper_revision: 0});
            return json({});
          };
          await window.unlock("operator-regression-token");
          document.getElementById("poll-toggle").click();
          const approve = document.querySelector(".approval-actions .secondary-action");
          if (!approve) return {error: "approval button not rendered", queue: document.getElementById("approvals-list").innerText};
          approve.click();
          document.getElementById("confirm-accept").click();
          await new Promise(resolve => setTimeout(resolve, 120));
          const unknownText = document.getElementById("approvals-result").innerText;
          const firstKey = window.decisionCalls[0] && window.decisionCalls[0].idempotency_key;
          const check = [...document.querySelectorAll("#approvals-result button")].find(button => button.innerText.includes("Check registration"));
          if (check) check.click();
          await new Promise(resolve => setTimeout(resolve, 80));
          const retry = [...document.querySelectorAll("#approvals-result button")].find(button => button.innerText.includes("Retry same decision"));
          const retryEnabledAfterCheck = Boolean(retry && !retry.disabled);
          if (retry) retry.click();
          await new Promise(resolve => setTimeout(resolve, 120));
          return {
            decisionCalls: window.decisionCalls,
            recordChecks: window.recordChecks,
            unknownText,
            retryEnabledAfterCheck,
            finalText: document.getElementById("approvals-result").innerText,
            sameRetryKey: window.decisionCalls.length === 2 && window.decisionCalls[1].idempotency_key === firstKey,
          };
        })()'''
    )
    assert len(result.get("decisionCalls", [])) == 2, result
    assert result["recordChecks"] == 1, result
    assert result["retryEnabledAfterCheck"], result
    assert result["sameRetryKey"], result
    assert "Decision outcome unknown" in result["unknownText"], result
    assert "Decision recorded" in result["finalText"], result

    queue_result = js(r'''(async()=>{
      const input = document.querySelector("#approvals-list input[id^=decision-reason-]");
      input.value = "Draft reason survives refresh";
      input.dispatchEvent(new Event("input", {bubbles:true}));
      input.focus(); input.setSelectionRange(6,12);
      await window.refreshApprovals();
      const current=document.getElementById(input.id);
      const success={value:current.value,focus:document.activeElement.id,selection:[current.selectionStart,current.selectionEnd]};
      const fetch=window.fetch;window.fetch=async(path,...args)=>{
        if(String(path).startsWith("/operator/registration-requests?"))throw new Error("synthetic queue outage");
        return fetch(path,...args);
      };
      await window.refreshApprovals();
      return {success,failed:{sameNode:current===document.getElementById(input.id),value:current.value,focus:document.activeElement.id,meta:document.getElementById("approvals-meta").textContent}};
    })()''')
    assert queue_result["success"]["value"] == "Draft reason survives refresh",queue_result
    assert queue_result["success"]["selection"] == [6,12],queue_result
    assert queue_result["failed"]["sameNode"],queue_result
    assert queue_result["failed"]["focus"] == queue_result["success"]["focus"],queue_result
    assert "previous queue" in queue_result["failed"]["meta"],queue_result

    epoch_result = js(
        r'''(async()=>{
          window.epochCalls = [];
          window.fetch = async (path, init = {}) => {
            if (String(path).includes("/lifecycle")) window.epochCalls.push({path: String(path), body: init.body || null});
            return new Response(JSON.stringify({result: {}}), {status: 200, headers: {"content-type": "application/json"}});
          };
          const client = document.getElementById("lifecycle-client");
          const key = document.getElementById("lifecycle-key");
          const clientEpoch = document.getElementById("lifecycle-epoch-client");
          const keyEpoch = document.getElementById("lifecycle-epoch-key");
          const grantEpoch = document.getElementById("lifecycle-epoch-grant");
          client.value = "client-regression";
          key.value = "regression-key-000000000000000";
          document.querySelector('input[name="lifecycle-action"][value="disable-authority"]').click();
          const invalid = {};
          for (const [name, target] of [["client", clientEpoch], ["key", keyEpoch], ["grant", grantEpoch]]) {
            clientEpoch.value = "0"; keyEpoch.value = "0"; grantEpoch.value = "0";
            target.value = "9999999999999999999";
            document.getElementById("lifecycle-submit").click();
            await new Promise(resolve => setTimeout(resolve, 20));
            invalid[name] = {
              active: document.activeElement.id,
              result: document.getElementById("lifecycle-result").innerText,
            };
          }
          return {invalid, calls: window.epochCalls};
        })()'''
    )
    assert epoch_result["calls"] == [], epoch_result
    for name, item in epoch_result["invalid"].items():
        assert item["active"] == "lifecycle-epoch-" + name, epoch_result
        assert "safe" in item["result"], epoch_result
    return {"decision": result, "epochs": epoch_result, "queue_refresh": queue_result}


def main():
    evidence = {
        "transport": "mocked; static document only",
        "workbench": run_workbench(),
        "operator": run_operator(),
    }
    (P / "evidence/frontend-regressions.json").write_text(json.dumps(evidence, indent=2) + "\n")
    print("FRONTEND_REGRESSIONS_OK")


if __name__ == "__main__":
    main()
