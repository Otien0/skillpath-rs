//! The agent feature end to end: the app with Claude (a local mock), with Claude failing,
//! and with the dev switch that forces a failure. A request never fails because the LLM did.

mod common;

use axum::{Router, http::StatusCode};
use common::{
    ADA, IN_MEMORY,
    claude::{Answer, MockClaude},
    config, get, post_json, send,
};
use serde_json::{Value, json};
use skillpath::{
    AppState,
    advisor::{ForcedFailure, GAP_CHANGED, LlmSettings},
};
use std::{sync::Arc, time::Duration};
use tokio::{sync::Notify, time::timeout};

/// Graph id of Docker in `skills.json`.
const DOCKER: i64 = 13;

async fn app_with(llm: LlmSettings) -> Router {
    let config = skillpath::Config {
        llm,
        ..config(IN_MEMORY)
    };
    let app = skillpath::app(AppState::init(&config).await.unwrap());
    let created = send(&app, post_json("/api/profiles", ADA)).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    app
}

async fn build(app: &Router) -> Value {
    let built = send(app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(built.status, StatusCode::CREATED, "{}", built.body);
    built.json()
}

#[tokio::test]
async fn claude_plans_the_path_and_the_page_says_so() {
    let mock = MockClaude::start([Answer::Plan]).await;
    let app = app_with(mock.settings()).await;

    let report = build(&app).await;
    assert_eq!(report["path"]["produced_by"], json!({"kind": "llm"}));
    let steps = report["path"]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 3);
    assert_eq!(
        steps[0]["est_minutes"], 600,
        "Claude's estimate, not the rule's"
    );
    assert_eq!(steps[2]["skip_reason"], "Your Go covers most of it.");
    assert_eq!(steps[0]["skip_reason"], Value::Null);

    let page = send(&app, get("/profiles/1")).await.body;
    assert!(page.contains(">Claude<"), "badge");
    assert!(page.contains("You may be able to skip this"), "skip hint");
}

#[tokio::test]
async fn a_failing_claude_still_gives_a_path_with_the_reason() {
    let mock = MockClaude::start([Answer::Status(500, &[]), Answer::Status(500, &[])]).await;
    let app = app_with(mock.settings()).await;

    let report = build(&app).await;
    assert_eq!(
        report["path"]["produced_by"],
        json!({"kind": "rules", "reason": "Claude answered HTTP 500 Internal Server Error"})
    );
    assert_eq!(report["path"]["steps"].as_array().unwrap().len(), 3);
    assert_eq!(mock.hits(), 2, "one retry");
}

#[tokio::test]
async fn the_forced_failure_switch_shows_the_fallback() {
    for (failure, reason) in [
        (ForcedFailure::Timeout, "Claude timed out"),
        (
            ForcedFailure::BadJson,
            "Claude's reply was not the expected JSON",
        ),
    ] {
        let app = app_with(LlmSettings {
            force_failure: Some(failure),
            ..LlmSettings::new(None)
        })
        .await;
        let report = build(&app).await;
        assert_eq!(report["path"]["produced_by"]["reason"], reason);

        let page = send(&app, get("/profiles/1")).await.body;
        let escaped = reason.replace('\'', "&#39;");
        assert!(
            page.contains(&format!("Rules: {reason}"))
                || page.contains(&format!("Rules: {escaped}")),
            "badge shows {reason:?}"
        );
    }
}

#[tokio::test]
async fn a_gap_change_asks_claude_again_and_a_no_op_does_not() {
    let mock = MockClaude::start([Answer::Plan, Answer::Plan]).await;
    let app = app_with(mock.settings()).await;
    build(&app).await;

    let added = send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "Docker"}"#),
    )
    .await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
    let report = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(report["path"]["version"], 2);
    assert_eq!(report["path"]["produced_by"], json!({"kind": "llm"}));
    assert_eq!(report["changes"]["added"][0]["id"], DOCKER);

    let again = send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "Docker"}"#),
    )
    .await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.body);
    assert_eq!(mock.hits(), 2, "an unchanged gap is not replanned");
    let report = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(report["path"]["version"], 2);
}

#[tokio::test]
async fn a_gap_change_while_claude_plans_gets_the_rule_plan_for_the_new_gap() {
    let arrived = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let mock = MockClaude::start([Answer::Gated {
        arrived: Arc::clone(&arrived),
        release: Arc::clone(&release),
    }])
    .await;
    // Attempts far longer than the test's own 5 s limits: only `release` opens the gate,
    // so a slow machine can't turn this into a timeout and a retry.
    let app = app_with(LlmSettings {
        attempt_timeout: Duration::from_secs(20),
        budget: Duration::from_secs(30),
        ..mock.settings()
    })
    .await;

    // Start a build and wait until Claude has the request (for the old gap).
    let building = tokio::spawn({
        let app = app.clone();
        async move { send(&app, post_json("/api/profiles/1/path", "")).await }
    });
    timeout(Duration::from_secs(5), arrived.notified())
        .await
        .expect("the build reached Claude");

    // Change the gap while Claude still holds the reply. No write lock is held during the
    // LLM call, so this completes at once; if the build held the lock for the whole call,
    // this would wait on it and miss the 5 s limit.
    let added = timeout(
        Duration::from_secs(5),
        send(
            &app,
            post_json("/api/profiles/1/gap/skills", r#"{"name": "Docker"}"#),
        ),
    )
    .await
    .expect("the gap change does not wait for Claude");
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);

    // Claude answers for the old gap; the save sees the new one and uses the rules.
    release.notify_one();
    let built = timeout(Duration::from_secs(5), building)
        .await
        .expect("the build finishes")
        .unwrap();
    assert_eq!(built.status, StatusCode::CREATED, "{}", built.body);
    let report = built.json();
    assert_eq!(
        report["path"]["produced_by"],
        json!({"kind": "rules", "reason": GAP_CHANGED})
    );
    let names: Vec<&str> = report["path"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["skill"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Rust", "SQL", "PostgreSQL", "Docker"]);
    assert_eq!(mock.hits(), 1);
}
