# Session 1, subagent 10: rust-reviewer: Review P6 changes for idiom

### User

Review the uncommitted P6 changes in ~\Desktop\proxify\skillpath-rs (run `git status --short` and `git diff`; new files are untracked: migrations/0005_study_sessions.sql, src/domain/path/steady.rs, src/domain/practice.rs, src/domain/practice/day.rs, src/http/views/today.rs, src/store/sessions.rs, tests/practice_api.rs).

What changed (decision D10):
1. Steady replans: `AdviceRequest` gained `previous: Option<&LearningPath>` plus `anchor()` (previous only when produced by the LLM). `llm/wire.rs` sends each step's previous position and minutes to Claude and the prompt asks it to keep them. After `check_plan`, `LlmAdvisor` applies pure `domain::path::steady`, a 25% deadband that puts back the old step (minutes, rationale, skip hint) when only noise changed. `http/flow.rs::plan_and_save` reads `store::paths::latest` before advising.
2. Daily practice: pure `domain::practice` (`Day` with Hinnant's civil-date algorithms, `StudyMinutes` 5 to 240, `StudySession`, `today()` computing focus, streak, rhythm, days_to_finish), `store::sessions`, flow functions `today_of`, `today_for`, `log_session` and `utc_today` (the clock is read in http::flow only), API routes `GET /api/profiles/{id}/today` and `POST /api/profiles/{id}/sessions`, a page form, a "Today" view section, and a new `AppError::Conflict(&'static str)` that maps to 409.

The project rules are in AGENTS.md and .claude/rules/*.md: domain is pure, traits only for real variation, at most 400 non-test lines per file, 60 lines per function, no em or en dashes, US English. Check correctness bugs, idiom, error handling, naming, layering, test quality and doc accuracy (README.md, docs/system-design.md). Do NOT edit files and do NOT run git add, commit or push. To build or test, run `export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TARGET_DIR=target/gate` first (target/debug is locked by a running server). Report findings ranked by severity, each with file:line and a concrete fix.

**Tool call: `Bash`**

```
{
  "command": "git status --short && git diff --stat && git diff -- src/ migrations/ | wc -l",
  "description": "Show status and diff stats"
}
```

**Tool call: `Bash`**

```
{
  "command": "export PATH=\"$HOME/.cargo/bin:$PATH\"; export CARGO_TARGET_DIR=target/gate; (cargo clippy --all-targets -- -D warnings 2>&1 | tail -15; cargo test 2>&1 | grep -E \"test result|FAILED|panicked|error\" ) ",
  "description": "Run clippy and tests in gate target dir",
  "run_in_background": true
}
```

**Result:**

```
M .worklog/README.md
 M README.md
 M docs/PHASES.md
 M docs/system-design.md
 M src/advisor.rs
 M src/advisor/fallback.rs
 M src/advisor/llm.rs
 M src/advisor/llm/wire.rs
 M src/domain.rs
 M src/domain/path.rs
 M src/error.rs
 M src/http/api.rs
 M src/http/flow.rs
 M src/http/pages.rs
 M src/http/views.rs
 M src/http/views/path.rs
 M src/store.rs
 M src/store/paths.rs
 M tests/advisor_api.rs
 M tests/llm_advisor.rs
?? migrations/0005_study_sessions.sql
?? src/domain/path/steady.rs
?? src/domain/practice.rs
?? src/domain/practice/
?? src/http/views/today.rs
?? src/store/sessions.rs
?? tests/practice_api.rs
warning: in the working copy of '.worklog/README.md', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/advisor.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/advisor/llm/wire.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/domain.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/error.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/http/views.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/advisor_api.rs', LF will be replaced by CRLF the next time Git touches it
 .worklog/README.md      |  84 ++++++++++++++---------------
 README.md               |  35 +++++++++---
 docs/PHASES.md          |   4 +-
 docs/system-design.md   |  14 +++++
 src/advisor.rs          |  17 +++++-
 src/advisor/fallback.rs |   4 ++
 src/advisor/llm.rs      |   5 +-
 src/advisor/llm/wire.rs |  34 +++++++++++-
 src/domain.rs           |   1 +
 src/domain/path.rs      |   2 +
 src/error.rs            |   4 ++
 src/http/api.rs         |  25 +++++++++
 src/http/flow.rs        |  90 +++++++++++++++++++++++++++++--
 src/http/pages.rs       |  24 ++++++++-
 src/http/views.rs       |   8 +++
 src/http/views/path.rs  |   2 +-
 src/store.rs            |   4 +-
 src/store/paths.rs      |  15 ++++++
 tests/advisor_api.rs    | 141 +++++++++++++++++++++++++++++++++++++++++++++++-
 tests/llm_advisor.rs    |   1 +
 20 files changed, 449 insertions(+), 65 deletions(-)
