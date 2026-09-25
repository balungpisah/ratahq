//! Browser-facing backend-for-frontend shell for RataHQ.
//!
//! The browser talks to this process only. It never sees a workload private
//! key, client assertion, or bearer token: those live in this process and in
//! files it reads at startup. Upstream calls go through
//! `ratahq-consumer-client` only; this crate never re-implements
//! `private_key_jwt` or token exchange.

pub mod app;
pub mod client_ip;
pub mod config;
pub mod console;
pub mod demo;
pub mod error;
mod extract;
pub mod join;
pub mod oidc;
pub mod operator;
pub mod rate_limit;
mod request_id;
pub mod session;
pub mod telemetry;
