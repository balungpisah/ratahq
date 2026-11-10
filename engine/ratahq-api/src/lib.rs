//! Consumer and management HTTP adapters for the RataHQ owning service.
//!
//! [`consumer::consumer_router`] and [`consumer::consumer_router_with_limit`] expose
//! the supported `/api/v1` surface through the durable `ratahq-service` owner.
//! This crate handles routing, extraction, and response mapping; domain decisions
//! remain in their owning layers.

pub mod auth;
pub mod consumer;
pub mod dto;
pub mod error;
pub mod extract;
pub mod peer;
pub mod security;
mod subject_page;
pub mod telemetry;

#[cfg(test)]
mod derivation_http_tests;
#[cfg(test)]
mod passport_concurrency;
#[cfg(test)]
mod remediation;
#[cfg(test)]
mod subject_http_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod trust_http_tests;
