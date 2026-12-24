#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

mod cli_commands;

use cli_commands::Command;
use ratahq_consumer_client::{
    ConsumerClient, Credential, HistoryFilter, PassportQuery, PreparedOnboarding, SignedEvidence,
    normalize_consumer_history_query,
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    time::Duration,
};

/// Largest request body read from --input (file or stdin). The service accepts at most
/// 1 MiB per command; this generous cap only stops an endless source such as /dev/zero.
const MAX_INPUT_BYTES: u64 = 4 * 1024 * 1024;

const USAGE: &str = r#"usage:
  ratahq-consumer enrol-member --base-url <origin> --credential <file> --account-ref <id> [--idempotency-key <key>]
  ratahq-consumer get-membership --base-url <origin> --credential <file> --membership-handle <handle>
  ratahq-consumer issue-membership-invitation --base-url <origin> --credential <file> --membership-handle <handle> --input <file|-> [--idempotency-key <key>]
  ratahq-consumer key generate --client-id <id> --key-id <id> --output <file>
  ratahq-consumer key public --credential <file>
  ratahq-consumer onboard --base-url <origin> --credential <file> --application-id <id> [--idempotency-key <key>] [--prepared-request <file>]
  ratahq-consumer manage-client-lifecycle --base-url <origin> --credential <file> --client-id <id> --input <file|-> [--idempotency-key <key>]
  ratahq-consumer manage-application-lifecycle --base-url <origin> --credential <file> --application-id <id> --input <file|-> [--idempotency-key <key>]
  ratahq-consumer get-client-lifecycle-operation --base-url <origin> --credential <file> --operation-id <id>
  ratahq-consumer submit-typed-claim --base-url <origin> --credential <file> --input <file|-> --expected-participation-epoch <n> --owner-presentation-grant-id <id> [--idempotency-key <key>]
  ratahq-consumer submit-lifecycle-event --base-url <origin> --credential <file> --input <file|-> --expected-participation-epoch <n> [--idempotency-key <key>]
  ratahq-consumer submit-evidence-record --base-url <origin> --credential <file> --input <file|->
  ratahq-consumer submit-evidence-transition --base-url <origin> --credential <file> --input <file|->
  ratahq-consumer sign-evidence-record --credential <file> --input <file|->
  ratahq-consumer sign-evidence-transition --credential <file> --input <file|->
  ratahq-consumer get-access --base-url <origin> --credential <file>
  ratahq-consumer get-platform-handle --base-url <origin> --credential <file>
  ratahq-consumer get-dispute-state --base-url <origin> --credential <file> --claim-id <id>
  ratahq-consumer get-management-dispute-state --base-url <origin> --credential <file> --application-id <id> --claim-id <id>
  ratahq-consumer register-grant --base-url <origin> --credential <file> --input <file|-> --owner-presentation-grant-id <id> [--idempotency-key <key>]
  ratahq-consumer inspect-grant --base-url <origin> --credential <file> --subject <handle> --owner-presentation-grant-id <id>
  ratahq-consumer withdraw-grant --base-url <origin> --credential <file> --input <file|-> --owner-presentation-grant-id <id> [--idempotency-key <key>]
  ratahq-consumer supersede-grant --base-url <origin> --credential <file> --input <file|-> --owner-presentation-grant-id <id> [--idempotency-key <key>]
  ratahq-consumer narrow-grant --base-url <origin> --credential <file> --input <file|-> --owner-presentation-grant-id <id> [--idempotency-key <key>]
  ratahq-consumer derive-reliability --base-url <origin> --credential <file> --input <file|->
  ratahq-consumer project-room-moderation --base-url <origin> --credential <file> --input <file|->
  ratahq-consumer get-trust-opinion --base-url <origin> --credential <file> --input <file|->
  ratahq-consumer get-passport-projection --base-url <origin> --credential <file> --subject <handle> --owner-presentation-grant-id <id> --purpose <purpose> --recipient <text> --period-start <unix> --period-end <unix> [--after-claim-id <cursor>] [--sources <app-id,app-id,...>] [--limit <1..200>]
  ratahq-consumer get-management-operation --base-url <origin> --credential <file> --operation-id <id>
  ratahq-consumer get-history --base-url <origin> --credential <file> [--input <file|->]
  ratahq-consumer get-history-detail --base-url <origin> --credential <file> --event-id <id>
  ratahq-consumer file-registration-request --base-url <origin> --credential <file> --input <file|-> [--idempotency-key <key>]

Every network command accepts [--token-audience <https-url>].

environment:
  RATAHQ_EDGE_ROOT=<pem>  trust only the root certificate(s) in this PEM file for the origin (private edge)

--base-url is https://host[:port], or http:// to a loopback host (tunnel or local proxy), written canonically. --token-audience defaults to <base-url>/api/v1/token; with an https base URL it must be that same endpoint, and only a loopback base URL may name the public edge it tunnels to.

--input (file or - for stdin) is read up to 4 MiB; credential and prepared-request files up to 64 KiB.

Evidence --input is the unsigned request: {kind, content, provenance, authority, protected_references, retention} for a record, {content, provenance} for a transition. Its actor may be the application's platform handle (get-platform-handle) when the platform states what it knows as itself. The client writes the content's canonical bytes, signs them with the credential's key, and sends the content's own idempotency_key as the Idempotency-Key. sign-evidence-* prints the signed request without sending it.

