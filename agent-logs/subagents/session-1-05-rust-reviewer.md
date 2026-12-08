# Session 1, subagent 5: rust-reviewer: Review P1 for idiomatic Rust

### User

Review the uncommitted P1 change in ~/Desktop/proxify/skillpath-rs (skill profile + persistence). Scope: `git diff HEAD` plus untracked files: src/domain.rs, src/domain/skill.rs, src/domain/profile.rs, src/domain/profile/value.rs, src/store.rs, src/store/skills.rs, src/store/profiles.rs, src/http.rs, src/http/{api,extract,pages,views}.rs, src/lib.rs, src/main.rs, src/error.rs, migrations/0001_skills_and_profiles.sql, tests/*.rs, tests/common/mod.rs. Project rules are in AGENTS.md and .claude/rules/*.md (read rust-rules, axum-rules, sqlx-rules first). Context: axum 0.8.9, sqlx 0.9.1 (sqlite-bundled; query fns take `impl SqlSafeStr`, `&'static str` literals are fine), maud 0.27, axum-extra 0.12 Form. fmt, clippy -D warnings and 51 tests already pass, so focus on correctness bugs, failure handling, idiom and design issues that clippy cannot see (e.g. transaction misuse, SQLite NOCASE vs ascii folding mismatch, error mapping/status codes, panics, needless clones/allocations, visibility, API guideline naming, missing tests for edge cases). Do not edit files. On Windows, run cargo with `export PATH="$HOME/.cargo/bin:$PATH"` first if you run anything. Report findings ranked by severity with file:line, the problem, and a concrete fix; mark each as BUG, IDIOM or NIT. Keep the report under 600 words.

**Tool call: `Bash`**

```
{
  "command": "cat .claude/rules/rust-rules.md .claude/rules/axum-rules.md .claude/rules/sqlx-rules.md | head -200; wc -l src/*.rs src/*/*.rs src/*/*/*.rs migrations/* tests/*.rs tests/common/*.rs",
  "description": "Read rules and file sizes"
}
```

**Result:**

```
---
paths:
  - "**/*.rs"
  - "Cargo.toml"
---
# Rust rules (judges score idiom)

**Errors**
- Typed errors with `thiserror` per module (`GraphError`, `AdvisorError`...); `#[from]` for wrapping, `#[source]` to keep the chain.
- `anyhow` only at the edges: `main.rs` and `AppError::Internal`. Never return `anyhow::Error` from domain code.
- `Result` + `?` everywhere. No `unwrap`/`expect`/`panic!` outside tests (clippy enforces it); no `unsafe` (forbidden).
- Error messages are lowercase, no trailing period (std convention).

**Types and ownership**
- Make invalid states unrepresentable: enums over string flags; newtypes for ids/levels (`SkillId(i64)`, `Level` 1 to 5
  with `TryFrom<u8>`). Parse at the boundary, trust inside.
- Borrow in arguments (`&str`, `&[T]`, `impl IntoIterator`), own in struct fields. Clone only where it is cheap or needed.
- Derive what fits: `Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize`. Implement `From`/`TryFrom`/`Display`
  rather than ad-hoc `to_x()` helpers.
- Iterators over index loops; `BTreeMap` when output order must be deterministic (paths, diffs, tests).

**Naming (Rust API Guidelines)**
- `snake_case` fns/modules, `UpperCamelCase` types, `SCREAMING_SNAKE` consts. Conversions: `as_` (cheap borrow),
  `to_` (expensive), `into_` (consuming). Getters have no `get_` prefix. Constructors `new` / `with_x` / `from_x`.

**Separation of concerns**
- `domain/` is pure: no `axum`, `sqlx`, `reqwest` or `tokio` imports, no I/O. It is tested with plain unit tests.
- `advisor/`: the `PathAdvisor` trait plus `LlmAdvisor` and `RuleAdvisor`. `store/`: all sqlx code. `http/`: thin
  handlers and the HTML UI. Dependencies point inward to `domain`.
- A trait needs more than one real implementation. No repository or service traits just for layering: `store` exposes
  plain `async fn`s that take `&SqlitePool` or a transaction. A test stub alone doesn't justify a trait (except
  `PathAdvisor`, which has two real implementations anyway).
