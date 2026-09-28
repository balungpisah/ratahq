"""Adversarial browser checks for the join state machine.

These checks use the static preview and an explicitly mocked transport. They exercise
late asynchronous callbacks and visibility gating only; they never claim API, database,
nonce, replay, or approval persistence coverage.
"""

from __future__ import annotations

import json
import pathlib
import subprocess
import tempfile
import time


ROOT = pathlib.Path(__file__).resolve().parent
GC = "/Users/laptopdp/.ghostchrome/bin/ghostchrome"
URL = json.loads((ROOT / "evidence/static-preview.json").read_text())["url"]


def gc(session: str, *args: str) -> str:
    result = subprocess.run(
        [GC, "-s", session, *args], capture_output=True, text=True, timeout=75
    )
    if result.returncode != 0:
        raise AssertionError(result.stdout + result.stderr)
    return result.stdout.strip()


def js(session: str, expression: str):
    with tempfile.NamedTemporaryFile(
        mode="w", suffix=".js", prefix="join-adversarial-", delete=False
    ) as handle:
        handle.write(
            "Promise.resolve("
            + expression
            + ").then(value=>JSON.stringify(value===undefined?null:value))"
        )
        path = pathlib.Path(handle.name)
    try:
        return json.loads(gc(session, "eval", "--script", str(path), "--raw"))
    finally:
        path.unlink(missing_ok=True)


def wait(session: str, expression: str, timeout: float = 10):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if js(session, expression):
            return
        time.sleep(0.1)
    raise AssertionError("browser condition did not become true: " + expression)


def fill_draft(session: str, application: str):
    values = {
        "join-application": application,
        "join-key-id": "key-adversarial-v1",
        "join-contact": "adversarial@example.invalid",
        "join-subjects": "subject-adversarial",
    }
    js(
        session,
        "(()=>{const values="
        + json.dumps(values)
        + ";for(const [id,value] of Object.entries(values)){const e=document.getElementById(id);e.value=value;e.dispatchEvent(new Event('input',{bubbles:true}))}return true})()",
    )


def fresh(session: str):
    gc(session, "goto", URL + "/join")


def late_key_generation():
    session = "ratahq-join-adversarial-keygen"
    fresh(session)
    fill_draft(session, "late-keygen-original")
    result = js(
        session,
        "(()=>{const noble=window.nobleEd25519;const original=noble.getPublicKey;window.keygenStarted=false;window.releaseKeygen=null;noble.getPublicKey=async seed=>{window.keygenStarted=true;return new Promise(resolve=>{window.releaseKeygen=()=>original(seed).then(resolve)})};document.getElementById('join-generate').click();return true})()",
    )
    assert result is True
    wait(session, "window.keygenStarted === true")
    js(
        session,
        "(()=>{const e=document.getElementById('join-application');e.value='late-keygen-edited';e.dispatchEvent(new Event('input',{bubbles:true}));window.releaseKeygen();return true})()",
    )
    wait(session, "document.getElementById('join-generate-result').textContent.includes('Key generation failed')")
    data = js(
        session,
        "({keySectionHidden:document.getElementById('join-key-section').hidden,verifying:document.getElementById('join-verifying').value,downloadDisabled:document.getElementById('join-download').disabled,phase:document.getElementById('join-flow-status').textContent})",
    )
    assert data["keySectionHidden"] and data["verifying"] == "" and data["downloadDisabled"], data
    return data


def write_credential(path: pathlib.Path, client: str, key: str, seed: str):
    path.write_text(json.dumps({"client_id": client, "key_id": key, "seed": seed}) + "\n")


