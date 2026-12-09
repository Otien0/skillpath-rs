//! skillpath: turns a developer's skills and a goal into a versioned,
//! step-by-step learning path.
//!
//! The binary in `main.rs` only wires up logging, config and the listener;
//! everything testable lives in this library crate. Modules (decision D3):
//! `domain` is pure logic, `store` is persistence, `advisor` plans paths (Claude, with the
//! rules as the fallback), and `http` serves the API and pages.

pub mod advisor;
pub mod config;
pub mod domain;
pub mod error;
mod http;
pub mod store;

use std::{
    fs, io,
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::Router;
use sqlx::SqlitePool;
use thiserror::Error;

pub use config::Config;
pub use error::AppError;

use advisor::{ApiKeySetting, FallbackAdvisor, LlmAdvisor};
use domain::{
    practice::Day,
    skill::{GraphError, SkillGraph},
};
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
    #[error("could not start the HTTP client for the LLM")]
    HttpClient(#[source] reqwest::Error),
}

/// Shared, cheaply cloneable state handed to every handler.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<Inner>,
    /// Today's UTC day. The only clock the app reads (for daily practice); tests pin it.
    today: fn() -> Day,
}

struct Inner {
    pool: SqlitePool,
    graph: SkillGraph,
    advisor: FallbackAdvisor<LlmAdvisor>,
}

impl AppState {
    /// Loads the skill graph, opens the database (running migrations), syncs the graph
    /// into it and sets up the path advisor.
    ///
    /// # Errors
    /// Returns [`InitError`] if `skills.json` can't be read or parsed, the database can't
    /// be opened, migrated or written, or the HTTP client can't start.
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

        let llm = &config.llm;
        match &llm.api_key {
            ApiKeySetting::Set(_) => tracing::info!(model = llm.model, "LLM advisor on"),
            ApiKeySetting::Unset => {
                tracing::info!("LLM advisor off (no ANTHROPIC_API_KEY); using the rules")
            }
            // The value is not kept, so it can't reach the log.
            ApiKeySetting::Invalid => tracing::warn!(
                "ANTHROPIC_API_KEY is set but not valid (not a usable header value); \
                 LLM advisor off, using the rules"
            ),
        }
        if let Some(failure) = &llm.force_failure {
            tracing::warn!(?failure, "LLM calls are forced to fail");
        }
        let advisor =
            FallbackAdvisor::new(LlmAdvisor::new(llm.clone()).map_err(InitError::HttpClient)?);

        Ok(Self {
            inner: Arc::new(Inner {
                pool,
                graph,
                advisor,
            }),
            today: utc_today,
        })
    }

    /// This state with `today` as its clock, so a test can pin the day.
    #[must_use]
    pub fn with_clock(self, today: fn() -> Day) -> Self {
        Self { today, ..self }
    }

    /// Today's UTC day.
    pub fn today(&self) -> Day {
        (self.today)()
    }

    /// The database pool shared by all requests.
    pub fn pool(&self) -> &SqlitePool {
        &self.inner.pool
    }

    /// The skill graph loaded from `skills.json` at startup.
    pub fn graph(&self) -> &SkillGraph {
        &self.inner.graph
    }

    /// The path advisor: Claude, falling back to the rules.
    pub fn advisor(&self) -> &FallbackAdvisor<LlmAdvisor> {
        &self.inner.advisor
    }
}

/// The current UTC day from the system clock.
fn utc_today() -> Day {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "the system clock is before 1970; using 1970-01-01");
            Duration::ZERO
        });
    Day::from_unix_seconds(i64::try_from(since_epoch.as_secs()).unwrap_or(i64::MAX))
}

/// Builds the application router. Kept separate from `main` so integration
/// tests can drive it without binding a socket.
pub fn app(state: AppState) -> Router {
    http::router().with_state(state)
}