- Separate HTTP DTOs only when the wire shape differs from the domain type. Otherwise derive `Serialize` on the
  domain type and use it directly.

**Size**
- At most **400 lines of code per `.rs` file**, not counting the `#[cfg(test)]` module (kept at the end of the file).
  Split into a module folder (`foo.rs` plus `foo/bar.rs`) before reaching it. The `style-check` hook flags it.
- Functions over 60 lines fail `clippy::too_many_lines` (threshold in `clippy.toml`): extract helpers.

**Modules and tests**
- One concept per module; `pub(crate)` by default, `pub` only for what tests or `main` need. `mod.rs`-free layout.
- Unit tests in `#[cfg(test)] mod tests` beside the code; HTTP tests in `tests/` via `tower::ServiceExt::oneshot`.
- Doc comment (`///`) on every `pub` item that isn't self-evident; say what errors it returns.
---
paths:
  - "src/http/**/*.rs"
  - "src/http.rs"
  - "src/lib.rs"
  - "tests/**/*.rs"
---
# axum 0.8 rules

- Path params use `/{id}` and `/{*rest}`. The old `/:id` syn
... [3145 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n migrations/*.sql src/domain.rs src/domain/skill.rs src/domain/profile.rs src/domain/profile/value.rs",
  "description": "Read migration and domain"
}
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/store.rs src/store/skills.rs src/store/profiles.rs src/error.rs src/lib.rs src/main.rs",
  "description": "Read store, error, lib, main"
}
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/http.rs src/http/api.rs src/http/extract.rs src/http/pages.rs src/http/views.rs",
  "description": "Read http layer"
}
```

**Result:**

```
<persisted-output>
Output too large (32.5KB). Full output saved to: ~\.claude\projects\<project-folder>\<id>\tool-results\bz02fafyd.txt

Preview (first 2KB):
     1	-- Skills (graph and custom), profiles, the skills a profile has, and the goal's target skills.
     2	-- Foreign keys are enforced by sqlx; each foreign-key column has an index (SQLite adds none).
     3	
     4	CREATE TABLE skills (
     5	    id        INTEGER PRIMARY KEY,
     6	    name      TEXT    NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
     7	    parent_id INTEGER REFERENCES skills (id),
     8	    source    TEXT    NOT NULL CHECK (source IN ('graph', 'custom'))
     9	) STRICT;
    10	
    11	CREATE INDEX skills_parent_id ON skills (parent_id);
    12	
    13	CREATE TABLE profiles (
    14	    id               INTEGER PRIMARY KEY,
    15	    name             TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    16	    years_experience INTEGER NOT NULL CHECK (years_experience BETWEEN 0 AND 60),
    17	    goal_kind        TEXT    NOT NULL CHECK (goal_kind IN ('role', 'project', 'stack')),
    18	    goal_title       TEXT    NOT NULL CHECK (length(trim(goal_title)) > 0),
    19	    created_at       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    20	) STRICT;
    21	
    22	CREATE TABLE profile_skills (
    23	    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    24	    skill_id   INTEGER NOT NULL REFERENCES skills (id),
    25	    level      INTEGER NOT NULL CHECK (level BETWEEN 1 AND 5),
    26	    years      INTEGER NOT NULL CHECK (years BETWEEN 0 AND 60),
    27	    PRIMARY KEY (profile_id, skill_id)
    28	) STRICT;
    29	
    30	CREATE INDEX profile_skills_skill_id ON profile_skills (skill_id);
    31	
    32	CREATE TABLE goal_targets (
    33	    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    34	    skill_id   INTEGER NOT NULL REFERENCES skills (id),
    35	    position   INTEGER NOT NULL CHECK (position >= 0),
    36	    PRIMARY KEY (profile_id, skill_id),
    37	    UNIQUE (profile_id, position)
    38	) STRICT;
    39	
...
</persisted-output>
```

**Result:**

```
1	//! Persistence in SQLite through sqlx (decision D5).
     2	//!
     3	//! The store exposes plain `async fn`s that take a pool or a connection; there are no
     4	//! repository traits (decision D3). Rows are converted into domain types at this boundary,
     5	//! so nothing outside `store` sees a sqlx type.
     6	
     7	pub mod profiles;
     8	pub mod skills;
     9	
    10	use std::{fmt::Display, str::FromStr, time::Duration};
    11	
    12	use sqlx::{
    13	    migrate::{MigrateError, Migrator},
    14	    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions},
    15	};
    16	use thiserror::Error;
    17	
    18	/// The migrations in `migrations/`, embedded at compile time.
    19	static MIGRATOR: Migrator = sqlx::migrate!();
    20	
    21	const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
    22	const MAX_FILE_CONNECTIONS: u32 = 5;
    23	
    24	/// A persistence failure. None of these are the user's fault (HTTP 500).
    25	#[derive(Debug, Error)]
    26	pub enum StoreError {
    27	    #[error("database error")]
    28	    Database(#[from] sqlx::Error),
    29	    #[error("database migration failed")]
    30	    Migrate(#[from] MigrateError),
    31	    #[error("stored data is invalid: {0}")]
    32	    Corrupt(String),
    33	}
    34	
    35	impl StoreError {
    36	    /// Wraps a failed row-to-domain conversion.
    37	    pub(crate) fn corrupt(reason: impl Display) -> Self {
    38	        Self::Corrupt(reason.to_string())
    39	    }
    40	}
    41	
    42	/// Opens the database at `database_url` and brings its schema up to date.
    43	///
    44	/// File databases get WAL journaling, a busy timeout and a small pool. An in-memory
    45	/// database (`sqlite::memory:`) exists only as long as its connection, so it gets exactly
    46	/// one connection that is never recycled. sqlx enables foreign keys by default; this keeps
    47	/// them on explicitly.
    48	///
    49	/// # Errors
    50	/// Returns [`StoreError`] if the URL is invalid, the file can't be opened, or a migration fails.
    51	pub async fn connect(database_url: &str) -> Result<SqlitePool, StoreError> {
    52	    let options = SqliteConnectOptions::from_str(database_url)?
    53	        .create_if_missing(true)
    54	        .journal_mode(SqliteJournalMode::Wal)
    55	        .busy_timeout(BUSY_TIMEOUT)
    56	        .foreign_keys(true);
    57	
    58	    let pool_options = if is_in_memory(database_url) {
    59	        SqlitePoolOptions::new()
    60	            .max_connections(1)
    61	            .idle_timeout(None)
    62	            .max_lifetime(None)
    63	    } else {
    64	        SqlitePoolOptions::new().max_connections(MAX_FILE_CONNECTIONS)
    65	    };
    66	
    67	    let pool = pool_options.connect_with(options).await?;
    68	    MIGRATOR.run(&pool).await?;
    69	    Ok(pool)
    70	}
    71	
    72	fn is_in_memory(database_url: &str) -> bool {
    73	    database_url.contains(":memory:") || da
... [25131 more characters not shown]
```

**Result:**

```
1	//! The HTTP layer: thin axum handlers for the JSON API and the HTML pages.
     2	//!
     3	//! Handlers parse input, call `store` (and later `domain` and `advisor`), and render.
     4	//! They hold no business rules.
     5	
     6	mod api;
     7	mod extract;
     8	mod pages;
     9	mod views;
    10	
    11	use std::time::Duration;
    12	
    13	use axum::{Json, Router, http::StatusCode, routing::get};
    14	use serde::Serialize;
    15	use tower_http::{timeout::TimeoutLayer, trace::TraceLayer};
    16	
    17	use crate::AppState;
    18	
    19	/// Requests taking longer than this get a 408.
    20	const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
    21	
    22	pub(crate) fn router() -> Router<AppState> {
    23	    Router::new()
    24	        .route("/health", get(health))
    25	        .merge(api::router())
    26	        .merge(pages::router())
    27	        .layer((
    28	            TraceLayer::new_for_http(),
    29	            TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, REQUEST_TIMEOUT),
    30	        ))
    31	}
    32	
    33	#[derive(Serialize)]
    34	struct Health {
    35	    status: &'static str,
    36	    version: &'static str,
    37	}
    38	
    39	async fn health() -> Json<Health> {
    40	    Json(Health {
    41	        status: "ok",
    42	        version: env!("CARGO_PKG_VERSION"),
    43	    })
    44	}
    45	//! The JSON API under `/api`.
    46	
    47	use axum::{
    48	    Json, Router,
    49	    extract::State,
    50	    http::{StatusCode, header},
    51	    response::IntoResponse,
    52	    routing::get,
    53	};
    54	
    55	use super::extract::{ApiJson, ApiPath};
    56	use crate::{
    57	    AppState,
    58	    domain::{
    59	        profile::{NewProfile, Profile, ProfileId, ProfileSummary},
    60	        skill::Skill,
    61	    },
    62	    error::AppError,
    63	    store,
    64	};
    65	
    66	pub(crate) fn router() -> Router<AppState> {
    67	    Router::new()
    68	        .route("/api/skills", get(list_skills))
    69	        .route("/api/profiles", get(list_profiles).post(create_profile))
    70	        .route("/api/profiles/{id}", get(get_profile))
    71	}
    72	
    73	/// `GET /api/skills`: every graph and custom skill, by name.
    74	async fn list_skills(State(state): State<AppState>) -> Result<Json<Vec<Skill>>, AppError> {
    75	    Ok(Json(store::skills::list(state.pool()).await?))
    76	}
    77	
    78	/// `GET /api/profiles`: every profile in short form.
    79	async fn list_profiles(
    80	    State(state): State<AppState>,
    81	) -> Result<Json<Vec<ProfileSummary>>, AppError> {
    82	    Ok(Json(store::profiles::list(state.pool()).await?))
    83	}
    84	
    85	/// `POST /api/profiles`: creates a profile; `201 Created` with a `Location` header.
    86	async fn create_profile(
    87	    State(state): State<AppState>,
    88	    ApiJson(new): ApiJson<NewProfile>,
    89	) -> Result<impl IntoResponse, AppError> {
    90	   
... [21249 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\.claude\\projects\\<project-folder>\\<id>\\tool-results\\bz02fafyd.txt",
  "offset": 40
}
```

**Result:**

```
40	    40	CREATE INDEX goal_targets_skill_id ON goal_targets (skill_id);
41	    41	//! The pure domain model: types and rules with no I/O and no web or database types.
42	    42	//!
43	    43	//! Everything here is deterministic and unit-tested. The `store`, `http` and `advisor`
44	    44	//! modules depend on this module, never the other way round.
45	    45	
46	    46	pub mod profile;
47	    47	pub mod skill;
48	    48	//! Skills and the skill graph loaded from `skills.json`.
49	    49	
50	    50	use std::{
51	    51	    collections::{BTreeMap, HashMap},
52	    52	    fmt,
53	    53	    str::FromStr,
54	    54	};
55	    55	
56	    56	use serde::{Deserialize, Serialize};
57	    57	use thiserror::Error;
58	    58	
59	    59	/// Identifier of a skill: taken from `skills.json` for graph skills, assigned by the store for custom ones.
60	    60	#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
61	    61	#[serde(transparent)]
62	    62	pub struct SkillId(i64);
63	    63	
64	    64	impl SkillId {
65	    65	    pub const fn new(raw: i64) -> Self {
66	    66	        Self(raw)
67	    67	    }
68	    68	
69	    69	    pub const fn get(self) -> i64 {
70	    70	        self.0
71	    71	    }
72	    72	}
73	    73	
74	    74	impl fmt::Display for SkillId {
75	    75	    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
76	    76	        self.0.fmt(f)
77	    77	    }
78	    78	}
79	    79	
80	    80	/// Where a skill comes from.
81	    81	#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
82	    82	#[serde(rename_all = "lowercase")]
83	    83	pub enum SkillSource {
84	    84	    /// Listed in `skills.json`.
85	    85	    Graph,
86	    86	    /// Added by a user because the graph doesn't have it (Rust and Elixir, for example).
87	    87	    Custom,
88	    88	}
89	    89	
90	    90	impl SkillSource {
91	    91	    pub const fn as_str(self) -> &'static str {
92	    92	        match self {
93	    93	            Self::Graph => "graph",
94	    94	            Self::Custom => "custom",
95	    95	        }
96	    96	    }
97	    97	}
98	    98	
99	    99	impl fmt::Display for SkillSource {
100	   100	    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
101	   101	        f.write_str(self.as_str())
102	   102	    }
103	   103	}
104	   104	
105	   105	/// A string that names none of an enum's variants.
106	   106	#[derive(Debug, Clone, PartialEq, Eq, Error)]
107	   107	#[error("unknown {kind} {value:?}")]
108	   108	pub struct UnknownVariant {
109	   109	    pub kind: &'static str,
110	   110	    pub value: String,
111	   111	}
112	   112	
113	   113	impl FromStr for SkillSource {
114	   114	    type Err = UnknownVariant;
115	   115	
116	   116	    fn from_str(s: &str) -> Result<Self, Self::Err> {
117	   117	        match s {
118	   118	            "graph" => Ok(Self::Graph),
119	   119	            "custom" => Ok(Self::Custom),
120	   120	            other => Err(UnknownVariant {
121	   
... [31581 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n tests/common/mod.rs tests/profiles_api.rs tests/pages.rs | grep -nE \"fn |status|StatusCode\" ; git diff HEAD --stat; git diff HEAD -- Cargo.toml src/config.rs",
  "description": "Skim tests and diff"
}
```

**Result:**

```
7:     7	    http::{HeaderMap, Request, StatusCode, header},
15:    15	pub fn config(database_url: &str) -> Config {
24:    24	pub async fn app(database_url: &str) -> Router {
29:    29	    pub status: StatusCode,
35:    35	    pub fn json(&self) -> serde_json::Value {
39:    39	    pub fn location(&self) -> &str {
44:    44	pub async fn send(app: &Router, request: Request<Body>) -> TestResponse {
46:    46	    let status = response.status();
50:    50	        status,
56:    56	pub fn get(uri: &str) -> Request<Body> {
60:    60	pub fn post_json(uri: &str, json: &str) -> Request<Body> {
67:    67	pub fn post_form(uri: &str, form: &str) -> Request<Body> {
85:    85	use axum::http::{Request, StatusCode, header};
89:    89	async fn creates_and_reads_a_profile() {
92:    92	    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
96:    96	    assert_eq!(fetched.status, StatusCode::OK);
112:   112	async fn custom_skills_and_profiles_survive_a_restart() {
118:   118	    assert_eq!(created.status, StatusCode::CREATED);
123:   123	    assert_eq!(fetched.status, StatusCode::OK);
136:   136	async fn assert_bad_request(body: &str, expected_message: &str) {
140:   140	        response.status,
141:   141	        StatusCode::BAD_REQUEST,
153:   153	async fn level_7_is_a_bad_request() {
159:   159	async fn unknown_goal_kind_is_a_bad_request() {
165:   165	async fn missing_targets_and_duplicates_are_bad_requests() {
173:   173	async fn unknown_fields_and_malformed_json_are_bad_requests() {
180:   180	async fn a_body_without_json_content_type_is_415() {
187:   187	    assert_eq!(response.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
192:   192	async fn missing_and_malformed_ids() {
195:   195	    assert_eq!(missing.status, StatusCode::NOT_FOUND);
198:   198	    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);
203:   203	async fn lists_graph_skills() {
212:   212	use axum::http::StatusCode;
220:   220	async fn home_shows_the_form_with_graph_skill_suggestions() {
223:   223	    assert_eq!(page.status, StatusCode::OK);
232:   232	async fn submitting_the_form_creates_a_profile_and_redirects() {
235:   235	    assert_eq!(created.status, StatusCode::SEE_OTHER, "{}", created.body);
239:   239	    assert_eq!(page.status, StatusCode::OK);
252:   252	async fn a_bad_form_is_re_rendered_with_the_error() {
256:   256	    assert_eq!(page.status, StatusCode::BAD_REQUEST);
265:   265	async fn unknown_profiles_render_an_html_404() {
268:   268	    assert_eq!(page.status, StatusCode::NOT_FOUND);
warning: in the working copy of '.claude/rules/axum-rules.md', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of '.claude/rules/sqlx-rules.md', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of '.claude/skills/add-migration/SKILL.md', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of '.claude/skills/ship-check/SKILL.md', LF will be replaced by CRLF the n
... [3398 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"skillpath::\" tests/*.rs tests/common/mod.rs; grep -n \"config()\\|\\.graph()\" -r src | head; python -c \"import json;print(max(s['id'] for s in json.load(open('skills.json'))))\"",
  "description": "Check public API usage and max skill id"
}
```

**Result:**

```
tests/common/mod.rs:10:use skillpath::{AppState, Config};
tests/common/mod.rs:25:    skillpath::app(AppState::init(config(database_url)).await.unwrap())
1628
```

**Tool call: `SubagentHandback`**

````
{
  "message": "P1 review (skill profile + persistence). I didn't rerun fmt, clippy or tests; I relied on your report that they pass. I read every file in scope. I found no panics in non-test code and no swallowed errors, and all SQL uses bound parameters. ASCII folding in `name_key` matches SQLite NOCASE, and names are trimmed before they are stored, so there is no mismatch there.\n\n**1. BUG: custom skill ids collide with future graph ids**\n- Location: `src/store/skills.rs:24-30` (`sync_graph`) and `:47-49` (`resolve_or_create`).\n- Custom skills get SQLite's `max(id)+1`. With the current graph that is 1629 and up, because the highest graph id is 1628.\n- If `skills.json` later adds id 1629, `ON CONFLICT (id) DO UPDATE` silently turns the user's custom skill into a different graph skill, and every profile linked to it changes.\n- If `skills.json` later adds \"Rust\" under any new id, the `UNIQUE(name)` violation is not covered by the `ON CONFLICT (id)` clause. `AppState::init` then fails on every start.\n- This breaks the \"custom skills survive a restart\" promise.\n- Fix: keep the two id spaces apart, either with a separate table or a reserved range (e.g. custom ids start at `1_000_000` through `MAX(id, 999_999)+1` on insert). Handle a name collision explicitly, e.g. promote the custom row with `UPDATE skills SET source='graph', id=? WHERE name=?` before the upsert. Add a test.\n\n**2. BUG (minor): blank skill name with a filled level is silently dropped**\n- Location: `src/http/pages.rs:69-70`.\n- A form row with level/years filled but an empty skill name disappears without any message.\n- Fix: return `ProfileError::Empty { field: \"skill name\" }` when `level` or `years` is non-blank and the name is blank.\n\n**3. BUG (minor): wrong error message for out-of-range numbers**\n- Location: `src/http/pages.rs:85-90`.\n- `\"300\"` or `\"-1\"` for level/years fails the `u8` parse and reports \"must be a whole number\". The user should see the range error.\n- Fix: parse as `i64` first, then `u8::try_from(n).map_or(Err(LevelOutOfRange..), ...)`, or add a `ProfileError::OutOfRange { field, value: i64 }`.\n\n**4. IDIOM: `StoreError::Corrupt(String)` loses the source chain**\n- Location: `src/store.rs:31-39`.\n- `corrupt(impl Display)` turns the cause into a string. The project rule asks for `#[source]`.\n- Fix:\n  ```rust\n  #[error(\"stored data is invalid\")]\n  Corrupt(#[source] Box<dyn std::error::Error + Send + Sync>),\n  ```\n  with `fn corrupt(e: impl Into<Box<dyn Error + Send + Sync>>)`.\n\n**5. IDIOM: `AppError::NotFound(String)` is stringly typed**\n- Location: `src/error.rs:16`.\n- Callers build it with `format!(\"profile {id}\")`.\n- Fix: `#[error(\"{entity} {id} not found\")] NotFound { entity: &'static str, id: i64 }`.\n\n**6. IDIOM: everything is `pub`, which hides dead code**\n- Location: `src/lib.rs:8-12`, plus the `pub fn`s in `store/*` and `domain/*`.\n- Integration tests only use `AppState`, `Config` and `app`.\n- `AppState::confi
... [2768 more characters not shown]
````

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
