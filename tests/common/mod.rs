//! Helpers shared by the integration tests.
#![allow(dead_code)] // each test crate uses a different subset of these helpers

pub mod claude;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use skillpath::{
    AppState, Config,
    advisor::{ApiKeySetting, LlmSettings},
};
use tower::ServiceExt;

pub const IN_MEMORY: &str = "sqlite::memory:";

pub fn config(database_url: &str) -> Config {
    Config {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        database_url: database_url.to_owned(),
        skills_path: concat!(env!("CARGO_MANIFEST_DIR"), "/skills.json").into(),
        // No key: tests never reach the real API, whatever the environment holds.
        llm: LlmSettings::new(ApiKeySetting::Unset),
    }
}

/// A fully initialized app (graph loaded, migrations run) on the given database.
pub async fn app(database_url: &str) -> Router {
    skillpath::app(AppState::init(&config(database_url)).await.unwrap())
}

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl TestResponse {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap()
    }

    pub fn location(&self) -> &str {
        self.headers[header::LOCATION].to_str().unwrap()
    }
}

pub async fn send(app: &Router, request: Request<Body>) -> TestResponse {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    TestResponse {
        status,
        headers,
        body: String::from_utf8(bytes.to_vec()).unwrap(),
    }
}

pub fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

pub fn delete(uri: &str) -> Request<Body> {
    Request::delete(uri).body(Body::empty()).unwrap()
}

pub fn post_json(uri: &str, json: &str) -> Request<Body> {
    Request::post(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json.to_owned()))
        .unwrap()
}

pub fn put_json(uri: &str, json: &str) -> Request<Body> {
    Request::put(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json.to_owned()))
        .unwrap()
}

pub fn post_form(uri: &str, form: &str) -> Request<Body> {
    Request::post(uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from(form.to_owned()))
        .unwrap()
}

/// A valid profile: one graph skill (Go), one custom skill (Elixir), and a custom target (Rust).
pub const ADA: &str = r#"{
    "name": "Ada", "years_experience": 6,
    "goal": {"kind": "stack", "title": "Rust backend", "targets": ["Rust", "PostgreSQL"]},
    "skills": [{"name": "Go", "level": 4, "years": 3}, {"name": "Elixir", "level": 2}]
}"#;
