//! TEST ONLY. Checks what the service really answers against `api/production-consumer-v1`.
//!
//! `ratahq-api` test builds wrap the consumer router in this check (feature
//! `contract-conformance`), so every response any router test produces is held to the published
//! contract without the test asking for it. A mismatch panics. Nothing here is lenient: a
//! success from an operation, status or media type the contract does not publish is a violation,
//! as is a refusal whose code is not registered or whose status the operation does not document.
//!
//! The contract is read from the source tree, never from a copy.

mod schema;

use std::{
    collections::BTreeMap,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use schema::Schemas;
use serde_json::Value;

const API_PREFIX: &str = "/api/v1";
const PROBLEM_SCHEMA: &str = "problem.schema.json";
/// The person's page is a document beside the versioned API; its three files are not operations.
const DOCUMENT_ROUTES: [&str; 3] = ["/me", "/static/me.js", "/static/me.css"];
/// When set, every checked success is appended to this file as `METHOD PATH STATUS`, for
/// `scripts/production-consumer/check-response-coverage.py`.
const OBSERVATIONS_VARIABLE: &str = "RATAHQ_CONTRACT_OBSERVATIONS";

/// One response as the caller received it.
#[derive(Clone, Copy, Debug)]
pub struct ObservedResponse<'a> {
    pub method: &'a str,
    /// The route template the router matched, or `None` for its fallback.
    pub route: Option<&'a str>,
    pub status: u16,
    pub content_type: Option<&'a str>,
    pub body: &'a [u8],
}

/// The published contract: OpenAPI operations, schemas and the problem registry.
#[derive(Debug)]
pub struct Contract {
    openapi: Value,
    problem_codes: Vec<String>,
    schemas: Schemas,
}

/// The contract directory in this source tree.
pub fn contract_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../api/production-consumer-v1")
}

