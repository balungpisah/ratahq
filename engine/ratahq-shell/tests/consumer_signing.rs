//! Browser-signing interop: the exact noble bundle bytes the shell serves
//! drive the shipped `consumer.js` in Node, and both assertions the page
//! signs verify here under ed25519-dalek with byte-exact header/claims.
//!
//! This proves the browser signing path and the Rust client's
//! `signed_assertion` agree on fields, field order, encoding, and signature
//! — the page is a second signer of the same JWT contract, not a lookalike.
//! It also pins the serve-time wrap: the bundle reads its free `exports` at
//! every call, so the wrap must define it as a lasting global (shim-delete
//! breaks signing) and no page may carry an inline shim (`script-src 'self'`
//! blocks it regardless).
//!
//! Requires `node` on `PATH`; the gates already do (`node --check`).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{net::SocketAddr, time::Duration};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, SigningKey, Verifier, VerifyingKey};
use ratahq_consumer_client::Credential;
use ratahq_shell::{
    app::{ShellState, build_router},
    config::{DemoRoutes, ShellConfig},
};

const CLIENT_ID: &str = "consumer-harness";
const KEY_ID: &str = "key-harness-v1";
const AUDIENCE: &str = "https://ratahq.internal/api/v1/token";
const IAT: u64 = 1790333468;
const UNLOCK_JTI: &str = "000102030405060708090a0b0c0d0e0f";
const CLAIM_JTI: &str = "202122232425262728292a2b2c2d2e2f";

