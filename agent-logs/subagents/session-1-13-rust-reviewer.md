# Session 1, subagent 13: rust-reviewer: Final whole-crate Rust review

### User

Final pre-submission review of the WHOLE crate in ~\Desktop\proxify\skillpath-rs (not a diff: the tree is clean and committed). Do not edit files. Build/test with `export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TARGET_DIR=target/gate` (fmt, clippy -D warnings and 215 tests already pass; don't rerun unless you need to).

The judges score, in order: (1) the five capabilities work, (2) how idiomatic the Rust is, (3) how well the LLM agent feature works, including when an LLM call fails. Read AGENTS.md and .claude/rules/*.md for the house rules.

Look across src/ (domain, advisor, store, http, lib.rs, main.rs, error.rs), migrations/ and tests/ for what a Rust judge would mark down:
- correctness bugs and panics reachable from requests; error handling (typed errors, `#[from]`/`#[source]`, no anyhow outside the edges, lowercase messages)
- invalid states that are representable; stringly-typed values; needless clones/allocations; borrowing in signatures
- API naming (as_/to_/into_, no get_ prefixes), visibility (`pub` vs `pub(crate)`), missing doc comments on pub items or missing `# Errors` sections
- layering violations (domain must be pure; store is the only sqlx; http thin)
- LLM robustness: timeouts, retry rules, validation, logging of secrets/prompts, the fallback being visible
- dead code, duplicated logic, traits without real variation, test gaps for important behavior
- README or docs/system-design.md claims that no longer match the code

Rank findings by severity (critical, high, medium, low, nit) with file:line and a concrete fix. Be concise and skip anything purely cosmetic that clippy/fmt would already catch. End with a short verdict on whether anything must be fixed before submission.

### Agent

I'll start by mapping the crate.

**Tool call: `Bash`**

```
{
  "command": "find src tests migrations -type f | xargs wc -l | sort -n | tail -60; ls .claude/rules docs",
  "description": "List source files with line counts"
}
```

**Result:**

```
12 src/domain.rs
    13 migrations/0005_study_sessions.sql
    16 src/http/extract.rs
    18 tests/health.rs
    33 src/main.rs
    35 src/advisor/rules.rs
    40 migrations/0003_paths_and_progress.sql
    42 migrations/0001_skills_and_profiles.sql
    48 src/http.rs
    71 src/advisor/llm/reply.rs
    71 src/domain/alias.rs
    92 src/store/sessions.rs
    94 tests/common/mod.rs
    96 src/http/views/gap.rs
   110 src/http/views/today.rs
   116 src/http/views/review.rs
   130 src/advisor/review.rs
   130 src/error.rs
   135 src/config.rs
   145 src/advisor/llm/settings.rs
   148 src/advisor.rs
   150 tests/profiles_api.rs
   161 src/lib.rs
   161 src/store.rs
   167 tests/gap_api.rs
   184 src/domain/practice/day.rs
   187 tests/pages.rs
   188 src/store/skills.rs
   190 src/domain/path/diff.rs
   195 src/domain/path/steady.rs
   199 src/http/api.rs
   202 tests/practice_api.rs
   209 src/http/pages.rs
   219 src/domain/profile/value.rs
   220 src/http/form.rs
   223 src/advisor/llm.rs
   223 tests/path_api.rs
   237 src/http/views/path.rs
   239 src/store/profiles.rs
   244 src/store/gaps.rs
   267 tests/common/claude.rs
   274 src/domain/path/check.rs
   278 src/domain/path/reorder.rs
   286 src/domain/progress.rs
   286 src/http/views.rs
   289 src/advisor/fallback.rs
   325 src/advisor/llm/review.rs
   328 src/domain/profile.rs
   345 src/advisor/llm/wire.rs
   349 tests/review_api.rs
   372 src/domain/practice.rs
   374 src/domain/skill.rs
   385 tests/advisor_api.rs
   387 src/http/flow.rs
   400 tests/llm_advisor.rs
   406 src/domain/path/plan.rs
   410 src/domain/path.rs
   457 src/domain/gap.rs
   505 src/store/paths.rs
 12133 total
.claude/rules:
axum-rules.md
llm-rules.md
rust-rules.md
sqlx-rules.md
worklog-rules.md
writing-rules.md

docs:
PHASES.md
REQUIREMENTS.md
system-design.md
```

**Tool call: `Bash`**

```
{
  "command": "cat .claude/rules/rust-rules.md .claude/rules/llm-rules.md .claude/rules/axum-rules.md .claude/rules/sqlx-rules.md; cat Cargo.toml",
  "description": "Read house rules and manifest"
}
```

**Tool call: `Bash`**

```
{
  "command": "cat src/lib.rs src/main.rs src/error.rs src/config.rs src/domain.rs src/http.rs src/http/extract.rs",
  "description": "Read top-level modules"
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
  - "src/advisor/**/*.rs"
---
# LLM / agent-feature rules (scored: "how well it works, including when an LLM call fails")

- One trait: `PathAdvisor` with
... [5984 more characters not shown]
```

**Result:**

```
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

use advisor::{FallbackAdvisor, LlmAdvisor};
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
        match (&llm.force_failure, &llm.api_key) {
            (Some(failure), _) => tracing::warn!(?fail
... [14527 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/advisor.rs src/advisor/rules.rs src/advisor/fallback.rs",
  "description": "Read advisor trait, rules, fallback"
}
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/advisor/llm.rs src/advisor/llm/settings.rs src/advisor/llm/reply.rs",
  "description": "Read LLM advisor"
}
```

**Result:**

```
1	//! The agent feature (decision D9): an advisor turns a gap into a planned path.
     2	//!
     3	//! [`PathAdvisor`] has two real implementations. [`LlmAdvisor`] asks Claude to personalize
     4	//! the order, the estimates and the rationales, and to flag steps the developer can skip;
     5	//! it can fail in many ways. [`RuleAdvisor`] applies the deterministic rules (D8) and can't
     6	//! fail. [`FallbackAdvisor`] puts them together so that a request never fails because the
     7	//! LLM did: any [`AdvisorError`] is logged, and the rule plan is used, tagged with the
     8	//! reason so the UI can show it. The same pair reviews the order of a path on request
     9	//! ("Challenge the order", decision D11).
    10	
    11	mod fallback;
    12	mod llm;
    13	mod review;
    14	mod rules;
    15	
    16	use std::future::Future;
    17	
    18	use reqwest::StatusCode;
    19	use thiserror::Error;
    20	
    21	pub use fallback::FallbackAdvisor;
    22	pub use llm::{ApiKey, ForcedFailure, InvalidApiKey, LlmAdvisor, LlmSettings, StopReason};
    23	pub use review::{
    24	    MIN_STEPS_TO_REVIEW, Proposal, Review, ReviewRequest, ReviewViolation, worth_reviewing,
    25	};
    26	pub use rules::RuleAdvisor;
    27	
    28	use crate::domain::{
    29	    gap::Gap,
    30	    path::{self, Advisor, LearningPath, PlanViolation, PlannedStep},
    31	    profile::Profile,
    32	    skill::SkillGraph,
    33	};
    34	
    35	/// The fallback reason when the gap changed while the LLM was planning for the old one.
    36	pub const GAP_CHANGED: &str = "the gap changed while Claude was planning";
    37	
    38	/// What an advisor plans from: the developer, the skill graph, the gap to close and the
    39	/// developer's current path, if any.
    40	#[derive(Debug, Clone, Copy)]
    41	pub struct AdviceRequest<'a> {
    42	    pub graph: &'a SkillGraph,
    43	    pub profile: &'a Profile,
    44	    pub gap: &'a Gap,
    45	    /// The latest version of the path, which a new plan replaces (decision D10).
    46	    pub previous: Option<&'a LearningPath>,
    47	}
    48	
    49	impl<'a> AdviceRequest<'a> {
    50	    /// The previous version's steps whose estimates a new LLM plan keeps where nothing
    51	    /// changed (decision D10): every step but those the rules wrote, whose estimates are
    52	    /// the baseline every request already carries (see [`path::anchor`]).
    53	    pub fn anchor(&self) -> Option<LearningPath> {
    54	        let baseline = path::rule_plan(self.graph, &self.profile.goal, self.gap, None);
    55	        path::anchor(self.previous?, &baseline)
    56	    }
    57	}
    58	
    59	/// A planned path and the advisor that produced it.
    60	#[derive(Debug, Clone, PartialEq, Eq)]
    61	pub struct Advice {
    62	    pub steps: Vec<PlannedStep>,
    63	    pub produced_by: Advisor,
    64	}
    65	
    66	impl Advice {
    67	    /// The rule plan for `request`, produced by the rules with an optional fallback reas
... [16605 more characters not shown]
```

**Result:**

```
1	//! [`LlmAdvisor`]: Claude through the Messages API. Rust has no official Anthropic SDK, so
     2	//! this is raw HTTP with reqwest, following the API's documented error and retry contract:
     3	//! retry only timeouts, dropped connections, 429 and 5xx, honor `retry-after`, and never
     4	//! retry when the reply says `x-should-retry: false`.
     5	
     6	mod reply;
     7	mod review;
     8	mod settings;
     9	mod wire;
    10	
    11	use std::time::Duration;
    12	
    13	use reqwest::{Client, StatusCode, header::HeaderMap};
    14	use serde::Serialize;
    15	use tokio::time::{Instant, sleep};
    16	
    17	pub use reply::StopReason;
    18	pub use settings::{ApiKey, ForcedFailure, InvalidApiKey, LlmSettings};
    19	
    20	use super::{Advice, AdviceRequest, AdvisorError, PathAdvisor, Review, ReviewRequest};
    21	use crate::domain::path::{self, Advisor};
    22	
    23	/// The API version this client speaks (the `anthropic-version` header).
    24	const API_VERSION: &str = "<date>";
    25	/// Opt-in for the server-side refusal fallback the request body asks for.
    26	const FALLBACK_BETA: &str = "server-side-fallback-<date>";
    27	const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
    28	/// A retry needs at least this much budget left after its wait, or it isn't made.
    29	const MIN_ATTEMPT: Duration = Duration::from_secs(2);
    30	/// How much of an error reply body the log keeps.
    31	const ERROR_DETAIL: usize = 500;
    32	
    33	/// Plans paths with Claude. Every failure is an [`AdvisorError`]; wrap it in a
    34	/// [`FallbackAdvisor`](super::FallbackAdvisor) so a failure becomes the rule plan.
    35	#[derive(Debug, Clone)]
    36	pub struct LlmAdvisor {
    37	    client: Client,
    38	    settings: LlmSettings,
    39	}
    40	
    41	/// A failed attempt, and whether (and after how long) to try once more.
    42	struct Failure {
    43	    error: AdvisorError,
    44	    retry_after: Option<Duration>,
    45	}
    46	
    47	impl LlmAdvisor {
    48	    /// An advisor using `settings`.
    49	    ///
    50	    /// # Errors
    51	    /// Returns the [`reqwest::Error`] if the HTTP client (its TLS backend) can't start.
    52	    pub fn new(settings: LlmSettings) -> Result<Self, reqwest::Error> {
    53	        let client = Client::builder()
    54	            .connect_timeout(CONNECT_TIMEOUT)
    55	            .user_agent(concat!("skillpath/", env!("CARGO_PKG_VERSION")))
    56	            .build()?;
    57	        Ok(Self { client, settings })
    58	    }
    59	
    60	    /// Claude's reply text for `body`, or the failure the settings force (dev builds only).
    61	    async fn reply<C: Serialize + Sync>(
    62	        &self,
    63	        body: &wire::MessagesRequest<'_, C>,
    64	    ) -> Result<String, AdvisorError> {
    65	        match self.settings.force_failure {
    66	            Some(ForcedFailure::Timeout) => {
    67	                tracing::info!("forced LLM failure: ti
... [15982 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -rn \"<date>\\|server-side-fallback\\|anthropic-version\\|fallback_model\\|fallback\" --include=*.md --include=*.rs . | grep -v target | head -40",
  "description": "Search for API version evidence"
}
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/advisor/llm/wire.rs",
  "description": "Read wire module"
}
```

**Result:**

```
1	//! The Messages API wire format for path advice: the prompt, the JSON schema Claude's
     2	//! reply must follow (sent as `output_config.format`, so the API enforces it), and the
     3	//! typed parsing of the reply. No I/O here.
     4	
     5	use std::collections::{HashMap, HashSet};
     6	
     7	use serde::{Deserialize, Serialize, Serializer, ser};
     8	use serde_json::{Value, json};
     9	
    10	use crate::{
    11	    advisor::{AdviceRequest, AdvisorError},
    12	    domain::{
    13	        gap::{GapItem, GapReason},
    14	        path::{self, MAX_TEXT, Minutes, ProposedStep},
    15	        profile::{Goal, Profile},
    16	        skill::SkillId,
    17	    },
    18	};
    19	
    20	/// Room for adaptive thinking plus a plan of a few dozen steps; well under the model's cap.
    21	const MAX_TOKENS: u32 = 16_000;
    22	/// Planning a short list is a modest task: low effort keeps an attempt inside its timeout.
    23	const EFFORT: &str = "low";
    24	
    25	/// A reply cut off mid-JSON, for the forced `bad_json` failure (of any request).
    26	pub(super) const TRUNCATED_REPLY: &str = r#"{"steps": [{"skill_id": 1, "minutes": "#;
    27	
    28	const SYSTEM: &str = "\
    29	You plan personal learning paths for software developers. You receive JSON with the \
    30	developer's goal, years of experience, the skills they already know (level 1 to 5) and \
    31	`steps`: the skills they still need, in a valid baseline order, each with a rule-of-thumb \
    32	estimate (`rule_minutes`).
    33	
    34	Return the same steps as a plan for this developer, as JSON with one key, `steps`: an array \
    35	of objects with exactly these keys:
    36	- `skill_id` (integer): a `skill_id` from the input. Include every input step exactly once. \
    37	Never add, drop or repeat a skill.
    38	- `minutes` (integer, 30 to 6000): realistic focused study time for this developer to become \
    39	productive in the skill. Adjust the baseline for what they already know.
    40	- `rationale` (string, one or two sentences, under 300 characters): addressed to the \
    41	developer as \"you\"; say why the step is here and why the estimate fits them.
    42	- `skip_reason` (string or null): only when the developer can likely skip or skim the step \
    43	because a skill they know transfers; name that skill. Otherwise null.
    44	
    45	Order: a step must come after every `skill_id` in its `after` list. Within that rule, order \
    46	for the shortest route to the goal, building on what the developer knows.
    47	
    48	Some steps have `previous`: the step's position and estimate in the plan you made for this \
    49	developer last time, which they track their progress against. Keep that estimate, and the \
    50	relative order of those steps, unless something in the input that bears on the step changed \
    51	(for example a new step it builds on, or a new known skill that transfers).";
    52	
    53	/// The request body for one call; `
... [10616 more characters not shown]
```

**Result:**

```
./.claude/rules/llm-rules.md:8:  `review` (argue about the order, at most one checked move) with the same fallback rules.
./.claude/rules/llm-rules.md:24:- Test the fallback without the network: a stub advisor that returns each error variant, and an assertion that the rule path is used.
./.claude/rules/llm-rules.md:25:- Make failure demoable: `SKILLPATH_FORCE_LLM_FAILURE=timeout|bad_json` (dev only) to show the fallback on video.
./AGENTS.md:39:- Agent feature: `PathAdvisor` trait, with `LlmAdvisor` (Claude) and `RuleAdvisor` (deterministic fallback). The UI
./docs/PHASES.md:50:- `PathAdvisor`, `LlmAdvisor` (Claude Messages API) and `RuleAdvisor`, plus the fallback wrapper. Timeout, one retry,
./docs/PHASES.md:55:- Done: D9. Claude plans through structured JSON output, checked against the gap; the fallback, retry and timeout
./docs/PHASES.md:71:  capabilities plus the LLM failure fallback. Public repo. Submission form filled in.
./docs/REQUIREMENTS.md:29:3. **How well the agent feature works, including when an LLM call fails.** The fallback must be visible in the demo.
./docs/system-design.md:22:| `advisor` | `PathAdvisor` trait, `LlmAdvisor`, `RuleAdvisor`, fallback wrapper | yes (LLM) |
./docs/system-design.md:61:paths           id PK, profile_id → profiles, version, advisor CHECK(llm|rules), fallback_reason NULL,
./docs/system-design.md:95:- Request: raw HTTP to the Messages API (no official Rust SDK), `anthropic-version: <date>`, model
./docs/system-design.md:96:  `claude-opus-5-5` at low effort, the reply schema in `output_config.format`, and server-side refusal fallbacks.
./docs/system-design.md:110:- Visibility: `paths.advisor` and `fallback_reason` are stored. The UI shows a badge ("Claude" or "Rules: <reason>")
./docs/system-design.md:115:- Tests: a stub per error variant for the fallback, and the real `LlmAdvisor` against a scripted local Messages API
./docs/system-design.md:124:  fallback version can hold both. The prompt shows each anchored step's previous position and minutes, and after
./docs/system-design.md:126:  hint unchanged. The rules' `rule_replan` keeps the previous order and every step still in the gap, so a fallback
./docs/system-design.md:127:  never swaps Claude's estimates for defaults; `next_version` saves no fallback whose steps are all the same.
./README.md:13:> advisor with its rule fallback (P4) and two extensions (P6) work end to end in the UI and the API, run live against
./README.md:25:| 5 | Agent feature: Claude personalizes the path, with a rule-based fallback | `/profiles/{id}` (advisor badge, skip hints) | `POST /api/profiles/{id}/path` (`produced_by`, `skip_reason`) | done |
./README.md:199:and estimate only new skills, and a fallback with the same steps saves no version, so a failed rebuild of an
./src/advisor/llm/settings.rs:50:/// fallback on demand.
./src/advisor/llm/settings.rs:96:    /// request timeout, so the fallback always answers in time.
./src/advisor/llm/wire.rs:61:    /// Server-side refus
... [1559 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/advisor/review.rs src/advisor/llm/review.rs | head -330",
  "description": "Read review modules"
}
```

**Result:**

```
1	//! "Challenge the order" (decision D11): an advisor argues about the order of a path. The
     2	//! LLM either defends the current order or argues for one move, which is checked like
     3	//! any move ([`StepMove::apply`]) before the developer sees it. The rules always defend
     4	//! the order: it is theirs, or a valid one they can't improve on.
     5	
     6	use serde::Serialize;
     7	use thiserror::Error;
     8	
     9	use crate::domain::{
    10	    path::{Advisor, LearningPath, MAX_TEXT, MoveError, StepMove},
    11	    profile::Profile,
    12	    skill::{Skill, SkillGraph, SkillId},
    13	};
    14	
    15	/// What a review looks at: the developer and their current path.
    16	#[derive(Debug, Clone, Copy)]
    17	pub struct ReviewRequest<'a> {
    18	    pub graph: &'a SkillGraph,
    19	    pub profile: &'a Profile,
    20	    pub path: &'a LearningPath,
    21	}
    22	
    23	/// The fewest steps still to do that leave an order to argue about.
    24	pub const MIN_STEPS_TO_REVIEW: usize = 2;
    25	
    26	/// Whether `path` has an order worth arguing about (two or more steps still to do).
    27	pub fn worth_reviewing(path: &LearningPath) -> bool {
    28	    path.steps_to_do() >= MIN_STEPS_TO_REVIEW
    29	}
    30	
    31	/// An argument about the order of a path, with at most one proposed move.
    32	#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    33	pub struct Review {
    34	    /// Addressed to the developer: why the order works, or why the move beats it.
    35	    pub argument: String,
    36	    /// The move argued for, already checked against the path; `None` defends the order.
    37	    pub proposal: Option<Proposal>,
    38	    pub produced_by: Advisor,
    39	}
    40	
    41	/// A checked move: `skill` right before `before`, or last when `before` is `None`.
    42	#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
    43	pub struct Proposal {
    44	    pub skill: Skill,
    45	    pub before: Option<Skill>,
    46	}
    47	
    48	impl Proposal {
    49	    /// The move to send back when the developer accepts it.
    50	    pub fn as_move(&self) -> StepMove {
    51	        StepMove {
    52	            skill: self.skill.id,
    53	            before: self.before.as_ref().map(|skill| skill.id),
    54	        }
    55	    }
    56	}
    57	
    58	/// Why an LLM review was rejected.
    59	#[derive(Debug, Clone, PartialEq, Eq, Error)]
    60	pub enum ReviewViolation {
    61	    #[error("the argument is blank or over {MAX_TEXT} characters")]
    62	    Argument,
    63	    #[error("it proposed a move without naming the step")]
    64	    NoStep,
    65	    #[error("it proposed a move that changes nothing")]
    66	    NoChange,
    67	    #[error(transparent)]
    68	    Move(#[from] MoveError),
    69	}
    70	
    71	impl Review {
    72	    /// The rules' review of `request.path`, with an optional fallback reason.
    73	    pub fn rules(request: &ReviewRequest<'_>, reason: Option<String>) -> Self
... [10390 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"MAX_TEXT\" -r src | head; awk '/#\\[cfg\\(test\\)\\]/{exit} {print FILENAME\":\"FNR\": \"$0}' src/domain/path.rs",
  "description": "Read domain path module"
}
```

**Result:**

```
src/advisor/llm/review.rs:277:        let too_long = "a".repeat(crate::domain::path::MAX_TEXT + 1);
src/advisor/llm/wire.rs:14:        path::{self, MAX_TEXT, Minutes, ProposedStep},
src/advisor/llm/wire.rs:345:const _: () = assert!(Minutes::MIN == 30 && Minutes::MAX == 6_000 && MAX_TEXT >= 300);
src/advisor/review.rs:10:    path::{Advisor, LearningPath, MAX_TEXT, MoveError, StepMove},
src/advisor/review.rs:61:    #[error("the argument is blank or over {MAX_TEXT} characters")]
src/advisor/review.rs:98:        if argument.is_empty() || argument.chars().count() > MAX_TEXT {
src/domain/path/check.rs:18:pub const MAX_TEXT: usize = 400;
src/domain/path/check.rs:44:    #[error("{0} has a text over {MAX_TEXT} characters")]
src/domain/path/check.rs:113:    } else if trimmed.chars().count() > MAX_TEXT {
src/domain/path/check.rs:262:        long.skip_reason = Some("x".repeat(MAX_TEXT + 1));
src/domain/path.rs:1: //! Learning paths: ordered steps with time estimates, versioned, with per-step progress
src/domain/path.rs:2: //! (decision D8).
src/domain/path.rs:3: //!
src/domain/path.rs:4: //! A path is never edited into a different plan: a new plan becomes version N+1, and step
src/domain/path.rs:5: //! statuses carry over by skill (from any earlier version, so progress on a skill that left
src/domain/path.rs:6: //! the path and came back is kept). Only the statuses of the latest version change.
src/domain/path.rs:7: 
src/domain/path.rs:8: mod check;
src/domain/path.rs:9: mod diff;
src/domain/path.rs:10: mod plan;
src/domain/path.rs:11: mod reorder;
src/domain/path.rs:12: mod steady;
src/domain/path.rs:13: 
src/domain/path.rs:14: use std::{collections::HashMap, fmt, str::FromStr};
src/domain/path.rs:15: 
src/domain/path.rs:16: use serde::{Deserialize, Serialize};
src/domain/path.rs:17: use thiserror::Error;
src/domain/path.rs:18: 
src/domain/path.rs:19: pub use check::{MAX_TEXT, PlanViolation, ProposedStep, check_plan};
src/domain/path.rs:20: pub use diff::{PathDiff, Reestimate};
src/domain/path.rs:21: pub use plan::{estimate, prerequisite_order, rule_plan, rule_replan};
src/domain/path.rs:22: pub use reorder::{MoveError, StepMove};
src/domain/path.rs:23: pub use steady::{DEADBAND_PERCENT, anchor, steady};
src/domain/path.rs:24: 
src/domain/path.rs:25: use super::skill::{Skill, SkillId, UnknownVariant};
src/domain/path.rs:26: 
src/domain/path.rs:27: /// A value a path can't hold.
src/domain/path.rs:28: #[derive(Debug, Clone, PartialEq, Eq, Error)]
src/domain/path.rs:29: pub enum PathError {
src/domain/path.rs:30:     #[error("an estimate must be {min} to {max} minutes, got {0}", min = Minutes::MIN, max = Minutes::MAX)]
src/domain/path.rs:31:     MinutesOutOfRange(u32),
src/domain/path.rs:32:     #[error("version must be 1 or more, got {0}")]
src/domain/path.rs:33:     BadVersion(i64),
src/domain/path.rs:34: }
src/domain/path.rs:35: 
src/domain/path.rs:36: /// Minutes of focused study for one step: 30 (one session) to 6,000 (100 hours).
src/domain/path.rs:37: 
... [15009 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/store.rs; awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/store/paths.rs",
  "description": "Read store root and paths"
}
```

**Result:**

```
1	//! Persistence in SQLite through sqlx (decision D5).
     2	//!
     3	//! The store exposes plain `async fn`s that take a pool (reads, self-contained writes) or a
     4	//! [`WriteTx`] (writes that must commit together); there are no repository traits
     5	//! (decision D3). Rows are converted into domain types at this boundary, so nothing
     6	//! outside `store` sees a sqlx type.
     7	
     8	pub mod gaps;
     9	pub mod paths;
    10	pub mod profiles;
    11	pub mod sessions;
    12	pub mod skills;
    13	
    14	use std::{error::Error as StdError, str::FromStr, time::Duration};
    15	
    16	use sqlx::{
    17	    Sqlite, SqliteConnection, Transaction,
    18	    migrate::{MigrateError, Migrator},
    19	    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions},
    20	};
    21	use thiserror::Error;
    22	
    23	/// The migrations in `migrations/`, embedded at compile time.
    24	static MIGRATOR: Migrator = sqlx::migrate!();
    25	
    26	const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
    27	const MAX_FILE_CONNECTIONS: u32 = 5;
    28	
    29	/// A persistence failure. None of these are the user's fault (HTTP 500).
    30	#[derive(Debug, Error)]
    31	pub enum StoreError {
    32	    #[error("database error")]
    33	    Database(#[from] sqlx::Error),
    34	    #[error("database migration failed")]
    35	    Migrate(#[from] MigrateError),
    36	    #[error("stored data is invalid")]
    37	    Corrupt(#[source] Box<dyn StdError + Send + Sync>),
    38	}
    39	
    40	impl StoreError {
    41	    /// Wraps a failed row-to-domain conversion, keeping its cause as the error source.
    42	    pub(crate) fn corrupt(cause: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
    43	        Self::Corrupt(cause.into())
    44	    }
    45	}
    46	
    47	/// A write transaction that reads and writes as one unit, for flows such as "change the
    48	/// gap, then save the replanned path". It starts with `BEGIN IMMEDIATE`, so it takes
    49	/// SQLite's write lock up front and waits on the busy timeout instead of failing when a
    50	/// deferred read tries to upgrade. Dropping it without [`WriteTx::commit`] rolls it back.
    51	///
    52	/// While it is open, use only this transaction: an in-memory database has one connection.
    53	pub struct WriteTx(Transaction<'static, Sqlite>);
    54	
    55	impl WriteTx {
    56	    /// Starts a write transaction.
    57	    ///
    58	    /// # Errors
    59	    /// Returns [`StoreError`] if no connection is available or the lock can't be taken.
    60	    pub async fn begin(pool: &SqlitePool) -> Result<Self, StoreError> {
    61	        Ok(Self(pool.begin_with("BEGIN IMMEDIATE").await?))
    62	    }
    63	
    64	    /// Commits every write made through this transaction.
    65	    ///
    66	    /// # Errors
    67	    /// Returns [`StoreError`] if the commit fails; nothing is wr
... [16457 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/http/flow.rs",
  "description": "Read HTTP flow"
}
```

**Result:**

```
1	//! The request flows the JSON API and the HTML pages share: load from `store`, compute
     2	//! with `domain`, write back. Each returns [`AppError`], so both front ends map errors the
     3	//! same way.
     4	//!
     5	//! Writes go through a [`WriteTx`], and inside one a flow uses only that transaction. The
     6	//! path advisor (an LLM call that can take seconds) never runs inside one, so it never
     7	//! holds SQLite's write lock (decision D9): a flow reads the gap, asks the advisor, then
     8	//! saves in a short transaction that checks the gap is still the one advised on. A gap
     9	//! change commits first and the replan follows; the path is derived from the gap, so if
    10	//! the replan fails (or the client goes away mid-call), the next build catches it up.
    11	
    12	use anyhow::anyhow;
    13	
    14	use crate::{
    15	    AppState,
    16	    advisor::{AdviceRequest, Review, ReviewRequest},
    17	    domain::{
    18	        gap::{self, Gap},
    19	        path::{LearningPath, StepMove, StepStatus},
    20	        practice::{Day, StudyMinutes, StudySession, Today},
    21	        profile::{Profile, ProfileId, SkillName},
    22	        progress::PathReport,
    23	        skill::{Skill, SkillId},
    24	    },
    25	    error::AppError,
    26	    store::{self, WriteTx, paths::StatusChange},
    27	};
    28	
    29	/// How many recent events a path report includes.
    30	const HISTORY: u32 = 8;
    31	
    32	/// Everything the profile page shows.
    33	pub(super) struct ProfilePage {
    34	    pub profile: Profile,
    35	    pub gap: Gap,
    36	    pub report: Option<PathReport>,
    37	    /// Today's practice plan; `None` before the first path.
    38	    pub today: Option<Today>,
    39	    /// Every skill, for the name suggestions.
    40	    pub skills: Vec<Skill>,
    41	}
    42	
    43	/// The outcome of [`build_path`].
    44	pub(super) enum Built {
    45	    /// The plan differed (or there was no path), so a new version was saved.
    46	    Created(PathReport),
    47	    /// The plan equals the latest version; nothing was saved.
    48	    Unchanged(PathReport),
    49	}
    50	
    51	/// Loads a profile.
    52	///
    53	/// # Errors
    54	/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
    55	pub(super) async fn find_profile(state: &AppState, id: ProfileId) -> Result<Profile, AppError> {
    56	    store::profiles::find(state.pool(), id)
    57	        .await?
    58	        .ok_or(AppError::NotFound {
    59	            entity: "profile",
    60	            id: id.get(),
    61	        })
    62	}
    63	
    64	/// Loads a profile and computes its gap.
    65	///
    66	/// # Errors
    67	/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
    68	pub(super) async fn profile_with_gap(
    69	    state: &AppState,
    
... [14596 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/http/api.rs src/http/pages.rs",
  "description": "Read API and page handlers"
}
```

**Result:**

```
1	//! The JSON API under `/api`.
     2	
     3	use axum::{
     4	    Json, Router,
     5	    extract::State,
     6	    http::{StatusCode, header},
     7	    response::IntoResponse,
     8	    routing::{delete, get, post, put},
     9	};
    10	
    11	use super::{
    12	    extract::{ApiJson, ApiPath},
    13	    flow,
    14	};
    15	use crate::{
    16	    AppState,
    17	    advisor::Review,
    18	    domain::{
    19	        gap::{Gap, NewGapSkill},
    20	        path::{StepMove, StepUpdate},
    21	        practice::{NewSession, Today},
    22	        profile::{NewProfile, Profile, ProfileId, ProfileSummary},
    23	        progress::PathReport,
    24	        skill::{Skill, SkillId},
    25	    },
    26	    error::AppError,
    27	    store,
    28	};
    29	
    30	pub(crate) fn router() -> Router<AppState> {
    31	    Router::new()
    32	        .route("/api/skills", get(list_skills))
    33	        .route("/api/profiles", get(list_profiles).post(create_profile))
    34	        .route("/api/profiles/{id}", get(get_profile))
    35	        .route("/api/profiles/{id}/gap", get(get_gap))
    36	        .route("/api/profiles/{id}/gap/skills", post(add_gap_skill))
    37	        .route(
    38	            "/api/profiles/{id}/gap/skills/{skill_id}",
    39	            delete(remove_gap_skill),
    40	        )
    41	        .route("/api/profiles/{id}/path", get(get_path).post(build_path))
    42	        .route(
    43	            "/api/profiles/{id}/path/steps/{skill_id}",
    44	            put(set_step_status),
    45	        )
    46	        .route("/api/profiles/{id}/path/review", post(review_path))
    47	        .route("/api/profiles/{id}/path/moves", post(move_step))
    48	        .route("/api/profiles/{id}/today", get(get_today))
    49	        .route("/api/profiles/{id}/sessions", post(log_session))
    50	}
    51	
    52	/// `GET /api/skills`: every graph and custom skill, by name.
    53	async fn list_skills(State(state): State<AppState>) -> Result<Json<Vec<Skill>>, AppError> {
    54	    Ok(Json(store::skills::list(state.pool()).await?))
    55	}
    56	
    57	/// `GET /api/profiles`: every profile in short form.
    58	async fn list_profiles(
    59	    State(state): State<AppState>,
    60	) -> Result<Json<Vec<ProfileSummary>>, AppError> {
    61	    Ok(Json(store::profiles::list(state.pool()).await?))
    62	}
    63	
    64	/// `POST /api/profiles`: creates a profile; `201 Created` with a `Location` header.
    65	async fn create_profile(
    66	    State(state): State<AppState>,
    67	    ApiJson(new): ApiJson<NewProfile>,
    68	) -> Result<impl IntoResponse, AppError> {
    69	    let profile = store::profiles::create(state.pool(), &new).await?;
    70	    let location = format!("/api/profiles/{}", profile.id);
    71	    Ok((
    72	        StatusCode::CREATED,
    73	        [(header::LOCATION, location)],
    74	        Json(profile)
... [14352 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "awk '/#\\[cfg\\(test\\)\\]/{exit} {print FILENAME\":\"FNR\": \"$0}' src/store/profiles.rs src/store/gaps.rs src/store/skills.rs src/store/sessions.rs",
  "description": "Read remaining store modules"
}
```

**Result:**

```
src/store/profiles.rs:1: //! The `profiles`, `profile_skills` and `goal_targets` tables.
src/store/profiles.rs:2: 
src/store/profiles.rs:3: use sqlx::{FromRow, SqliteConnection, SqlitePool};
src/store/profiles.rs:4: 
src/store/profiles.rs:5: use super::{
src/store/profiles.rs:6:     StoreError,
src/store/profiles.rs:7:     skills::{SkillRow, resolve_or_create},
src/store/profiles.rs:8: };
src/store/profiles.rs:9: use crate::domain::{
src/store/profiles.rs:10:     profile::{Goal, Level, NewProfile, Profile, ProfileId, ProfileSummary, UserSkill, Years},
src/store/profiles.rs:11:     skill::Skill,
src/store/profiles.rs:12: };
src/store/profiles.rs:13: 
src/store/profiles.rs:14: #[derive(FromRow)]
src/store/profiles.rs:15: struct ProfileRow {
src/store/profiles.rs:16:     id: i64,
src/store/profiles.rs:17:     name: String,
src/store/profiles.rs:18:     years_experience: i64,
src/store/profiles.rs:19:     goal_kind: String,
src/store/profiles.rs:20:     goal_title: String,
src/store/profiles.rs:21: }
src/store/profiles.rs:22: 
src/store/profiles.rs:23: #[derive(FromRow)]
src/store/profiles.rs:24: struct UserSkillRow {
src/store/profiles.rs:25:     #[sqlx(flatten)]
src/store/profiles.rs:26:     skill: SkillRow,
src/store/profiles.rs:27:     level: i64,
src/store/profiles.rs:28:     years: i64,
src/store/profiles.rs:29: }
src/store/profiles.rs:30: 
src/store/profiles.rs:31: fn level(raw: i64) -> Result<Level, StoreError> {
src/store/profiles.rs:32:     let raw = u8::try_from(raw).map_err(StoreError::corrupt)?;
src/store/profiles.rs:33:     Level::try_from(raw).map_err(StoreError::corrupt)
src/store/profiles.rs:34: }
src/store/profiles.rs:35: 
src/store/profiles.rs:36: fn years(raw: i64) -> Result<Years, StoreError> {
src/store/profiles.rs:37:     let raw = u8::try_from(raw).map_err(StoreError::corrupt)?;
src/store/profiles.rs:38:     Years::try_from(raw).map_err(StoreError::corrupt)
src/store/profiles.rs:39: }
src/store/profiles.rs:40: 
src/store/profiles.rs:41: impl TryFrom<UserSkillRow> for UserSkill {
src/store/profiles.rs:42:     type Error = StoreError;
src/store/profiles.rs:43: 
src/store/profiles.rs:44:     fn try_from(row: UserSkillRow) -> Result<Self, Self::Error> {
src/store/profiles.rs:45:         Ok(Self {
src/store/profiles.rs:46:             skill: row.skill.try_into()?,
src/store/profiles.rs:47:             level: level(row.level)?,
src/store/profiles.rs:48:             years: years(row.years)?,
src/store/profiles.rs:49:         })
src/store/profiles.rs:50:     }
src/store/profiles.rs:51: }
src/store/profiles.rs:52: 
src/store/profiles.rs:53: impl TryFrom<ProfileRow> for ProfileSummary {
src/store/profiles.rs:54:     type Error = StoreError;
src/store/profiles.rs:55: 
src/store/profiles.rs:56:     fn try_from(row: ProfileRow) -> Result<Self, Self::Error> {
src/store/profiles.rs:57:         Ok(Self {
src/store/profiles.rs:58:             id: ProfileId::new(row.id),
src/store/profiles.rs:59:             name: row.name,
src/store/profiles.r
... [7501 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "for f in src/store/gaps.rs src/store/skills.rs src/store/sessions.rs; do awk '/#\\[cfg\\(test\\)\\]/{exit} {print FILENAME\":\"FNR\": \"$0}' $f; done",
  "description": "Read gaps, skills, sessions store"
}
```

**Result:**

```
src/store/gaps.rs:1: //! The `gap_overrides` table: the skills a user added to or removed from a profile's gap.
src/store/gaps.rs:2: 
src/store/gaps.rs:3: use sqlx::{FromRow, SqliteConnection, SqlitePool};
src/store/gaps.rs:4: 
src/store/gaps.rs:5: use super::{
src/store/gaps.rs:6:     StoreError, WriteTx,
src/store/gaps.rs:7:     skills::{SkillRow, resolve_or_create},
src/store/gaps.rs:8: };
src/store/gaps.rs:9: use crate::domain::{
src/store/gaps.rs:10:     gap::{GapAction, GapOverride},
src/store/gaps.rs:11:     profile::{ProfileId, SkillName},
src/store/gaps.rs:12:     skill::{Skill, SkillId},
src/store/gaps.rs:13: };
src/store/gaps.rs:14: 
src/store/gaps.rs:15: #[derive(FromRow)]
src/store/gaps.rs:16: struct OverrideRow {
src/store/gaps.rs:17:     #[sqlx(flatten)]
src/store/gaps.rs:18:     skill: SkillRow,
src/store/gaps.rs:19:     action: String,
src/store/gaps.rs:20: }
src/store/gaps.rs:21: 
src/store/gaps.rs:22: impl TryFrom<OverrideRow> for GapOverride {
src/store/gaps.rs:23:     type Error = StoreError;
src/store/gaps.rs:24: 
src/store/gaps.rs:25:     fn try_from(row: OverrideRow) -> Result<Self, Self::Error> {
src/store/gaps.rs:26:         Ok(Self {
src/store/gaps.rs:27:             skill: row.skill.try_into()?,
src/store/gaps.rs:28:             action: row.action.parse().map_err(StoreError::corrupt)?,
src/store/gaps.rs:29:         })
src/store/gaps.rs:30:     }
src/store/gaps.rs:31: }
src/store/gaps.rs:32: 
src/store/gaps.rs:33: /// Every add and remove for `profile`'s gap, ordered by skill name.
src/store/gaps.rs:34: ///
src/store/gaps.rs:35: /// # Errors
src/store/gaps.rs:36: /// Returns [`StoreError`] on any database failure or an invalid stored row.
src/store/gaps.rs:37: pub async fn overrides(
src/store/gaps.rs:38:     pool: &SqlitePool,
src/store/gaps.rs:39:     profile: ProfileId,
src/store/gaps.rs:40: ) -> Result<Vec<GapOverride>, StoreError> {
src/store/gaps.rs:41:     let mut conn = pool.acquire().await?;
src/store/gaps.rs:42:     load(&mut conn, profile).await
src/store/gaps.rs:43: }
src/store/gaps.rs:44: 
src/store/gaps.rs:45: /// [`overrides`], read inside `tx` so a change and the replan that follows see the same gap.
src/store/gaps.rs:46: ///
src/store/gaps.rs:47: /// # Errors
src/store/gaps.rs:48: /// Returns [`StoreError`] on any database failure or an invalid stored row.
src/store/gaps.rs:49: pub async fn overrides_in(
src/store/gaps.rs:50:     tx: &mut WriteTx,
src/store/gaps.rs:51:     profile: ProfileId,
src/store/gaps.rs:52: ) -> Result<Vec<GapOverride>, StoreError> {
src/store/gaps.rs:53:     load(tx.conn(), profile).await
src/store/gaps.rs:54: }
src/store/gaps.rs:55: 
src/store/gaps.rs:56: /// Adds the skill called `name` to `profile`'s gap, resolving aliases and creating a
src/store/gaps.rs:57: /// custom skill for a name nobody used before. Adding a skill the user removed earlier
src/store/gaps.rs:58: /// puts it back. The profile must exist.
src/store/gaps.rs:59: ///
src/store/gaps.rs:60: /// # Errors
src/sto
... [13935 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "ls migrations; cat migrations/*.sql",
  "description": "Read migrations"
}
```

**Result:**

```
0001_skills_and_profiles.sql
0002_gap_overrides.sql
0003_paths_and_progress.sql
0004_step_skip_reason.sql
0005_study_sessions.sql
-- Skills (graph and custom), profiles, the skills a profile has, and the goal's target skills.
-- Foreign keys are enforced by sqlx; each foreign-key column has an index (SQLite adds none).
-- Graph skills keep their ids from skills.json; custom skills get ids from 1000000 up, so the two
-- never collide. ON UPDATE CASCADE lets a custom skill be promoted to a graph id later.

CREATE TABLE skills (
    id        INTEGER PRIMARY KEY,
    name      TEXT    NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    parent_id INTEGER REFERENCES skills (id) ON UPDATE CASCADE,
    source    TEXT    NOT NULL CHECK (source IN ('graph', 'custom'))
) STRICT;

CREATE INDEX skills_parent_id ON skills (parent_id);

CREATE TABLE profiles (
    id               INTEGER PRIMARY KEY,
    name             TEXT    NOT NULL CHECK (length(trim(name)) > 0),
    years_experience INTEGER NOT NULL CHECK (years_experience BETWEEN 0 AND 60),
    goal_kind        TEXT    NOT NULL CHECK (goal_kind IN ('role', 'project', 'stack')),
    goal_title       TEXT    NOT NULL CHECK (length(trim(goal_title)) > 0),
    created_at       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
) STRICT;

CREATE TABLE profile_skills (
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    level      INTEGER NOT NULL CHECK (level BETWEEN 1 AND 5),
    years      INTEGER NOT NULL CHECK (years BETWEEN 0 AND 60),
    PRIMARY KEY (profile_id, skill_id)
) STRICT;

CREATE INDEX profile_skills_skill_id ON profile_skills (skill_id);

CREATE TABLE goal_targets (
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    position   INTEGER NOT NULL CHECK (position >= 0),
    PRIMARY KEY (profile_id, skill_id),
    UNIQUE (profile_id, position)
) STRICT;

CREATE INDEX goal_targets_skill_id ON goal_targets (skill_id);
-- The user's own changes to a profile's gap: 'add' puts a skill in, 'remove' takes one out.
-- One row per profile and skill, so a later change replaces the earlier one (upsert).

CREATE TABLE gap_overrides (
    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    action     TEXT    NOT NULL CHECK (action IN ('add', 'remove')),
    PRIMARY KEY (profile_id, skill_id)
) STRICT;

CREATE INDEX gap_overrides_skill_id ON gap_overrides (skill_id);
-- Learning paths: append-only versions per profile, their ordered steps, and progress events.
-- A new plan is a new version (never an edit of an old one); only step statuses change in place.

CREATE TABLE paths (
    id              INTEGER PRIMARY KEY,
    profile_id      INTEGER NOT NULL REFERENCES profiles (id) ON 
... [2830 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/profile.rs; awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/alias.rs",
  "description": "Read domain profile and alias"
}
```

**Result:**

```
1: //! Skill profiles: the user's skills, experience and goal.
2: //!
3: //! Input types parse into valid values or fail ("parse, don't validate", decision D6): a
4: //! [`NewProfile`] that exists is valid, whether it came from JSON or from the HTML form.
5: 
6: use std::{collections::HashSet, fmt};
7: 
8: use serde::{Deserialize, Serialize};
9: use thiserror::Error;
10: 
11: use super::skill::{Skill, SkillId, UnknownVariant};
12: use value::clean_text;
13: pub use value::{GoalKind, Level, SkillName, Years};
14: 
15: mod value;
16: 
17: /// Most skills one profile may list.
18: pub const MAX_SKILLS: usize = 50;
19: /// Most target skills one goal may list.
20: pub const MAX_TARGETS: usize = 20;
21: const MAX_PROFILE_NAME: usize = 80;
22: const MAX_GOAL_TITLE: usize = 120;
23: 
24: /// Why profile input was rejected. Every variant is the user's mistake (HTTP 400).
25: #[derive(Debug, Clone, PartialEq, Eq, Error)]
26: pub enum ProfileError {
27:     #[error("level must be {min} to {max}, got {0}", min = Level::MIN, max = Level::MAX)]
28:     LevelOutOfRange(u8),
29:     #[error("years must be 0 to {max}, got {0}", max = Years::MAX)]
30:     YearsOutOfRange(u8),
31:     #[error("{field} must not be empty")]
32:     Empty { field: &'static str },
33:     #[error("{field} must be at most {max} characters")]
34:     TooLong { field: &'static str, max: usize },
35:     #[error("the goal needs at least one target skill")]
36:     NoTargets,
37:     #[error("at most {max} {what} are allowed")]
38:     TooMany { what: &'static str, max: usize },
39:     #[error("skill {0:?} is listed more than once")]
40:     DuplicateSkill(String),
41:     #[error("target {0:?} is listed more than once")]
42:     DuplicateTarget(String),
43:     #[error(transparent)]
44:     UnknownGoalKind(#[from] UnknownVariant),
45: }
46: 
47: /// One skill the user already has, as entered.
48: #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
49: #[serde(deny_unknown_fields)]
50: pub struct NewUserSkill {
51:     pub name: SkillName,
52:     pub level: Level,
53:     #[serde(default)]
54:     pub years: Years,
55: }
56: 
57: /// The goal as entered: its kind, a title and the skills it targets.
58: #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
59: #[serde(deny_unknown_fields)]
60: pub struct NewGoal {
61:     pub kind: GoalKind,
62:     pub title: String,
63:     pub targets: Vec<SkillName>,
64: }
65: 
66: /// A valid request to create a profile. Build it with [`NewProfile::new`] or deserialize it.
67: #[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
68: #[serde(try_from = "RawNewProfile")]
69: pub struct NewProfile {
70:     name: String,
71:     years_experience: Years,
72:     goal: NewGoal,
73:     skills: Vec<NewUserSkill>,
74: }
75: 
76: /// The JSON shape of [`NewProfile`] before its cross-field rules are checked.
77: #[derive(Deserialize)]
78: #[serde(deny_unknown_fields)]
79: struct RawNewProfile {
80:     name: String,
81:     years_experience: Years,
82:     goal:
... [6481 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"fn key\\|to_lowercase\\|to_ascii_lowercase\\|fn clean_text\" -A8 src/domain/profile/value.rs | head -50; grep -rn \"pub fn get\\b\\|fn get(\" src --include=*.rs | head -20",
  "description": "Inspect SkillName key and getters"
}
```

**Result:**

```
16:pub(super) fn clean_text(
17-    raw: &str,
18-    field: &'static str,
19-    max: usize,
20-) -> Result<String, ProfileError> {
21-    let text = raw.trim();
22-    if text.is_empty() {
23-        Err(ProfileError::Empty { field })
24-    } else if text.chars().count() > max {
--
115:    pub fn key(&self) -> String {
116-        name_key(alias::canonical(&self.0))
117-    }
118-}
119-
120-impl TryFrom<String> for SkillName {
121-    type Error = ProfileError;
122-
123-    fn try_from(value: String) -> Result<Self, Self::Error> {
src/domain/path.rs:56:    pub const fn get(self) -> u32 {
src/domain/path.rs:87:    pub const fn get(self) -> u32 {
src/domain/practice.rs:39:    pub const fn get(self) -> u32 {
src/domain/profile/value.rs:45:    pub const fn get(self) -> u8 {
src/domain/profile/value.rs:78:    pub const fn get(self) -> u8 {
src/domain/profile.rs:173:    pub const fn get(self) -> i64 {
src/domain/skill.rs:29:    pub const fn get(self) -> i64 {
src/domain/skill.rs:199:    pub fn get(&self, id: SkillId) -> Option<&Skill> {
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"fn name_key\" -A6 src/domain/*.rs src/domain/*/*.rs; awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/skill.rs | sed -n 1,120p",
  "description": "Read name_key and skill module"
}
```

**Result:**

```
src/domain/skill.rs:103:pub fn name_key(name: &str) -> String {
src/domain/skill.rs-104-    name.trim().to_ascii_lowercase()
src/domain/skill.rs-105-}
src/domain/skill.rs-106-
src/domain/skill.rs-107-/// Why `skills.json` could not be turned into a [`SkillGraph`].
src/domain/skill.rs-108-#[derive(Debug, Error)]
src/domain/skill.rs-109-pub enum GraphError {
1: //! Skills and the skill graph loaded from `skills.json`.
2: 
3: use std::{
4:     collections::{BTreeMap, HashMap},
5:     fmt,
6:     str::FromStr,
7: };
8: 
9: use serde::{Deserialize, Serialize};
10: use thiserror::Error;
11: 
12: use super::alias;
13: 
14: /// Identifier of a skill: taken from `skills.json` for graph skills, assigned by the store for custom ones.
15: ///
16: /// The two never collide: graph ids must be below [`SkillId::CUSTOM_START`], and custom ids start there.
17: #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
18: #[serde(transparent)]
19: pub struct SkillId(i64);
20: 
21: impl SkillId {
22:     /// The first id given to a custom skill. Graph ids must be positive and below it.
23:     pub const CUSTOM_START: i64 = 1_000_000;
24: 
25:     pub const fn new(raw: i64) -> Self {
26:         Self(raw)
27:     }
28: 
29:     pub const fn get(self) -> i64 {
30:         self.0
31:     }
32: }
33: 
34: impl fmt::Display for SkillId {
35:     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
36:         self.0.fmt(f)
37:     }
38: }
39: 
40: /// Where a skill comes from.
41: #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
42: #[serde(rename_all = "lowercase")]
43: pub enum SkillSource {
44:     /// Listed in `skills.json`.
45:     Graph,
46:     /// Added by a user because the graph doesn't have it (Rust and Elixir, for example).
47:     Custom,
48: }
49: 
50: impl SkillSource {
51:     pub const fn as_str(self) -> &'static str {
52:         match self {
53:             Self::Graph => "graph",
54:             Self::Custom => "custom",
55:         }
56:     }
57: }
58: 
59: impl fmt::Display for SkillSource {
60:     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
61:         f.write_str(self.as_str())
62:     }
63: }
64: 
65: /// A string that names none of an enum's variants.
66: #[derive(Debug, Clone, PartialEq, Eq, Error)]
67: #[error("unknown {kind} {value:?}, expected {expected}")]
68: pub struct UnknownVariant {
69:     pub kind: &'static str,
70:     pub value: String,
71:     pub expected: &'static str,
72: }
73: 
74: impl FromStr for SkillSource {
75:     type Err = UnknownVariant;
76: 
77:     fn from_str(s: &str) -> Result<Self, Self::Err> {
78:         match s {
79:             "graph" => Ok(Self::Graph),
80:             "custom" => Ok(Self::Custom),
81:             other => Err(UnknownVariant {
82:                 kind: "skill source",
83:                 value: other.to_owned(),
84:                 expected: "graph or custom",
85:             }),
86:         }
87:     }
88: 
... [1314 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -rnE \"use (axum|sqlx|reqwest|tokio)|axum::|sqlx::|reqwest::\" src/domain; echo ---; grep -rnE \"\\.unwrap\\(\\)|\\.expect\\(|panic!|unreachable!|\\[[a-z_0-9]+\\]| as (u8|u16|u32|i32|usize|i64)\\b\" src --include=*.rs | grep -v \"^\\S*:\\s*//\" | awk -F: '{print $1\":\"$2}' | head -80",
  "description": "Check layering and panics"
}
```

**Result:**

```
---
src/advisor/fallback.rs:106
src/advisor/fallback.rs:110
src/advisor/fallback.rs:115
src/advisor/fallback.rs:128
src/advisor/fallback.rs:210
src/advisor/fallback.rs:259
src/advisor/llm/reply.rs:57
src/advisor/llm/review.rs:160
src/advisor/llm/review.rs:183
src/advisor/llm/review.rs:184
src/advisor/llm/review.rs:202
src/advisor/llm/review.rs:216
src/advisor/llm/review.rs:225
src/advisor/llm/review.rs:226
src/advisor/llm/review.rs:227
src/advisor/llm/review.rs:228
src/advisor/llm/review.rs:229
src/advisor/llm/review.rs:230
src/advisor/llm/review.rs:233
src/advisor/llm/review.rs:242
src/advisor/llm/review.rs:253
src/advisor/llm/review.rs:258
src/advisor/llm/review.rs:269
src/advisor/llm/review.rs:305
src/advisor/llm/settings.rs:118
src/advisor/llm/settings.rs:120
src/advisor/llm/settings.rs:126
src/advisor/llm/settings.rs:132
src/advisor/llm/settings.rs:139
src/advisor/review.rs:68
src/advisor.rs:78
src/advisor.rs:97
src/advisor.rs:103
src/config.rs:33
src/config.rs:37
src/config.rs:39
src/config.rs:89
src/config.rs:91
src/config.rs:96
src/config.rs:99
src/config.rs:105
src/config.rs:109
src/config.rs:114
src/config.rs:119
src/config.rs:130
src/domain/alias.rs:54
src/domain/alias.rs:61
src/domain/alias.rs:63
src/domain/gap.rs:216
src/domain/gap.rs:262
src/domain/gap.rs:266
src/domain/gap.rs:292
src/domain/gap.rs:307
src/domain/gap.rs:314
src/domain/gap.rs:315
src/domain/gap.rs:317
src/domain/gap.rs:321
src/domain/gap.rs:331
src/domain/gap.rs:334
src/domain/gap.rs:340
src/domain/gap.rs:343
src/domain/gap.rs:350
src/domain/gap.rs:355
src/domain/gap.rs:361
src/domain/gap.rs:364
src/domain/gap.rs:370
src/domain/gap.rs:371
src/domain/gap.rs:374
src/domain/gap.rs:388
src/domain/gap.rs:391
src/domain/gap.rs:407
src/domain/gap.rs:408
src/domain/gap.rs:409
src/domain/gap.rs:410
src/domain/gap.rs:413
src/domain/gap.rs:421
src/domain/gap.rs:424
src/domain/gap.rs:437
src/domain/gap.rs:440
src/domain/gap.rs:449
```

**Tool call: `Bash`**

```
{
  "command": "for f in $(find src -name '*.rs'); do awk -v F=$f '/#\\[cfg\\(test\\)\\]/{exit} {print F\":\"FNR\": \"$0}' $f; done > ~/AppData/Local/Temp/claude/s/576780156527/scratchpad/nontest.txt; grep -nE \" as (u8|u16|u32|u64|i32|i64|usize|f64|f32)\\b|\\[[a-z_]+\\]|\\[[0-9]+\\]|\\[.*\\.\\.|unreachable!|panic!|todo!|\\.unwrap_or_default\\(\\)|let _ =|\\.ok\\(\\);|\\.clone\\(\\)|to_string\\(\\)|to_owned\\(\\)\" ~/AppData/Local/Temp/claude/s/576780156527/scratchpad/nontest.txt | cut -d: -f2- | grep -v \"//\" | head -80",
  "description": "Scan non-test code for casts, indexing, clones"
}
```

**Result:**

```
src/advisor/fallback.rs:33:                 Advice::rules(request, Some(error.to_string()))
src/advisor/fallback.rs:48:                 Review::rules(request, Some(error.to_string()))
src/advisor/fallback.rs:68:         chain.push(cause.to_string());
src/advisor/llm/settings.rs:68:                 value: other.to_owned(),
src/advisor/llm/settings.rs:104:             endpoint: Self::ENDPOINT.to_owned(),
src/advisor/llm/settings.rs:105:             model: Self::MODEL.to_owned(),
src/advisor/llm/wire.rs:303:         GapReason::Target => "a target skill of the goal".to_owned(),
src/advisor/llm/wire.rs:307:         GapReason::Added => "the developer added it".to_owned(),
src/advisor/llm.rs:72:                 Ok(wire::TRUNCATED_REPLY.to_owned())
src/advisor/llm.rs:135:             .to_owned();
src/advisor/llm.rs:139:             let body = response.text().await.unwrap_or_default();
src/advisor/review.rs:68:     Move(#[from] MoveError),
src/advisor/review.rs:81:             argument: argument.to_owned(),
src/advisor/review.rs:117:             argument: argument.to_owned(),
src/advisor/review.rs:128:         .map(|step| step.skill.clone())
src/advisor.rs:78:     #[must_use]
src/advisor.rs:81:             Advisor::Llm => Some(GAP_CHANGED.to_owned()),
src/advisor.rs:97:     Network(#[source] reqwest::Error),
src/advisor.rs:103:     BadJson(#[source] serde_json::Error),
src/config.rs:33:         #[source]
src/config.rs:37:     InvalidApiKey(#[from] InvalidApiKey),
src/config.rs:39:     InvalidForcedFailure(#[source] UnknownVariant),
src/config.rs:52:         let bind = lookup("BIND_ADDR").unwrap_or_else(|| DEFAULT_BIND_ADDR.to_owned());
src/config.rs:74:             database_url: lookup("DATABASE_URL").unwrap_or_else(|| DEFAULT_DATABASE_URL.to_owned()),
src/domain/gap.rs:56:                 value: other.to_owned(),
src/domain/gap.rs:185:             skill: skill.clone(),
src/domain/gap.rs:216:             None => self.push(skill, GapReason::Foundation { of: vec![of] }),
src/domain/gap.rs:234:         self.items.push((skill.clone(), reason));
src/domain/gap.rs:248:             self.skills.push(user_skill.clone());
src/domain/path/check.rs:75:             return Err(PlanViolation::Duplicate(skill.name.clone()));
src/domain/path/check.rs:83:                 skill: skill.name.clone(),
src/domain/path/check.rs:84:                 prerequisite: prerequisite.name.clone(),
src/domain/path/check.rs:88:             skill: skill.name.clone(),
src/domain/path/check.rs:92:             .ok_or_else(|| PlanViolation::NoRationale(skill.name.clone()))?;
src/domain/path/check.rs:93:         let skip_reason = text(step.skip_reason.unwrap_or_default(), skill)?;
src/domain/path/check.rs:95:             skill: skill.clone(),
src/domain/path/check.rs:103:         Some(item) => Err(PlanViolation::Missing(item.skill.name.clone())),
src/domain/path/check.rs:114:         Err(PlanViolation::TooLong(skill.name.clone()))
src/domain/path/check.rs:116:         Ok(Some(trimmed.to_owned()))
... [2925 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/path/check.rs; awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/path/steady.rs",
  "description": "Read plan checker and steady"
}
```

**Result:**

```
1: //! Checking a plan that an advisor (the LLM) proposes against the gap it was asked about
2: //! (decision D9). Every rule is a hard constraint: one violation rejects the whole plan,
3: //! and the caller falls back to the rule plan. The advisor may reorder, re-estimate,
4: //! explain and flag skips; it can't invent, drop or repeat a skill, or put a skill before
5: //! one that groups it in the graph.
6: 
7: use std::collections::{HashMap, HashSet};
8: 
9: use thiserror::Error;
10: 
11: use super::{Minutes, PlannedStep, plan::SESSION};
12: use crate::domain::{
13:     gap::Gap,
14:     skill::{Skill, SkillGraph, SkillId},
15: };
16: 
17: /// The longest rationale or skip reason accepted, in characters.
18: pub const MAX_TEXT: usize = 400;
19: 
20: /// One step as an advisor proposes it, before it is checked.
21: #[derive(Debug, Clone, PartialEq, Eq)]
22: pub struct ProposedStep {
23:     pub skill: SkillId,
24:     pub minutes: u32,
25:     pub rationale: String,
26:     pub skip_reason: Option<String>,
27: }
28: 
29: /// Why a proposed plan was rejected. The message names the first problem found.
30: #[derive(Debug, Clone, PartialEq, Eq, Error)]
31: pub enum PlanViolation {
32:     #[error("skill {0} is not in the gap")]
33:     UnknownSkill(SkillId),
34:     #[error("{0} appears more than once")]
35:     Duplicate(String),
36:     #[error("{0} is missing")]
37:     Missing(String),
38:     #[error("{skill} comes before {prerequisite}, which groups it")]
39:     OutOfOrder { skill: String, prerequisite: String },
40:     #[error("{skill} gets {minutes} minutes, outside {min} to {max}", min = Minutes::MIN, max = Minutes::MAX)]
41:     Minutes { skill: String, minutes: u32 },
42:     #[error("{0} has no rationale")]
43:     NoRationale(String),
44:     #[error("{0} has a text over {MAX_TEXT} characters")]
45:     TooLong(String),
46: }
47: 
48: /// Turns `proposed` into a plan for `gap`, or rejects it.
49: ///
50: /// Each step must name a skill in the gap, once, after every graph ancestor that is also
51: /// in the gap; every gap skill must appear. Minutes must be within [`Minutes`] bounds and
52: /// are rounded up to whole study sessions. Texts are trimmed; a blank skip reason means
53: /// "don't skip".
54: ///
55: /// # Errors
56: /// Returns the first [`PlanViolation`] found.
57: pub fn check_plan(
58:     graph: &SkillGraph,
59:     gap: &Gap,
60:     proposed: Vec<ProposedStep>,
61: ) -> Result<Vec<PlannedStep>, PlanViolation> {
62:     let in_gap: HashMap<SkillId, &Skill> = gap
63:         .missing
64:         .iter()
65:         .map(|item| (item.skill.id, &item.skill))
66:         .collect();
67:     let mut placed = HashSet::with_capacity(proposed.len());
68:     let mut plan = Vec::with_capacity(proposed.len());
69: 
70:     for step in proposed {
71:         let skill = *in_gap
72:             .get(&step.skill)
73:             .ok_or(PlanViolation::UnknownSkill(step.skill))?;
74:         if !placed.insert(skill.id) {
75:        
... [5254 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -rn \"PreEscaped\\|pub fn\\|pub(crate) fn\\|pub struct\\|pub enum\" src/http src/domain/progress.rs src/domain/practice.rs src/domain/practice/day.rs src/domain/gap.rs | head -60",
  "description": "Survey pub items and escaping"
}
```

**Result:**

```
src/http/api.rs:30:pub(crate) fn router() -> Router<AppState> {
src/http/pages.rs:28:pub(crate) fn router() -> Router<AppState> {
src/http/views.rs:3:use maud::{DOCTYPE, Markup, PreEscaped, html};
src/http/views.rs:79:pub(crate) fn layout(title: &str, body: &Markup) -> Markup {
src/http/views.rs:87:                style { (PreEscaped(STYLE)) }
src/http/views.rs:98:pub(crate) fn index(
src/http/views.rs:196:pub(crate) fn profile(page: &ProfilePage, review: Option<&Review>) -> Markup {
src/http/views.rs:263:pub(crate) fn error(title: &str, message: &str) -> Markup {
src/domain/progress.rs:17:pub enum ProgressKind {
src/domain/progress.rs:74:pub struct BadTimestamp(String);
src/domain/progress.rs:80:pub struct Timestamp(String);
src/domain/progress.rs:83:    pub fn as_str(&self) -> &str {
src/domain/progress.rs:118:pub struct ProgressEvent {
src/domain/progress.rs:128:pub struct Progress {
src/domain/progress.rs:166:pub struct PathReport {
src/domain/progress.rs:178:    pub fn new(
src/domain/practice.rs:28:pub struct StudyMinutes(u32);
src/domain/practice.rs:47:pub struct BadStudyMinutes(pub u32);
src/domain/practice.rs:70:pub struct NewSession {
src/domain/practice.rs:76:pub struct StudySession {
src/domain/practice.rs:87:pub struct NothingToStudy;
src/domain/practice.rs:94:    pub fn on_next_step(
src/domain/practice.rs:111:pub enum Rhythm {
src/domain/practice.rs:124:pub struct Focus {
src/domain/practice.rs:135:pub struct Today {
src/domain/practice.rs:159:    pub fn new(
src/domain/practice/day.rs:17:pub struct Day(i64);
src/domain/practice/day.rs:22:pub struct BadDay(String);
src/domain/gap.rs:24:pub enum GapAction {
src/domain/gap.rs:66:pub struct NewGapSkill {
src/domain/gap.rs:72:pub struct GapOverride {
src/domain/gap.rs:80:pub enum GapReason {
src/domain/gap.rs:91:pub struct GapItem {
src/domain/gap.rs:101:pub struct Gap {
src/domain/gap.rs:118:    pub fn is_added(&self, skill: SkillId) -> bool {
src/domain/gap.rs:132:pub fn analyze(graph: &SkillGraph, profile: &Profile, overrides: &[GapOverride]) -> Gap {
```

**Tool call: `Bash`**

```
{
  "command": "awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/progress.rs | sed -n 60,130p; awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/practice.rs | sed -n 20,110p",
  "description": "Read progress and practice parts"
}
```

**Result:**

```
60:             "skipped" => Ok(Self::Skipped),
61:             "path_changed" => Ok(Self::PathChanged),
62:             other => Err(UnknownVariant {
63:                 kind: "progress kind",
64:                 value: other.to_owned(),
65:                 expected: "done, undone, skipped or path_changed",
66:             }),
67:         }
68:     }
69: }
70: 
71: /// A stored time that is not a UTC timestamp of the form `YYYY-MM-DDTHH:MM:SSZ`.
72: #[derive(Debug, Clone, PartialEq, Eq, Error)]
73: #[error("not a UTC timestamp: {0:?}")]
74: pub struct BadTimestamp(String);
75: 
76: /// A UTC time as SQLite's `strftime('%Y-%m-%dT%H:%M:%SZ')` writes it
77: /// (`YYYY-MM-DDTHH:MM:SSZ`). Kept as text: the app only shows and orders it.
78: #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
79: #[serde(transparent)]
80: pub struct Timestamp(String);
81: 
82: impl Timestamp {
83:     pub fn as_str(&self) -> &str {
84:         &self.0
85:     }
86: }
87: 
88: impl TryFrom<String> for Timestamp {
89:     type Error = BadTimestamp;
90: 
91:     fn try_from(value: String) -> Result<Self, Self::Error> {
92:         // Digits everywhere except the fixed separators.
93:         const SHAPE: &[u8; 20] = b"<time>";
94:         let fits = value.len() == SHAPE.len()
95:             && value.bytes().zip(SHAPE).all(|(byte, &want)| {
96:                 if want == b'0' {
97:                     byte.is_ascii_digit()
98:                 } else {
99:                     byte == want
100:                 }
101:             });
102:         if fits {
103:             Ok(Self(value))
104:         } else {
105:             Err(BadTimestamp(value))
106:         }
107:     }
108: }
109: 
110: impl fmt::Display for Timestamp {
111:     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
112:         f.write_str(&self.0)
113:     }
114: }
115: 
116: /// One recorded event: a step's status changed, or a new path version was made.
117: #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
118: pub struct ProgressEvent {
119:     pub kind: ProgressKind,
120:     pub version: Version,
121:     /// The step's skill; `None` for `PathChanged`.
122:     pub skill: Option<Skill>,
123:     pub at: Timestamp,
124: }
125: 
126: /// Totals for one path. Skipped steps count toward neither the time nor the steps left.
127: #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
128: pub struct Progress {
129:     pub steps: usize,
130:     pub done_steps: usize,
20: use super::{
21:     path::{LearningPath, Minutes, StepStatus},
22:     skill::{Skill, SkillId},
23: };
24: 
25: /// Minutes logged for one session: 5 to 240.
26: #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
27: #[serde(try_from = "u32", into = "u32")]
28: pub struct StudyMinutes(u32);
29: 
30: impl StudyMinutes {
31:     /// The shortest session worth logging.
32:     pub const MIN: u32 = 5;
33:     /// The longest session one log may hold (fo
... [2626 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -nE \"/api|SKILLPATH|DATABASE_URL|BIND_ADDR|SKILLS_PATH|RUST_LOG|cargo |TODO|retry|timeout|second|20 s|45\" README.md | head -60",
  "description": "Grep README for claims"
}
```

**Result:**

```
10:Demo video: TODO
14:> Claude and against a local mock of the Messages API for the failure paths. `TODO (Pn)` marks work planned for phase *n* in
21:| 1 | Skill profile: skills, level, years of experience, goal | `/` (form), `/profiles/{id}` | `POST /api/profiles`, `GET /api/profiles[/{id}]` | done |
22:| 2 | Gap analysis: missing skills from the graph, with add/remove | `/profiles/{id}` (gap section) | `GET /api/profiles/{id}/gap`, `POST .../gap/skills`, `DELETE .../gap/skills/{skill_id}` | done |
23:| 3 | Learning path: ordered steps with time estimates | `/profiles/{id}` (path section) | `POST /api/profiles/{id}/path`, `GET /api/profiles/{id}/path` | done |
24:| 4 | Progress check: done, what's next, path changes (version + diff) | `/profiles/{id}` (path section) | `PUT /api/profiles/{id}/path/steps/{skill_id}`, `GET .../path` | done |
25:| 5 | Agent feature: Claude personalizes the path, with a rule-based fallback | `/profiles/{id}` (advisor badge, skip hints) | `POST /api/profiles/{id}/path` (`produced_by`, `skip_reason`) | done |
32:  API: `GET /api/profiles/{id}/today`, `POST /api/profiles/{id}/sessions`.
47:cargo run
58:BIND_ADDR=127.0.0.1:8080 cargo run
63:$env:BIND_ADDR = "127.0.0.1:8080"; cargo run
68:| `BIND_ADDR` | `127.0.0.1:3000` | yes (an invalid value stops startup with an error) |
69:| `RUST_LOG` | `info` | yes (`tracing` filter, e.g. `info,skillpath=debug`) |
70:| `DATABASE_URL` | `sqlite://skillpath.db?mode=rwc` | yes (`sqlite::memory:` for a throwaway database) |
71:| `SKILLS_PATH` | `skills.json` | yes (an invalid graph stops startup with an error) |
73:| `SKILLPATH_FORCE_LLM_FAILURE` | none | yes, dev builds only: `timeout` or `bad_json` makes every LLM call fail (refused in release builds) |
80:$env:ANTHROPIC_API_KEY = "<your key>"; cargo run
100:rules stood in (no key, a timeout, a rejected plan, ...). A step Claude thinks you can skip says **You may be able to
120:| `GET /api/skills` | all graph and custom skills | 200 |
121:| `GET /api/profiles` | profiles in short form | 200 |
122:| `POST /api/profiles` | create a profile | 201 + `Location`; 400 bad input; 415 not JSON |
123:| `GET /api/profiles/{id}` | one profile with skills and goal | 200; 404; 400 bad id |
124:| `GET /api/profiles/{id}/gap` | the gap: `missing`, `known`, `removed` | 200; 404 |
125:| `POST /api/profiles/{id}/gap/skills` | add a skill by name (`{"name": "Docker"}`), or restore a removed one | 200 + gap; 400; 404 |
126:| `DELETE /api/profiles/{id}/gap/skills/{skill_id}` | take a skill out of the gap | 200 + gap; 404 unknown profile or skill |
127:| `POST /api/profiles/{id}/path` | build the path from the current gap (asks Claude; the rules on any failure) | 201 new version; 200 unchanged; 404 |
128:| `GET /api/profiles/{id}/path` | the current path: `path`, `next`, `progress`, `changes`, `history` | 200; 404 before the first build |
129:| `PUT /api/profiles/{id}/path/steps/{skill_id}` | set a step's status (`{"status": "done"}`, `todo` or `skipped`)
... [3244 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "sed -n 195,245p README.md",
  "description": "Read README failure table"
}
```

**Result:**

```
**When it fails, you still get a path.** A `PathAdvisor` trait has two implementations, `LlmAdvisor` and the
deterministic `RuleAdvisor`. `FallbackAdvisor` tries Claude and, on any error, logs it and saves the rule plan tagged
with the reason, which the badge shows (for example `Rules: Claude timed out`). Its `advise` returns a plan, not a
`Result`, so an LLM failure can't fail a request. On a replan, the rules keep every step still in the gap as it was
and estimate only new skills, and a fallback with the same steps saves no version, so a failed rebuild of an
unchanged gap changes nothing. What can go wrong, and what happens:

| Failure | Retried? | Badge reason |
|---|---|---|
| No `ANTHROPIC_API_KEY` | no call made | `no ANTHROPIC_API_KEY set` |
| Attempt over 20 s, or HTTP 408 | once | `Claude timed out` |
| HTTP 429 | once, after `retry-after` if it fits the budget | `Claude is rate-limiting requests` |
| HTTP 5xx (including 529 overloaded) | once, unless `x-should-retry: false` | `Claude answered HTTP 500 Internal Server Error` |
| Other HTTP 4xx (bad key, bad request) | never | `Claude answered HTTP 401 Unauthorized` |
| Connection refused, reset or cut off (any transport error) | once | `could not reach Claude` |
| Refusal or token cap (`stop_reason`) | never | `Claude stopped early (refusal)` |
| Reply not JSON of the schema | never | `Claude's reply was not the expected JSON` |
| Plan breaks a rule (see below) | never | `Claude's plan broke a rule: Docker is missing` |

**Steady replans (decision D10).** A replan shows Claude each step's position and minutes in the previous version
(for the steps Claude wrote) and asks it to keep them unless something that bears on the step changed. A pure deadband
(`domain::path::steady`) then guarantees it: a step whose new estimate is within 25% of the old one, with its skip hint
unchanged, keeps its old estimate, rationale and hint. So adding Docker shows "Added: Docker", not four re-estimates;
a real change (twice the time, a new skip hint) still shows. A step the rules wrote is never an anchor. The band holds even when a
small change was justified; profiles can't be edited yet, so a step's own inputs don't change between replans.

**Challenge the order (decision D11).** The same advisor pair reviews the order on request. Claude gets your path in
its current order (status, estimate, skip hint, and the steps each one must follow) and returns, in a JSON schema, a
verdict (`move` or `keep`), an argument, and for a move the step and the step it should come before. The move is
checked by the pure `StepMove::apply`, the same check a manual move gets. Any failure, a move that breaks the order
included, gives the rules' review instead (they defend the order), with the reason on the badge, for example
`Rules: Claude's review broke a rule: PostgreSQL can't come before SQL, which groups it`.

**Safeguards.** Each attempt has a 20 s timeout and both attempts share a 45 s budget, below the 60 s request
timeout.
... [1096 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -rhoE \"skillpath::[a-z_:{}A-Z, ]+\" tests | sort | uniq -c | sort -rn | head -30; grep -n \"fn \\|#\\[tokio::test\\]\" tests/llm_advisor.rs | head -50",
  "description": "Check public API usage by tests"
}
```

**Result:**

```
4 skillpath::app
      3 skillpath::{
      2 skillpath::advisor::Advice, AdvisorError
      2 skillpath::Config {
      1 skillpath::{AppState, domain::practice::Day}
      1 skillpath::{AppState, Config, advisor::LlmSettings}
      1 skillpath::advisor::{ApiKey, LlmSettings}
33:    fn new() -> Self {
60:    fn request(&self) -> AdviceRequest<'_> {
70:async fn advise(settings: LlmSettings) -> Result<skillpath::advisor::Advice, AdvisorError> {
79:async fn run(answers: Vec<Answer>) -> (Result<skillpath::advisor::Advice, AdvisorError>, usize) {
85:#[tokio::test]
86:async fn a_valid_reply_becomes_claudes_plan() {
102:#[tokio::test]
103:async fn the_request_follows_the_messages_api_contract() {
128:#[tokio::test]
129:async fn a_rate_limit_is_retried_once_after_retry_after() {
139:#[tokio::test]
140:async fn server_errors_get_one_retry_only() {
152:#[tokio::test]
153:async fn two_rate_limits_report_rate_limiting() {
162:#[tokio::test]
163:async fn x_should_retry_false_stops_the_retry() {
176:#[tokio::test]
177:async fn a_retry_after_beyond_the_budget_is_not_waited_for() {
187:#[tokio::test]
188:async fn client_errors_are_never_retried() {
199:#[tokio::test]
200:async fn a_slow_reply_times_out_and_is_retried_once() {
217:#[tokio::test]
218:async fn the_budget_bounds_both_attempts() {
232:#[tokio::test]
233:async fn a_refusal_is_reported_and_not_retried() {
242:#[tokio::test]
243:async fn a_truncated_reply_is_incomplete() {
251:#[tokio::test]
252:async fn a_reply_that_is_not_the_schema_is_bad_json() {
268:#[tokio::test]
269:async fn a_plan_that_breaks_the_rules_is_rejected_whole() {
270:    fn drop_docker(mut steps: Vec<Value>) -> Vec<Value> {
274:    fn child_first(mut steps: Vec<Value>) -> Vec<Value> {
278:    fn invent(mut steps: Vec<Value>) -> Vec<Value> {
282:    fn too_long(mut steps: Vec<Value>) -> Vec<Value> {
311:#[tokio::test]
312:async fn no_key_means_no_call() {
325:#[tokio::test]
326:async fn a_dropped_connection_is_retried_once() {
337:#[tokio::test]
338:async fn a_reply_cut_off_mid_body_is_retried_once() {
349:#[tokio::test]
350:async fn a_connection_dropped_twice_is_a_network_error() {
364:#[tokio::test]
365:async fn an_unreachable_endpoint_is_a_network_error() {
384:#[tokio::test]
385:async fn forced_failures_never_reach_the_api() {
```

**Tool call: `Bash`**

```
{
  "command": "grep -rln \"GAP_CHANGED\\|gap changed\" tests src | head; grep -rn \"fn .*review\\|claude\" tests/review_api.rs | head -20; grep -n \"#\\[tokio::test\\]\" -A1 tests/advisor_api.rs | grep fn",
  "description": "Check tests for gap-changed and review"
}
```

**Result:**

```
tests/advisor_api.rs
src/advisor/fallback.rs
src/advisor.rs
src/http/flow.rs
10:    claude::{Answer, MockClaude, reply},
58:async fn ask_review(app: &Router) -> Value {
74:async fn claude_argues_for_a_move_and_the_developer_applies_it() {
143:async fn a_review_that_breaks_the_order_leaves_the_rules_defending_it() {
227:async fn a_review_needs_a_profile_with_a_path() {
242:async fn with_fewer_than_two_steps_to_do_claude_is_not_asked() {
41-async fn claude_plans_the_path_and_the_page_says_so() {
62-async fn a_failing_claude_still_gives_a_path_with_the_reason() {
76-async fn the_forced_failure_switch_shows_the_fallback() {
103-async fn a_gap_change_asks_claude_again_and_a_no_op_does_not() {
131-async fn a_gap_change_while_claude_plans_gets_the_rule_plan_for_the_new_gap() {
242-async fn a_replan_keeps_claudes_estimates_unless_they_really_change() {
297-async fn a_failed_replan_never_overwrites_claudes_steps_with_defaults() {
354-async fn a_rule_path_is_no_anchor_for_claude() {
```

**Tool call: `Bash`**

```
{
  "command": "awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/path/reorder.rs | sed -n 1,130p",
  "description": "Read reorder module"
}
```

**Result:**

```
1: //! Moving one step of a path (decision D11): what "Challenge the order" proposes and the
2: //! developer applies. The graph rule still holds: no step may come before a step that
3: //! groups it. Only a step still to do can move; done and skipped steps are history.
4: 
5: use std::collections::HashMap;
6: 
7: use serde::Deserialize;
8: use thiserror::Error;
9: 
10: use super::{LearningPath, PlannedStep, StepStatus};
11: use crate::domain::skill::{SkillGraph, SkillId};
12: 
13: /// Why a move can't be made.
14: #[derive(Debug, Clone, PartialEq, Eq, Error)]
15: pub enum MoveError {
16:     /// The skill to move, or to move before, has no step on the path.
17:     #[error("skill {0} has no step on this path")]
18:     NoStep(SkillId),
19:     /// The step to move, or the step to move before, is done or skipped: history stays put.
20:     #[error("{0} is already done or skipped, so it stays where it is")]
21:     NotTodo(String),
22:     /// The move would put a step before a step that groups it in the graph.
23:     #[error("{skill} can't come before {prerequisite}, which groups it")]
24:     OutOfOrder { skill: String, prerequisite: String },
25: }
26: 
27: /// A move of one step: `skill` goes right before `before`, or last when `before` is `None`.
28: #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
29: #[serde(deny_unknown_fields)]
30: pub struct StepMove {
31:     #[serde(rename = "skill_id")]
32:     pub skill: SkillId,
33:     pub before: Option<SkillId>,
34: }
35: 
36: impl StepMove {
37:     /// The steps of `path` with this move made, every estimate, rationale and skip hint
38:     /// kept. Moving a step to where it already is gives the same steps back.
39:     ///
40:     /// # Errors
41:     /// [`MoveError::NoStep`] if `skill` or `before` has no step on `path`;
42:     /// [`MoveError::NotTodo`] if either step is done or skipped; [`MoveError::OutOfOrder`]
43:     /// if the move puts a step before one that groups it in `graph`.
44:     pub fn apply(
45:         self,
46:         graph: &SkillGraph,
47:         path: &LearningPath,
48:     ) -> Result<Vec<PlannedStep>, MoveError> {
49:         let from = to_do_step(path, self.skill)?;
50:         if let Some(before) = self.before {
51:             to_do_step(path, before)?;
52:         }
53:         let mut steps: Vec<PlannedStep> = path.steps.iter().map(PlannedStep::from).collect();
54:         if self.before == Some(self.skill) {
55:             return Ok(steps);
56:         }
57:         let moving = steps.remove(from);
58:         let to = match self.before {
59:             None => steps.len(),
60:             Some(before) => steps
61:                 .iter()
62:                 .position(|step| step.skill.id == before)
63:                 .ok_or(MoveError::NoStep(before))?,
64:         };
65:         steps.insert(to, moving);
66:         check_order(graph, &steps)?;
67:         Ok(steps)
68:     }
69: 
70:     /// Whether this move leaves `path` in the order it alread
... [1883 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "awk '/#\\[cfg\\(test\\)\\]/{exit} {print FNR\": \"$0}' src/domain/practice/day.rs",
  "description": "Read Day module"
}
```

**Result:**

```
1: //! A calendar day (UTC) without a date crate: the conversions are Howard Hinnant's
2: //! public-domain `days_from_civil` and `civil_from_days` (proleptic Gregorian calendar,
3: //! loop-free, exact over the whole range used here).
4: 
5: use std::{fmt, str::FromStr};
6: 
7: use serde::{Serialize, Serializer};
8: use thiserror::Error;
9: 
10: const SECONDS_PER_DAY: i64 = 86_400;
11: /// Days from 0000-03-01 (where the algorithm's eras start) to <date>.
12: const EPOCH_SHIFT: i64 = 719_468;
13: const DAYS_PER_ERA: i64 = 146_097;
14: 
15: /// One UTC calendar day, as days since <date>. Written as `YYYY-MM-DD`, years 1 to 9999.
16: #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
17: pub struct Day(i64);
18: 
19: /// Text that is not a valid `YYYY-MM-DD` day.
20: #[derive(Debug, Clone, PartialEq, Eq, Error)]
21: #[error("not a YYYY-MM-DD day: {0:?}")]
22: pub struct BadDay(String);
23: 
24: impl Day {
25:     /// The day `days` after <date> (before it, if negative).
26:     pub const fn from_unix_days(days: i64) -> Self {
27:         Self(days)
28:     }
29: 
30:     /// The UTC day holding the Unix time `seconds`.
31:     pub const fn from_unix_seconds(seconds: i64) -> Self {
32:         Self(seconds.div_euclid(SECONDS_PER_DAY))
33:     }
34: 
35:     /// The day before this one.
36:     #[must_use]
37:     pub const fn previous(self) -> Self {
38:         Self(self.0 - 1)
39:     }
40: 
41:     /// Whole days from `earlier` to this day (negative if `earlier` is later).
42:     pub const fn days_since(self, earlier: Self) -> i64 {
43:         self.0 - earlier.0
44:     }
45: 
46:     /// The day for a year, month (1 to 12) and day of month (1 to 31), if it exists.
47:     fn from_civil(year: i64, month: i64, day: i64) -> Option<Self> {
48:         if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
49:             return None;
50:         }
51:         // Count from March, so the leap day is the last day of the counting year.
52:         let march_year = if month <= 2 { year - 1 } else { year };
53:         let era = march_year.div_euclid(400);
54:         let year_of_era = march_year.rem_euclid(400);
55:         let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
56:         let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
57:         let found = Self(era * DAYS_PER_ERA + day_of_era - EPOCH_SHIFT);
58:         // Day 31 of a 30-day month (or February 29 of a common year) lands in the next
59:         // month: only a day that converts back unchanged exists.
60:         (found.civil() == (year, month, day)).then_some(found)
61:     }
62: 
63:     /// The year, month (1 to 12) and day of month of this day.
64:     fn civil(self) -> (i64, i64, i64) {
65:         let days = self.0 + EPOCH_SHIFT;
66:         let era = days.div_euclid(DAYS_PER_ERA);
67:         let day_of_era = days.rem_euclid(DAYS_PER_ERA);
68:         let year_of_era =
6
... [1916 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -rn \"Rules\\|reason()\" src/http/views*.rs src/http/views/*.rs | head; cat -n src/http/form.rs | sed -n 1,120p",
  "description": "Check badge rendering and form parsing"
}
```

**Result:**

```
src/http/views/path.rs:112:            Advisor::Rules { reason: None } => span.badge title=(by_rules) { "Rules" },
src/http/views/path.rs:113:            Advisor::Rules { reason: Some(reason) } => span.badge.warn title=(after_failure) {
src/http/views/path.rs:114:                "Rules: " (reason)
src/http/views/path.rs:227:    fn a_fallback_badge_shows_the_reason() {
src/http/views/path.rs:228:        let advisor = Advisor::Rules {
src/http/views/path.rs:234:                .contains("Rules: timeout")
src/http/views/review.rs:108:            produced_by: Advisor::Rules {
src/http/views/review.rs:114:        assert!(!html.contains("/path/moves") && html.contains("Rules: Claude timed out"));
     1	//! The HTML profile form: its raw fields and their conversion into a [`NewProfile`].
     2	
     3	use serde::Deserialize;
     4	use thiserror::Error;
     5	
     6	use crate::domain::profile::{
     7	    GoalKind, Level, NewGoal, NewProfile, NewUserSkill, ProfileError, SkillName, Years,
     8	};
     9	
    10	/// How many skill rows the form shows.
    11	pub(crate) const SKILL_ROWS: usize = 6;
    12	
    13	/// The profile form as submitted. Every field is text, so the form always deserializes and
    14	/// mistakes are shown on the re-rendered form instead of an extractor error page.
    15	/// Skill rows arrive as repeated `skill`, `level` and `years` keys (`axum_extra`'s `Form`).
    16	#[derive(Debug, Default, Deserialize)]
    17	#[serde(default)]
    18	pub(crate) struct ProfileForm {
    19	    pub(crate) name: String,
    20	    pub(crate) years_experience: String,
    21	    pub(crate) goal_kind: String,
    22	    pub(crate) goal_title: String,
    23	    pub(crate) targets: String,
    24	    pub(crate) skill: Vec<String>,
    25	    pub(crate) level: Vec<String>,
    26	    pub(crate) years: Vec<String>,
    27	}
    28	
    29	/// Why the form could not become a profile. Only form text can be "not a number"; every
    30	/// other rule is the domain's [`ProfileError`], shared with the JSON API.
    31	#[derive(Debug, Clone, PartialEq, Eq, Error)]
    32	pub(crate) enum FormError {
    33	    #[error("{field} must be a whole number, got {value:?}")]
    34	    NotANumber { field: &'static str, value: String },
    35	    #[error("{field} {value} is out of range")]
    36	    OutOfRange { field: &'static str, value: i64 },
    37	    #[error("skill row {row} has a level or years but no skill name")]
    38	    MissingSkillName { row: usize },
    39	    #[error(transparent)]
    40	    Profile(#[from] ProfileError),
    41	}
    42	
    43	impl TryFrom<&ProfileForm> for NewProfile {
    44	    type Error = FormError;
    45	
    46	    /// Applies the same rules as the JSON API, through [`NewProfile::new`].
    47	    fn try_from(form: &ProfileForm) -> Result<Self, Self::Error> {
    48	        let goal = NewGoal {
    49	            kind: form
    50	                .goal_kind
    51	                .parse::<GoalKind>()
    52	   
... [2899 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "sed -n 1,60p docs/system-design.md; sed -n 88,135p docs/system-design.md",
  "description": "Read system design doc"
}
```

**Result:**

```
# System design: skillpath-rs

Requirements: [REQUIREMENTS.md](REQUIREMENTS.md). Plan: [PHASES.md](PHASES.md). The reasons behind the choices are in
[the decision log](../.worklog/README.md) (D-ids below). This document describes the **target** design; the README says what
is built today.

## Shape

One Rust binary (D1). axum serves a JSON API under `/api` and a few server-rendered HTML pages. State lives in one
SQLite file through sqlx, with migrations embedded and run at startup. The skill graph is loaded from `skills.json`
at startup. The LLM is reached over HTTPS with reqwest. No other services are involved.

## Modules (dependencies point inward to `domain`)

| Module | Responsibility | I/O? |
|---|---|---|
| `main.rs` | logging, `Config::from_env`, listener, graceful shutdown | yes |
| `lib.rs` | `AppState` (config, pool, graph, advisor) and `app()` router builder | no |
| `config` / `error` | typed env config / `AppError` → HTTP status + JSON body | no |
| `domain` | `SkillGraph`, profile and goal types, gap analysis, path ordering, versions and diff, progress | **no** |
| `store` | pool, migrations, plain query functions (no repository traits); row ↔ domain conversions (`TryFrom`) | yes |
| `advisor` | `PathAdvisor` trait, `LlmAdvisor`, `RuleAdvisor`, fallback wrapper | yes (LLM) |
| `http` | thin handlers, maud views, extractors that turn bad input into 400 | yes |

`domain` is pure and fully unit-tested. Everything else is tested via `tower::ServiceExt::oneshot` against an
in-memory database, with a stub advisor.

## Entities

- `SkillId(i64)` and `Skill { id, name, parent: Option<SkillId>, source: Graph | Custom }`.
- `SkillGraph`: every skill indexed by id and by case-insensitive name, plus parent/child links. Built in two passes
  (insert all, then link) because `skills.json` lists some children before their parents. Rust and Elixir are missing
  from the graph, so custom skills are first-class. Lookups first map common aliases to the graph's spelling
  (`domain::alias`: "Go" to "Golang", "Postgres" to "PostgreSQL").
- `Profile { name, years_experience, goal: Goal, skills: Vec<UserSkill> }`.
- `UserSkill { skill, level: Level (1 to 5, TryFrom<u8>), years }`.
- `Goal { kind: Role | Project | Stack, title, targets: Vec<SkillId> }`.
- `Gap { missing: Vec<GapItem>, known: Vec<UserSkill>, removed: Vec<Skill> }`, where
  `GapItem { skill, reason: Target | Foundation { of } | Added, current: Option<Level> }`. Built by the pure
  `domain::gap::analyze(graph, profile, overrides)`; overrides are `GapOverride { skill, action: Add | Remove }`.
- `LearningPath { version: Version, produced_by: Advisor, steps: Vec<PathStep> }`, with `Advisor = Llm | Rules { reason }`.
  `LearningPath::next_version(previous, plan, advisor)` returns `None` when nothing changed.
- `PathStep { skill, est_minutes: Minutes (30 to 6000), status: Todo | Done | Skipped, rationale }`; the position is the
  index in `steps`. An advisor's output is `Vec<PlannedStep>` (a step w
... [5720 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "export PATH=\"$HOME/.cargo/bin:$PATH\"; export CARGO_TARGET_DIR=target/gate; RUSTFLAGS=\"\" cargo clippy --lib -j 2 -- -W missing_docs -W clippy::missing_errors_doc -W clippy::pedantic 2>&1 | grep -E \"^(warning|error)\" | sort | uniq -c | sort -rn | head -30",
  "description": "Run clippy with pedantic and missing_docs lints",
  "timeout": 600000
}
```

**Result:**

```
119 warning: missing documentation for a struct field
     63 warning: missing documentation for a variant
     52 warning: this method could have a `#[must_use]` attribute
     18 warning: missing documentation for a method
     11 warning: missing documentation for an associated constant
      9 warning: this function could have a `#[must_use]` attribute
      4 warning: missing documentation for an associated function
      2 warning: unused `async` for async trait impl function with no `.await` statements
      2 warning: missing documentation for a module
      1 warning: unnecessary boolean `not` operation
      1 warning: this argument is passed by value, but not consumed in the function body
      1 warning: the following explicit lifetimes could be elided: 'a
      1 warning: redundant closure
      1 warning: missing documentation for an enum
      1 warning: docs for function returning `Result` missing `# Errors` section
      1 warning: consider adding a `;` to the last statement for consistent formatting
      1 warning: `skillpath` (lib) generated 287 warnings (run `cargo clippy --fix --lib -p skillpath -- -W missing_docs -W clippy::missing_errors_doc -W clippy::pedantic` to apply 65 suggestions)
```

**Tool call: `Bash`**

```
{
  "command": "export PATH=\"$HOME/.cargo/bin:$PATH\"; export CARGO_TARGET_DIR=target/gate; cargo clippy --lib -j 2 -- -W missing_docs -W clippy::missing_errors_doc -W clippy::pedantic 2>&1 | grep -A4 -E \"missing \\`# Errors\\`|missing documentation for (a module|an enum|an associated function|a method)|passed by value|explicit lifetimes|redundant closure|boolean .not|unused .async\" | grep -E \"^\\s*-->|^warning\" | paste - - | head -40",
  "description": "Locate selected pedantic warnings",
  "timeout": 600000
}
```

**Result:**

```
warning: redundant closure	   --> src\advisor\llm\wire.rs:235:45
warning: unnecessary boolean `not` operation	  --> src\advisor\review.rs:74:24
warning: unused `async` for async trait impl function with no `.await` statements	  --> src\advisor\rules.rs:24:5
warning: unused `async` for async trait impl function with no `.await` statements	  --> src\advisor\rules.rs:32:5
warning: the following explicit lifetimes could be elided: 'a	  --> src\advisor.rs:49:6
warning: docs for function returning `Result` missing `# Errors` section	  --> src\config.rs:45:5
warning: this argument is passed by value, but not consumed in the function body	   --> src\domain\path\check.rs:109:14
warning: missing documentation for a module	  --> src\lib.rs:10:1
warning: missing documentation for a module	  --> src\lib.rs:12:1
warning: missing documentation for an associated function	  --> src\advisor\fallback.rs:19:5
warning: missing documentation for an enum	  --> src\config.rs:29:1
warning: missing documentation for an associated function	  --> src\config.rs:45:5
warning: missing documentation for a method	  --> src\domain\path.rs:56:5
warning: missing documentation for a method	  --> src\domain\path.rs:87:5
warning: missing documentation for a method	  --> src\domain\path.rs:92:5
warning: missing documentation for a method	   --> src\domain\profile.rs:129:5
warning: missing documentation for a method	   --> src\domain\profile.rs:133:5
warning: missing documentation for a method	   --> src\domain\profile.rs:137:5
warning: missing documentation for a method	   --> src\domain\profile.rs:141:5
warning: missing documentation for an associated function	   --> src\domain\profile.rs:169:5
warning: missing documentation for a method	   --> src\domain\profile.rs:173:5
warning: missing documentation for a method	  --> src\domain\profile\value.rs:45:5
warning: missing documentation for a method	  --> src\domain\profile\value.rs:78:5
warning: missing documentation for a method	   --> src\domain\profile\value.rs:109:5
warning: missing documentation for a method	   --> src\domain\profile\value.rs:155:5
warning: missing documentation for a method	  --> src\domain\progress.rs:83:5
warning: missing documentation for an associated function	  --> src\domain\skill.rs:25:5
warning: missing documentation for a method	  --> src\domain\skill.rs:29:5
warning: missing documentation for a method	  --> src\domain\skill.rs:51:5
warning: missing documentation for a method	   --> src\domain\skill.rs:199:5
warning: missing documentation for a method	   --> src\domain\skill.rs:225:5
warning: missing documentation for a method	   --> src\domain\skill.rs:229:5
```

**Tool call: `SubagentHandback`**

```
{
  "message": "## Review: skillpath-rs, whole crate, pre-submission\n\nI read all of `src/`, the migrations, the test file list (plus the LLM, advisor and review test names), the README's failure and safeguard sections, and `docs/system-design.md`. I also ran a clippy pass with `-W missing_docs -W clippy::missing_errors_doc -W clippy::pedantic` to find doc gaps. Default fmt, clippy and tests were already green, so I didn't rerun them.\n\n**Clean on every hard rule:**\n- No panics reachable from requests. The only indexing is `steps.remove(from)` in `reorder.rs:57`, and that index is already bounds-checked.\n- `domain/` imports no axum, sqlx, reqwest or tokio.\n- Every SQL value is bound.\n- Multi-row writes run in transactions.\n- No LLM call ever holds the write lock.\n- `anyhow` appears only in `main.rs` and `AppError::Internal`.\n- Errors use thiserror with `#[source]`/`#[from]` and lowercase messages.\n- The key is redacted and its header is marked sensitive.\n- The retry and budget logic matches `llm-rules.md`.\n- The fallback is enforced by the type: `FallbackAdvisor::advise` returns `Advice`, not a `Result`.\n\nNothing is critical or high.\n\n### Medium\n\n1. **A failed rebuild leaves no trace in the UI or API.** `src/http/flow.rs:132-138` and `350-373`, with `src/domain/path.rs:267-271`. On a rebuild of an unchanged gap, `rule_replan` reproduces the previous steps, so `next_version` returns `None`. `plan_and_save` then drops `advice.produced_by`. The client gets 200 and the old \"Claude\" badge, and the timeout or bad-JSON reason never reaches the user; only the server log has it. Judges score failure visibility. In the demo, a forced failure on a profile that already has a Claude path shows nothing.\n   - Fix: return the attempt's advisor with `Built::Unchanged`, and show it as a notice or as an API field:\n     `pub(super) enum Built { Created(PathReport), Unchanged { report: PathReport, attempt: Advisor } }`\n     Then render \"Claude failed (Claude timed out); your path is unchanged\" when `attempt.reason().is_some()`.\n\n2. **A concurrent move can be overwritten.** `src/http/flow.rs:360-368`. `plan_and_save` reads `previous` before the LLM call. After the call, the transaction only checks that the gap hasn't changed. If a move or another build saves a version while Claude is planning, the plan built from the stale `previous` is saved over it, and that reorder is silently undone.\n   - Fix: also compare the latest version inside the transaction:\n     `let latest = store::paths::latest_in(&mut tx, profile.id).await?; if current != *gap || latest.as_ref().map(|p| p.version) != previous.map(|p| p.version) { advice.redo_with_rules(...) }`\n\n3. **Unverified API contract (check before recording).** `src/advisor/llm.rs:24-26` and `wire.rs:61-62, 118-125`. If `anthropic-version: <date>`, the `server-side-fallback-<date>` beta, the body field `fallbacks: \"default\"` or `output_config.effort` is not accepted, every live call gets a 
... [5038 more characters not shown]
```

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
