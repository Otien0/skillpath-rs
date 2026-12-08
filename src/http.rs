//! The HTTP layer: thin axum handlers for the JSON API and the HTML pages.
//!
//! Handlers parse input, run a shared flow (`flow`: load, change, recompute through `store`
//! and `domain`), and render JSON or HTML. They hold no business rules.

mod api;
mod extract;
mod flow;
mod form;
mod pages;
mod views;

use std::time::Duration;

use axum::{Json, Router, http::StatusCode, routing::get};
use serde::Serialize;
use tower_http::{timeout::TimeoutLayer, trace::TraceLayer};

use crate::{AppState, advisor::LlmSettings};

/// Requests taking longer than this get a 408. Longer than the LLM advisor's whole budget
/// ([`LlmSettings::BUDGET`]), so a slow LLM ends in the rule fallback, never in a 408.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const _: () = assert!(LlmSettings::BUDGET.as_secs() + 10 <= REQUEST_TIMEOUT.as_secs());

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .merge(api::router())
        .merge(pages::router())
        .layer((
            TraceLayer::new_for_http(),
            TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, REQUEST_TIMEOUT),
        ))
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    version: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}
