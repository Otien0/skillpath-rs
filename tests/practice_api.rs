//! Daily practice: today's focus and rhythm, logging sessions, and the page section.

mod common;

use std::sync::atomic::{AtomicI64, Ordering};

use axum::{Router, http::StatusCode};
use common::{ADA, IN_MEMORY, config, get, post_form, post_json, put_json, send};
use serde_json::{Value, json};
use skillpath::{AppState, domain::practice::Day};

/// A fixed "today", so no test can straddle midnight.
fn fixed_day() -> Day {
    Day::from_unix_days(20_000)
}

/// The day for [`a_missed_day_and_a_return_read_as_such`], moved by that test alone.
static MOVING: AtomicI64 = AtomicI64::new(20_000);

fn moving_day() -> Day {
    Day::from_unix_days(MOVING.load(Ordering::SeqCst))
}

async fn app_on(today: fn() -> Day) -> Router {
    let state = AppState::init(&config(IN_MEMORY)).await.unwrap();
    skillpath::app(state.with_clock(today))
}

async fn app_with_ada_path() -> Router {
    ada_path_on(fixed_day).await
}

async fn ada_path_on(today: fn() -> Day) -> Router {
    let app = app_on(today).await;
    let created = send(&app, post_json("/api/profiles", ADA)).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let built = send(&app, post_json("/api/profiles/1/path", "")).await;
    assert_eq!(built.status, StatusCode::CREATED, "{}", built.body);
    app
}

async fn log(app: &Router, json: &str) -> (StatusCode, Value) {
    let logged = send(app, post_json("/api/profiles/1/sessions", json)).await;
    let body = serde_json::from_str(&logged.body).unwrap_or(Value::Null);
    (logged.status, body)
}

#[tokio::test]
async fn today_needs_a_profile_with_a_path() {
    let app = app_on(fixed_day).await;
    let missing = send(&app, get("/api/profiles/9/today")).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.json()["error"], "profile 9 not found");

    send(&app, post_json("/api/profiles", ADA)).await;
    let no_path = send(&app, get("/api/profiles/1/today")).await;
    assert_eq!(no_path.status, StatusCode::NOT_FOUND);
    assert_eq!(no_path.json()["error"], "path for profile 1 not found");
    let (status, _) = log(&app, r#"{"minutes": 20}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_first_day_starts_on_the_next_step() {
    let app = app_with_ada_path().await;
    let today = send(&app, get("/api/profiles/1/today")).await;
    assert_eq!(today.status, StatusCode::OK, "{}", today.body);
    let today = today.json();

    assert_eq!(today["rhythm"], json!({"kind": "first_day"}));
    assert_eq!(today["daily_minutes"], 20);
    assert_eq!(
        (today["logged_today"].clone(), today["left_today"].clone()),
        (json!(0), json!(20))
    );
    assert_eq!(today["streak"], 0);
    assert_eq!(today["focus"]["skill"]["name"], "Rust");
    assert_eq!(today["focus"]["logged_minutes"], 0);
    assert_eq!(today["day"], fixed_day().to_string());
    assert!(today["days_to_finish"].as_u64().unwrap() > 0);
}

#[tokio::test]
async fn logging_a_session_counts_toward_the_day_and_the_step() {
    let app = app_with_ada_path().await;
    let before = send(&app, get("/api/profiles/1/today")).await.json();

    let (status, today) = log(&app, r#"{"minutes": 15}"#).await;
    assert_eq!(status, StatusCode::CREATED, "{today}");
    assert_eq!(today["rhythm"], json!({"kind": "on_track"}));
    assert_eq!(
        (today["streak"].clone(), today["left_today"].clone()),
        (json!(1), json!(5))
    );

    let (_, today) = log(&app, r#"{"minutes": 30}"#).await;
    assert_eq!(today["logged_today"], 45);
    assert_eq!(
        today["left_today"], 0,
        "the target is reached, not exceeded into debt"
    );
    assert_eq!(today["focus"]["logged_minutes"], 45);
    assert!(
        today["days_to_finish"].as_u64() <= before["days_to_finish"].as_u64(),
        "logged time shortens the forecast"
    );
}

#[tokio::test]
async fn session_input_is_validated() {
    let app = app_with_ada_path().await;
    for bad in [
        r#"{"minutes": 0}"#,
        r#"{"minutes": 241}"#,
        r#"{"minutes": "20"}"#,
        r#"{"minutes": 20, "skill": 1}"#,
        "{}",
    ] {
        let (status, body) = log(&app, bad).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {body}");
    }
    let today = send(&app, get("/api/profiles/1/today")).await.json();
    assert_eq!(today["logged_today"], 0, "nothing was recorded");
}

#[tokio::test]
async fn a_finished_path_has_nothing_to_log_against() {
    let app = app_with_ada_path().await;
    let path = send(&app, get("/api/profiles/1/path")).await.json();
    for step in path["path"]["steps"].as_array().unwrap() {
        let uri = format!("/api/profiles/1/path/steps/{}", step["skill"]["id"]);
        let done = send(&app, put_json(&uri, r#"{"status": "done"}"#)).await;
        assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    }
    let today = send(&app, get("/api/profiles/1/today")).await.json();
    assert_eq!(today["focus"], Value::Null);
    assert_eq!(today["days_to_finish"], 0);

    let (status, body) = log(&app, r#"{"minutes": 20}"#).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("no step to log time against")
    );
}

#[tokio::test]
async fn the_page_logs_a_session_and_shows_the_streak() {
    let app = app_with_ada_path().await;
    let page = send(&app, get("/profiles/1")).await.body;
    assert!(page.contains(r#"id="today""#), "the section is there");
    assert!(page.contains("Day one."));

    let logged = send(&app, post_form("/profiles/1/sessions", "minutes=20")).await;
    assert_eq!(logged.status, StatusCode::SEE_OTHER, "{}", logged.body);
    assert_eq!(logged.location(), "/profiles/1#today");
    let page = send(&app, get("/profiles/1")).await.body;
    assert!(page.contains("1-day streak."), "streak shown");
    assert!(page.contains("are done"), "today's target reached");

    let bad = send(&app, post_form("/profiles/1/sessions", "minutes=1000")).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_missed_day_and_a_return_read_as_such() {
    let app = ada_path_on(moving_day).await;
    let rhythm = |today: &Value| today["rhythm"]["kind"].as_str().unwrap().to_owned();
    let (_, today) = log(&app, r#"{"minutes": 20}"#).await;
    assert_eq!(
        (rhythm(&today), today["streak"].clone()),
        ("on_track".into(), json!(1))
    );

    MOVING.store(20_001, Ordering::SeqCst);
    let today = send(&app, get("/api/profiles/1/today")).await.json();
    assert_eq!(
        (rhythm(&today), today["streak"].clone()),
        ("on_track".into(), json!(1))
    );
    assert_eq!(today["left_today"], 20, "a new day, a new target");

    MOVING.store(20_002, Ordering::SeqCst);
    let today = send(&app, get("/api/profiles/1/today")).await.json();
    assert_eq!(
        (rhythm(&today), today["streak"].clone()),
        ("missed_one".into(), json!(0))
    );
    assert_eq!(today["left_today"], 20, "no catching up");
    let page = send(&app, get("/profiles/1")).await.body;
    assert!(page.contains("does not break a habit"));

    MOVING.store(20_010, Ordering::SeqCst);
    let today = send(&app, get("/api/profiles/1/today")).await.json();
    assert_eq!(
        today["rhythm"],
        json!({"kind": "welcome_back", "days_away": 9})
    );
    assert_eq!(today["left_today"], 20);
}