impl Contract {
    /// The contract in this source tree, loaded once.
    ///
    /// # Panics
    ///
    /// When the contract cannot be read or uses a schema feature the evaluator lacks.
    #[allow(clippy::panic)]
    pub fn published() -> &'static Self {
        static CONTRACT: OnceLock<Contract> = OnceLock::new();
        CONTRACT.get_or_init(|| {
            Self::load(&contract_root())
                .unwrap_or_else(|error| panic!("PUBLIC_CONTRACT_UNREADABLE: {error}"))
        })
    }

    pub fn load(root: &Path) -> Result<Self, String> {
        let mut documents = BTreeMap::new();
        let directory = root.join("schemas");
        for entry in fs::read_dir(&directory).map_err(|error| error.to_string())? {
            let path = entry.map_err(|error| error.to_string())?.path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("a schema file name is not UTF-8")?
                .to_owned();
            documents.insert(name, read_json(&path)?);
        }
        let registry = read_json(&root.join("problem-types.json"))?;
        let problem_codes = registry["codes"]
            .as_array()
            .ok_or("problem-types.json has no codes")?
            .iter()
            .filter_map(|code| code.as_str().map(str::to_owned))
            .collect();
        Ok(Self {
            openapi: read_json(&root.join("openapi.json"))?,
            problem_codes,
            schemas: Schemas::new(documents)?,
        })
    }

    /// Validate one value against a published schema, by file name.
    pub fn validate(&self, schema_file: &str, value: &Value) -> Result<(), String> {
        self.schemas.validate(schema_file, value)
    }

    /// Hold one response to the contract.
    pub fn check(&self, response: &ObservedResponse<'_>) -> Result<(), String> {
        let outcome = if response.status >= 400 {
            self.check_refusal(response)
        } else {
            self.check_success(response)
        };
        outcome.map_err(|violation| {
            format!(
                "{} {} answered {}: {violation}",
                response.method,
                response.route.unwrap_or("(no route)"),
                response.status,
            )
        })
    }

    fn check_success(&self, response: &ObservedResponse<'_>) -> Result<(), String> {
        let route = response.route.ok_or("a success outside every route")?;
        if DOCUMENT_ROUTES.contains(&route) {
            return Ok(());
        }
        let operation = self
            .operation(response.method, route)
            .ok_or("the operation is not in openapi.json")?;
        let documented = self
            .documented(operation, response.status)
            .ok_or("the status is not documented for this operation")?;
        let content = documented.get("content");
        if response.method == "HEAD" || content.is_none() {
            return if response.body.is_empty() {
                Ok(())
            } else {
                Err("the contract documents no body".to_owned())
            };
        }
        let media = response.content_type.unwrap_or("(none)");
        let schema = content
            .and_then(|content| content.get(media))
            .ok_or_else(|| format!("content type {media} is not documented"))?
            .pointer("/schema/$ref")
            .and_then(Value::as_str)
            .and_then(|reference| reference.strip_prefix("schemas/"))
            .ok_or("the documented response names no published schema")?;
        let body = parse(response.body)?;
        self.validate(schema, &body)
            .map_err(|violation| format!("{schema}: {violation}"))
    }

    fn check_refusal(&self, response: &ObservedResponse<'_>) -> Result<(), String> {
        if response.method == "HEAD" && response.body.is_empty() {
            return Ok(());
        }
        if response.content_type != Some("application/problem+json") {
            return Err(format!(
                "a refusal is not application/problem+json but {:?}",
                response.content_type
            ));
        }
        let problem = parse(response.body)?;
        self.validate(PROBLEM_SCHEMA, &problem)
            .map_err(|violation| format!("{PROBLEM_SCHEMA}: {violation}"))?;
        let code = problem["code"].as_str().unwrap_or_default();
        if !self.problem_codes.iter().any(|known| known == code) {
            return Err(format!("problem code {code} is not in problem-types.json"));
        }
        if ratahq_contract::problem::canonical_status(code) != Some(response.status)
            || problem["status"].as_u64() != Some(u64::from(response.status))
        {
            return Err(format!("problem code {code} does not carry this status"));
        }
        if !problem["type"]
            .as_str()
            .is_some_and(|kind| kind.ends_with(&format!("/problems/v1/{code}")))
        {
            return Err(format!("problem type does not name {code}"));
        }
        // An unknown path and an undocumented method belong to no operation.
        if let Some(operation) = response
            .route
            .and_then(|route| self.operation(response.method, route))
            && self.documented(operation, response.status).is_none()
        {
            return Err(format!("{code} is not documented for this operation"));
        }
        Ok(())
    }

    fn operation(&self, method: &str, route: &str) -> Option<&Value> {
        let method = if method == "HEAD" { "GET" } else { method };
        self.openapi["paths"]
            .get(route.strip_prefix(API_PREFIX)?)?
            .get(method.to_ascii_lowercase())
    }

    fn documented<'a>(&'a self, operation: &'a Value, status: u16) -> Option<&'a Value> {
        let response = operation["responses"].get(status.to_string())?;
        match response.get("$ref").and_then(Value::as_str) {
            Some(reference) => self.openapi.pointer(reference.strip_prefix('#')?),
            None => Some(response),
        }
    }
}

/// Panic unless `response` satisfies the published contract; record it when asked to.
///
/// # Panics
///
/// On any violation. That is the point: a test cannot overlook it.
#[allow(clippy::panic)]
pub fn enforce(response: &ObservedResponse<'_>) {
    if let Err(violation) = Contract::published().check(response) {
        panic!("PUBLIC_CONTRACT_VIOLATION: {violation}");
    }
    if response.status < 400
        && let Some(route) = response
            .route
            .and_then(|route| route.strip_prefix(API_PREFIX))
        && let Some(path) = std::env::var_os(OBSERVATIONS_VARIABLE)
    {
        let line = format!("{} {route} {}\n", response.method, response.status);
        let written = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut file| file.write_all(line.as_bytes()));
        if let Err(error) = written {
            panic!("PUBLIC_CONTRACT_OBSERVATION_FAILED: {error}");
        }
    }
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))
}

fn parse(body: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(body).map_err(|error| format!("the body is not JSON: {error}"))
}