warning: in the working copy of 'src/advisor.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/advisor/llm/wire.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/domain.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/error.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/http/views.rs', LF will be replaced by CRLF the next time Git touches it
572
```

**Result:**

```
Command running in background with ID: bgtzvogvy. Output is being written to: ~\AppData\Local\Temp\claude\0220ae68535ec280\<id>\tasks\bgtzvogvy.output. You will be notified when it completes -- do not poll that file or sleep while waiting. Read the file only if the user asks for progress, or if you need a line it prints before you can go on, such as a server's ready line or port.
```

**Tool call: `Bash`**

```
{
  "command": "git diff -- src/ migrations/ 2>/dev/null",
  "description": "Show source diff"
}
```

**Result:**

```
diff --git a/src/advisor.rs b/src/advisor.rs
index eeca629..93e9db6 100644
--- a/src/advisor.rs
+++ b/src/advisor.rs
@@ -22,7 +22,7 @@ pub use rules::RuleAdvisor;
 
 use crate::domain::{
     gap::Gap,
-    path::{Advisor, PlanViolation, PlannedStep},
+    path::{Advisor, LearningPath, PlanViolation, PlannedStep},
     profile::Profile,
     skill::SkillGraph,
 };
@@ -30,12 +30,25 @@ use crate::domain::{
 /// The fallback reason when the gap changed while the LLM was planning for the old one.
 pub const GAP_CHANGED: &str = "the gap changed while Claude was planning";
 
-/// What an advisor plans from: the developer, the skill graph and the gap to close.
+/// What an advisor plans from: the developer, the skill graph, the gap to close and the
+/// developer's current path, if any.
 #[derive(Debug, Clone, Copy)]
 pub struct AdviceRequest<'a> {
     pub graph: &'a SkillGraph,
     pub profile: &'a Profile,
     pub gap: &'a Gap,
+    /// The latest version of the path, which a new plan replaces (decision D10).
+    pub previous: Option<&'a LearningPath>,
+}
+
+impl<'a> AdviceRequest<'a> {
+    /// The previous version when the LLM made it: the plan whose estimates a new LLM plan
+    /// keeps where nothing changed (decision D10). A rule plan is no anchor: its estimates
+    /// are the baseline every request already carries.
+    pub fn anchor(&self) -> Option<&'a LearningPath> {
+        self.previous
+            .filter(|path| path.produced_by == Advisor::Llm)
+    }
 }
 
 /// A planned path and the advisor that produced it.
diff --git a/src/advisor/fallback.rs b/src/advisor/fallback.rs
index 3ee469b..2fc2d83 100644
--- a/src/advisor/fallback.rs
+++ b/src/advisor/fallback.rs
@@ -126,6 +126,7 @@ mod tests {
             graph: &g,
             profile: &p,
             gap: &gap,
+            previous: None,
         };
         let rule_steps = RuleAdvisor.plan(&request);
 
@@ -153,6 +154,7 @@ mod tests {
             graph: &g,
             profile: &p,
             gap: &gap,
+            previous: None,
         };
         let advice = FallbackAdvisor::new(RuleAdvisor).advise(&request).await;
         assert_eq!(advice.produced_by, Advisor::RULES);
@@ -168,6 +170,7 @@ mod tests {
             graph: &g,
             profile: &p,
             gap: &gap,
+            previous: None,
         };
         let advice = FallbackAdvisor::new(Unreachable).advise(&request).await;
         assert_eq!(advice, Advice::rules(&request, None));
@@ -183,6 +186,7 @@ mod tests {
             graph: &g,
             profile: &p,
             gap: &gap,
+            previous: None,
         };
         let llm = Advice {
             steps: Vec::new(),
diff --git a/src/advisor/llm.rs b/src/advisor/llm.rs
index 8077a16..f6c3b1e 100644
--- a/src/advisor/llm.rs
+++ b/src/advisor/llm.rs
@@ -189,7 +189,10 @@ impl PathAdvisor for LlmAdvisor {
             }
         };
         let proposed = wire::parse_plan(&reply)?;
