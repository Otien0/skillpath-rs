//! The path API: build a versioned path from the gap, track progress, and see what changes.

mod common;

use axum::{Router, http::StatusCode};
use common::{ADA, IN_MEMORY, app, delete, get, post_json, put_json, send};
use serde_json::{Value, json};

/// Graph ids from `skills.json`.
const SQL: i64 = 92;
const DOCKER: i64 = 13;

async fn app_with_ada() -> Router {
    let app = app(IN_MEMORY).await;
    let created = send(&app, post_json("/api/profiles", ADA)).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    app
}

async fn build(app: &Router) -> Value {
    let built = send(app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(built.status, StatusCode::CREATED, "{}", built.body);
    built.json()
}

fn step_names(report: &Value) -> Vec<&str> {
    report["path"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["skill"]["name"].as_str().unwrap())
        .collect()
}

fn names(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect()
}

async fn set(app: &Router, skill: impl std::fmt::Display, status: &str) -> Value {
    let uri = format!("/api/profiles/1/path/steps/{skill}");
    let body = format!(r#"{{"status": "{status}"}}"#);
    let response = send(app, put_json(&uri, &body)).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.json()
}

#[tokio::test]
async fn building_a_path_orders_and_estimates_the_gap() {
    let app = app_with_ada().await;
    let report = build(&app).await;

    assert_eq!(report["path"]["version"], 1);
    assert_eq!(
        report["path"]["produced_by"],
        json!({"kind": "rules", "reason": "no ANTHROPIC_API_KEY set"}),
        "without a key the rules plan, and say why"
    );
    assert_eq!(step_names(&report), ["Rust", "SQL", "PostgreSQL"]);
    let minutes: Vec<i64> = report["path"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["est_minutes"].as_i64().unwrap())
        .collect();
    assert_eq!(minutes, [1200, 1200, 600]);
    assert_eq!(report["path"]["steps"][0]["status"], "todo");
    assert_eq!(report["progress"]["total_minutes"], 3000);
    assert_eq!(report["next"]["skill"]["name"], "Rust");
    assert_eq!(report["changes"], Value::Null);
    assert_eq!(report["history"][0]["kind"], "path_changed");

    let again = send(&app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(
        again.status,
        StatusCode::OK,
        "an unchanged plan makes no new version"
    );
    assert_eq!(again.json()["path"]["version"], 1);
    assert_eq!(
        send(&app, get("/api/profiles/1/path")).await.json(),
        again.json()
    );
}

#[tokio::test]
async fn marking_steps_moves_next_and_progress() {
    let app = app_with_ada().await;
    let rust = build(&app).await["path"]["steps"][0]["skill"]["id"].clone();

    let report = set(&app, &rust, "done").await;
    assert_eq!(report["next"]["skill"]["name"], "SQL");
    assert_eq!(report["progress"]["done_minutes"], 1200);
    assert_eq!(report["progress"]["percent"], 40);

    let report = set(&app, SQL, "skipped").await;
    assert_eq!(report["next"]["skill"]["name"], "PostgreSQL");
    assert_eq!(report["progress"]["total_minutes"], 1800);
    assert_eq!(report["history"][0]["kind"], "skipped");
    assert_eq!(report["history"][0]["skill"]["name"], "SQL");

    let report = set(&app, &rust, "todo").await;
    assert_eq!(report["next"]["skill"]["name"], "Rust");
    assert_eq!(report["history"][0]["kind"], "undone");
}

#[tokio::test]
async fn changing_the_gap_makes_a_new_version_with_a_diff() {
    let app = app_with_ada().await;
    let rust = build(&app).await["path"]["steps"][0]["skill"]["id"].clone();
    set(&app, &rust, "done").await;

    let removed = send(&app, delete(&format!("/api/profiles/1/gap/skills/{SQL}"))).await;
    assert_eq!(removed.status, StatusCode::OK);
    let report = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(report["path"]["version"], 2);
    assert_eq!(step_names(&report), ["Rust", "PostgreSQL"]);
    assert_eq!(
        report["path"]["steps"][0]["status"], "done",
        "statuses carry over"
    );
    let changes = &report["changes"];
    assert_eq!(changes["from_version"], 1);
    assert_eq!(names(&changes["removed"]), ["SQL"]);
    assert_eq!(changes["added"], json!([]));
    assert_eq!(changes["moved"], json!([]));

    send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "Docker"}"#),
    )
    .await;
    let report = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(report["path"]["version"], 3);
    assert_eq!(names(&report["changes"]["added"]), ["Docker"]);
}

#[tokio::test]
async fn bad_path_requests_are_rejected() {
    let app = app_with_ada().await;
    let before = send(&app, get("/api/profiles/1/path")).await;
    assert_eq!(before.status, StatusCode::NOT_FOUND);
    assert_eq!(before.json()["error"], "path for profile 1 not found");
    let early = send(
        &app,
        put_json(
            &format!("/api/profiles/1/path/steps/{SQL}"),
            r#"{"status": "done"}"#,
        ),
    )
    .await;
    assert_eq!(early.status, StatusCode::NOT_FOUND);

    build(&app).await;
    let cases = [
        (
            get("/api/profiles/9/path"),
            StatusCode::NOT_FOUND,
            "profile 9 not found",
        ),
        (
            post_json("/api/profiles/9/path", ""),
            StatusCode::NOT_FOUND,
            "profile 9 not found",
        ),
        (
            put_json(
                &format!("/api/profiles/1/path/steps/{DOCKER}"),
                r#"{"status": "done"}"#,
            ),
            StatusCode::NOT_FOUND,
            "step for skill 13 not found",
        ),
        (
            put_json(
                &format!("/api/profiles/1/path/steps/{SQL}"),
                r#"{"status": "finished"}"#,
            ),
            StatusCode::BAD_REQUEST,
            "unknown variant `finished`",
        ),
        (
            put_json(
                &format!("/api/profiles/1/path/steps/{SQL}"),
                r#"{"status": "done", "x": 1}"#,
            ),
            StatusCode::BAD_REQUEST,
            "unknown field `x`",
        ),
    ];
    for (request, status, message) in cases {
        let response = send(&app, request).await;
        assert_eq!(response.status, status, "{}", response.body);
        let error = response.json()["error"].as_str().unwrap().to_owned();
        assert!(error.contains(message), "{error:?} lacks {message:?}");
    }
}

#[tokio::test]
async fn progress_survives_a_skill_leaving_and_returning() {
    let app = app_with_ada().await;
    build(&app).await;
    set(&app, SQL, "done").await;

    send(&app, delete(&format!("/api/profiles/1/gap/skills/{SQL}"))).await;
    send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "SQL"}"#),
    )
    .await;
    let report = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(report["path"]["version"], 3);
    let sql = report["path"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["skill"]["id"] == SQL)
        .unwrap();
    assert_eq!(sql["status"], "done");
}
