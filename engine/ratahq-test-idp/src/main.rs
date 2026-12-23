//! DEV/TEST ONLY: run the local OpenID provider.
//!
//! `ratahq-test-idp --listen 127.0.0.1:8899 --client-id <id> --subject <sub>` prints the
//! issuer, endpoints and the pinned key to register as a provider route, then serves until
//! interrupted. Never part of a release image.

use std::sync::Arc;

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let mut listen = "127.0.0.1:8899".to_owned();
    let mut client_id = "ratahq-dev".to_owned();
    let mut subject = "dev-subject-1".to_owned();
    let mut client_secret = None;
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value = args.next().unwrap_or_default();
        match flag.as_str() {
            "--listen" => listen = value,
            "--client-id" => client_id = value,
            "--subject" => subject = value,
            "--client-secret" => client_secret = Some(value),
            _ => {
                eprintln!(
                    "usage: ratahq-test-idp [--listen ADDR] [--client-id ID] [--subject SUB] \
                     [--client-secret SECRET]"
                );
                std::process::exit(2);
            }
        }
    }
    let clock = Arc::new(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0)
    });
    let idp = ratahq_test_idp::TestIdp::spawn_on(&listen, &client_id, &subject, clock).await?;
    idp.require_client_secret(client_secret.as_deref());
    println!(
        "{}",
        serde_json::json!({
            "issuer": idp.issuer(),
            "authorization_endpoint": idp.authorization_endpoint(),
            "token_endpoint": idp.token_endpoint(),
            "jwks_uri": idp.jwks_uri(),
            "client_id": client_id,
            "token_endpoint_auth_method": match client_secret {
                Some(_) => "client_secret_basic",
                None => "none",
            },
            "keys": [idp.pinned_key()],
        })
    );
    tokio::signal::ctrl_c().await?;
    Ok(())
}
