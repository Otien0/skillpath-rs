//! skillpath: turns a developer's skills and a goal into a versioned,
//! step-by-step learning path.
//!
//! The binary in `main.rs` only wires up logging, config and the listener;
//! everything testable lives in this library crate. Modules (decision D3):
//! `domain` is pure logic, `store` is persistence, and `http` serves the API and pages.

pub mod config;
pub mod domain;
pub mod error;
mod http;
pub mod store;

use std::{fs, io, path::PathBuf, sync::Arc};

use axum::Router;
use sqlx::SqlitePool;
use thiserror::Error;

pub use config::Config;
pub use error::AppError;

use domain::skill::{GraphError, SkillGraph};
use store::StoreError;

/// Why the service could not start.
#[derive(Debug, Error)]
pub enum InitError {
    #[error("could not read the skill graph at {path}")]
    ReadSkills {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid skill graph in {path}")]
    Graph {
        path: PathBuf,
        #[source]
        source: GraphError,
    },
    #[error("could not open or migrate the database")]
    Store(#[from] StoreError),
    #[error("could not sync the skill graph into the database")]
    SyncGraph(#[source] StoreError),
}

/// Shared, cheaply cloneable state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
}

struct Inner {
    pool: SqlitePool,
    graph: SkillGraph,
}

impl AppState {
    /// Loads the skill graph, opens the database (running migrations) and syncs the
    /// graph into it.
    ///
    /// # Errors
    /// Returns [`InitError`] if `skills.json` can't be read or parsed, or the database
    /// can't be opened, migrated or written.
    pub async fn init(config: &Config) -> Result<Self, InitError> {
        let path = &config.skills_path;
        let json = fs::read_to_string(path).map_err(|source| InitError::ReadSkills {
            path: path.clone(),
            source,
        })?;
        let graph = SkillGraph::from_json(&json).map_err(|source| InitError::Graph {
            path: path.clone(),
            source,
        })?;

        let pool = store::connect(&config.database_url).await?;
        store::skills::sync_graph(&pool, &graph)
            .await
            .map_err(InitError::SyncGraph)?;
        tracing::info!(skills = graph.len(), "skill graph loaded");

        Ok(Self {
            inner: Arc::new(Inner { pool, graph }),
        })
    }

    /// The database pool shared by all requests.
    pub fn pool(&self) -> &SqlitePool {
        &self.inner.pool
    }

    /// The skill graph loaded from `skills.json` at startup.
    pub fn graph(&self) -> &SkillGraph {
        &self.inner.graph
    }
}

/// Builds the application router. Kept separate from `main` so integration
/// tests can drive it without binding a socket.
pub fn app(state: AppState) -> Router {
    http::router().with_state(state)
}