-        let steps = path::check_plan(request.gr
... [17261 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n migrations/0005_study_sessions.sql src/domain/path/steady.rs src/domain/practice.rs; ls src/domain/practice/",
  "description": "Show new domain files"
}
```

**Result:**

```
1	-- Daily study sessions (decision D10): minutes studied on one UTC day, logged against the skill
     2	-- that was next on the path. The app writes `day` as YYYY-MM-DD; sessions are only ever added.
     3	
     4	CREATE TABLE study_sessions (
     5	    id         INTEGER PRIMARY KEY,
     6	    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
     7	    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
     8	    day        TEXT    NOT NULL CHECK (day GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
     9	    minutes    INTEGER NOT NULL CHECK (minutes BETWEEN 5 AND 240)
    10	) STRICT;
    11	
    12	CREATE INDEX study_sessions_profile_id_day ON study_sessions (profile_id, day);
    13	CREATE INDEX study_sessions_skill_id ON study_sessions (skill_id);
    14	//! Keeping a replanned path steady (decision D10). An LLM asked twice gives slightly
    15	//! different estimates and wording even when nothing changed, and every such wobble would
    16	//! show as a re-estimate in the diff. A deadband (the dead zone a thermostat uses so it
    17	//! doesn't switch on and off around its set point) separates that noise from real change:
    18	//! a step whose new estimate stays close to the old one keeps the old step as it was.
    19	
    20	use std::collections::HashMap;
    21	
    22	use super::{LearningPath, PathStep, PlannedStep};
    23	use crate::domain::skill::SkillId;
    24	
    25	/// How far a new estimate may move, in percent of the old one, and still count as noise.
    26	pub const DEADBAND_PERCENT: u32 = 25;
    27	
    28	/// `plan` with every step that only drifted from `previous` put back as it was.
    29	///
    30	/// A step is put back (estimate, rationale and skip hint) when `previous` has a step for
    31	/// the same skill, the step still has (or still lacks) a skip hint, and the new estimate
    32	/// is within [`DEADBAND_PERCENT`] of the old one. The order and every other step are
    33	/// kept, so a real change (a new skill, a large re-estimate, a new skip hint) still shows.
    34	pub fn steady(plan: Vec<PlannedStep>, previous: &LearningPath) -> Vec<PlannedStep> {
    35	    let before: HashMap<SkillId, &PathStep> = previous
    36	        .steps
    37	        .iter()
    38	        .map(|step| (step.skill.id, step))
    39	        .collect();
    40	    plan.into_iter()
    41	        .map(|step| match before.get(&step.skill.id) {
    42	            Some(old) if only_drifted(old, &step) => PlannedStep {
    43	                skill: step.skill,
    44	                est_minutes: old.est_minutes,
    45	                rationale: old.rationale.clone(),
    46	                skip_reason: old.skip_reason.clone(),
    47	            },
    48	            _ => step,
    49	        })
    50	        .collect()
    51	}
    52	
    53	/// Whether `new` differs from `old` by no more than noise.
    54	fn only_drifted(old: &PathStep, new: &PlannedStep) -> bool {
    55	  
... [17436 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/domain/practice/day.rs src/store/sessions.rs src/http/views/today.rs",
  "description": "Show day, sessions store and today view"
}
```

**Result:**

```
1	//! A calendar day (UTC) without a date crate: the conversions are Howard Hinnant's
     2	//! public-domain `days_from_civil` and `civil_from_days` (proleptic Gregorian calendar,
     3	//! loop-free, exact over the whole range used here).
     4	
     5	use std::{fmt, str::FromStr};
     6	
     7	use serde::{Serialize, Serializer};
     8	use thiserror::Error;
     9	
    10	const SECONDS_PER_DAY: i64 = 86_400;
    11	/// Days from 0000-03-01 (where the algorithm's eras start) to <date>.
    12	const EPOCH_SHIFT: i64 = 719_468;
    13	const DAYS_PER_ERA: i64 = 146_097;
    14	
    15	/// One UTC calendar day, as days since <date>. Written as `YYYY-MM-DD`, years 1 to 9999.
    16	#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    17	pub struct Day(i64);
    18	
    19	/// Text that is not a valid `YYYY-MM-DD` day.
    20	#[derive(Debug, Clone, PartialEq, Eq, Error)]
    21	#[error("not a YYYY-MM-DD day: {0:?}")]
    22	pub struct BadDay(String);
    23	
    24	impl Day {
    25	    /// The day `days` after <date> (before it, if negative).
    26	    pub const fn from_unix_days(days: i64) -> Self {
    27	        Self(days)
    28	    }
    29	
    30	    /// The UTC day holding the Unix time `seconds`.
    31	    pub const fn from_unix_seconds(seconds: i64) -> Self {
    32	        Self(seconds.div_euclid(SECONDS_PER_DAY))
    33	    }
    34	
    35	    /// The day before this one.
    36	    #[must_use]
    37	    pub const fn previous(self) -> Self {
    38	        Self(self.0 - 1)
    39	    }
    40	
    41	    /// Whole days from `earlier` to this day (negative if `earlier` is later).
    42	    pub const fn days_since(self, earlier: Self) -> i64 {
    43	        self.0 - earlier.0
    44	    }
    45	
    46	    /// The day for a year, month (1 to 12) and day of month (1 to 31), if it exists.
    47	    fn from_civil(year: i64, month: i64, day: i64) -> Option<Self> {
    48	        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
    49	            return None;
    50	        }
    51	        // Count from March, so the leap day is the last day of the counting year.
    52	        let march_year = if month <= 2 { year - 1 } else { year };
    53	        let era = march_year.div_euclid(400);
    54	        let year_of_era = march_year.rem_euclid(400);
    55	        let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    56	        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    57	        let found = Self(era * DAYS_PER_ERA + day_of_era - EPOCH_SHIFT);
    58	        // Day 31 of a 30-day month (or February 29 of a common year) lands in the next
    59	        // month: only a day that converts back unchanged exists.
    60	        (found.civil() == (year, month, day)).then_some(found)
    61	    }
    62	
    63	    /// The year, month (1 to 12) and day of month of this day.
    64	    fn civil(self) -> (i64, i64, 
... [13237 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat \"~\\AppData\\Local\\Temp\\claude\\0220ae68535ec280\\<id>\\tasks\\bgtzvogvy.output\"",
  "description": "Read clippy and test output"
}
```

**Result:**

```
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.92s
test error::tests::internal_errors_hide_their_details ... ok
test error::tests::unprocessable_becomes_bad_request ... ok
test http::form::tests::a_row_with_a_level_but_no_name_is_an_error ... ok
test store::sessions::tests::a_stored_row_becomes_a_session_or_a_corrupt_error ... ok
test result: ok. 126 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.09s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test client_errors_are_never_retried ... ok
test a_connection_dropped_twice_is_a_network_error ... ok
test server_errors_get_one_retry_only ... ok
test an_unreachable_endpoint_is_a_network_error ... ok
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.08s
test a_bad_form_is_re_rendered_with_the_error ... ok
test bad_gap_forms_get_html_errors ... ok
test bad_step_forms_get_html_errors ... ok
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.48s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[exited with code 0]
```

**Tool call: `Bash`**

```
{
  "command": "export PATH=\"$HOME/.cargo/bin:$PATH\"; cargo fmt --check 2>&1 | head -30; cat -n tests/practice_api.rs; git diff -- tests/ 2>/dev/null",
  "description": "Check fmt and show tests"
}
```

**Result:**

```
1	//! Daily practice: today's focus and rhythm, logging sessions, and the page section.
     2	
     3	mod common;
     4	
     5	use axum::{Router, http::StatusCode};
     6	use common::{ADA, IN_MEMORY, app, get, post_form, post_json, put_json, send};
     7	use serde_json::{Value, json};
     8	
     9	async fn app_with_ada_path() -> Router {
    10	    let app = app(IN_MEMORY).await;
    11	    let created = send(&app, post_json("/api/profiles", ADA)).await;
    12	    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    13	    let built = send(&app, post_json("/api/profiles/1/path", "")).await;
    14	    assert_eq!(built.status, StatusCode::CREATED, "{}", built.body);
    15	    app
    16	}
    17	
    18	async fn log(app: &Router, json: &str) -> (StatusCode, Value) {
    19	    let logged = send(app, post_json("/api/profiles/1/sessions", json)).await;
    20	    let body = serde_json::from_str(&logged.body).unwrap_or(Value::Null);
    21	    (logged.status, body)
    22	}
    23	
    24	#[tokio::test]
    25	async fn today_needs_a_profile_with_a_path() {
    26	    let app = app(IN_MEMORY).await;
    27	    let missing = send(&app, get("/api/profiles/9/today")).await;
    28	    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    29	    assert_eq!(missing.json()["error"], "profile 9 not found");
    30	
    31	    send(&app, post_json("/api/profiles", ADA)).await;
    32	    let no_path = send(&app, get("/api/profiles/1/today")).await;
    33	    assert_eq!(no_path.status, StatusCode::NOT_FOUND);
    34	    assert_eq!(no_path.json()["error"], "path for profile 1 not found");
    35	    let (status, _) = log(&app, r#"{"minutes": 20}"#).await;
    36	    assert_eq!(status, StatusCode::NOT_FOUND);
    37	}
    38	
    39	#[tokio::test]
    40	async fn a_first_day_starts_on_the_next_step() {
    41	    let app = app_with_ada_path().await;
    42	    let today = send(&app, get("/api/profiles/1/today")).await;
    43	    assert_eq!(today.status, StatusCode::OK, "{}", today.body);
    44	    let today = today.json();
    45	
    46	    assert_eq!(today["rhythm"], json!({"kind": "first_day"}));
    47	    assert_eq!(today["daily_minutes"], 20);
    48	    assert_eq!(
    49	        (today["logged_today"].clone(), today["left_today"].clone()),
    50	        (json!(0), json!(20))
    51	    );
    52	    assert_eq!(today["streak"], 0);
    53	    assert_eq!(today["focus"]["skill"]["name"], "Rust");
    54	    assert_eq!(today["focus"]["logged_minutes"], 0);
    55	    let day = today["day"].as_str().unwrap();
    56	    assert!(day.len() == 10 && day.as_bytes()[4] == b'-', "{day}");
    57	    assert!(today["days_to_finish"].as_u64().unwrap() > 0);
    58	}
    59	
    60	#[tokio::test]
    61	async fn logging_a_session_counts_toward_the_day_and_the_step() {
    62	    let app = app_with_ada_path().await;
    63	    let before = send(&app, get("/api/profiles/1/today")).await.json();
    64	
    65	    let (status, today) = lo
... [8881 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"skip_reason\\|fn check_plan\\|known\" src/domain/path/check.rs | head -40; grep -n \"fn next_step\" -A8 src/domain/path.rs; cat -n src/error.rs | sed -n 1,90p; grep -rn \"Conflict\\|status()\" src/http/*.rs | head",
  "description": "Inspect check_plan, next_step and error mapping"
}
```

**Result:**

```
26:    pub skip_reason: Option<String>,
33:    UnknownSkill(SkillId),
57:pub fn check_plan(
73:            .ok_or(PlanViolation::UnknownSkill(step.skill))?;
93:        let skip_reason = text(step.skip_reason.unwrap_or_default(), skill)?;
98:            skip_reason,
140:            known: Vec::new(),
150:            skip_reason: None,
163:        docker.skip_reason = Some("  You know containers from Go work.  ".to_owned());
175:            plan[0].skip_reason.as_deref(),
178:        assert_eq!(plan[1].skip_reason, None);
189:            Err(PlanViolation::UnknownSkill(kubernetes))
262:        long.skip_reason = Some("x".repeat(MAX_TEXT + 1));
282:    pub fn next_step(&self) -> Option<&PathStep> {
283-        self.steps.iter().find(|s| s.status == StepStatus::Todo)
284-    }
285-
286-    /// Each step's skill with its status: what a later version should remember.
287-    pub fn statuses(&self) -> HashMap<SkillId, StepStatus> {
288-        self.steps.iter().map(|s| (s.skill.id, s.status)).collect()
289-    }
290-}
     1	use axum::{
     2	    Json,
     3	    extract::rejection::{JsonRejection, PathRejection},
     4	    http::StatusCode,
     5	    response::{IntoResponse, Response},
     6	};
     7	use axum_extra::extract::FormRejection;
     8	use serde_json::json;
     9	use thiserror::Error;
    10	
    11	use crate::{domain::profile::ProfileError, store::StoreError};
    12	
    13	/// Errors a request handler can return. Each variant maps to one HTTP status, so handlers
    14	/// just use `?` and the conversion happens here.
    15	#[derive(Debug, Error)]
    16	pub enum AppError {
    17	    #[error("{entity} {id} not found")]
    18	    NotFound { entity: &'static str, id: i64 },
    19	    /// Input that can't be parsed: malformed JSON, wrong types, unknown fields, a bad path.
    20	    #[error("{message}")]
    21	    Rejected { status: StatusCode, message: String },
    22	    /// Input that parsed but breaks a domain rule.
    23	    #[error(transparent)]
    24	    Invalid(#[from] ProfileError),
    25	    /// A valid request that the resource's current state can't take.
    26	    #[error("{0}")]
    27	    Conflict(&'static str),
    28	    #[error("internal error")]
    29	    Store(#[from] StoreError),
    30	    #[error("internal error")]
    31	    Internal(#[from] anyhow::Error),
    32	}
    33	
    34	impl AppError {
    35	    /// The HTTP status this error maps to.
    36	    pub fn status(&self) -> StatusCode {
    37	        match self {
    38	            Self::NotFound { .. } => StatusCode::NOT_FOUND,
    39	            Self::Rejected { status, .. } => *status,
    40	            Self::Invalid(_) => StatusCode::BAD_REQUEST,
    41	            Self::Conflict(_) => StatusCode::CONFLICT,
    42	            Self::Store(_) | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    43	        }
    44	    }
    45	
    46	    /// Keeps an extractor's status, except that a body that parsed but didn't fit the
    47	    /
... [1977 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -rn \"DELETE FROM\\|REFERENCES skills\\|foreign_keys\" src/ migrations/ | head -20; sed -n 180,215p src/http/pages.rs; grep -n \"enum Advisor\" -A12 src/domain/path.rs",
  "description": "Check skill deletions, FKs and page error mapping"
}
```

**Result:**

```
src/store/gaps.rs:113:    let done = sqlx::query("DELETE FROM gap_overrides WHERE profile_id = ? AND skill_id = ?")
src/store.rs:91:        .foreign_keys(true);
migrations/0001_skills_and_profiles.sql:9:    parent_id INTEGER REFERENCES skills (id) ON UPDATE CASCADE,
migrations/0001_skills_and_profiles.sql:26:    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
migrations/0001_skills_and_profiles.sql:36:    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
migrations/0002_gap_overrides.sql:6:    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
migrations/0003_paths_and_progress.sql:18:    skill_id    INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
migrations/0003_paths_and_progress.sql:32:    skill_id   INTEGER REFERENCES skills (id) ON UPDATE CASCADE,
migrations/0005_study_sessions.sql:7:    skill_id   INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
    fn from(rejection: PathRejection) -> Self {
        Self(rejection.into())
    }
}

impl From<FormRejection> for PageError {
    fn from(rejection: FormRejection) -> Self {
        Self(rejection.into())
    }
}

impl IntoResponse for PageError {
    fn into_response(self) -> Response {
        self.0.log_if_internal();
        let status = self.0.status();
        let title = status.canonical_reason().unwrap_or("Error");
        (status, views::error(title, &self.0.to_string())).into_response()
    }
}
168:pub enum Advisor {
169-    Llm,
170-    Rules { reason: Option<String> },
171-}
172-
173-impl Advisor {
174-    /// The rules, chosen directly rather than as a fallback.
175-    pub const RULES: Self = Self::Rules { reason: None };
176-
177-    /// Rebuilds an advisor from its stored name (`paths.advisor`) and fallback reason.
178-    ///
179-    /// # Errors
180-    /// Returns [`UnknownVariant`] for a name other than `llm` or `rules`.
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"const MAX\\|const MIN\" src/domain/path.rs; for f in src/http/flow.rs src/advisor/llm/wire.rs src/advisor/llm.rs src/domain/practice.rs src/http/views.rs src/store/paths.rs src/domain/path.rs src/http/api.rs src/http/pages.rs; do t=$(grep -n \"^#\\[cfg(test)\\]\" $f | head -1 | cut -d: -f1); echo \"$f total=$(wc -l <$f) test_at=$t\"; done; grep -n \"previous\\|Today\\|today\\|session\\|steady\\|deadband\\|409\" README.md docs/system-design.md | head -60",
  "description": "Check limits, line counts and docs mentions"
}
```

**Result:**

```
40:    pub const MIN: u32 = 30;
41:    pub const MAX: u32 = 6_000;
src/http/flow.rs total=317 test_at=
src/advisor/llm/wire.rs total=376 test_at=
src/advisor/llm.rs total=206 test_at=
src/domain/practice.rs total=323 test_at=203
src/http/views.rs total=277 test_at=261
src/store/paths.rs total=493 test_at=344
src/domain/path.rs total=376 test_at=292
src/http/api.rs total=171 test_at=
src/http/pages.rs total=198 test_at=
README.md:28:- **Steady replans.** Claude sees its own previous estimate and position for each step, and a deadband keeps a step
README.md:30:- **Today: 20 minutes before standup.** A daily practice section: the step to study now, a **Log minutes** button,
README.md:32:  API: `GET /api/profiles/{id}/today`, `POST /api/profiles/{id}/sessions`.
README.md:63:| Variable | Default | Used today |
README.md:100:Once there is a path, **Today** sits above it: the step to focus on, the minutes logged on it against its estimate, and
README.md:121:| `GET /api/profiles/{id}/today` | today's plan: `focus`, `logged_today`, `left_today`, `rhythm`, `streak`, `days_to_finish` | 200; 404 before the first build |
README.md:122:| `POST /api/profiles/{id}/sessions` | log study time on the next step (`{"minutes": 20}`, 5 to 240) | 201 + today; 400; 404; 409 every step done or skipped |
README.md:172:skill you already know (level 3 or above) to 25%; every estimate is rounded up to 30-minute sessions. Skipped steps
README.md:201:**Steady replans (decision D10).** A replan shows Claude each step's position and minutes in its previous plan (when
README.md:202:Claude made that plan) and asks it to keep them unless something that bears on the step changed. A pure deadband
README.md:203:(`domain::path::steady`) then guarantees it: a step whose new estimate is within 25% of the old one, with its skip hint
README.md:231:  proposed plan against the gap), `path/steady.rs` (the replan deadband) and `path/diff.rs`, `progress.rs` (totals,
README.md:232:  events, the report), and `practice.rs` (daily sessions, streak and rhythm) with `practice/day.rs` (UTC calendar days).
README.md:235:  (`paths.rs`), study sessions (`sessions.rs`). Plain async functions, no repository traits.
README.md:239:  and their maud views (`views.rs`, `views/gap.rs`, `views/path.rs`, `views/today.rs`),
docs/system-design.md:5:is built today.
docs/system-design.md:42:  `LearningPath::next_version(previous, plan, advisor)` returns `None` when nothing changed.
docs/system-design.md:49:- `StudySession { day: Day, skill, minutes: StudyMinutes (5 to 240) }` and `Today { day, daily_minutes, focus,
docs/system-design.md:50:  logged_today, left_today, rhythm: FirstDay | OnTrack | MissedOne | WelcomeBack { days_away }, streak,
docs/system-design.md:51:  days_to_finish }`, from the pure `practice::today(path, sessions, day, daily)` (P6, D10).
docs/system-design.md:67:study_sessions  id PK, profile_id → profiles, skill_id → skills, day (YYYY-MM-DD, UTC), minutes CHECK(5..240)
docs/system-design.md:102:  sk
... [674 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "sed -n 24,34p README.md; echo ----; sed -n 98,104p README.md; echo ----; sed -n 198,210p README.md; echo ----; sed -n 118,132p docs/system-design.md; echo; grep -n \"P6\" docs/PHASES.md | head; git diff -- .worklog/README.md | grep \"^[-+]\" | grep -n \"D10\" | head",
  "description": "Read doc sections for accuracy"
}
```

**Result:**

```
| 4 | Progress check: done, what's next, path changes (version + diff) | `/profiles/{id}` (path section) | `PUT /api/profiles/{id}/path/steps/{skill_id}`, `GET .../path` | done |
| 5 | Agent feature: Claude personalizes the path, with a rule-based fallback | `/profiles/{id}` (advisor badge, skip hints) | `POST /api/profiles/{id}/path` (`produced_by`, `skip_reason`) | done |

**Extensions (P6, decision D10):**
- **Steady replans.** Claude sees its own previous estimate and position for each step, and a deadband keeps a step
  exactly as it was when its new estimate moved by 25% or less. A replan's diff shows only real changes.
- **Today: 20 minutes before standup.** A daily practice section: the step to study now, a **Log minutes** button,
  the streak, a forecast of the study days left, and a target that never grows after a missed day.
  API: `GET /api/profiles/{id}/today`, `POST /api/profiles/{id}/sessions`.

## Quick start
----
skip this:** and why; skipping stays your call.

Once there is a path, **Today** sits above it: the step to focus on, the minutes logged on it against its estimate, and
a field to **Log minutes** (20 a day by default, sized to fit before a standup). It shows your streak, and after a
missed day it says so kindly and keeps the target at 20 minutes: one missed day doesn't break a habit (Lally et al.,
2010), and spaced practice beats cramming (Cepeda et al., 2006), so there is nothing to catch up on. Once the logged
time reaches a step's estimate, it suggests marking the step done. Days are UTC days.
----
| Reply not JSON of the schema | never | `Claude's reply was not the expected JSON` |
| Plan breaks a rule (see below) | never | `Claude's plan broke a rule: Docker is missing` |

**Steady replans (decision D10).** A replan shows Claude each step's position and minutes in its previous plan (when
Claude made that plan) and asks it to keep them unless something that bears on the step changed. A pure deadband
(`domain::path::steady`) then guarantees it: a step whose new estimate is within 25% of the old one, with its skip hint
unchanged, keeps its old estimate, rationale and hint. So adding Docker shows "Added: Docker", not four re-estimates;
a real change (twice the time, a new skip hint) still shows. A rule plan is never an anchor.

**Safeguards.** Each attempt has a 20 s timeout and both attempts share a 45 s budget, below the 60 s request
timeout. The reply format is a JSON schema sent as `output_config.format`, so the API enforces its shape; the reply
is then parsed into typed structs and **checked against the gap**: every step a skill in the gap, none twice, none
missing, no skill before one that groups it in the graph, 30 to 6000 minutes, a non-blank rationale. One violation
----
  an end-to-end race: the gap changes while Claude is planning, and the save falls back to the rules for the new gap.

## Extensions (P6; decision D10)

- Steady replans: `AdviceRequest.previous` carries the latest version. When the LLM made it
... [1262 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -rnP \"[\\x{2013}\\x{2014}]\" README.md docs .worklog src tests migrations | head; git diff -- .worklog/README.md 2>/dev/null | grep \"^+\" | sed -n 60,95p; wc -l .worklog/README.md",
  "description": "Scan for dashes and read D10 worklog entry"
}
```

**Result:**

```
grep: -P supports only unibyte and UTF-8 locales
199 .worklog/README.md
```

**Tool call: `Bash`**

```
{
  "command": "LC_ALL=C.UTF-8 grep -rnP \"[\\x{2013}\\x{2014}]\" README.md docs .worklog src tests migrations | head; grep -n \"D10\" -A14 .worklog/README.md | sed -n 1,20p",
  "description": "Scan for dashes and read D10 entry"
}
```

**Result:**

```
182:### D10. Extensions: steady replans (Claude sees its last plan, plus a deadband) and daily practice
183-
184-- **When:** day 5
185-- **Area:** agent, domain, data, UI
186-- **Context:** live replans re-estimated unchanged steps (noisy diffs); the brief suggests standup-sized sessions.
187-- **Options considered:** prompt, deadband or both; after a miss, raise the target or not; a date crate or Hinnant.
188-- **Choice:** Claude sees each step's previous position and minutes (from an LLM version only), and pure `path::steady`
189-  puts back a step whose estimate moved by 25% or less with its skip hint unchanged. `study_sessions` per UTC day;
190-  pure `practice::today` gives the focus, streak, rhythm and days left; a miss never raises the 20-minute target.
191-- **Why:** the prompt reduces drift and the band guarantees a diff shows only real change. One miss doesn't break a
192-  habit (Lally et al., 2010); spaced practice beats cramming (Cepeda et al., 2006).
193-- **Agent's role:** the user asked for the drift fix first; the agent researched, designed and mutation-tested both.
194-- **Commits:**
195-- **Looking back:**
196-
```

**Tool call: `Bash`**

```
{
  "command": "sed -n 28,46p src/http/api.rs; grep -n \"fn plan_and_save\\|plan_and_save(\" src/http/flow.rs; grep -n \"Reestimate\\|est_minutes\" src/domain/path/diff.rs | head",
  "description": "Check routes and replan triggers"
}
```

**Result:**

```
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/skills", get(list_skills))
        .route("/api/profiles", get(list_profiles).post(create_profile))
        .route("/api/profiles/{id}", get(get_profile))
        .route("/api/profiles/{id}/gap", get(get_gap))
        .route("/api/profiles/{id}/gap/skills", post(add_gap_skill))
        .route(
            "/api/profiles/{id}/gap/skills/{skill_id}",
            delete(remove_gap_skill),
        )
        .route("/api/profiles/{id}/path", get(get_path).post(build_path))
        .route(
            "/api/profiles/{id}/path/steps/{skill_id}",
            put(set_step_status),
        )
        .route("/api/profiles/{id}/today", get(get_today))
        .route("/api/profiles/{id}/sessions", post(log_session))
125:    let created = plan_and_save(state, &profile, &gap).await?.is_some();
272:        && let Err(error) = plan_and_save(state, profile, &after).await
282:async fn plan_and_save(
12:pub struct Reestimate {
30:    pub re_estimated: Vec<Reestimate>,
76:                (before.est_minutes != step.est_minutes).then(|| Reestimate {
78:                    from: before.est_minutes,
79:                    to: step.est_minutes,
162:        let expected = Reestimate {
```

**Tool call: `Bash`**

```
{
  "command": "sed -n 262,292p src/http/flow.rs; awk 'length > 120 {print FILENAME\": \"FNR\": \"length}' src/http/flow.rs src/domain/practice.rs src/advisor/llm/wire.rs src/http/views/today.rs",
  "description": "Inspect plan_and_save context and long lines"
}
```

**Result:**

```
state: &AppState,
    mut tx: WriteTx,
    profile: &Profile,
    before: &Gap,
) -> Result<Gap, AppError> {
    let after = gap_in(state, &mut tx, profile).await?;
    let has_path = store::paths::exists(&mut tx, profile.id).await?;
    tx.commit().await?;
    if has_path
        && after != *before
        && let Err(error) = plan_and_save(state, profile, &after).await
    {
        tracing::error!(profile = %profile.id, %error, "replan after a gap change failed");
    }
    Ok(after)
}

/// Asks the advisor to plan `gap` (with no transaction open, showing it the latest path so
/// an LLM plan can keep what still fits), then saves the plan in one write transaction. If the gap changed in the meantime, the rule plan for the gap as it
/// is now is saved instead (see [`Advice::redo_with_rules`](crate::advisor::Advice::redo_with_rules)).
async fn plan_and_save(
    state: &AppState,
    profile: &Profile,
    gap: &Gap,
) -> Result<Option<LearningPath>, AppError> {
    let previous = store::paths::latest(state.pool(), profile.id).await?;
    let advice = state
        .advisor()
        .advise(&request(state, profile, gap, previous.as_ref()))
        .await;
    let mut tx = WriteTx::begin(state.pool()).await?;
src/http/flow.rs: 280: 156
```

**Tool call: `Bash`**

```
{
  "command": "for f in src/domain/practice.rs src/domain/practice/day.rs src/domain/path/steady.rs src/store/sessions.rs src/http/views/today.rs; do t=$(grep -n \"^#\\[cfg(test)\\]\" $f | head -1 | cut -d: -f1); head -n $((t-1)) $f | grep -nE \"unwrap|expect\\(|\\bas (u|i)[0-9]|\\[[a-z0-9_]+\\]\" | sed \"s|^|$f:|\"; done; git diff -U0 -- src | grep -E \"^\\+.*(unwrap\\(|expect\\(| as (u|i)[0-9])\"",
  "description": "Scan new non-test code for panics and casts"
}
```

**Result:**

```
src/domain/practice.rs:135:    let logged = |skill: SkillId| per_skill.get(&skill).copied().unwrap_or(0);
src/domain/practice.rs:181:            days_away: u32::try_from(gap - 1).unwrap_or(u32::MAX),
src/domain/practice/day.rs:36:    #[must_use]
```

**Tool call: `SubagentHandback`**

````
{
  "message": "## Review of the uncommitted P6 change (D10)\n\n**Gates:** `cargo clippy --all-targets -- -D warnings` and `cargo test` pass with `CARGO_TARGET_DIR=target/gate` (126 unit tests plus every integration suite). `cargo fmt --check` is clean. No new `.rs` file is over 400 non-test lines: `wire.rs` has 376 and is the closest, `flow.rs` has 317. No changed file contains an em or en dash.\n\nI found no panics in the new non-test code. There is no `unwrap`, `expect`, indexing or truncating `as`. The `Day` arithmetic stays inside `i64` even for `from_unix_seconds(i64::MAX)`. In `steady`, the worst case is 6000 * 100, which fits in `u32`. `days_to_finish` cannot divide by zero because `StudyMinutes` is at least 5.\n\n### High\nNone.\n\n### Medium\n\n1. **`src/error.rs:27` and `src/http/flow.rs:214`: the `Conflict` error is a plain string, and its rule lives in the http layer.**\n   - `AppError::Conflict(&'static str)` carries free text. \"Pick the next Todo step or fail\" is domain logic, but it sits in `http::flow`, which makes the handler less thin and leaves the rule without a unit test.\n   - Fix: add a typed domain error and constructor, then map it with `#[from]`.\n     ```rust\n     // domain/practice.rs\n     #[derive(Debug, Error)] #[error(\"every step is done or skipped, so there is no step to log time against\")]\n     pub struct NothingToStudy;\n     pub fn session_on(path: &LearningPath, day: Day, minutes: StudyMinutes) -> Result<StudySession, NothingToStudy>\n     // error.rs\n     #[error(transparent)] Conflict(#[from] NothingToStudy),\n     ```\n\n2. **`src/http/flow.rs:270-275`: a failed replan is logged without its cause.**\n   - The code is older, but this change adds a new fallible read (`store::paths::latest`) to `plan_and_save`, and its failures land here.\n   - `%error` on `AppError::Store` or `AppError::Internal` prints only \"internal error\", so the log loses the cause chain. That breaks the \"errors swallowed nowhere\" rule.\n   - Fix: `tracing::error!(profile = %profile.id, error = ?error, \"replan after a gap change failed\");` (or call `error.log_if_internal()`).\n\n3. **`src/http/flow.rs:287`: a failed anchor read now blocks the whole replan, including the rule fallback.**\n   - The anchor is optional, yet `store::paths::latest(...).await?` makes a read failure abort planning.\n   - The same caller has already loaded what it needs: `finish_gap_change` runs `paths::exists` inside its transaction (line 268), then `plan_and_save` loads the full path again.\n   - Fix: read `latest` once inside the transaction in `finish_gap_change`, replacing `exists` (`let previous = store::paths::latest_in(&mut tx, id).await?; let has_path = previous.is_some();`), and pass `previous.as_ref()` into `plan_and_save`. This removes a query and makes the `has_path` check and the anchor come from the same snapshot.\n\n### Low\n\n4. **`src/domain/path/steady.rs:54-59`: the deadband ignores whether the step's input changed.**\n   - A step
... [5016 more characters not shown]
````

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
