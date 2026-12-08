//! skillpath: turns a developer's skills and a goal into a versioned,
//! step-by-step learning path.
//!
//! The binary in `main.rs` only wires up logging, config and the listener;
//! everything testable lives in this library crate.

pub mod config;
pub mod error;
mod routes;

use std::sync::Arc;

use axum::Router;

pub use config::Config;
pub use error::AppError;

/// Shared, cheaply cloneable state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

struct Inner {
    config: Config,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self {
            inner: Arc::new(Inner { config }),
        }
    }

    pub fn config(&self) -> &Config {
        &self.inner.config
    }
}

/// Builds the application router. Kept separate from `main` so integration
/// tests can drive it without binding a socket.
pub fn app(state: AppState) -> Router {
    routes::router().with_state(state)
}
