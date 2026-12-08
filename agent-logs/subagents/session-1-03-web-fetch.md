# Session 1, subagent 3: web-fetch: Research sqlx 0.9 changes

### User

Read the sqlx CHANGELOG at https://github.com/launchbadge/sqlx/blob/main/CHANGELOG.md (or the raw file https://raw.githubusercontent.com/launchbadge/sqlx/main/CHANGELOG.md) and report precisely, quoting it, the breaking changes in 0.9.0 (and 0.9.1 if present) that affect an application using: sqlx::query / query_as with runtime (non-macro) SQL strings (is there a new `SqlSafeStr` / `AssertSqlSafe` requirement? which string types are accepted?), `#[derive(FromRow)]`, `SqlitePoolOptions` / `SqliteConnectOptions` (create_if_missing, journal_mode, busy_timeout, foreign_keys), `sqlx::migrate!()`, transactions (`pool.begin()`, using `&mut *tx` as executor), the `sqlite` vs `sqlite-unbundled` features, and the minimum Rust version. Also report the 0.9 release date. Be exact; quote the changelog lines.

**Tool call: `WebFetch`**

```
{
  "url": "https://raw.githubusercontent.com/launchbadge/sqlx/main/CHANGELOG.md",
  "prompt": "Find the sections for 0.9.0 and 0.9.1 (if present). Quote exactly the lines about breaking changes, and any lines mentioning: SqlSafeStr, AssertSqlSafe, query/query_as string requirements, FromRow, SqlitePoolOptions, SqliteConnectOptions (create_if_missing, journal_mode, busy_timeout, foreign_keys), migrate!, transactions/begin/&mut *tx, sqlite or sqlite-unbundled features, minimum Rust version (MSRV), and the release date of 0.9.0. Report the exact text and the version headings."
}
```

**Result:**

```
Fetched https://raw.githubusercontent.com/launchbadge/sqlx/main/CHANGELOG.md from a non-preapproved source (HTTP 200 OK, text/plain, 186450 characters, truncated to the first 39922, then a model-extracted summary of the rest; the final 46528 characters were not read -- to read on, call WebFetch again with the same url and offset: 139922).
<fetched-web-content>
# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## 0.9.1 - <date>

### AI Policy Announcement

Prompted by  a recent uptick in AI-generated pull requests, we added an [`AI_POLICY.md`](./AI_POLICY.md) to clarify our position
on AI-generated contributions. This is not strictly a new policy, but a codification of existing sentiment among the
maintainers and community.

TL;DR: the use of generative AI is **not** expressly prohibited, but there's a few big things that will not be accepted 
(note that this list is not exhaustive):

* Issues and pull requests authored primarily or entirely by agents like Claude Code.
* Comments and interactions that are clearly AI generated.
* Commits authored by or attributed to Claude or other agents.
* PRs that duplicate the effort of other existing pull requests without acknowledging them.

See also [#4472] for motivation and discussion.

### Added
* [[#4080]]: feat(sqlite): expose thread_stack_size option [[@ZenasSong]]
* [[#4130]]: mysql: add TLS server name override for SNI [[@mingley]]
* [[#4295]]: Add Infinity check functions to `PgInterval` [[@firebladed]]
* [[#4334]]: feat: add ability to set or unset the CLIENT_FOUND_ROWS flag [[@andreastedile]]
* [[#4475]]: feat(tls): support native roots with the rustls AWS-LC backend [[@markuskobler]]
  * Adds `tls-rustls-aws-lc-rs-native-roots` feature.
* [[#4478]]: feat: add Type for MySQL, Sqlite, and Any byte arrays [[@daimond113]]

### Changed
* [[#4242]]: Reuse the TLS connector across connection attempts [[@goffrie]]
* [[#4263]]: sqlx-cli: drop the literal style override that was invisible on light terminals [[@c-tonneslan]]
* [[#4264]]: chore: Add README to examples [[@szabgab]]
* [[#4278]]: docs: document sqlx test connection limits [[@angelnereira]]
* [[#4344]]: docs(postgres): document default TimeZone=UTC session behavior [[@jeremie0342]]
* [[#4345]]: docs(macros): document that bind parameter nullability is not compile-checked [[@jeremie0342]]
* [[#4367]]: Error on .sql migration files that don't match the expected filename format [[@teddytennant]]
* [[#4377]]: Update README.md versions to 0.9 [[@Voklen]]
* [[#4388]]: Replace license symlinks with copies [[@WaterWhisperer]]
* [[#4392]]: Improve sqlx prepare invocation error [[@mameikagou]]
* [[#4398]]: docs: clarify `Pool::size` and `Pool::num_idle` [[@valentynkit]]
* [[#4402]]: sqlx-sqlite: relax libsqlite3-sys constraint to allow 0.38.x [[@dtolnay
... [38387 more characters not shown]
```

### Agent

## Report: sqlx 0.9.0 and 0.9.1 changelog

