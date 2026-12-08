---
name: add-migration
description: Add a new sqlx SQLite migration plus the matching store/ mapping and a test. Use for any schema change; never edit an existing migration.
argument-hint: "<short_snake_name> <what changes>"
---
Add a migration for: $ARGUMENTS

1. Name it `migrations/<NNNN>_<short_snake_name>.sql`, where NNNN is the highest existing number plus one, zero-padded
   (`ls migrations`). Never timestamp it (no dates in the repo, D5). Never modify an older migration file.
2. Write plain SQLite DDL. Use `STRICT` tables, `INTEGER PRIMARY KEY`, `NOT NULL` unless the column really is
   optional, `CHECK` for enums and ranges, `REFERENCES ... ON DELETE CASCADE`, and
   `CREATE INDEX` on each foreign-key column.
3. Update `src/store/`: a `#[derive(sqlx::FromRow)]` row struct, `TryFrom<Row>` into the domain type, and runtime
   `sqlx::query_as` with `.bind()`. Use a transaction for multi-row writes.
4. `migrate!()` embeds the files at compile time. If cargo doesn't pick up the new file, `touch src/store.rs`.
5. Add a test that runs the migrations on `sqlite::memory:` (`max_connections(1)`) and round-trips one row.
6. If the schema choice is a real decision, log it in `.worklog/README.md` (see worklog rules). Then run `/ship-check`.
