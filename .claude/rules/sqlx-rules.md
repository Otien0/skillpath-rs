---
paths:
  - "src/store.rs"
  - "src/store/**/*.rs"
  - "migrations/**/*.sql"
---
# sqlx + SQLite rules

- Migrations live in `migrations/` as `NNNN_<name>.sql` (numbered, never timestamped: no dates in the repo, D5) and
  are embedded with `sqlx::migrate!()`, then run at startup. **Never edit an applied migration**; add a new one (use `/add-migration`).
- Use runtime `sqlx::query_as::<_, Row>(..)` with `#[derive(sqlx::FromRow)]`, not the `query!` macros. The macros need
  a live DB or `cargo sqlx prepare` at build time, and judges must be able to `cargo run` with no setup (decision D1).
- Always bind parameters (`.bind(x)`, `?` placeholders). Never `format!` values into SQL.
- Connect with `SqliteConnectOptions`: `create_if_missing(true)`, `journal_mode(Wal)`, `busy_timeout(5s)`. sqlx turns
  `foreign_keys` on by default; keep it on. Tests use `sqlite::memory:` with `max_connections(1)`.
- Multi-statement writes (new path version + its steps) go in one transaction: `let mut tx = pool.begin().await?; ... tx.commit().await?`.
- Schema: `INTEGER PRIMARY KEY`, `NOT NULL` by default, `CHECK` constraints for enums and ranges (level 1 to 5),
  `REFERENCES ... ON DELETE CASCADE`, and an index on every foreign-key column (SQLite doesn't add them).
- Map rows into domain types at the `store/` boundary (`TryFrom<Row>`). Domain code never sees `sqlx` types.
- Store timestamps as UTC ISO-8601 `TEXT`. Never store secrets or raw LLM prompts containing them.
