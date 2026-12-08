//! P1 "done means": profiles round-trip through the JSON API, a custom skill survives a
//! restart, and bad input gets a 400 with a JSON error.

mod common;

use axum::http::{Request, StatusCode, header};
use common::{ADA, IN_MEMORY, app, get, post_json, send};

#[tokio::test]
async fn creates_and_reads_a_profile() {
    let app = app(IN_MEMORY).await;
    let created = send(&app, post_json("/api/profiles", ADA)).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    assert_eq!(created.location(), "/api/profiles/1");

    let fetched = send(&app, get(created.location())).await;
    assert_eq!(fetched.status, StatusCode::OK);
    let profile = fetched.json();
    assert_eq!(profile, created.json());
    assert_eq!(profile["name"], "Ada");
    assert_eq!(profile["goal"]["kind"], "stack");
    assert_eq!(profile["goal"]["targets"][0]["name"], "Rust");
    assert_eq!(profile["goal"]["targets"][0]["source"], "custom");
    assert_eq!(profile["goal"]["targets"][1]["source"], "graph");
    assert_eq!(profile["skills"][0]["skill"]["name"], "Golang");
    assert_eq!(profile["skills"][0]["skill"]["source"], "graph");
    assert_eq!(profile["skills"][0]["level"], 4);

    let list = send(&app, get("/api/profiles")).await.json();
    assert_eq!(list[0]["goal_title"], "Rust backend");
}

#[tokio::test]
async fn custom_skills_and_profiles_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite://{}?mode=rwc", dir.path().join("test.db").display());

    let first_run = app(&url).await;
    let created = send(&first_run, post_json("/api/profiles", ADA)).await;
    assert_eq!(created.status, StatusCode::CREATED);
    drop(first_run);

    let second_run = app(&url).await;
    let fetched = send(&second_run, get(created.location())).await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.json(), created.json());

    let skills = send(&second_run, get("/api/skills")).await.json();
    let rust = skills
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "Rust")
        .unwrap();
    assert_eq!(rust["source"], "custom");
}

async fn assert_bad_request(body: &str, expected_message: &str) {
    let app = app(IN_MEMORY).await;
    let response = send(&app, post_json("/api/profiles", body)).await;
    assert_eq!(
        response.status,
        StatusCode::BAD_REQUEST,
        "{}",
        response.body
    );
    let message = response.json()["error"].as_str().unwrap().to_owned();
    assert!(
        message.contains(expected_message),
        "{message:?} lacks {expected_message:?}"
    );
}

#[tokio::test]
async fn level_7_is_a_bad_request() {
    let body = ADA.replace(r#""level": 4"#, r#""level": 7"#);
    assert_bad_request(&body, "level must be 1 to 5, got 7").await;
}

#[tokio::test]
async fn unknown_goal_kind_is_a_bad_request() {
    let body = ADA.replace(r#""kind": "stack""#, r#""kind": "boss""#);
    assert_bad_request(&body, "unknown variant `boss`").await;
}

#[tokio::test]
async fn missing_targets_and_duplicates_are_bad_requests() {
    let no_targets = ADA.replace(r#"["Rust", "PostgreSQL"]"#, "[]");
    assert_bad_request(&no_targets, "at least one target").await;
    let duplicate = ADA.replace(r#""Elixir""#, r#""go""#);
    assert_bad_request(&duplicate, "listed more than once").await;
}

#[tokio::test]
async fn unknown_fields_and_malformed_json_are_bad_requests() {
    let extra = ADA.replace(r#""name": "Ada""#, r#""name": "Ada", "admin": true"#);
    assert_bad_request(&extra, "unknown field `admin`").await;
    assert_bad_request("{not json", "").await;
}

#[tokio::test]
async fn a_body_without_json_content_type_is_415() {
    let app = app(IN_MEMORY).await;
    let request = Request::post("/api/profiles")
        .header(header::CONTENT_TYPE, "text/plain")
        .body(ADA.into())
        .unwrap();
    let response = send(&app, request).await;
    assert_eq!(response.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(response.json()["error"].is_string());
}

#[tokio::test]
async fn missing_and_malformed_ids() {
    let app = app(IN_MEMORY).await;
    let missing = send(&app, get("/api/profiles/42")).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.json()["error"], "profile 42 not found");
    let malformed = send(&app, get("/api/profiles/abc")).await;
    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);
    assert!(malformed.json()["error"].is_string());
}

#[tokio::test]
async fn lists_graph_skills() {
    let app = app(IN_MEMORY).await;
    let skills = send(&app, get("/api/skills")).await.json();
    assert_eq!(skills.as_array().unwrap().len(), 100);
}

#[tokio::test]
async fn too_many_skills_or_targets_are_bad_requests() {
    let skills: Vec<String> = (0..51)
        .map(|i| format!(r#"{{"name": "Skill {i}", "level": 1}}"#))
        .collect();
    let body = format!(
        r#"{{"name": "Ada", "years_experience": 1,
            "goal": {{"kind": "role", "title": "T", "targets": ["Rust"]}}, "skills": [{}]}}"#,
        skills.join(",")
    );
    assert_bad_request(&body, "at most 50 skills").await;

    let targets: Vec<String> = (0..21).map(|i| format!(r#""Target {i}""#)).collect();
    let body = format!(
        r#"{{"name": "Ada", "years_experience": 1,
            "goal": {{"kind": "role", "title": "T", "targets": [{}]}}}}"#,
        targets.join(",")
    );
    assert_bad_request(&body, "at most 20 target skills").await;
}
