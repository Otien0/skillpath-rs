mod common;

use axum::http::StatusCode;
use common::{IN_MEMORY, app, get, send};

#[tokio::test]
async fn health_reports_ok() {
    let app = app(IN_MEMORY).await;
    let response = send(&app, get("/health")).await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json()["status"], "ok");
}

#[tokio::test]
async fn unknown_routes_are_404() {
    let app = app(IN_MEMORY).await;
    assert_eq!(send(&app, get("/nope")).await.status, StatusCode::NOT_FOUND);
}