Onboard writes <credential>.onboard.<application-id>.json (or --prepared-request) before HTTP so a lost response can be retried after process restart without changing the service fingerprint. Keep that file until the operation is observed.
"#;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(
        &args,
        &mut std::io::stdin(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code)
}
fn run(args: &[String], stdin: &mut impl Read, out: &mut impl Write, err: &mut impl Write) -> i32 {
    if matches!(args, [value] if value == "--help" || value == "help") {
        return if write!(out, "{USAGE}").is_ok() { 0 } else { 1 };
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = writeln!(err, "error: runtime initialization failed: {error}");
            return 1;
        }
    };
    match runtime.block_on(dispatch(args, stdin)) {
        Ok(v) => match serde_json::to_writer_pretty(&mut *out, &v)
            .and_then(|_| writeln!(out).map_err(serde_json::Error::io))
        {
            Ok(()) => 0,
            Err(e) => {
                let _ = writeln!(err, "error: output failed: {e}");
                1
            }
        },
        Err(e) => {
            let _ = writeln!(err, "error: {e}");
            if e.starts_with("usage") {
                let _ = write!(err, "{USAGE}");
                2
            } else {
                1
            }
        }
    }
}
async fn dispatch(args: &[String], stdin: &mut impl Read) -> Result<Value, String> {
    if args.is_empty() {
        return Err("usage: command required".into());
    }
    let (command, start) = if args[0] == "key" {
        if args.len() < 2 {
            return Err("usage: key subcommand required".into());
        };
        (format!("key {}", args[1]), 2)
    } else {
        (args[0].clone(), 1)
    };
    let command = Command::parse(&command)?;
    let flags = parse_command_flags(command, &args[start..])?;
    let credential = || Credential::load(req(&flags, "credential")?).map_err(|e| e.to_string());
    match command {
        Command::KeyGenerate => {
            let c = Credential::generate(req(&flags, "client-id")?, req(&flags, "key-id")?)
                .map_err(|e| e.to_string())?;
            c.save_new(req(&flags, "output")?)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(c.public().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        }
        Command::KeyPublic => {
            serde_json::to_value(credential()?.public().map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())
        }
        Command::Onboard => {
            let credential_path = req(&flags, "credential")?;
            let application_id = req(&flags, "application-id")?;
            let consumer = client(&flags, credential()?)?;
            let prepared_path = flags
                .get("prepared-request")
                .cloned()
                .unwrap_or_else(|| format!("{credential_path}.onboard.{application_id}.json"));
            let prepared = PreparedOnboarding::load_or_create(
                prepared_path,
                application_id,
                flags.get("idempotency-key").map(String::as_str),
            )
            .map_err(|e| e.to_string())?;
            consumer
                .onboard_prepared(&prepared)
                .await
                .map_err(|e| e.to_string())
        }
        Command::ManageClientLifecycle => {
            let client_id = req(&flags, "client-id")?;
            ratahq_consumer_client::validate_consumer_identifier(client_id)
                .map_err(|_| "invalid client id".to_owned())?;
            if let Some(key) = flags.get("idempotency-key") {
                ratahq_consumer_client::validate_idempotency_key(key)
                    .map_err(|_| "invalid idempotency key".to_owned())?;
            }
            let body = read_json_input(&flags, stdin)?;
            client(&flags, credential()?)?
                .manage_client_lifecycle(
                    client_id,
                    &body,
                    flags.get("idempotency-key").map(String::as_str),
                )
                .await
                .map_err(|e| e.to_string())
        }
        Command::ManageApplicationLifecycle => {
            let application_id = req(&flags, "application-id")?;
            ratahq_consumer_client::validate_consumer_identifier(application_id)
                .map_err(|_| "invalid application id".to_owned())?;
            if let Some(key) = flags.get("idempotency-key") {
                ratahq_consumer_client::validate_idempotency_key(key)
                    .map_err(|_| "invalid idempotency key".to_owned())?;
            }
            let body = read_json_input(&flags, stdin)?;
            client(&flags, credential()?)?
                .manage_application_lifecycle(
                    application_id,
                    &body,
                    flags.get("idempotency-key").map(String::as_str),
                )
                .await
                .map_err(|e| e.to_string())
        }
        Command::SubmitTypedClaim | Command::SubmitLifecycleEvent => {
            let body = read_json_input(&flags, stdin)?;
            let client = client(&flags, credential()?)?;
            if command == Command::SubmitTypedClaim {
                client
                    .submit_typed_claim(
                        &body,
                        req_u64(&flags, "expected-participation-epoch")?,
                        req(&flags, "owner-presentation-grant-id")?,
                        flags.get("idempotency-key").map(String::as_str),
                    )
                    .await
                    .map_err(|e| e.to_string())
            } else {
                client
                    .submit_lifecycle_event(
                        &body,
                        req_u64(&flags, "expected-participation-epoch")?,
                        flags.get("idempotency-key").map(String::as_str),
                    )
                    .await
                    .map_err(|e| e.to_string())
            }
        }
        Command::EnrolMember => client(&flags, credential()?)?
            .enrol_member(
                req(&flags, "account-ref")?,
                flags.get("idempotency-key").map(String::as_str),
            )
            .await
            .map_err(|e| e.to_string()),
        Command::GetMembership => client(&flags, credential()?)?
            .get_membership(req(&flags, "membership-handle")?)
            .await
            .map_err(|e| e.to_string()),
        Command::IssueMembershipInvitation => {
            let body = read_json_input(&flags, stdin)?;
            client(&flags, credential()?)?
                .issue_membership_invitation(
                    req(&flags, "membership-handle")?,
                    &body,
                    flags.get("idempotency-key").map(String::as_str),
                )
                .await
                .map_err(|e| e.to_string())
        }
        Command::SubmitEvidenceRecord | Command::SubmitEvidenceTransition => {
            let unsigned = read_json_input(&flags, stdin)?;
            let client = client(&flags, credential()?)?;
            if command == Command::SubmitEvidenceRecord {
                client.submit_evidence_record(&unsigned).await
            } else {
                client.submit_evidence_transition(&unsigned).await
            }
            .map_err(|e| e.to_string())
        }
        Command::SignEvidenceRecord | Command::SignEvidenceTransition => {
            let unsigned = read_json_input(&flags, stdin)?;
            let credential = credential()?;
            if command == Command::SignEvidenceRecord {
                SignedEvidence::sign_record(&credential, &unsigned)
            } else {
                SignedEvidence::sign_transition(&credential, &unsigned)
            }
            .map(|signed| signed.body().clone())
            .map_err(|e| e.to_string())
        }
        Command::GetAccess => client(&flags, credential()?)?
            .get_access()
            .await
            .map_err(|e| e.to_string()),
        Command::GetPlatformHandle => client(&flags, credential()?)?
            .get_platform_handle()
            .await
            .map_err(|e| e.to_string()),
        Command::GetDisputeState => client(&flags, credential()?)?
            .get_dispute_state(req(&flags, "claim-id")?)
            .await
            .map_err(|e| e.to_string()),
        Command::GetManagementDisputeState => client(&flags, credential()?)?
            .get_management_dispute_state(req(&flags, "application-id")?, req(&flags, "claim-id")?)
            .await
            .map_err(|e| e.to_string()),
        Command::RegisterGrant => {
            let body = read_json_input(&flags, stdin)?;
            client(&flags, credential()?)?
                .register_owner_presentation_grant(
                    &body,
                    req(&flags, "owner-presentation-grant-id")?,
                    flags.get("idempotency-key").map(String::as_str),
                )
                .await
                .map_err(|e| e.to_string())
        }
        Command::InspectGrant => client(&flags, credential()?)?
            .inspect_owner_presentation_grant(
                req(&flags, "owner-presentation-grant-id")?,
                req(&flags, "subject")?,
            )
            .await
            .map_err(|e| e.to_string()),
        Command::WithdrawGrant | Command::SupersedeGrant | Command::NarrowGrant => {
            let body = read_json_input(&flags, stdin)?;
            let client = client(&flags, credential()?)?;
            let grant_id = req(&flags, "owner-presentation-grant-id")?;
            let idempotency = flags.get("idempotency-key").map(String::as_str);
            match command {
                Command::WithdrawGrant => {
                    client
                        .withdraw_owner_presentation_grant(&body, grant_id, idempotency)
                        .await
                }
                Command::SupersedeGrant => {
                    client
                        .supersede_owner_presentation_grant(&body, grant_id, idempotency)
                        .await
                }
                _ => {
                    client
                        .narrow_owner_presentation_grant(&body, grant_id, idempotency)
                        .await
                }
            }
            .map_err(|e| e.to_string())
        }
        Command::DeriveReliability | Command::ProjectRoomModeration | Command::GetTrustOpinion => {
            let body = read_json_input(&flags, stdin)?;
            let client = client(&flags, credential()?)?;
            match command {
                Command::DeriveReliability => client.derive_passport_reliability(&body).await,
                Command::ProjectRoomModeration => {
                    client.project_passport_room_moderation(&body).await
                }
                _ => client.get_trust_opinion(&body).await,
            }
            .map_err(|e| e.to_string())
        }
        Command::GetPassportProjection => {
            let source_refs = flags
                .get("sources")
                .map(|value| value.split(',').collect::<Vec<_>>())
                .unwrap_or_default();
            let query = PassportQuery {
                subject: req(&flags, "subject")?,
                owner_presentation_grant_id: req(&flags, "owner-presentation-grant-id")?,
                purpose: req(&flags, "purpose")?,
                recipient: req(&flags, "recipient")?,
                period_starts_at_unix_seconds: req_u64(&flags, "period-start")?,
                period_ends_at_unix_seconds: req_u64(&flags, "period-end")?,
                after_claim_id: flags.get("after-claim-id").map(String::as_str),
                limit: flags
                    .get("limit")
                    .map(|value| {
                        value
                            .parse::<u16>()
                            .map_err(|_| "usage: --limit must be an unsigned integer".to_owned())
                    })
                    .transpose()?,
                sources: &source_refs,
            };
            query.validate().map_err(|e| e.to_string())?;
            client(&flags, credential()?)?
                .get_passport_projection(&query)
                .await
                .map_err(|e| e.to_string())
        }
        Command::GetManagementOperation => client(&flags, credential()?)?
            .get_management_operation(req(&flags, "operation-id")?)
            .await
            .map_err(|e| e.to_string()),
        Command::GetClientLifecycleOperation => client(&flags, credential()?)?
            .get_client_lifecycle_operation(req(&flags, "operation-id")?)
            .await
            .map_err(|e| e.to_string()),
        Command::GetHistory => {
            let filter = if flags.contains_key("input") {
                normalize_consumer_history_query(&read_json_input(&flags, stdin)?)
                    .map_err(|e| e.to_string())?
            } else {
                HistoryFilter::default()
            };
            client(&flags, credential()?)?
                .get_consumer_history(&filter)
                .await
                .map_err(|e| e.to_string())
        }
        Command::GetHistoryDetail => client(&flags, credential()?)?
            .get_consumer_history_detail(req(&flags, "event-id")?)
            .await
            .map_err(|e| e.to_string()),
        Command::FileRegistrationRequest => {
            let body = read_json_input(&flags, stdin)?;
            client(&flags, credential()?)?
                .file_registration_request(&body, flags.get("idempotency-key").map(String::as_str))
                .await
                .map_err(|e| e.to_string())
        }
    }
}

fn read_json_input(
    flags: &BTreeMap<String, String>,
    stdin: &mut impl Read,
) -> Result<Value, String> {
    let input = req(flags, "input")?;
    let mut data = Vec::new();
    let read = if input == "-" {
        stdin.take(MAX_INPUT_BYTES + 1).read_to_end(&mut data)
    } else {
        std::fs::File::open(input)
            .and_then(|file| file.take(MAX_INPUT_BYTES + 1).read_to_end(&mut data))
    };
    read.map_err(|_| "input read failed".to_string())?;
    if data.len() as u64 > MAX_INPUT_BYTES {
        return Err(format!(
            "input exceeds the client limit of {MAX_INPUT_BYTES} bytes"
        ));
    }
    serde_json::from_slice(&data).map_err(|_| "input is not valid JSON".to_string())
}
fn parse_command_flags(
    command: Command,
    args: &[String],
) -> Result<BTreeMap<String, String>, String> {
    let spec = command.flags();
    let flags = parse(args)?;
    for name in flags.keys() {
        if !spec.allows(name) {
            return Err(format!("usage: unknown or inapplicable --{name}"));
        }
    }
    for name in spec.required {
        if !flags.contains_key(*name) {
            return Err(format!("usage: missing --{name}"));
        }
    }
    Ok(flags)
}
fn client(flags: &BTreeMap<String, String>, c: Credential) -> Result<ConsumerClient, String> {
    ConsumerClient::new(
        req(flags, "base-url")?,
        flags.get("token-audience").map(String::as_str),
        c,
        Duration::from_secs(30),
    )
    .map_err(|e| e.to_string())
}
fn req<'a>(f: &'a BTreeMap<String, String>, n: &str) -> Result<&'a str, String> {
    f.get(n)
        .map(String::as_str)
        .ok_or_else(|| format!("usage: missing --{n}"))
}
fn req_u64(f: &BTreeMap<String, String>, n: &str) -> Result<u64, String> {
    req(f, n)?
        .parse()
        .map_err(|_| format!("usage: --{n} must be an unsigned integer"))
}
fn parse(args: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut m = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        let Some(n) = args[i].strip_prefix("--") else {
            return Err(format!("usage: unexpected {}", args[i]));
        };
        if i + 1 >= args.len() || args[i + 1].starts_with("--") {
            return Err(format!("usage: missing value for --{n}"));
        }
        if m.insert(n.into(), args[i + 1].clone()).is_some() {
            return Err(format!("usage: duplicate --{n}"));
        }
        i += 2
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn help_is_successful() {
        let mut input = &b""[..];
        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(run(&["--help".into()], &mut input, &mut out, &mut err), 0);
        assert!(String::from_utf8(out).unwrap().starts_with("usage:"));
        assert!(err.is_empty());
    }

    #[test]
    fn malformed_arguments_are_usage_errors() {
        let mut input = &b""[..];
        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(
            run(
                &["submit-typed-claim".into(), "--input".into()],
                &mut input,
                &mut out,
                &mut err
            ),
            2
        );
        assert!(out.is_empty());
        assert!(String::from_utf8(err).unwrap().contains("usage"));
    }

    #[test]
    fn membership_commands_require_their_public_coordinates() {
        for (command, expected_flag) in [
            ("enrol-member", "--account-ref"),
            ("get-membership", "--membership-handle"),
        ] {
            let (code, out, err) = run_args(&[
                command,
                "--base-url",
                "http://127.0.0.1:1",
                "--credential",
                "missing.json",
            ]);
            assert_eq!(code, 2, "{command}: {err}");
            assert!(out.is_empty(), "{command}");
            assert!(err.contains(expected_flag), "{command}: {err}");
        }
    }

    #[test]
    fn key_generate_prints_public_material_only() {
        let path = std::env::temp_dir().join(format!("ratahq-cli-key-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let args = vec![
            "key".into(),
            "generate".into(),
            "--client-id".into(),
            "client-one".into(),
            "--key-id".into(),
            "key-one".into(),
            "--output".into(),
            path.to_string_lossy().into_owned(),
        ];
        let mut input = &b""[..];
        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(run(&args, &mut input, &mut out, &mut err), 0);
        let public: Value = serde_json::from_slice(&out).unwrap();
        assert!(public.get("seed").is_none());
        assert_eq!(public["verifying_key"].as_array().map(Vec::len), Some(32));
        let secret: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert!(
            !String::from_utf8(out)
                .unwrap()
                .contains(secret["seed"].as_str().unwrap())
        );
        std::fs::remove_file(path).unwrap();
    }

    fn run_args(args: &[&str]) -> (i32, String, String) {
        let args: Vec<String> = args.iter().map(|value| (*value).to_owned()).collect();
        let mut input = &b""[..];
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = run(&args, &mut input, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn read_request(mut stream: &std::net::TcpStream) -> (String, Value) {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            let count = stream.read(&mut buffer).unwrap();
            assert_ne!(count, 0, "request ended before its declared body");
            bytes.extend_from_slice(&buffer[..count]);
            let Some(header_end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") else {
                continue;
            };
            let headers = String::from_utf8(bytes[..header_end].to_vec()).unwrap();
            let content_length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|value| value.parse::<usize>().ok())
                })
                .unwrap_or(0);
            if bytes.len() >= header_end + 4 + content_length {
                let body =
                    serde_json::from_slice(&bytes[header_end + 4..header_end + 4 + content_length])
                        .unwrap();
                return (headers, body);
            }
        }
    }

    fn read_head(mut stream: &std::net::TcpStream) -> String {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            let count = stream.read(&mut buffer).unwrap();
            assert_ne!(count, 0, "request ended before its head");
            bytes.extend_from_slice(&buffer[..count]);
            if let Some(header_end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                return String::from_utf8(bytes[..header_end].to_vec()).unwrap();
            }
        }
    }

    fn respond(mut stream: std::net::TcpStream, body: Value) {
        let bytes = serde_json::to_vec(&body).unwrap();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        )
        .unwrap();
        stream.write_all(&bytes).unwrap();
    }

    /// Finding 8: --input is read through a cap from stdin and from files.
    #[test]
    fn oversized_input_is_refused_before_credential_or_transport() {
        let oversized = usize::try_from(MAX_INPUT_BYTES).unwrap() + 1;
        let args: Vec<String> = [
            "submit-lifecycle-event",
            "--base-url",
            "http://127.0.0.1:1",
            "--credential",
            "missing.json",
            "--input",
            "-",
            "--expected-participation-epoch",
            "1",
        ]
        .iter()
        .map(|value| (*value).to_owned())
        .collect();
        let mut input = std::io::repeat(b' ').take(u64::try_from(oversized).unwrap() + 1);
        let mut out = Vec::new();
        let mut err = Vec::new();
        assert_eq!(run(&args, &mut input, &mut out, &mut err), 1);
        let err = String::from_utf8(err).unwrap();
        assert!(err.contains("input exceeds the client limit"), "{err}");

        let path =
            std::env::temp_dir().join(format!("ratahq-cli-oversized-{}.json", std::process::id()));
        std::fs::write(&path, vec![b' '; oversized]).unwrap();
        let (code, out, err) = run_args(&[
            "submit-lifecycle-event",
            "--base-url",
            "http://127.0.0.1:1",
            "--credential",
            "missing.json",
            "--input",
            path.to_str().unwrap(),
            "--expected-participation-epoch",
            "1",
        ]);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(code, 1, "{err}");
        assert!(out.is_empty());
        assert!(err.contains("input exceeds the client limit"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn endless_input_file_is_refused() {
        let (code, _, err) = run_args(&[
            "submit-lifecycle-event",
            "--base-url",
            "http://127.0.0.1:1",
            "--credential",
            "missing.json",
            "--input",
            "/dev/zero",
            "--expected-participation-epoch",
            "1",
        ]);
        assert_eq!(code, 1, "{err}");
        assert!(err.contains("input exceeds the client limit"), "{err}");
    }

    #[test]
    fn remediation_sec_07_rejects_unknown_typo_and_inapplicable_flags() {
        let operation_id = "c".repeat(64);
        let cases: &[(&[&str], &str)] = &[
            (
                &[
                    "onboard",
                    "--base-url",
                    "http://127.0.0.1:1",
                    "--credential",
                    "missing.json",
                    "--application-id",
                    "application-one",
                    "--idempotncy-key",
                    "abcdefghijklmnopqrstuvwxyz123456",
                ],
                "idempotncy-key",
            ),
            (
                &[
                    "onboard",
                    "--base-url",
                    "http://127.0.0.1:1",
                    "--credential",
                    "missing.json",
                    "--application-id",
                    "application-one",
                    "--verbose",
                    "1",
                ],
                "verbose",
            ),
            (
                &[
                    "onboard",
                    "--base-url",
                    "http://127.0.0.1:1",
                    "--credential",
                    "missing.json",
                    "--application-id",
                    "application-one",
                    "--claim-id",
                    "claim-one",
                ],
                "claim-id",
            ),
            (
                &[
                    "get-dispute-state",
                    "--base-url",
                    "http://127.0.0.1:1",
                    "--credential",
                    "missing.json",
                    "--claim-id",
                    "claim-one",
                    "--idempotency-key",
                    "abcdefghijklmnopqrstuvwxyz123456",
                ],
                "idempotency-key",
            ),
            (
                &[
                    "key",
                    "public",
                    "--credential",
                    "missing.json",
                    "--output",
                    "x",
                ],
                "output",
            ),
            (
                &[
                    "submit-typed-claim",
                    "--base-url",
                    "http://127.0.0.1:1",
                    "--credential",
                    "missing.json",
                    "--input",
                    "-",
                    "--expected-participation-epoch",
                    "1",
                    "--owner-presentation-grant-id",
                    "owner-grant-client-001",
                    "--application-id",
                    "application-one",
                ],
                "application-id",
            ),
            (
                &[
                    "get-management-operation",
                    "--base-url",
                    "http://127.0.0.1:1",
                    "--credential",
                    "missing.json",
                    "--operation-id",
                    operation_id.as_str(),
                    "--base_url",
                    "x",
                ],
                "base_url",
            ),
            (
                &[
                    "manage-client-lifecycle",
                    "--base-url",
                    "http://127.0.0.1:1",
                    "--credential",
                    "missing.json",
                    "--client-id",
                    "client-one",
                    "--input",
                    "-",
                    "--after-claim-id",
                    "claim-one",
                ],
                "after-claim-id",
            ),
            (
                &[
                    "get-client-lifecycle-operation",
                    "--base-url",
                    "http://127.0.0.1:1",
                    "--credential",
                    "missing.json",
                    "--operation-id",
                    operation_id.as_str(),
                    "--idempotency-key",
                    "abcdefghijklmnopqrstuvwxyz123456",
                ],
                "idempotency-key",
            ),
        ];
        for (args, flag) in cases {
            let (code, out, err) = run_args(args);
            assert_eq!(code, 2, "{args:?} {err}");
            assert!(out.is_empty(), "{args:?}");
            assert!(err.contains("usage"), "{args:?} {err}");
            assert!(err.contains(&format!("--{flag}")), "{args:?} {err}");
        }
    }

    #[test]
    fn remediation_sec_07_unknown_flags_do_not_write_key_files() {
        let path =
            std::env::temp_dir().join(format!("ratahq-cli-sec07-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let output = path.to_string_lossy().into_owned();
        let (code, out, err) = run_args(&[
            "key",
            "generate",
            "--client-id",
            "client-one",
            "--key-id",
            "key-one",
            "--output",
            &output,
            "--idempotency-key",
            "abcdefghijklmnopqrstuvwxyz123456",
        ]);
        assert_eq!(code, 2, "{err}");
        assert!(out.is_empty());
        assert!(err.contains("usage"));
        assert!(err.contains("--idempotency-key"));
        assert!(!path.exists());
    }

    #[test]
    fn remediation_sec_07_invalid_flags_do_not_open_http() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let base = format!("http://{address}");
        let (code, out, err) = run_args(&[
            "onboard",
            "--base-url",
            &base,
            "--credential",
            "missing.json",
            "--application-id",
            "application-one",
            "--verbose",
            "true",
        ]);
        assert_eq!(code, 2, "{err}");
        assert!(out.is_empty());
        assert!(err.contains("usage"));
        assert!(err.contains("--verbose"));
        let (duplicate_code, duplicate_out, duplicate_err) = run_args(&[
            "get-passport-projection",
            "--base-url",
            &base,
            "--credential",
            "missing.json",
            "--subject",
            "member-one",
            "--owner-presentation-grant-id",
            "owner-grant-client-001",
            "--purpose",
            "living_record",
            "--recipient",
            "community-room-one",
            "--period-start",
            "1",
            "--period-end",
            "2",
            "--limit",
            "50",
            "--limit",
            "51",
        ]);
        assert_eq!(duplicate_code, 2, "{duplicate_err}");
        assert!(duplicate_out.is_empty());
        assert!(duplicate_err.contains("usage: duplicate --limit"));
        assert!(
            listener
                .accept()
                .is_err_and(|error| error.kind() == std::io::ErrorKind::WouldBlock)
        );
    }

    #[test]
    fn invalid_passport_paging_is_refused_before_credential_or_transport() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let invalid = [
            ("--limit", "0"),
            ("--limit", "201"),
            ("--after-claim-id", "line\nbreak"),
            ("--recipient", ""),
            ("--period-start", "3"),
        ];
        for (flag, value) in invalid {
            let mut args = vec![
                "get-passport-projection",
                "--base-url",
                &base,
                "--credential",
                "missing.json",
                "--subject",
                "member-one",
                "--owner-presentation-grant-id",
                "owner-grant-client-001",
                "--purpose",
                "living_record",
                "--recipient",
                "community-room-one",
                "--period-start",
                "1",
                "--period-end",
                "2",
            ];
            if flag == "--recipient" {
                args[12] = value;
            } else if flag == "--period-start" {
                args[14] = value;
            } else {
                args.extend([flag, value]);
            }
            let (code, out, err) = run_args(&args);
            assert_eq!(code, 1, "{args:?} {err}");
            assert!(out.is_empty());
            assert!(!err.contains("credential I/O failed"), "{args:?} {err}");
        }
        assert!(
            listener
                .accept()
                .is_err_and(|error| error.kind() == std::io::ErrorKind::WouldBlock)
        );
    }

    #[test]
    fn lifecycle_management_and_paginated_passport_commands_reach_wire() {
        let credential_path = std::env::temp_dir().join(format!(
            "ratahq-cli-management-credential-{}.json",
            std::process::id()
        ));
        let body_path = std::env::temp_dir().join(format!(
            "ratahq-cli-management-body-{}.json",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&credential_path);
        let _ = std::fs::remove_file(&body_path);
        let credential = Credential::generate("manager-client", "manager-key").unwrap();
        credential.save_new(&credential_path).unwrap();
        let body = serde_json::json!({
            "created_at_unix_seconds": 1,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "action": {"action": "disable-authority"}
        });
        std::fs::write(&body_path, serde_json::to_vec(&body).unwrap()).unwrap();
        let secret: Value =
            serde_json::from_slice(&std::fs::read(&credential_path).unwrap()).unwrap();
        let seed = secret["seed"].as_str().unwrap().to_owned();

        let operation_id = "d".repeat(64);
        let operation_id_for_server = operation_id.clone();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for token in ["rt1_manage", "rt1_lifecycle_read", "rt1_passport"] {
                let (token_stream, _) = listener.accept().unwrap();
                let (headers, _) = read_request(&token_stream);
                assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
                respond(
                    token_stream,
                    serde_json::json!({
                        "access_token": token,
                        "token_type": "Bearer",
                        "expires_at": 4_000_000_000u64,
                        "scope": ["management-onboard"],
                    }),
                );

                let (operation_stream, _) = listener.accept().unwrap();
                if token == "rt1_manage" {
                    let (headers, received) = read_request(&operation_stream);
                    assert!(headers.starts_with(
                        "POST /api/v1/management/clients/client-managed-one/lifecycle HTTP/1.1"
                    ));
                    assert!(
                        headers
                            .to_ascii_lowercase()
                            .contains("idempotency-key: lifecycle-command-key-001\r\n")
                    );
                    assert_eq!(received, body);
                    respond(
                        operation_stream,
                        serde_json::json!({
                            "result": {"operation_id": operation_id_for_server.clone()}
                        }),
                    );
                } else {
                    let headers = read_head(&operation_stream);
                    if token == "rt1_lifecycle_read" {
                        assert!(headers.starts_with(&format!(
                            "GET /api/v1/management/client-lifecycle-operations/{operation_id_for_server} HTTP/1.1"
                        )));
                        respond(
                            operation_stream,
                            serde_json::json!({
                                "result": {"operation_id": operation_id_for_server}
                            }),
                        );
                    } else {
                        assert!(
                            headers.starts_with(
                                "GET /api/v1/passport/subjects/member-one/projection?"
                            )
                        );
                        assert!(headers.contains(
                            "after_claim_id=collaboration%3A%2F%2Fclaims%2Fopaque%2F0007"
                        ));
                        assert!(headers.contains("limit=37"));
                        respond(
                            operation_stream,
                            serde_json::json!({
                                "subject": "member-one",
                                "signals": [],
                                "next_cursor": "collaboration://claims/opaque/0044"
                            }),
                        );
                    }
                }
            }
        });

        let base = format!("http://{address}");
        let credential_arg = credential_path.to_str().unwrap();
        let body_arg = body_path.to_str().unwrap();
        let managed = run_args(&[
            "manage-client-lifecycle",
            "--base-url",
            &base,
            "--credential",
            credential_arg,
            "--client-id",
            "client-managed-one",
            "--input",
            body_arg,
            "--idempotency-key",
            "lifecycle-command-key-001",
        ]);
        assert_eq!(managed.0, 0, "{}", managed.2);
        assert_eq!(
            serde_json::from_str::<Value>(&managed.1).unwrap()["result"]["operation_id"],
            operation_id
        );

        let lifecycle = run_args(&[
            "get-client-lifecycle-operation",
            "--base-url",
            &base,
            "--credential",
            credential_arg,
            "--operation-id",
            &operation_id,
        ]);
        assert_eq!(lifecycle.0, 0, "{}", lifecycle.2);

        let passport = run_args(&[
            "get-passport-projection",
            "--base-url",
            &base,
            "--credential",
            credential_arg,
            "--subject",
            "member-one",
            "--owner-presentation-grant-id",
            "owner-grant-client-001",
            "--purpose",
            "living_record",
            "--recipient",
            "community-room-one",
            "--period-start",
            "1",
            "--period-end",
            "2",
            "--after-claim-id",
            "collaboration://claims/opaque/0007",
            "--limit",
            "37",
        ]);
        assert_eq!(passport.0, 0, "{}", passport.2);
        assert_eq!(
            serde_json::from_str::<Value>(&passport.1).unwrap()["next_cursor"],
            "collaboration://claims/opaque/0044"
        );
        for output in [
            managed.1,
            managed.2,
            lifecycle.1,
            lifecycle.2,
            passport.1,
            passport.2,
        ] {
            assert!(!output.contains(&seed));
            assert!(!output.contains("rt1_"));
        }
        server.join().unwrap();
        std::fs::remove_file(credential_path).unwrap();
        std::fs::remove_file(body_path).unwrap();
    }

    #[test]
    fn remediation_sec_06_cli_lost_response_retry_survives_restart() {
        use std::sync::mpsc;
        use std::thread;

        let credential = std::env::temp_dir().join(format!(
            "ratahq-cli-onboard-cred-{}.json",
            std::process::id()
        ));
        let sidecar = std::path::PathBuf::from(format!(
            "{}.onboard.application-one.json",
            credential.to_string_lossy()
        ));
        let _ = std::fs::remove_file(&credential);
        let _ = std::fs::remove_file(&sidecar);
        let (code, _, err) = run_args(&[
            "key",
            "generate",
            "--client-id",
            "client-one",
            "--key-id",
            "key-one",
            "--output",
            credential.to_str().unwrap(),
        ]);
        assert_eq!(code, 0, "{err}");

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (seen_tx, seen_rx) = mpsc::channel();
        let server = thread::spawn(move || {
            let mut onboarding_requests = 0;
            for _ in 0..4 {
                let (stream, _) = listener.accept().unwrap();
                let (headers, body) = read_request(&stream);
                if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                    respond(
                        stream,
                        serde_json::json!({
                            "access_token": "rt1_cli",
                            "token_type": "Bearer",
                            "expires_at": 4_000_000_000u64,
                            "scope": ["trust-submit"],
                        }),
                    );
                    continue;
                }
                seen_tx.send(body).unwrap();
                onboarding_requests += 1;
                if onboarding_requests == 1 {
                    drop(stream);
                } else {
                    respond(
                        stream,
                        serde_json::json!({"result": {"operation_id": "onboard-operation-one"}}),
                    );
                }
            }
        });

        let base = format!("http://{address}");
        let cred = credential.to_str().unwrap();
        let first = run_args(&[
            "onboard",
            "--base-url",
            &base,
            "--credential",
            cred,
            "--application-id",
            "application-one",
            "--idempotency-key",
            "abcdefghijklmnopqrstuvwxyz123456",
        ]);
        assert_eq!(first.0, 1, "lost response must fail: {}", first.2);
        assert!(first.1.is_empty());
        assert!(first.2.contains("HTTP transport failed"));
        assert!(sidecar.exists());
        let prepared = PreparedOnboarding::load(&sidecar).unwrap();
        let second = run_args(&[
            "onboard",
            "--base-url",
            &base,
            "--credential",
            cred,
            "--application-id",
            "application-one",
            "--idempotency-key",
            "abcdefghijklmnopqrstuvwxyz123456",
        ]);
        assert_eq!(second.0, 0, "{}", second.2);
        let restored = PreparedOnboarding::load(&sidecar).unwrap();
        assert_eq!(
            prepared.http_body_bytes().unwrap(),
            restored.http_body_bytes().unwrap()
        );
        let recorded = [
            seen_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
            seen_rx.recv_timeout(Duration::from_secs(5)).unwrap(),
        ];
        assert_eq!(recorded[0], recorded[1]);
        server.join().unwrap();
        std::fs::remove_file(&credential).unwrap();
        std::fs::remove_file(&sidecar).unwrap();
    }

    const EVIDENCE_RECORD_REQUEST: &str = include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request.json"
    );
    const EVIDENCE_TRANSITION_REQUEST: &str = include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-transition-request.json"
    );
    const EVIDENCE_TRANSITION_RESPONSE: &str = include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-transition-response.json"
    );

    /// A private credential file holding the contract fixtures' illustrative key (seed `[12; 32]`)
    /// and an unsigned-input file; both removed on drop.
    struct EvidenceFiles {
        credential: std::path::PathBuf,
        input: std::path::PathBuf,
    }

    impl EvidenceFiles {
        fn new(label: &str, unsigned: &Value) -> Self {
            let base = std::env::temp_dir().join(format!(
                "ratahq-cli-evidence-{label}-{}",
                std::process::id()
            ));
            let files = Self {
                credential: base.with_extension("credential.json"),
                input: base.with_extension("input.json"),
            };
            let _ = std::fs::remove_file(&files.credential);
            let credential: Credential = serde_json::from_value(serde_json::json!({
                "client_id": "application-example",
                "key_id": "key-example",
                "seed": "DAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAw",
            }))
            .unwrap();
            credential.save_new(&files.credential).unwrap();
            std::fs::write(&files.input, serde_json::to_vec(unsigned).unwrap()).unwrap();
            files
        }

        fn credential(&self) -> &str {
            self.credential.to_str().unwrap()
        }

        fn input(&self) -> &str {
            self.input.to_str().unwrap()
        }
    }

    impl Drop for EvidenceFiles {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.credential);
            let _ = std::fs::remove_file(&self.input);
        }
    }

    fn unsigned_record(signed: &Value) -> Value {
        serde_json::json!({
            "kind": signed["record"]["kind"],
            "content": signed["record"]["wire"]["content"],
            "provenance": signed["provenance"],
            "authority": signed["authority"],
            "protected_references": signed["protected_references"],
            "retention": signed["retention"],
        })
    }

    /// Signing offline prints exactly the contract fixture: the same key over the same canonical
    /// bytes gives the same Ed25519 signature.
    #[test]
    fn sign_evidence_record_prints_the_signed_request_without_sending() {
        let signed: Value = serde_json::from_str(EVIDENCE_RECORD_REQUEST).unwrap();
        let files = EvidenceFiles::new("sign", &unsigned_record(&signed));
        let (code, out, err) = run_args(&[
            "sign-evidence-record",
            "--credential",
            files.credential(),
            "--input",
            files.input(),
        ]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), signed);
        let (code, out, err) = run_args(&[
            "sign-evidence-record",
            "--base-url",
            "http://127.0.0.1:1",
            "--credential",
            files.credential(),
            "--input",
            files.input(),
        ]);
        assert_eq!(code, 2, "{err}");
        assert!(out.is_empty());
        assert!(err.contains("--base-url"), "{err}");
    }

    #[test]
    fn submit_evidence_transition_prints_the_receipt() {
        let signed: Value = serde_json::from_str(EVIDENCE_TRANSITION_REQUEST).unwrap();
        let receipt: Value = serde_json::from_str(EVIDENCE_TRANSITION_RESPONSE).unwrap();
        let files = EvidenceFiles::new(
            "submit",
            &serde_json::json!({
                "content": signed["transition"]["content"],
                "provenance": signed["provenance"],
            }),
        );
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let expected = signed.clone();
        let answer = receipt.clone();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(
                stream,
                serde_json::json!({
                    "access_token": "rt1_evidence_cli",
                    "token_type": "Bearer",
                    "expires_at": 4_000_000_000u64,
                    "scope": ["trust-submit"],
                }),
            );
            let (stream, _) = listener.accept().unwrap();
            let (headers, body) = read_request(&stream);
            assert!(headers.starts_with("POST /api/v1/evidence/transitions HTTP/1.1"));
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("idempotency-key: wd9xyz1ab3cd5ef7gh9ij1\r\n")
            );
            assert_eq!(body, expected);
            respond(stream, answer);
        });
        let (code, out, err) = run_args(&[
            "submit-evidence-transition",
            "--base-url",
            &format!("http://{address}"),
            "--credential",
            files.credential(),
            "--input",
            files.input(),
        ]);
        server.join().unwrap();
        assert_eq!(code, 0, "{err}");
        assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), receipt);
        assert!(!out.contains("rt1_"));
    }

    #[test]
    fn invalid_evidence_input_is_refused_before_transport() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let signed: Value = serde_json::from_str(EVIDENCE_RECORD_REQUEST).unwrap();
        let mut unsigned = unsigned_record(&signed);
        unsigned["content"]["envelope"]["contexts"]
            .as_array_mut()
            .unwrap()
            .push(signed["record"]["wire"]["content"]["envelope"]["contexts"][0].clone());
        let files = EvidenceFiles::new("invalid", &unsigned);
        let (code, out, err) = run_args(&[
            "submit-evidence-record",
            "--base-url",
            &format!("http://{}", listener.local_addr().unwrap()),
            "--credential",
            files.credential(),
            "--input",
            files.input(),
        ]);
        assert_eq!(code, 1, "{err}");
        assert!(out.is_empty());
        assert!(err.contains("content.envelope.contexts"), "{err}");
        assert!(!err.contains("credential"), "{err}");
        assert!(
            listener
                .accept()
                .is_err_and(|error| error.kind() == std::io::ErrorKind::WouldBlock)
        );
    }
}
