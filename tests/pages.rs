//! The HTML pages: the form creates a profile, mistakes re-render the form with a 400.

mod common;

use axum::http::StatusCode;
use common::{IN_MEMORY, app, get, post_form, send};

const FORM: &str = "name=Ada&years_experience=6&goal_kind=stack&goal_title=Rust+backend\
    &targets=Rust%2C+PostgreSQL\
    &skill=Go&level=4&years=3&skill=Elixir&level=2&years=&skill=&level=&years=";

#[tokio::test]
async fn home_shows_the_form_with_graph_skill_suggestions() {
    let app = app(IN_MEMORY).await;
    let page = send(&app, get("/")).await;
    assert_eq!(page.status, StatusCode::OK);
    assert!(
        page.body
            .contains(r#"<form method="post" action="/profiles">"#)
    );
    assert!(page.body.contains(r#"<option value="PostgreSQL">"#));
}

#[tokio::test]
async fn submitting_the_form_creates_a_profile_and_redirects() {
    let app = app(IN_MEMORY).await;
    let created = send(&app, post_form("/profiles", FORM)).await;
    assert_eq!(created.status, StatusCode::SEE_OTHER, "{}", created.body);
    assert_eq!(created.location(), "/profiles/1");

    let page = send(&app, get("/profiles/1")).await;
    assert_eq!(page.status, StatusCode::OK);
    for text in ["Ada", "Rust backend", "Elixir", "custom", "●●●●○"] {
        assert!(page.body.contains(text), "profile page lacks {text:?}");
    }
    assert!(
        send(&app, get("/"))
            .await
            .body
            .contains(r#"href="/profiles/1""#)
    );
}

#[tokio::test]
async fn a_bad_form_is_re_rendered_with_the_error() {
    let app = app(IN_MEMORY).await;
    let form = FORM.replace("level=4", "level=7");
    let page = send(&app, post_form("/profiles", &form)).await;
    assert_eq!(page.status, StatusCode::BAD_REQUEST);
    assert!(page.body.contains("level must be 1 to 5, got 7"));
    assert!(
        page.body.contains(r#"value="Rust backend""#),
        "input should be kept"
    );
}

#[tokio::test]
async fn unknown_profiles_render_an_html_404() {
    let app = app(IN_MEMORY).await;
    let page = send(&app, get("/profiles/9")).await;
    assert_eq!(page.status, StatusCode::NOT_FOUND);
    assert!(page.body.contains("profile 9 not found"));
    assert!(page.body.starts_with("<!DOCTYPE html>"));
}

#[tokio::test]
async fn a_non_form_body_gets_an_html_415() {
    let app = app(IN_MEMORY).await;
    let page = send(&app, common::post_json("/profiles", "{}")).await;
    assert_eq!(page.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert!(page.body.starts_with("<!DOCTYPE html>"));
}

#[tokio::test]
async fn a_row_with_a_level_but_no_skill_name_is_reported() {
    let app = app(IN_MEMORY).await;
    let form = FORM.replace("skill=Go&", "skill=&");
    let page = send(&app, post_form("/profiles", &form)).await;
    assert_eq!(page.status, StatusCode::BAD_REQUEST);
    assert!(
        page.body
            .contains("skill row 1 has a level or years but no skill name")
    );
}

#[tokio::test]
async fn the_profile_page_shows_the_gap_and_its_changes() {
    let app = app(IN_MEMORY).await;
    send(&app, post_form("/profiles", FORM)).await;
    let page = send(&app, get("/profiles/1")).await.body;
    for text in [
        "Gap analysis",
        "3 skills to learn",
        "foundation",
        "PostgreSQL",
        "new",
    ] {
        assert!(page.contains(text), "profile page lacks {text:?}");
    }

    let added = send(&app, post_form("/profiles/1/gap/skills", "name=Docker")).await;
    assert_eq!(added.status, StatusCode::SEE_OTHER, "{}", added.body);
    assert_eq!(added.location(), "/profiles/1#gap");
    let page = send(&app, get("/profiles/1")).await.body;
    assert!(page.contains("4 skills to learn"));
    assert!(page.contains("added by you"));

    let removed = send(&app, post_form("/profiles/1/gap/skills/92/remove", "")).await;
    assert_eq!(removed.status, StatusCode::SEE_OTHER, "{}", removed.body);
    let page = send(&app, get("/profiles/1")).await.body;
    assert!(page.contains("Removed by you"));
    assert!(page.contains("<s>SQL</s>"));
    assert!(page.contains("restore"));
}

#[tokio::test]
async fn bad_gap_forms_get_html_errors() {
    let app = app(IN_MEMORY).await;
    send(&app, post_form("/profiles", FORM)).await;

    let empty = send(&app, post_form("/profiles/1/gap/skills", "name=+")).await;
    assert_eq!(empty.status, StatusCode::BAD_REQUEST);
    assert!(empty.body.starts_with("<!DOCTYPE html>"));
    assert!(empty.body.contains("skill name must not be empty"));

    let unknown = send(&app, post_form("/profiles/1/gap/skills/999999/remove", "")).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert!(unknown.body.contains("skill 999999 not found"));
}

#[tokio::test]
async fn the_profile_page_builds_and_tracks_the_path() {
    let app = app(IN_MEMORY).await;
    send(&app, post_form("/profiles", FORM)).await;
    let page = send(&app, get("/profiles/1")).await.body;
    assert!(page.contains("Build my learning path"));

    let built = send(&app, post_form("/profiles/1/path", "")).await;
    assert_eq!(built.status, StatusCode::SEE_OTHER, "{}", built.body);
    assert_eq!(built.location(), "/profiles/1#path");
    let page = send(&app, get("/profiles/1")).await.body;
    for text in [
        "Learning path",
        "v1",
        "Rules: no ANTHROPIC_API_KEY set",
        "Next up:",
        "0 of 3 steps done",
        "Path created",
    ] {
        assert!(page.contains(text), "path section lacks {text:?}");
    }

    let done = send(&app, post_form("/profiles/1/path/steps/92", "status=done")).await;
    assert_eq!(done.status, StatusCode::SEE_OTHER, "{}", done.body);
    let page = send(&app, get("/profiles/1")).await.body;
    assert!(page.contains("1 of 3 steps done"));
    assert!(page.contains("Done: SQL"));

    // Removing the PostgreSQL target also drops SQL, the foundation only it needed (D7).
    send(&app, post_form("/profiles/1/gap/skills/14/remove", "")).await;
    let page = send(&app, get("/profiles/1")).await.body;
    for text in [
        "v2",
        "What changed since v1",
        "Removed: </strong>SQL, PostgreSQL",
    ] {
        assert!(page.contains(text), "changed path lacks {text:?}");
    }
}

#[tokio::test]
async fn bad_step_forms_get_html_errors() {
    let app = app(IN_MEMORY).await;
    send(&app, post_form("/profiles", FORM)).await;
    let early = send(&app, post_form("/profiles/1/path/steps/92", "status=done")).await;
    assert_eq!(early.status, StatusCode::NOT_FOUND);
    assert!(early.body.contains("path for profile 1 not found"));

    send(&app, post_form("/profiles/1/path", "")).await;
    let bad = send(
        &app,
        post_form("/profiles/1/path/steps/92", "status=finished"),
    )
    .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert!(bad.body.starts_with("<!DOCTYPE html>"));
}