**Read:** https://raw.githubusercontent.com/launchbadge/sqlx/main/CHANGELOG.md. The fetch returned the 0.9.1 and 0.9.0 sections verbatim within the first 39,922 characters. The model-extracted summary of the rest said neither section was present. That was wrong, so disregard it. I did not read the older releases.

**Source note:** This is a non-preapproved source, so quotes below are capped at 125 characters and everything else is paraphrased.

### Release dates
- 0.9.0: "0.9.0 - <date>"
- 0.9.1: "0.9.1 - <date>"

### Minimum Rust version
- 0.9.0 "Breaking" section: "the supported Rust version for this release cycle is [`1.94.0`]". This is the MSRV for the 0.9 cycle, per the FAQ MSRV policy.
- The 0.9.0 groundwork PR (#3821) says "Increased MSRV to 1.86 and set rust-version", but the cycle-level 1.94.0 statement is the one that applies to 0.9.0.
- No MSRV change is listed for 0.9.1.

### Query / query_as with runtime SQL strings (SqlSafeStr)
Yes, this is a breaking change in 0.9.0, from PR #3723:
- "all `query*()` functions now take `impl SqlSafeStr`"
- The trait is "only implemented for `&'static str` and `AssertSqlSafe`."
- "For all others, wrap in `AssertSqlSafe(<query>)`."
- The changelog says the trait is "deliberately similar to `std::panic::UnwindSafe`", a speed bump against building queries with `format!()`.
- Effect: a `String` or `&String` passed to `query`/`query_as` must be wrapped in `AssertSqlSafe(...)`. A `&'static str` literal does not need wrapping.
- Related: #3960 lets owned queries be returned as `Query<'static, DB>`. #4153 added a diagnostic on the unimplemented `SqlStr` case.

### #[derive(FromRow)]
No entry in 0.9.0 or 0.9.1 mentions `FromRow`. Related items that are not `FromRow`-specific:
- #3971 (Added): single-field named structs can be `transparent`.
- #4008 (Breaking): `#[derive(sqlx::Type)]` now auto-generates `impl PgHasArrayType` for newtype structs. Manual impls conflict, so delete them or add `#[sqlx(no_pg_array)]`.

### SqlitePoolOptions / SqliteConnectOptions (create_if_missing, journal_mode, busy_timeout, foreign_keys)
No entry mentions `SqlitePoolOptions`, `create_if_missing`, `journal_mode`, `busy_timeout`, or `foreign_keys`. The SQLite entries that do exist:
- #3928 (Breaking): SQLite extension loading, including through `sqlx-toml`, is now `unsafe`. The new non-default features are `sqlite-deserialize`, `sqlite-load-extension` (enables `SqliteConnectOptions::extension()` and `::extension_with_entrypoint()`), and `sqlite-unlock-notify`.
- #3928: `SqliteValue` is now `!Sync` and `SqliteValueRef` is `!Send`. Values decoded as borrowed `&[u8]` or `&str` now error if decoded as any other type.
- 0.9.1 #4340, #4433, and #4473 are SQLite fixes (datetime decoding, out-of-range INTEGER, transaction depth after auto-rollback). None is described as breaking.

### sqlx::migrate!() and migrations
- #3383 (Breaking, `sqlx.toml`): "Significant changes to the `Migrate` trait". `sqlx::migrate::resolve_blocking()` is now `#[doc(hidden)]`, so it is SemVer-exempt.
- #3526 (Minor breaking): `Migrator::set_ignore_missing` and `set_locking` now return `&mut Self` instead of `&Self`. The changelog says this "may break code in rare circumstances".
- 0.9.1 #4367 (Changed): "Error on .sql migration files that don't match the expected filename format". Non-matching filenames now error.
- Non-breaking additions in 0.9.0: #3846 (skip migrations), #4015 (`no_tx` migration support for SQLite), #4020 (`Migrator::with_migrations()`), #4136 (deterministic migration order).
- The `migrate!()` macro itself is not named in any breaking entry.

### Transactions (pool.begin(), &mut *tx)
No entry mentions `pool.begin()` or `&mut *tx` as an executor. Transaction-related changes are fixes, not API changes:
- 0.9.0 #3980: ROLLBACK when a transaction is dropped during BEGIN. #3981: SQLite transaction-level accounting fix.
- 0.9.1 #4473: SQLite transaction depth is resynchronized after an automatic rollback.
- 0.9.1 #4394: Postgres rolls back a transaction cancelled during BEGIN.
- 0.9.0 #3886: `QueryAs::fetch` now uses `Executor::fetch`.

### sqlite vs sqlite-unbundled features
`sqlite-unbundled` is not mentioned anywhere in the 0.9.0 or 0.9.1 sections. What is mentioned:
- #3928: the `libsqlite3-sys` version is now a range. The maximum "may now be increased in any backwards-compatible release."
- 0.9.0 Release PR: "Increased max of `libsqlite3-sys` version range to `<0.38.0`".
- 0.9.1: #4402 relaxed the constraint to allow 0.38.x, #4502 allowed 0.39.x, and #4525 allowed 0.40.x.
- Feature names `sqlite` and `sqlite-unbundled` are not otherwise described.

### Other 0.9.0 breaking changes that may matter
- #3613: `RawSql` methods now take a `DB` type parameter.
- #3924 (MySQL): text columns are inferred as `String` rather than `Vec<u8>`. `RawSql::fetch_optional()` now returns `Option<DB::Row>`.
- #3541 (Postgres): forced generic plan "may alter the output of the `query!()` macros".
- #3957, #3958, #3960: lifetime parameters removed from `SqliteArguments`, `AnyArguments`, and the `Arguments` trait.
- #3928: "`SqliteValue` is now `!Sync`".
- Cargo.lock removed from tracking. The changelog says "`cargo install --locked sqlx-cli` will no longer work."

### 0.9.1 breaking-behavior note
- #4514 (Postgres only): "`hostaddr`(env: `PGHOSTADDR`) is no longer treated as a simple alias for `host`."

### Other
- 0.9.1 "AI Policy Announcement": the changelog says it will not accept "Commits authored by or attributed to Claude or other agents." This applies to upstream contributions, not to using sqlx.

**Tool call: `SubagentHandback`**

```
{
  "message": "## Report: sqlx 0.9.0 and 0.9.1 changelog\n\n**Read:** https://raw.githubusercontent.com/launchbadge/sqlx/main/CHANGELOG.md. The fetch returned the 0.9.1 and 0.9.0 sections verbatim within the first 39,922 characters. The model-extracted summary of the rest said neither section was present. That was wrong, so disregard it. I did not read the older releases.\n\n**Source note:** This is a non-preapproved source, so quotes below are capped at 125 characters and everything else is paraphrased.\n\n### Release dates\n- 0.9.0: \"0.9.0 - <date>\"\n- 0.9.1: \"0.9.1 - <date>\"\n\n### Minimum Rust version\n- 0.9.0 \"Breaking\" section: \"the supported Rust version for this release cycle is [`1.94.0`]\". This is the MSRV for the 0.9 cycle, per the FAQ MSRV policy.\n- The 0.9.0 groundwork PR (#3821) says \"Increased MSRV to 1.86 and set rust-version\", but the cycle-level 1.94.0 statement is the one that applies to 0.9.0.\n- No MSRV change is listed for 0.9.1.\n\n### Query / query_as with runtime SQL strings (SqlSafeStr)\nYes, this is a breaking change in 0.9.0, from PR #3723:\n- \"all `query*()` functions now take `impl SqlSafeStr`\"\n- The trait is \"only implemented for `&'static str` and `AssertSqlSafe`.\"\n- \"For all others, wrap in `AssertSqlSafe(<query>)`.\"\n- The changelog says the trait is \"deliberately similar to `std::panic::UnwindSafe`\", a speed bump against building queries with `format!()`.\n- Effect: a `String` or `&String` passed to `query`/`query_as` must be wrapped in `AssertSqlSafe(...)`. A `&'static str` literal does not need wrapping.\n- Related: #3960 lets owned queries be returned as `Query<'static, DB>`. #4153 added a diagnostic on the unimplemented `SqlStr` case.\n\n### #[derive(FromRow)]\nNo entry in 0.9.0 or 0.9.1 mentions `FromRow`. Related items that are not `FromRow`-specific:\n- #3971 (Added): single-field named structs can be `transparent`.\n- #4008 (Breaking): `#[derive(sqlx::Type)]` now auto-generates `impl PgHasArrayType` for newtype structs. Manual impls conflict, so delete them or add `#[sqlx(no_pg_array)]`.\n\n### SqlitePoolOptions / SqliteConnectOptions (create_if_missing, journal_mode, busy_timeout, foreign_keys)\nNo entry mentions `SqlitePoolOptions`, `create_if_missing`, `journal_mode`, `busy_timeout`, or `foreign_keys`. The SQLite entries that do exist:\n- #3928 (Breaking): SQLite extension loading, including through `sqlx-toml`, is now `unsafe`. The new non-default features are `sqlite-deserialize`, `sqlite-load-extension` (enables `SqliteConnectOptions::extension()` and `::extension_with_entrypoint()`), and `sqlite-unlock-notify`.\n- #3928: `SqliteValue` is now `!Sync` and `SqliteValueRef` is `!Send`. Values decoded as borrowed `&[u8]` or `&str` now error if decoded as any other type.\n- 0.9.1 #4340, #4433, and #4473 are SQLite fixes (datetime decoding, out-of-range INTEGER, transaction depth after auto-rollback). None is described as breaking.\n\n### sqlx::migrate!() and migrations\n- #
... [2765 more characters not shown]
```

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
