#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

use ratahq_consumer_client::{ConsumerClient, Credential};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    time::Duration,
};

const USAGE: &str = "usage:\n  ratahq-consumer key generate --client-id <id> --key-id <id> --output <file>\n  ratahq-consumer key public --credential <file>\n  ratahq-consumer onboard --base-url <origin> --token-audience <https-url> --credential <file> --application-id <id> [--idempotency-key <key>]\n  ratahq-consumer submit-typed-claim --base-url <origin> --credential <file> --input <file|-> --expected-participation-epoch <n> --owner-presentation-grant-id <id> [--idempotency-key <key>]\n  ratahq-consumer submit-lifecycle-event --base-url <origin> --credential <file> --input <file|-> --expected-participation-epoch <n> [--idempotency-key <key>]\n  ratahq-consumer get-dispute-state --base-url <origin> --credential <file> --claim-id <id>\n  ratahq-consumer get-passport-projection --base-url <origin> --credential <file> --subject <id> --owner-presentation-grant-id <id> --purpose <purpose> --recipient <id> --period-start <unix> --period-end <unix>
  ratahq-consumer get-management-operation --base-url <origin> --credential <file> --operation-id <id>\n\nenvironment:\n  RATAHQ_EDGE_ROOT=<pem>  trust only this root for the origin (private edge)\n";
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
    match dispatch(args, stdin) {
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
fn dispatch(args: &[String], stdin: &mut impl Read) -> Result<Value, String> {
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
    let flags = parse(&args[start..])?;
    let credential = || Credential::load(req(&flags, "credential")?).map_err(|e| e.to_string());
    match command.as_str() {
        "key generate" => {
            let c = Credential::generate(req(&flags, "client-id")?, req(&flags, "key-id")?)
                .map_err(|e| e.to_string())?;
            c.save_new(req(&flags, "output")?)
                .map_err(|e| e.to_string())?;
            serde_json::to_value(c.public().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        }
        "key public" => serde_json::to_value(credential()?.public().map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string()),
        "onboard" => client(&flags, credential()?)?
            .onboard(
                req(&flags, "application-id")?,
                flags.get("idempotency-key").map(String::as_str),
            )
            .map_err(|e| e.to_string()),
        "submit-typed-claim" | "submit-lifecycle-event" => {
            let input = req(&flags, "input")?;
            let mut data = String::new();
            if input == "-" {
                stdin
                    .read_to_string(&mut data)
                    .map_err(|_| "input read failed".to_string())?;
            } else {
                data =
                    std::fs::read_to_string(input).map_err(|_| "input read failed".to_string())?
            };
            let body =
                serde_json::from_str(&data).map_err(|_| "input is not valid JSON".to_string())?;
            let client = client(&flags, credential()?)?;
            if command == "submit-typed-claim" {
                client
                    .submit_typed_claim(
                        &body,
                        req_u64(&flags, "expected-participation-epoch")?,
                        req(&flags, "owner-presentation-grant-id")?,
                        flags.get("idempotency-key").map(String::as_str),
                    )
                    .map_err(|e| e.to_string())
            } else {
                client
                    .submit_lifecycle_event(
                        &body,
                        req_u64(&flags, "expected-participation-epoch")?,
                        flags.get("idempotency-key").map(String::as_str),
                    )
                    .map_err(|e| e.to_string())
            }
        }
        "get-dispute-state" => client(&flags, credential()?)?
            .get_dispute_state(req(&flags, "claim-id")?)
            .map_err(|e| e.to_string()),
        "get-passport-projection" => client(&flags, credential()?)?
            .get_passport_projection(
                req(&flags, "subject")?,
                req(&flags, "owner-presentation-grant-id")?,
                req(&flags, "purpose")?,
                req(&flags, "recipient")?,
                req_u64(&flags, "period-start")?,
                req_u64(&flags, "period-end")?,
            )
            .map_err(|e| e.to_string()),
        "get-management-operation" => client(&flags, credential()?)?
            .get_management_operation(req(&flags, "operation-id")?)
            .map_err(|e| e.to_string()),
        _ => Err(format!("usage: unknown command {command}")),
    }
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
}