def status_switch_and_visibility():
    session = "ratahq-join-adversarial-status"
    fresh(session)
    with tempfile.TemporaryDirectory(prefix="join-status-adversarial-") as directory:
        directory_path = pathlib.Path(directory)
        first = directory_path / "first.json"
        second = directory_path / "second.json"
        write_credential(first, "client-status-first", "key-status-v1", "A" * 43)
        write_credential(second, "client-status-second", "key-status-v2", "B" * 43)
        js(
            session,
            "(()=>{window.statusBodies=[];window.resolveChallenge=null;window.fetch=async(url,init)=>{window.statusBodies.push({url:String(url),body:JSON.parse(init.body)});if(String(url).endsWith('/join/status/challenge'))return new Promise(resolve=>window.resolveChallenge=()=>resolve(new Response(JSON.stringify({challenge_id:'ch-switch',nonce:'AQIDBAUGBwgJCgsMDQ4PEA',expires_at_unix_seconds:Math.floor(Date.now()/1000)+120,proof_audience:'https://status.test/registration-status',proof_type:'ratahq-registration-status+jwt'}),{status:200,headers:{'content-type':'application/json'}})));return new Response(JSON.stringify({status:'pending',request_id:'req-switch'}),{status:200,headers:{'content-type':'application/json'}})}})()",
        )
        gc(session, "upload", "--selector", "#join-status-file", str(first))
        wait(session, "!document.getElementById('join-status-check').disabled")
        js(session, "document.getElementById('join-status-check').click()")
        wait(session, "window.resolveChallenge !== null")
        gc(session, "upload", "--selector", "#join-status-file", str(second))
        wait(session, "document.getElementById('join-status-identity').textContent.includes('client-status-second')")
        js(session, "window.resolveChallenge()")
        wait(session, "document.getElementById('join-status-check').disabled === false")
        switched = js(
            session,
            "({identity:document.getElementById('join-status-identity').textContent,pill:document.getElementById('join-status-pill').textContent,calls:window.statusBodies.length,statusCalls:window.statusBodies.filter(x=>x.url.endsWith('/join/status')).length})",
        )
        assert switched["identity"].startswith("Loaded client-status-second"), switched
        assert switched["statusCalls"] == 0 and switched["calls"] == 1, switched

        # A pending result may schedule work, but a hidden document must not send it.
        js(
            session,
            "(()=>{window.statusBodies=[];window.pendingTimer=null;window.realSetTimeout=window.setTimeout;window.setTimeout=(fn,delay)=>{window.pendingTimer={fn,delay};return 1};Object.defineProperty(document,'visibilityState',{configurable:true,value:'hidden'});window.resolveChallenge=null;window.fetch=async(url,init)=>{window.statusBodies.push({url:String(url),body:JSON.parse(init.body)});if(String(url).endsWith('/join/status/challenge'))return new Response(JSON.stringify({challenge_id:'ch-hidden',nonce:'AQIDBAUGBwgJCgsMDQ4PEA',expires_at_unix_seconds:Math.floor(Date.now()/1000)+120,proof_audience:'https://status.test/registration-status',proof_type:'ratahq-registration-status+jwt'}),{status:200,headers:{'content-type':'application/json'}});return new Response(JSON.stringify({status:'pending',request_id:'req-hidden'}),{status:200,headers:{'content-type':'application/json'}})}})()",
        )
        js(session, "document.getElementById('join-status-check').click()")
        wait(session, "window.statusBodies.length === 2")
        wait(session, "window.pendingTimer !== null")
        js(session, "window.pendingTimer.fn()")
        wait(session, "window.pendingTimer !== null")
        hidden_before = js(session, "({calls:window.statusBodies.length,pill:document.getElementById('join-status-pill').textContent,refreshDelay:window.pendingTimer.delay})")
        assert hidden_before["calls"] == 2 and hidden_before["pill"] == "pending", hidden_before
        js(session, "(()=>{document.dispatchEvent(new Event('visibilitychange'));return true})()")
        hidden_after = js(session, "window.statusBodies.length")
        assert hidden_after == 2, hidden_after

        # Malformed success responses stay local and do not become a false status.
        js(
            session,
            "(()=>{Object.defineProperty(document,'visibilityState',{configurable:true,value:'visible'});window.fetch=async(url,init)=>{if(String(url).endsWith('/join/status/challenge'))return new Response(JSON.stringify({challenge_id:'ch-malformed',nonce:'AQIDBAUGBwgJCgsMDQ4PEA',expires_at_unix_seconds:Math.floor(Date.now()/1000)+120,proof_audience:'https://status.test/registration-status',proof_type:'ratahq-registration-status+jwt'}),{status:200,headers:{'content-type':'application/json'}});return new Response(JSON.stringify({status:'not-a-status'}),{status:200,headers:{'content-type':'application/json'}})}})()",
        )
        js(session, "document.getElementById('join-status-refresh').click()")
        wait(session, "document.getElementById('join-status-result').textContent.includes('invalid')")
        malformed = js(
            session,
            "({result:document.getElementById('join-status-result').textContent,pill:document.getElementById('join-status-pill').textContent})",
        )
        assert "invalid" in malformed["result"].lower(), malformed
        return {"switched": switched, "hidden": hidden_before, "malformed": malformed}


