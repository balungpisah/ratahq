//! Browser-facing backend-for-frontend shell for RataHQ.
//!
//! The browser talks to this process only. It never sees this process's
//! workload private key: that lives here and in files read at startup.
//! A consumer console page additionally holds its own keypair in page
//! memory and sends caller-signed assertions here; the shell exchanges
//! each one once, never logs or stores assertion or bearer, and never
//! forwards either anywhere but the configured origin. Upstream calls go
//! through `ratahq-consumer-client` only; this crate never re-implements
//! `private_key_jwt` or token exchange.

pub mod app;
pub mod client_ip;
pub mod config;
pub mod console;
pub mod consumer;
pub mod demo;
pub mod error;
mod extract;
pub mod identity;
pub mod join;
pub mod oidc;
pub mod operator;
pub mod rate_limit;
mod request_id;
pub mod serve;
pub mod session;
pub mod telemetry;
pub(crate) mod wire;