fn manifest_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Serve the shell with no upstream: the bundle route never leaves the process.
async fn served_bundle() -> Vec<u8> {
    let config = ShellConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        base_url: "http://127.0.0.1:1".to_owned(),
        token_audience: AUDIENCE.to_owned(),
        credential: Credential::generate("client-harness", "key-harness").unwrap(),
        client_id: "client-harness".to_owned(),
        key_id: "key-harness".to_owned(),
        management_base_url: None,
        operator_token: None,
        http_timeout: Duration::from_secs(5),
        oidc: None,
    };
    let state = ShellState::from_config_with(&config, DemoRoutes::Enabled).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        axum::serve(
            listener,
            build_router(state).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap();
    let response = http
        .get(format!("http://{addr}/static/noble-ed25519.js"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let bytes = response.bytes().await.unwrap().to_vec();
    task.abort();
    bytes
}

#[tokio::test]
async fn served_bundle_is_wrapped_vendor_bytes_with_a_lasting_exports() {
    let served = String::from_utf8(served_bundle().await).unwrap();
    let vendor =
        std::fs::read_to_string(manifest_dir().join("static/vendor/noble-ed25519-1.2.6.js"))
            .unwrap();
    assert!(
        served.starts_with(
            "\"use strict\";window.nobleEd25519=(function(){\"use strict\";var exports={};"
        ),
        "prelude opens the IIFE that scopes the bundle's bindings"
    );
    assert!(
        served.contains(&vendor),
        "served bytes carry the vendored bundle verbatim"
    );
    assert!(
        served.ends_with(";return exports;})();"),
        "postlude publishes the filled object where the pages read it"
    );
    assert!(
        !served.contains("delete window.exports") && !served.contains("delete exports"),
        "nothing deletes exports: the bundle reads it back at every call"
    );
}

#[tokio::test]
async fn noble_pages_carry_no_inline_script() {
    for page in ["static/join.html", "static/consumer.html"] {
        let html = std::fs::read_to_string(manifest_dir().join(page)).unwrap();
        for chunk in html.match_indices("<script") {
            let tag_end = html[chunk.0..]
                .find('>')
                .map(|offset| chunk.0 + offset)
                .unwrap();
            assert!(
                html[chunk.0..tag_end].contains("src="),
                "{page} must not inline scripts: script-src 'self' blocks them"
            );
        }
    }
}

/// The page's two assertions verify here: same fields, same order, same
/// encoding, valid ed25519 signatures — the JWT the Rust client would sign.
#[tokio::test]
async fn page_signed_assertions_verify_with_exact_bytes() {
    let served = served_bundle().await;
    let bundle_path = std::env::temp_dir().join(format!(
        "ratahq-noble-served-{}-{}.js",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos())
    ));
    std::fs::write(&bundle_path, &served).unwrap();
    let output = std::process::Command::new("node")
        .arg(manifest_dir().join("tests/consumer_signing_harness.mjs"))
        .arg(&bundle_path)
        .output()
        .expect("node must be on PATH (the gates already require it)");
    assert!(
        output.status.success(),
        "harness failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let vector: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(vector["client_id"], CLIENT_ID);
    assert_eq!(vector["key_id"], KEY_ID);
    assert_eq!(vector["audience"], AUDIENCE);
    assert_eq!(vector["iat"], IAT);

    let seed = URL_SAFE_NO_PAD
        .decode(vector["seed_b64u"].as_str().unwrap())
        .unwrap();
    assert_eq!(seed.len(), 32);
    let signing = SigningKey::from_bytes(seed.as_slice().try_into().unwrap());
    let verifying: VerifyingKey = signing.verifying_key();

    for (label, field, jti) in [
        ("unlock", "unlock_assertion", UNLOCK_JTI),
        ("claim", "claim_assertion", CLAIM_JTI),
    ] {
        let assertion = vector[field].as_str().unwrap();
        ratahq_consumer_client::validate_supplied_assertion(assertion).unwrap();
        let mut parts = assertion.split('.');
        let (header, claims, signature) = match (parts.next(), parts.next(), parts.next()) {
            (Some(header), Some(claims), Some(signature)) => (header, claims, signature),
            _ => panic!("{label} assertion is not three parts"),
        };
        // Byte-exact against serde's struct order in signed_assertion: both
        // serializers emit these fields in this order with no whitespace.
        assert_eq!(
            URL_SAFE_NO_PAD.decode(header).unwrap(),
            format!(r#"{{"alg":"EdDSA","kid":"{KEY_ID}","typ":"JWT"}}"#).as_bytes(),
            "{label} header bytes"
        );
        assert_eq!(
            URL_SAFE_NO_PAD.decode(claims).unwrap(),
            format!(
                r#"{{"iss":"{CLIENT_ID}","sub":"{CLIENT_ID}","aud":"{AUDIENCE}","iat":{IAT},"exp":{},"jti":"{jti}"}}"#,
                IAT + 120
            )
            .as_bytes(),
            "{label} claims bytes"
        );
        let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature).unwrap()).unwrap();
        verifying
            .verify(format!("{header}.{claims}").as_bytes(), &signature)
            .unwrap_or_else(|_| panic!("{label} signature does not verify"));
    }
    assert_ne!(
        vector["unlock_assertion"], vector["claim_assertion"],
        "each action signs its own fresh proof"
    );
    let _ = std::fs::remove_file(&bundle_path);
}

#[test]
fn workbench_bindings_loader_adopts_seeded_membership_handle() {
    let script = r#"
import { readFileSync } from "node:fs";
import { join } from "node:path";
import vm from "node:vm";

const staticDir = process.argv[1];
const elements = new Map();
function makeElement() {
  return {
    dataset: {},
    disabled: false,
    value: "",
    files: [],
    hidden: false,
    className: "",
    textContent: "",
    classList: { toggle() {}, add() {} },
    addEventListener() {},
    dispatchEvent() {},
    appendChild() {},
    replaceChildren() {},
    setAttribute() {},
    removeAttribute() {},
    querySelector() { return null; },
    closest() { return null; },
    scrollIntoView() {},
    focus() {},
  };
}
const documentStub = {
  getElementById(id) {
    if (!elements.has(id)) elements.set(id, makeElement());
    return elements.get(id);
  },
  createElement() { return makeElement(); },
  querySelectorAll() { return []; },
};
const cryptoStub = {
  getRandomValues(arr) {
    for (let i = 0; i < arr.length; i += 1) arr[i] = i & 0xff;
    return arr;
  },
};
const sandbox = {
  console,
  document: documentStub,
  window: { confirm: () => true },
  crypto: cryptoStub,
  URL,
  URLSearchParams,
  Event: class { constructor(type) { this.type = type; } },
};
vm.createContext(sandbox);
vm.runInContext(readFileSync(join(staticDir, "crypto.js"), "utf8"), sandbox, { filename: "crypto.js" });
vm.runInContext(readFileSync(join(staticDir, "app.js"), "utf8"), sandbox, { filename: "app.js" });

const handle = "bc1432c1d2cee0edfe4373a48d807a17";
const baseSummary = {
  management_tenant_id: "tenant-local-demo",
  demo_application_id: "application-local-demo",
  demo_subject: "subject-demo-alex",
  demo_context_ref: "context-local-demo",
  owner_presentation_grant_id: "owner-grant-local-demo",
  expected_participation_epoch: 1,
  demo_purpose: "living_record",
  demo_recipient: "context-local-demo",
  demo_period_starts_at_unix_seconds: 1700000000,
  demo_period_ends_at_unix_seconds: 1731536000,
};

// Case 1: direct demo_subject_handle
await sandbox.loadBindingsSummary({
  text: async () => JSON.stringify({ ...baseSummary, demo_subject_handle: handle }),
});
const direct = {
  captureSubject: documentStub.getElementById("capture-subject").value,
  passportSubject: documentStub.getElementById("passport-subject").value,
  note: documentStub.getElementById("capture-bindings-note").textContent,
};

// Case 2: seeded_memberships fallback without demo_subject_handle
documentStub.getElementById("capture-subject").value = "";
documentStub.getElementById("passport-subject").value = "";
await sandbox.loadBindingsSummary({
  text: async () => JSON.stringify({
    ...baseSummary,
    seeded_memberships: [
      {
        application: "application-other",
        subject: "subject-demo-alex",
        tenant: "tenant-local-demo",
        membership: "mem-other",
        handle: "11111111111111111111111111111111",
      },
      {
        application: "application-local-demo",
        subject: "subject-demo-alex",
        tenant: "tenant-local-demo",
        membership: "mem-1",
        handle,
      },
    ],
  }),
});
const fallback = {
  captureSubject: documentStub.getElementById("capture-subject").value,
  passportSubject: documentStub.getElementById("passport-subject").value,
  note: documentStub.getElementById("capture-bindings-note").textContent,
};

// Case 3: foreign application/tenant memberships are never adopted
documentStub.getElementById("capture-subject").value = "";
documentStub.getElementById("passport-subject").value = "";
await sandbox.loadBindingsSummary({
  text: async () => JSON.stringify({
    ...baseSummary,
    seeded_memberships: [
      {
        application: "application-other",
        subject: "subject-demo-alex",
        tenant: "tenant-local-demo",
        membership: "mem-other",
        handle: "11111111111111111111111111111111",
      },
      {
        application: "application-local-demo",
        subject: "subject-demo-alex",
        tenant: "tenant-foreign",
        membership: "mem-foreign",
        handle: "22222222222222222222222222222222",
      },
      {
        application: "application-local-demo",
        subject: "subject-other",
        tenant: "tenant-local-demo",
        membership: "mem-other-subject",
        handle: "33333333333333333333333333333333",
      },
    ],
  }),
});
const foreign = {
  captureSubject: documentStub.getElementById("capture-subject").value,
  passportSubject: documentStub.getElementById("passport-subject").value,
  note: documentStub.getElementById("capture-bindings-note").textContent,
};

console.log(JSON.stringify({ direct, fallback, foreign }));
"#;
    let output = std::process::Command::new("node")
        .arg("--input-type=module")
        .arg("-e")
        .arg(script)
        .arg(manifest_dir().join("static"))
        .output()
        .expect("node must be on PATH");
    assert!(
        output.status.success(),
        "workbench harness failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    for case in ["direct", "fallback"] {
        assert_eq!(
            parsed[case]["captureSubject"].as_str(),
            Some("bc1432c1d2cee0edfe4373a48d807a17"),
            "{case}"
        );
        assert_eq!(
            parsed[case]["passportSubject"].as_str(),
            Some("bc1432c1d2cee0edfe4373a48d807a17"),
            "{case}"
        );
        let note = parsed[case]["note"].as_str().unwrap();
        assert!(note.contains("membership handle"), "{case}: {note}");
        assert!(
            !note.contains("still comes from provisioning output"),
            "{case}: {note}"
        );
    }
    assert_eq!(parsed["foreign"]["captureSubject"].as_str(), Some(""));
    assert_eq!(parsed["foreign"]["passportSubject"].as_str(), Some(""));
    assert!(
        parsed["foreign"]["note"]
            .as_str()
            .unwrap()
            .contains("still comes from provisioning output")
    );
}