def status_file_error_race_and_refresh_recovery():
    session = "ratahq-join-review-regressions"
    fresh(session)
    js(session, """(()=>{const original=File.prototype.text;File.prototype.text=function(){if(this.name==='late-invalid.json')return new Promise(resolve=>window.releaseInvalid=()=>{window.invalidReleased=true;resolve('invalid json')});return original.call(this)};const set=file=>{const d=new DataTransfer();d.items.add(file);const input=document.getElementById('join-status-file');input.files=d.files;input.dispatchEvent(new Event('change',{bubbles:true}))};set(new File(['invalid'],'late-invalid.json'));set(new File([JSON.stringify({client_id:'client-review-race',key_id:'key-review',seed:'AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE'})],'valid.json'));return true})()""")
    wait(session, "document.getElementById('join-status-identity').textContent.includes('client-review-race')")
    js(session, "window.releaseInvalid()")
    # A later task observes the completed stale promise continuation.
    js(session, "new Promise(resolve=>setTimeout(resolve,0))")
    race=js(session,"({identity:document.getElementById('join-status-identity').textContent,disabled:document.getElementById('join-status-check').disabled,error:document.getElementById('join-status-file-error').textContent})")
    assert not race['disabled'] and not race['error'],race
    js(session, """(()=>{window.refreshCallback=null;window.challengeCalls=0;const timer=window.setTimeout;window.setTimeout=(fn,delay)=>{if(delay>=30000){window.refreshCallback=fn;return 987654}return timer(fn,delay)};Object.defineProperty(document,'visibilityState',{configurable:true,value:'visible'});window.fetch=async url=>{if(String(url).endsWith('/challenge')){window.challengeCalls++;if(window.challengeCalls===2)throw new TypeError('temporary network failure');return new Response(JSON.stringify({challenge_id:'review-challenge',nonce:'AQIDBAUGBwgJCgsMDQ4PEA',expires_at_unix_seconds:Math.floor(Date.now()/1000)+120,proof_audience:'ratahq-registration-status',proof_type:'ratahq-registration-status+jwt'}),{status:200})}return new Response(JSON.stringify({status:'pending',request_id:'review-request'}),{status:200})};document.getElementById('join-status-check').click();return true})()""")
    wait(session,"window.refreshCallback!==null")
    js(session,"(()=>{const fn=window.refreshCallback;window.refreshCallback=null;fn();return true})()")
    wait(session,"window.challengeCalls===2 && window.refreshCallback!==null")
    js(session,"(()=>{const fn=window.refreshCallback;window.refreshCallback=null;fn();return true})()")
    wait(session,"window.challengeCalls===3 && document.getElementById('join-status-pill').textContent==='pending'")
    return {'stale_file_error':race,'refresh_recovered':True,'challenge_calls':3}


if __name__ == "__main__":
    output = {"late_key_generation": late_key_generation(), "status": status_switch_and_visibility(), "review_regressions": status_file_error_race_and_refresh_recovery()}
    evidence = {"transport": "mocked; static document only", **output}
    (ROOT / "evidence/join-adversarial-frontend.json").write_text(json.dumps(evidence, indent=2) + "\n")
    print("JOIN_ADVERSARIAL_FRONTEND_OK", json.dumps(output))
