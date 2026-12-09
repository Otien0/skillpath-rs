//! The agent feature end to end: the app with Claude (a local mock), with Claude failing,
//! and with the dev switch that forces a failure. A request never fails because the LLM did.

mod common;

use axum::{Router, http::StatusCode};
use common::{
    ADA, IN_MEMORY,
    claude::{Answer, MockClaude, asked_steps},
    config, delete, get, post_json, send,
};
use serde_json::{Value, json};
use skillpath::{
    AppState,
    advisor::{ApiKeySetting, ForcedFailure, GAP_CHANGED, LlmSettings},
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

/// The forced failure switch, and a malformed key (which no longer stops startup, D12).
#[tokio::test]
async fn forced_failures_and_a_malformed_key_show_the_fallback() {
    let forced = |failure| LlmSettings {
        force_failure: Some(failure),
        ..LlmSettings::new(ApiKeySetting::Unset)
    };
    let malformed = LlmSettings::new(ApiKeySetting::from_raw(Some("sk-ant-bad\nkey")));
    for (settings, reason) in [
        (forced(ForcedFailure::Timeout), "Claude timed out"),
        (
            forced(ForcedFailure::BadJson),
            "Claude's reply was not the expected JSON",
        ),
        (malformed, "ANTHROPIC_API_KEY is not valid"),
    ] {
        let app = app_with(settings).await;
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

/// Claude's plan with no skip hints.
fn no_skips(steps: Vec<Value>) -> Vec<Value> {
    steps
        .into_iter()
        .map(|mut step| {
            step["skip_reason"] = Value::Null;
            step
        })
        .collect()
}

/// [`no_skips`], reworded, with every estimate `percent` of what Claude first said.
fn rescaled(steps: Vec<Value>, percent: u64) -> Vec<Value> {
    no_skips(steps)
        .into_iter()
        .map(|mut step| {
            let minutes = step["minutes"].as_u64().unwrap();
            step["minutes"] = json!(minutes * percent / 100);
            step["rationale"] = json!("Reworded by a second run.");
            step
        })
        .collect()
}

/// Run-to-run noise: 10% more and new words.
fn drifted(steps: Vec<Value>) -> Vec<Value> {
    rescaled(steps, 110)
}

/// A real change: twice the time.
fn doubled(steps: Vec<Value>) -> Vec<Value> {
    rescaled(steps, 200)
}

fn names(report: &Value, list: &str) -> Vec<String> {
    report["changes"][list]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            s["skill"]["name"]
                .as_str()
                .unwrap_or_else(|| s["name"].as_str().unwrap())
                .to_owned()
        })
        .collect()
}

#[tokio::test]
async fn a_replan_keeps_claudes_estimates_unless_they_really_change() {
    let mock = MockClaude::start([
        Answer::PlanWith(no_skips),
        Answer::PlanWith(drifted),
        Answer::PlanWith(doubled),
    ])
    .await;
    let app = app_with(mock.settings()).await;
    let v1 = build(&app).await;
    assert!(
        asked_steps(&mock.first().body)
            .iter()
            .all(|s| s.get("previous").is_none()),
        "a first plan has nothing to anchor to"
    );

    // Docker joins the gap; Claude rewords and nudges the other estimates by 10%.
    let added = send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "Docker"}"#),
    )
    .await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
    let asked = asked_steps(&mock.first().body);
    assert_eq!(asked[0]["previous"], json!({"position": 1, "minutes": 600}));
    assert_eq!(asked[2]["previous"]["position"], 3);
    assert!(asked[3].get("previous").is_none(), "Docker is new");

    let v2 = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(v2["path"]["version"], 2);
    assert_eq!(names(&v2, "added"), ["Docker"]);
    assert!(names(&v2, "re_estimated").is_empty(), "{}", v2["changes"]);
    assert!(names(&v2, "moved").is_empty(), "{}", v2["changes"]);
    for i in 0..3 {
        assert_eq!(
            v2["path"]["steps"][i]["rationale"],
            v1["path"]["steps"][i]["rationale"]
        );
    }

    // Docker leaves again, and this time Claude doubles every estimate: that shows.
    let removed = send(
        &app,
        delete(&format!("/api/profiles/1/gap/skills/{DOCKER}")),
    )
    .await;
    assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
    let v3 = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(v3["path"]["version"], 3);
    assert_eq!(names(&v3, "removed"), ["Docker"]);
    assert_eq!(names(&v3, "re_estimated"), ["Rust", "SQL", "PostgreSQL"]);
    assert_eq!(v3["path"]["steps"][0]["est_minutes"], 1200);
}

#[tokio::test]
async fn a_failed_replan_never_overwrites_claudes_steps_with_defaults() {
    let mock = MockClaude::start([
        Answer::PlanWith(no_skips),
        Answer::Status(400, &[]),
        Answer::Status(400, &[]),
        Answer::PlanWith(drifted),
    ])
    .await;
    let app = app_with(mock.settings()).await;
    let v1 = build(&app).await;

    let rebuilt = send(&app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(
        rebuilt.status,
        StatusCode::OK,
        "Claude failed and the gap is unchanged: nothing to save"
    );
    let report = rebuilt.json();
    assert_eq!(report["path"]["version"], 1);
    assert_eq!(report["path"]["steps"], v1["path"]["steps"]);

    let added = send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "Docker"}"#),
    )
    .await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
    let v2 = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(v2["path"]["version"], 2);
    assert_eq!(v2["path"]["produced_by"]["kind"], "rules");
    assert_eq!(names(&v2, "added"), ["Docker"]);
    assert_eq!(
        v2["changes"]["re_estimated"],
        json!([]),
        "the rules keep Claude's estimates for the steps they know"
    );

    // Claude is back and only drifts: its own steps stay put; the rules' Docker step is
    // no anchor, so Claude's estimate replaces it.
    let rebuilt = send(&app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(rebuilt.status, StatusCode::CREATED, "{}", rebuilt.body);
    let v3 = rebuilt.json();
    assert_eq!(v3["path"]["produced_by"], json!({"kind": "llm"}));
    assert_eq!(names(&v3, "re_estimated"), ["Docker"], "{}", v3["changes"]);
    assert_eq!(mock.hits(), 4);
    for _ in 0..3 {
        mock.first();
    }
    let asked = asked_steps(&mock.first().body);
    assert_eq!(asked[0]["previous"], json!({"position": 1, "minutes": 600}));
    assert!(
        asked[3].get("previous").is_none(),
        "Docker was the rules' step"
    );
}

#[tokio::test]
async fn a_rule_path_is_no_anchor_for_claude() {
    let mock = MockClaude::start([
        Answer::Status(500, &[]),
        Answer::Status(500, &[]),
        Answer::PlanWith(drifted),
    ])
    .await;
    let app = app_with(mock.settings()).await;
    let v1 = build(&app).await;
    assert_eq!(v1["path"]["produced_by"]["kind"], "rules");

    let added = send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "Docker"}"#),
    )
    .await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
    assert_eq!(mock.hits(), 3);
    mock.first();
    mock.first();
    assert!(
        asked_steps(&mock.first().body)
            .iter()
            .all(|s| s.get("previous").is_none())
    );
    let v2 = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(v2["path"]["produced_by"]["kind"], "llm");
    assert_eq!(
        v2["path"]["steps"][0]["rationale"],
        "Reworded by a second run."
    );
}
