//! Persistence in SQLite through sqlx (decision D5).
//!
//! The store exposes plain `async fn`s that take a pool (reads, self-contained writes) or a
//! [`WriteTx`] (writes that must commit together); there are no repository traits
//! (decision D3). Rows are converted into domain types at this boundary, so nothing
//! outside `store` sees a sqlx type.

pub mod gaps;
pub mod paths;
pub mod profiles;
pub mod sessions;
pub mod skills;

use std::{error::Error as StdError, str::FromStr, time::Duration};

use sqlx::{
    Sqlite, SqliteConnection, Transaction,
    migrate::{MigrateError, Migrator},
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions},
};
use thiserror::Error;

/// The migrations in `migrations/`, embedded at compile time.
static MIGRATOR: Migrator = sqlx::migrate!();

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_FILE_CONNECTIONS: u32 = 5;

/// A persistence failure. None of these are the user's fault (HTTP 500).
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error")]
    Database(#[from] sqlx::Error),
    #[error("database migration failed")]
    Migrate(#[from] MigrateError),
    #[error("stored data is invalid")]
    Corrupt(#[source] Box<dyn StdError + Send + Sync>),
}

impl StoreError {
    /// Wraps a failed row-to-domain conversion, keeping its cause as the error source.
    pub(crate) fn corrupt(cause: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
        Self::Corrupt(cause.into())
    }
}

/// A write transaction that reads and writes as one unit, for flows such as "change the
/// gap, then save the replanned path". It starts with `BEGIN IMMEDIATE`, so it takes
/// SQLite's write lock up front and waits on the busy timeout instead of failing when a
/// deferred read tries to upgrade. Dropping it without [`WriteTx::commit`] rolls it back.
///
/// While it is open, use only this transaction: an in-memory database has one connection.
pub struct WriteTx(Transaction<'static, Sqlite>);

impl WriteTx {
    /// Starts a write transaction.
    ///
    /// # Errors
    /// Returns [`StoreError`] if no connection is available or the lock can't be taken.
    pub async fn begin(pool: &SqlitePool) -> Result<Self, StoreError> {
        Ok(Self(pool.begin_with("BEGIN IMMEDIATE").await?))
    }

    /// Commits every write made through this transaction.
    ///
    /// # Errors
    /// Returns [`StoreError`] if the commit fails; nothing is written in that case.
    pub async fn commit(self) -> Result<(), StoreError> {
        Ok(self.0.commit().await?)
    }

    pub(crate) fn conn(&mut self) -> &mut SqliteConnection {
        &mut self.0
    }
}

/// Opens the database at `database_url` and brings its schema up to date.
///
/// File databases get WAL journaling, a busy timeout and a small pool. An in-memory
/// database (`sqlite::memory:`) exists only as long as its connection, so it gets exactly
/// one connection that is never recycled. sqlx enables foreign keys by default; this keeps
/// them on explicitly.
///
/// # Errors
/// Returns [`StoreError`] if the URL is invalid, the file can't be opened, or a migration fails.
pub async fn connect(database_url: &str) -> Result<SqlitePool, StoreError> {
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(BUSY_TIMEOUT)
        .foreign_keys(true);

    let pool_options = if is_in_memory(database_url) {
        SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
    } else {
        SqlitePoolOptions::new().max_connections(MAX_FILE_CONNECTIONS)
    };

    let pool = pool_options.connect_with(options).await?;
    MIGRATOR.run(&pool).await?;
    Ok(pool)
}

fn is_in_memory(database_url: &str) -> bool {
    database_url.contains(":memory:") || database_url.contains("mode=memory")
}

#[cfg(test)]
pub(crate) mod test_support {
    use sqlx::SqlitePool;

    use crate::domain::skill::SkillGraph;

    /// A migrated in-memory database with the real skill graph synced into it.
    pub(crate) async fn pool_with_graph() -> (SqlitePool, SkillGraph) {
        let pool = super::connect("sqlite::memory:").await.unwrap();
        let graph = SkillGraph::from_json(include_str!("../skills.json")).unwrap();
        super::skills::sync_graph(&pool, &graph).await.unwrap();
        (pool, graph)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_in_memory_urls() {
        assert!(is_in_memory("sqlite::memory:"));
        assert!(is_in_memory("sqlite://file.db?mode=memory"));
        assert!(!is_in_memory("sqlite://skillpath.db?mode=rwc"));
    }

    #[tokio::test]
    async fn migrations_apply_to_a_fresh_database() {
        let pool = connect("sqlite::memory:").await.unwrap();
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE '\\_%' ESCAPE '\\' ORDER BY name",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            tables,
            [
                "gap_overrides",
                "goal_targets",
                "path_steps",
                "paths",
                "profile_skills",
                "profiles",
                "progress_events",
                "skills",
                "study_sessions"
            ]
        );
    }
}
