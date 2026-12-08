//! A rebuild that Claude fails is never silent, even when it changes nothing, and a plan
//! that took a while never undoes what was saved meanwhile (a move, another build).

mod common;

use axum::{Router, http::StatusCode};
use common::{
    ADA, IN_MEMORY,
    claude::{Answer, MockClaude},
    config, post_form, post_json, send,
};
use serde_json::{Value, json};
use skillpath::{
    AppState,
    advisor::{GAP_CHANGED, LlmSettings},
};
use std::{sync::Arc, time::Duration};
use tokio::{sync::Notify, time::timeout};

/// Graph id of SQL in `skills.json`.
const SQL: i64 = 92;
/// The id of Rust, ADA's custom target (the first custom skill).
const RUST: i64 = 1_000_001;

async fn app_with(llm: LlmSettings) -> Router {
    let config = skillpath::Config {
        llm,
        ..config(IN_MEMORY)
    };
    let app = skillpath::app(AppState::init(&config).await.unwrap());
    let created = send(&app, post_json("/api/profiles", ADA)).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let built = send(&app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(built.status, StatusCode::CREATED, "{}", built.body);
    assert_eq!(built.json()["path"]["produced_by"], json!({"kind": "llm"}));
    app
}

fn names(report: &Value) -> Vec<&str> {
    report["path"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["skill"]["name"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn a_failed_rebuild_that_changes_nothing_still_says_why() {
    let mock = MockClaude::start([
        Answer::Plan,
        Answer::Status(400, &[]),
        Answer::Status(400, &[]),
    ])
    .await;
    let app = app_with(mock.settings()).await;
    let reason = "Claude answered HTTP 400 Bad Request";

    let rebuilt = send(&app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(rebuilt.status, StatusCode::OK, "{}", rebuilt.body);
    let report = rebuilt.json();
    assert_eq!(report["path"]["version"], 1);
    assert_eq!(report["path"]["produced_by"], json!({"kind": "llm"}));
    assert_eq!(report["fallback_reason"], reason);

    let page = send(&app, post_form("/profiles/1/path", "")).await;
    assert_eq!(page.status, StatusCode::OK, "shown, not redirected");
    assert!(
        page.body.contains(&format!("Rules: {reason}")),
        "{}",
        page.body
    );
    assert!(page.body.contains("nothing changed"));
}

#[tokio::test]
async fn a_successful_or_unchanged_rebuild_has_no_fallback_notice() {
    let mock = MockClaude::start([Answer::Plan, Answer::Plan]).await;
    let app = app_with(mock.settings()).await;
    let rebuilt = send(&app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(rebuilt.status, StatusCode::OK, "{}", rebuilt.body);
    assert!(rebuilt.json().get("fallback_reason").is_none());
}

#[tokio::test]
async fn a_move_saved_while_claude_plans_is_not_undone() {
    let arrived = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let mock = MockClaude::start([
        Answer::Plan,
        Answer::Gated {
            arrived: Arc::clone(&arrived),
            release: Arc::clone(&release),
        },
    ])
    .await;
    // Attempts far longer than the test's own 5 s limits: only `release` opens the gate.
    let app = app_with(LlmSettings {
        attempt_timeout: Duration::from_secs(20),
        budget: Duration::from_secs(30),
        ..mock.settings()
    })
    .await;

    let building = tokio::spawn({
        let app = app.clone();
        async move { send(&app, post_json("/api/profiles/1/path", "")).await }
    });
    timeout(Duration::from_secs(5), arrived.notified())
        .await
        .expect("the rebuild reached Claude");

    // While Claude plans from v1, the developer moves Rust after SQL: v2.
    let moved = send(
        &app,
        post_json(
            "/api/profiles/1/path/moves",
            &format!(r#"{{"skill_id": {RUST}}}"#),
        ),
    )
    .await;
    assert_eq!(moved.status, StatusCode::CREATED, "{}", moved.body);
    let v2 = moved.json();
    assert_eq!(names(&v2), ["SQL", "PostgreSQL", "Rust"]);

    // Claude answers for v1; the save sees v2 and keeps it.
    release.notify_one();
    let built = timeout(Duration::from_secs(5), building)
        .await
        .expect("the rebuild finishes")
        .unwrap();
    assert_eq!(built.status, StatusCode::OK, "{}", built.body);
    let report = built.json();
    assert_eq!(report["path"]["version"], 2, "nothing saved over the move");
    assert_eq!(names(&report), ["SQL", "PostgreSQL", "Rust"]);
    assert_eq!(report["fallback_reason"], GAP_CHANGED);
    assert_eq!(report["path"]["steps"][0]["skill"]["id"], SQL);
}
