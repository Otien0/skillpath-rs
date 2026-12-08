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
    advisor::{ForcedFailure, LlmSettings},
};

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
