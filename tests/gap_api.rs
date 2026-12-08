//! The gap API: targets plus their graph foundations, minus known skills, with adds and removes.

mod common;

use axum::http::StatusCode;
use common::{ADA, IN_MEMORY, app, delete, get, post_json, send};
use serde_json::{Value, json};

/// Graph ids from `skills.json`.
const SQL: i64 = 92;
const POSTGRESQL: i64 = 14;

fn names(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|item| {
            item["skill"]["name"]
                .as_str()
                .or(item["name"].as_str())
                .unwrap()
        })
        .collect()
}

async fn app_with_ada() -> axum::Router {
    let app = app(IN_MEMORY).await;
    let created = send(&app, post_json("/api/profiles", ADA)).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    app
}

#[tokio::test]
async fn the_gap_lists_targets_after_their_foundations() {
    let app = app_with_ada().await;
    let gap = send(&app, get("/api/profiles/1/gap")).await;
    assert_eq!(gap.status, StatusCode::OK);
    let gap = gap.json();
    assert_eq!(names(&gap["missing"]), ["Rust", "SQL", "PostgreSQL"]);
    assert_eq!(gap["missing"][0]["reason"], json!({"kind": "target"}));
    assert_eq!(gap["missing"][0]["skill"]["source"], "custom");
    assert_eq!(
        gap["missing"][1]["reason"],
        json!({"kind": "foundation", "of": [POSTGRESQL]})
    );
    assert_eq!(gap["missing"][1]["current"], Value::Null);
    assert_eq!(gap["known"], json!([]));
    assert_eq!(gap["removed"], json!([]));
}

#[tokio::test]
async fn competent_skills_leave_the_gap_and_weaker_ones_show_their_level() {
    let app = app(IN_MEMORY).await;
    let profile = r#"{"name": "Bo", "years_experience": 2,
        "goal": {"kind": "role", "title": "Frontend", "targets": ["React.js", "PostgreSQL"]},
        "skills": [{"name": "JavaScript", "level": 3}, {"name": "sql", "level": 2}]}"#;
    send(&app, post_json("/api/profiles", profile)).await;
    let gap = send(&app, get("/api/profiles/1/gap")).await.json();
    assert_eq!(names(&gap["missing"]), ["React.js", "SQL", "PostgreSQL"]);
    assert_eq!(gap["missing"][1]["current"], 2);
    assert_eq!(names(&gap["known"]), ["JavaScript"]);
}

#[tokio::test]
async fn adding_and_removing_skills_changes_the_gap() {
    let app = app_with_ada().await;

    let added = send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "k8s"}"#),
    )
    .await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
    let gap = added.json();
    assert_eq!(
        names(&gap["missing"]),
        ["Rust", "SQL", "PostgreSQL", "Kubernetes"]
    );
    assert_eq!(gap["missing"][3]["reason"], json!({"kind": "added"}));

    let removed = send(&app, delete(&format!("/api/profiles/1/gap/skills/{SQL}"))).await;
    assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
    let gap = removed.json();
    assert_eq!(names(&gap["missing"]), ["Rust", "PostgreSQL", "Kubernetes"]);
    assert_eq!(names(&gap["removed"]), ["SQL"]);

    let restored = send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "sql"}"#),
    )
    .await;
    let gap = restored.json();
    assert_eq!(
        names(&gap["missing"]),
        ["Rust", "SQL", "PostgreSQL", "Kubernetes"]
    );
    assert_eq!(gap["removed"], json!([]));

    let persisted = send(&app, get("/api/profiles/1/gap")).await.json();
    assert_eq!(persisted, gap);
}

#[tokio::test]
async fn an_added_custom_skill_can_be_removed_again() {
    let app = app_with_ada().await;
    let gap = send(
        &app,
        post_json("/api/profiles/1/gap/skills", r#"{"name": "Phoenix"}"#),
    )
    .await;
    let gap = gap.json();
    let phoenix = &gap["missing"][3]["skill"];
    assert_eq!(phoenix["name"], "Phoenix");
    assert_eq!(phoenix["source"], "custom");

    let uri = format!("/api/profiles/1/gap/skills/{}", phoenix["id"]);
    let gap = send(&app, delete(&uri)).await.json();
    assert_eq!(names(&gap["missing"]), ["Rust", "SQL", "PostgreSQL"]);
    assert_eq!(
        gap["removed"],
        json!([]),
        "removing an add drops it, it isn't listed"
    );
}

#[tokio::test]
async fn bad_gap_requests_are_rejected() {
    let app = app_with_ada().await;
    let cases = [
        (
            get("/api/profiles/9/gap"),
            StatusCode::NOT_FOUND,
            "profile 9 not found",
        ),
        (
            post_json("/api/profiles/9/gap/skills", r#"{"name": "Docker"}"#),
            StatusCode::NOT_FOUND,
            "profile 9 not found",
        ),
        (
            delete("/api/profiles/1/gap/skills/999999"),
            StatusCode::NOT_FOUND,
            "skill 999999 not found",
        ),
        (
            post_json("/api/profiles/1/gap/skills", r#"{"name": " "}"#),
            StatusCode::BAD_REQUEST,
            "skill name must not be empty",
        ),
        (
            post_json("/api/profiles/1/gap/skills", r#"{"skill": "Docker"}"#),
            StatusCode::BAD_REQUEST,
            "unknown field `skill`",
        ),
        (
            delete("/api/profiles/1/gap/skills/abc"),
            StatusCode::BAD_REQUEST,
            "abc",
        ),
    ];
    for (request, status, message) in cases {
        let response = send(&app, request).await;
        assert_eq!(response.status, status, "{}", response.body);
        let error = response.json()["error"].as_str().unwrap().to_owned();
        assert!(error.contains(message), "{error:?} lacks {message:?}");
    }
}
