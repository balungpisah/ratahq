//! The evaluator agrees with the reference checker on the whole published corpus, and the
//! response check refuses each way an answer can leave the contract.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;

use ratahq_contract_conformance::{Contract, ObservedResponse, contract_root};
use serde_json::{Value, json};

/// The longest published schema name that starts the fixture's file name.
fn schema_for(fixture: &str) -> String {
    fs::read_dir(contract_root().join("schemas"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|schema| fixture.starts_with(schema.trim_end_matches(".schema.json")))
        .max_by_key(String::len)
        .unwrap_or_else(|| panic!("no schema for fixture {fixture}"))
}

#[test]
fn the_evaluator_agrees_with_every_published_fixture() {
    let contract = Contract::published();
    let mut checked = 0;
    for (category, valid) in [("positive", true), ("boundary", true), ("negative", false)] {
        for entry in fs::read_dir(contract_root().join("fixtures").join(category)).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            let value: Value = serde_json::from_slice(&fs::read(entry.path()).unwrap()).unwrap();
            let outcome = contract.validate(&schema_for(&name), &value);
            assert_eq!(outcome.is_ok(), valid, "{category}/{name}: {outcome:?}");
            checked += 1;
        }
    }
    assert!(checked > 100, "only {checked} fixtures were found");
}

fn check(
    method: &str,
    route: Option<&str>,
    status: u16,
    content_type: Option<&str>,
    body: &Value,
) -> Result<(), String> {
    let body = if body.is_null() {
        Vec::new()
    } else {
        serde_json::to_vec(body).unwrap()
    };
    Contract::published().check(&ObservedResponse {
        method,
        route,
        status,
        content_type,
        body: &body,
    })
}

const JSON: Option<&str> = Some("application/json");
const PROBLEM: Option<&str> = Some("application/problem+json");
const HANDLE: &str = "/api/v1/evidence/platform-handle";

fn problem(code: &str, status: u16) -> Value {
    json!({
        "type": format!("https://api.ratahq.test/problems/v1/{code}"),
        "title": "Refused",
        "status": status,
        "code": code,
        "detail": "refused",
        "request_id": "rqh-0123456789abcdef",
    })
}

#[test]
fn a_success_outside_the_contract_is_refused() {
    let good = json!({"result": {
        "tenant_id": "tenant-example",
        "application_id": "application-example",
        "platform_handle": "0123456789abcdef0123456789abcdef",
    }});
    let mut extra = good.clone();
    extra["result"]["is_platform"] = json!(true);
    assert_eq!(check("GET", Some(HANDLE), 200, JSON, &good), Ok(()));
    for (label, outcome) in [
        ("extra field", check("GET", Some(HANDLE), 200, JSON, &extra)),
        (
            "empty body",
            check("GET", Some(HANDLE), 200, JSON, &Value::Null),
        ),
        (
            "undocumented status",
            check("GET", Some(HANDLE), 201, JSON, &good),
        ),
        (
            "undocumented media type",
            check("GET", Some(HANDLE), 200, Some("text/plain"), &good),
        ),
        (
            "undocumented method",
            check("PUT", Some(HANDLE), 200, JSON, &good),
        ),
        (
            "undocumented route",
            check("GET", Some("/api/v1/new-route"), 200, JSON, &good),
        ),
        (
            "unversioned route",
            check("GET", Some("/new-route"), 200, JSON, &good),
        ),
        ("no route", check("GET", None, 200, JSON, &good)),
        (
            "body where none is documented",
            check("POST", Some("/api/v1/subject/logout"), 204, JSON, &good),
        ),
    ] {
        assert!(outcome.is_err(), "{label} was accepted");
    }
}

#[test]
fn a_refusal_outside_the_registry_is_refused() {
    let good = problem("access-denied", 403);
    assert_eq!(check("GET", Some(HANDLE), 403, PROBLEM, &good), Ok(()));
    assert_eq!(
        check("GET", None, 404, PROBLEM, &problem("not-found", 404)),
        Ok(())
    );
    for (label, outcome) in [
        ("plain json", check("GET", Some(HANDLE), 403, JSON, &good)),
        (
            "unregistered code",
            check("GET", Some(HANDLE), 403, PROBLEM, &problem("invented", 403)),
        ),
        (
            "wrong status for the code",
            check(
                "GET",
                Some(HANDLE),
                401,
                PROBLEM,
                &problem("access-denied", 401),
            ),
        ),
        (
            "status and body disagree",
            check("GET", Some(HANDLE), 401, PROBLEM, &good),
        ),
        (
            "status the operation does not document",
            check(
                "GET",
                Some(HANDLE),
                404,
                PROBLEM,
                &problem("not-found", 404),
            ),
        ),
    ] {
        assert!(outcome.is_err(), "{label} was accepted");
    }
}
