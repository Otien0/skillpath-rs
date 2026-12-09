//! "Challenge the order": Claude argues about the order of a path (a local mock of the
//! Messages API), the developer applies a proposed move, and every failure leaves the
//! rules defending the order. Moves are checked like any other input.

mod common;

use axum::{Router, http::StatusCode};
use common::{
    IN_MEMORY,
    claude::{Answer, MockClaude, reply},
    config, get, post_form, post_json, put_json, send,
};
use serde_json::{Value, json};
use skillpath::{
    AppState,
    advisor::{ApiKeySetting, ForcedFailure, LlmSettings},
};

/// Graph ids from `skills.json`.
const SQL: i64 = 92;
const POSTGRESQL: i64 = 14;
const REDIS: i64 = 19;

/// Graph skills only, so every id is known: the gap is SQL, PostgreSQL (grouped under
/// SQL), Docker and Redis.
const BEA: &str = r#"{
    "name": "Bea", "years_experience": 4,
    "goal": {"kind": "stack", "title": "Data backend", "targets": ["PostgreSQL", "Docker", "Redis"]},
    "skills": [{"name": "Go", "level": 4, "years": 3}]
}"#;

async fn app_with(llm: LlmSettings) -> Router {
    let state = AppState::init(&skillpath::Config {
        llm,
        ..config(IN_MEMORY)
    })
    .await
    .unwrap();
    let app = skillpath::app(state);
    let created = send(&app, post_json("/api/profiles", BEA)).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let built = send(&app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(built.status, StatusCode::CREATED, "{}", built.body);
    app
}

/// A review reply from Claude.
fn verdict(verdict: &str, skill: Option<i64>, before: Option<i64>) -> Answer {
    let text = json!({
        "verdict": verdict,
        "argument": "Redis first gives you a quick, visible win before the long SQL stretch.",
        "skill_id": skill,
        "place_before": before,
    });
    Answer::Body(reply(&text.to_string(), "end_turn"))
}

async fn ask_review(app: &Router) -> Value {
    let reviewed = send(app, post_json("/api/profiles/1/path/review", "")).await;
    assert_eq!(reviewed.status, StatusCode::OK, "{}", reviewed.body);
    reviewed.json()
}

fn step_names(report: &Value) -> Vec<&str> {
    report["path"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["skill"]["name"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn claude_argues_for_a_move_and_the_developer_applies_it() {
    let mock = MockClaude::start([
        Answer::Plan,
        verdict("move", Some(REDIS), Some(SQL)),
        verdict("move", Some(REDIS), Some(SQL)),
    ])
    .await;
    let app = app_with(mock.settings()).await;

    let review = ask_review(&app).await;
    assert_eq!(review["produced_by"], json!({"kind": "llm"}));
    assert_eq!(review["proposal"]["skill"]["name"], "Redis");
    assert_eq!(review["proposal"]["before"]["name"], "SQL");
    assert!(
        review["argument"]
            .as_str()
            .unwrap()
            .starts_with("Redis first")
    );

    mock.first();
    let asked = mock.first().body;
    assert!(asked["system"].as_str().unwrap().contains("argue"));
    let context: Value =
        serde_json::from_str(asked["messages"][0]["content"].as_str().unwrap()).unwrap();
    let steps = context["steps"].as_array().unwrap();
    assert_eq!(steps[1]["after"], json!([SQL]), "PostgreSQL waits for SQL");
    assert_eq!(steps[0]["status"], "todo");
    assert_eq!(context["goal"]["title"], "Data backend");

    let page = send(&app, post_form("/profiles/1/path/review", "")).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(page.body.contains("Move Redis before SQL"));

    let moved = send(
        &app,
        post_json(
            "/api/profiles/1/path/moves",
            &format!(r#"{{"skill_id": {REDIS}, "before": {SQL}}}"#),
        ),
    )
    .await;
    assert_eq!(moved.status, StatusCode::CREATED, "{}", moved.body);
    let report = moved.json();
    assert_eq!(report["path"]["version"], 2);
    assert_eq!(report["path"]["produced_by"], json!({"kind": "llm"}));
    assert_eq!(
        step_names(&report),
        ["Redis", "SQL", "PostgreSQL", "Docker"]
    );
    assert_eq!(report["changes"]["moved"][0]["name"], "Redis");
    assert_eq!(report["changes"]["re_estimated"], json!([]));

    let again = send(
        &app,
        post_json(
            "/api/profiles/1/path/moves",
            &format!(r#"{{"skill_id": {REDIS}, "before": {SQL}}}"#),
        ),
    )
    .await;
    assert_eq!(
        again.status,
        StatusCode::OK,
        "already there: no new version"
    );
}

#[tokio::test]
async fn a_review_that_breaks_the_order_leaves_the_rules_defending_it() {
    let mock =
        MockClaude::start([Answer::Plan, verdict("move", Some(POSTGRESQL), Some(SQL))]).await;
    let app = app_with(mock.settings()).await;
    let review = ask_review(&app).await;
    assert_eq!(
        review["produced_by"],
        json!({"kind": "rules", "reason": "Claude's review broke a rule: PostgreSQL can't come before SQL, which groups it"})
    );
    assert_eq!(review["proposal"], Value::Null);
    assert!(
        review["argument"]
            .as_str()
            .unwrap()
            .starts_with("Keep this order.")
    );
}

/// Settings under which Claude can't review, with the reason the badge gives.
fn rule_review_cases() -> Vec<(LlmSettings, &'static str)> {
    vec![
        (
            LlmSettings::new(ApiKeySetting::Unset),
            "no ANTHROPIC_API_KEY set",
        ),
        (
            LlmSettings::new(ApiKeySetting::Invalid),
            "ANTHROPIC_API_KEY is not valid",
        ),
        (
            LlmSettings {
                force_failure: Some(ForcedFailure::BadJson),
                ..LlmSettings::new(ApiKeySetting::Unset)
            },
            "Claude's reply was not the expected JSON",
        ),
        (
            LlmSettings {
                force_failure: Some(ForcedFailure::Timeout),
                ..LlmSettings::new(ApiKeySetting::Unset)
            },
            "Claude timed out",
        ),
    ]
}

#[tokio::test]
async fn every_failure_leaves_the_rules_defending_the_order() {
    for (settings, reason) in rule_review_cases() {
        let app = app_with(settings).await;
        let review = ask_review(&app).await;
        assert_eq!(review["produced_by"]["reason"], reason);
        assert_eq!(review["proposal"], Value::Null);
    }

    let mock = MockClaude::start([
        Answer::Plan,
        Answer::Status(500, &[]),
        Answer::Status(500, &[]),
    ])
    .await;
    let app = app_with(mock.settings()).await;
    let review = ask_review(&app).await;
    assert_eq!(
        review["produced_by"]["reason"],
        "Claude answered HTTP 500 Internal Server Error"
    );
    assert_eq!(
        mock.hits(),
        3,
        "the build, then one review attempt and one retry"
    );

    let keep = MockClaude::start([Answer::Plan, verdict("keep", None, None)]).await;
    let app = app_with(keep.settings()).await;
    let review = ask_review(&app).await;
    assert_eq!(
        (review["produced_by"].clone(), review["proposal"].clone()),
        (json!({"kind": "llm"}), Value::Null),
        "Claude may defend the order too"
    );

    // SQL already sits right before PostgreSQL: a move that changes nothing is rejected.
    let no_op =
        MockClaude::start([Answer::Plan, verdict("move", Some(SQL), Some(POSTGRESQL))]).await;
    let app = app_with(no_op.settings()).await;
    let review = ask_review(&app).await;
    assert_eq!(
        review["produced_by"]["reason"],
        "Claude's review broke a rule: it proposed a move that changes nothing"
    );
    assert_eq!(review["proposal"], Value::Null);
}

#[tokio::test]
async fn a_review_needs_a_profile_with_a_path() {
    let app = app_with(LlmSettings::new(ApiKeySetting::Unset)).await;
    let pathless = send(&app, post_json("/api/profiles", BEA)).await;
    assert_eq!(pathless.status, StatusCode::CREATED);
    for uri in ["/api/profiles/2/path/review", "/api/profiles/9/path/review"] {
        let reviewed = send(&app, post_json(uri, "")).await;
        assert_eq!(reviewed.status, StatusCode::NOT_FOUND, "{uri}");
    }
    for uri in ["/profiles/2/path/review", "/profiles/9/path/review"] {
        let page = send(&app, post_form(uri, "")).await;
        assert_eq!(page.status, StatusCode::NOT_FOUND, "{uri}");
    }
}

#[tokio::test]
async fn with_fewer_than_two_steps_to_do_claude_is_not_asked() {
    let mock = MockClaude::start([Answer::Plan]).await;
    let app = app_with(mock.settings()).await;
    for skill in [SQL, POSTGRESQL, 13] {
        let uri = format!("/api/profiles/1/path/steps/{skill}");
        let done = send(&app, put_json(&uri, r#"{"status": "done"}"#)).await;
        assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    }
    let review = ask_review(&app).await;
    assert_eq!(
        review["produced_by"],
        json!({"kind": "rules", "reason": null})
    );
    assert!(
        review["argument"]
            .as_str()
            .unwrap()
            .starts_with("Fewer than two steps")
    );
    assert_eq!(mock.hits(), 1, "only the build reached Claude");

    let page = send(&app, get("/profiles/1")).await.body;
    assert!(
        !page.contains("Challenge the order"),
        "no button with one step left"
    );
}

#[tokio::test]
async fn moves_are_checked_like_any_input() {
    let app = app_with(LlmSettings::new(ApiKeySetting::Unset)).await;
    let attempt = |body: String| {
        let app = app.clone();
        async move { send(&app, post_json("/api/profiles/1/path/moves", &body)).await }
    };

    let child_first = attempt(format!(r#"{{"skill_id": {POSTGRESQL}, "before": {SQL}}}"#)).await;
    assert_eq!(child_first.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        child_first.json()["error"],
        "PostgreSQL can't come before SQL, which groups it"
    );
    let unknown = attempt(r#"{"skill_id": 1}"#.to_owned()).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.json()["error"], "step for skill 1 not found");
    let extra = attempt(format!(r#"{{"skill_id": {REDIS}, "to": 0}}"#)).await;
    assert_eq!(extra.status, StatusCode::BAD_REQUEST);

    let done = send(
        &app,
        put_json(
            &format!("/api/profiles/1/path/steps/{REDIS}"),
            r#"{"status": "done"}"#,
        ),
    )
    .await;
    assert_eq!(done.status, StatusCode::OK);
    let moved_done = attempt(format!(r#"{{"skill_id": {REDIS}}}"#)).await;
    assert_eq!(moved_done.status, StatusCode::BAD_REQUEST);
    assert!(
        moved_done.json()["error"]
            .as_str()
            .unwrap()
            .contains("already done or skipped")
    );

    let no_path = send(
        &app,
        post_json("/api/profiles/9/path/moves", r#"{"skill_id": 1}"#),
    )
    .await;
    assert_eq!(no_path.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_page_form_moves_or_refuses() {
    let app = app_with(LlmSettings::new(ApiKeySetting::Unset)).await;
    let page = send(
        &app,
        post_form(
            "/profiles/1/path/moves",
            &format!("skill_id={SQL}&before={POSTGRESQL}"),
        ),
    )
    .await;
    assert_eq!(page.status, StatusCode::SEE_OTHER, "{}", page.body);
    let report = send(&app, get("/api/profiles/1/path")).await.json();
    assert_eq!(
        report["path"]["version"], 1,
        "SQL was already right before PostgreSQL"
    );

    let bad_page_move = send(
        &app,
        post_form(
            "/profiles/1/path/moves",
            &format!("skill_id={POSTGRESQL}&before={SQL}"),
        ),
    )
    .await;
    assert_eq!(bad_page_move.status, StatusCode::BAD_REQUEST);
    let not_a_number = send(&app, post_form("/profiles/1/path/moves", "skill_id=redis")).await;
    assert!(
        not_a_number.status.is_client_error(),
        "{}",
        not_a_number.status
    );
}
