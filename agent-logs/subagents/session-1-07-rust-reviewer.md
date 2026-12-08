# Session 1, subagent 7: rust-reviewer: Review P3 learning path code

### User

Review the uncommitted P3 (learning path + progress check) changes in ~\Desktop\proxify\skillpath-rs for correctness, idiomatic Rust and the project rules in AGENTS.md and .claude/rules/*. Do NOT edit files and do NOT run git add/commit. Use `git diff` and `git status`. New files: src/domain/path.rs, src/domain/path/plan.rs, src/domain/path/diff.rs, src/domain/progress.rs, src/store/paths.rs, src/http/flow.rs (helpers moved out of src/http.rs plus path flows), src/http/views/path.rs, migrations/0003_paths_and_progress.sql, tests/path_api.rs. Changed: src/http/api.rs, src/http/pages.rs, src/http/views.rs, src/http/views/gap.rs, src/domain/profile.rs (Goal::target_names), tests/pages.rs, tests/common/mod.rs, src/store.rs, docs.

Design intent: rule_plan orders the gap with Kahn's algorithm (min-heap on gap index, ancestors first); estimates: 1200 min for a root or custom skill, 600 for a child, times 4/4, 3/4, 2/4 or 1/4 by current level, rounded up to 30; LearningPath::next_version returns None when the plan and advisor are unchanged, else version+1 with statuses carried over by skill; PathDiff moved = common steps outside one longest increasing subsequence of old positions; save_plan and set_status use BEGIN IMMEDIATE transactions; a gap change creates a new version only if a path already exists. In Git Bash prefix cargo with `export PATH="$HOME/.cargo/bin:$PATH"` and use -j 4. The gate passes (fmt, clippy -D warnings, 117 tests).

Report concrete findings ranked by severity (bug, rule violation, idiom nit), each with file:line and a suggested fix. Under 500 words.

**Tool call: `Bash`**

```
{
  "command": "git diff HEAD --stat && wc -l src/domain/path.rs src/domain/path/*.rs src/domain/progress.rs src/store/paths.rs src/http/flow.rs src/http/views/path.rs migrations/0003_paths_and_progress.sql tests/path_api.rs",
  "description": "Show diff stats and new file sizes"
}
```

**Result:**

```
warning: in the working copy of 'src/domain.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/domain/profile.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/http/api.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/http/pages.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/http/views.rs', LF will be replaced by CRLF the next time Git touches it
 .worklog/README.md    | 37 ++++++++++++++---------
 README.md             | 42 ++++++++++++++++++++++----
 docs/PHASES.md        |  6 ++--
 docs/REQUIREMENTS.md  |  4 +--
 docs/system-design.md | 21 ++++++++-----
 src/domain.rs         |  2 ++
 src/domain/profile.rs | 34 ++++++++++++++++++++-
 src/http.rs           | 82 +++------------------------------------------------
 src/http/api.rs       | 65 +++++++++++++++++++++++++++++++++-------
 src/http/pages.rs     | 48 +++++++++++++++++++++++-------
 src/http/views.rs     | 29 ++++++++++++++++--
 src/http/views/gap.rs | 45 ++++------------------------
 src/store.rs          |  4 +++
 tests/common/mod.rs   |  7 +++++
 tests/pages.rs        | 58 ++++++++++++++++++++++++++++++++++++
 15 files changed, 310 insertions(+), 174 deletions(-)
  339 src/domain/path.rs
  190 src/domain/path/diff.rs
  259 src/domain/path/plan.rs
  212 src/domain/progress.rs
  420 src/store/paths.rs
  181 src/http/flow.rs
  192 src/http/views/path.rs
   40 migrations/0003_paths_and_progress.sql
  199 tests/path_api.rs
 2032 total
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\domain\\path.rs"
}
```

**Result:**

```
1	//! Learning paths: ordered steps with time estimates, versioned, with per-step progress
2	//! (decision D8).
3	//!
4	//! A path is never edited into a different plan: a new plan becomes version N+1, and step
5	//! statuses carry over by skill. Only the statuses of the latest version change.
6	
7	mod diff;
8	mod plan;
9	
10	use std::{collections::HashMap, fmt, str::FromStr};
11	
12	use serde::{Deserialize, Serialize};
13	use thiserror::Error;
14	
15	pub use diff::{PathDiff, Reestimate};
16	pub use plan::{estimate, prerequisite_order, rule_plan};
17	
18	use super::skill::{Skill, SkillId, UnknownVariant};
19	
20	/// A value a path can't hold.
21	#[derive(Debug, Clone, PartialEq, Eq, Error)]
22	pub enum PathError {
23	    #[error("an estimate must be {min} to {max} minutes, got {0}", min = Minutes::MIN, max = Minutes::MAX)]
24	    MinutesOutOfRange(u32),
25	    #[error("version must be 1 or more, got {0}")]
26	    BadVersion(i64),
27	}
28	
29	/// Minutes of focused study for one step: 30 (one session) to 6,000 (100 hours).
30	#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
31	#[serde(try_from = "u32", into = "u32")]
32	pub struct Minutes(u32);
33	
34	impl Minutes {
35	    pub const MIN: u32 = 30;
36	    pub const MAX: u32 = 6_000;
37	
38	    /// `raw` clamped into the allowed range.
39	    pub const fn saturating(raw: u32) -> Self {
40	        if raw < Self::MIN {
41	            Self(Self::MIN)
42	        } else if raw > Self::MAX {
43	            Self(Self::MAX)
44	        } else {
45	            Self(raw)
46	        }
47	    }
48	
49	    pub const fn get(self) -> u32 {
50	        self.0
51	    }
52	}
53	
54	impl TryFrom<u32> for Minutes {
55	    type Error = PathError;
56	
57	    fn try_from(value: u32) -> Result<Self, Self::Error> {
58	        if (Self::MIN..=Self::MAX).contains(&value) {
59	            Ok(Self(value))
60	        } else {
61	            Err(PathError::MinutesOutOfRange(value))
62	        }
63	    }
64	}
65	
66	impl From<Minutes> for u32 {
67	    fn from(minutes: Minutes) -> Self {
68	        minutes.0
69	    }
70	}
71	
72	/// A path's version number: 1 for the first path of a profile, then 2, 3, ...
73	#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
74	#[serde(transparent)]
75	pub struct Version(u32);
76	
77	impl Version {
78	    pub const FIRST: Self = Self(1);
79	
80	    pub const fn get(self) -> u32 {
81	        self.0
82	    }
83	
84	    #[must_use]
85	    pub const fn next(self) -> Self {
86	        Self(self.0.saturating_add(1))
87	    }
88	}
89	
90	impl TryFrom<i64> for Version {
91	    type Error = PathError;
92	
93	    fn try_from(value: i64) -> Result<Self, Self::Error> {
94	        u32::try_from(value)
95	            .ok()
96	            .filter(|&v| v >= 1)
97	            .map(Self)
98	            .ok_or(PathError::BadVersion(value))
99	    }
100	}
101	
102	impl fmt::Display for Version {
103	    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> f
... [8660 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\domain\\path\\plan.rs"
}
```

**Result:**

```
1	//! The rule-based plan: the gap in prerequisite order, with time estimates and a short
2	//! rationale per step (decision D8). Deterministic, so it is also the LLM's fallback.
3	
4	use std::{
5	    cmp::Reverse,
6	    collections::{BinaryHeap, HashMap},
7	};
8	
9	use super::{Minutes, PlannedStep};
10	use crate::domain::{
11	    gap::{Gap, GapItem, GapReason},
12	    profile::{Goal, Level},
13	    skill::{Skill, SkillGraph},
14	};
15	
16	/// Study time is planned in sessions of this many minutes.
17	const SESSION: u32 = 30;
18	/// A broad skill (a graph root, or a custom skill): about 20 hours to get productive,
19	/// after Kaufman's "first 20 hours" of deliberate practice.
20	const BROAD_SKILL: u32 = 20 * 60;
21	/// A narrower skill grouped under a parent: about 10 hours, since it builds on the parent.
22	const NARROW_SKILL: u32 = 10 * 60;
23	
24	/// The rule-based plan for `gap`: every missing skill once, ancestors before descendants,
25	/// otherwise in gap order (the goal's priority).
26	pub fn rule_plan(graph: &SkillGraph, goal: &Goal, gap: &Gap) -> Vec<PlannedStep> {
27	    let skills: Vec<&Skill> = gap.missing.iter().map(|item| &item.skill).collect();
28	    prerequisite_order(graph, &skills)
29	        .into_iter()
30	        .filter_map(|at| gap.missing.get(at))
31	        .map(|item| PlannedStep {
32	            skill: item.skill.clone(),
33	            est_minutes: estimate(&item.skill, item.current),
34	            rationale: rationale(graph, goal, item),
35	        })
36	        .collect()
37	}
38	
39	/// Indices into `skills`, ordered so that every graph ancestor comes before its
40	/// descendants. Among the skills that are free to go next, the lowest index goes first
41	/// (Kahn's algorithm with a min-heap), so the result is deterministic and keeps the input
42	/// order wherever the graph allows.
43	pub fn prerequisite_order(graph: &SkillGraph, skills: &[&Skill]) -> Vec<usize> {
44	    let index: HashMap<_, _> = skills.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
45	    let mut waiting_on = vec![0_usize; skills.len()];
46	    let mut unlocks: Vec<Vec<usize>> = vec![Vec::new(); skills.len()];
47	    for (i, skill) in skills.iter().enumerate() {
48	        for ancestor in graph.ancestors(skill.id) {
49	            if let (Some(&before), Some(count)) = (index.get(&ancestor.id), waiting_on.get_mut(i)) {
50	                *count += 1;
51	                if let Some(list) = unlocks.get_mut(before) {
52	                    list.push(i);
53	                }
54	            }
55	        }
56	    }
57	
58	    let mut ready: BinaryHeap<Reverse<usize>> = (0..skills.len())
59	        .filter(|&i| waiting_on.get(i) == Some(&0))
60	        .map(Reverse)
61	        .collect();
62	    let mut order = Vec::with_capacity(skills.len());
63	    while let Some(Reverse(i)) = ready.pop() {
64	        order.push(i);
65	        for &next in unlocks.get(i).into_iter().flatten() {
66	            if let Some(count) = waiting_on.get_mut(next) {

... [7394 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\domain\\path\\diff.rs"
}
```

**Result:**

```
1	//! What changed between two versions of a path.
2	
3	use std::collections::{HashMap, HashSet};
4	
5	use serde::Serialize;
6	
7	use super::{LearningPath, Minutes, PathStep, Version};
8	use crate::domain::skill::{Skill, SkillId};
9	
10	/// A step whose estimate changed.
11	#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
12	pub struct Reestimate {
13	    pub skill: Skill,
14	    pub from: Minutes,
15	    pub to: Minutes,
16	}
17	
18	/// The changes from one path version to the next, each list in the new version's order
19	/// (`removed` in the old version's order).
20	#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
21	pub struct PathDiff {
22	    pub from_version: Version,
23	    pub to_version: Version,
24	    pub added: Vec<Skill>,
25	    pub removed: Vec<Skill>,
26	    /// Steps in both versions that changed place relative to the others. The steps that
27	    /// stay form the largest set kept in the same relative order, so a single step moved
28	    /// to the front counts as one move, not as every other step shifting.
29	    pub moved: Vec<Skill>,
30	    pub re_estimated: Vec<Reestimate>,
31	}
32	
33	impl PathDiff {
34	    /// The changes that turn `old` into `new`.
35	    pub fn between(old: &LearningPath, new: &LearningPath) -> Self {
36	        let old_at: HashMap<SkillId, usize> = old
37	            .steps
38	            .iter()
39	            .enumerate()
40	            .map(|(i, s)| (s.skill.id, i))
41	            .collect();
42	        let new_ids: HashSet<SkillId> = new.steps.iter().map(|s| s.skill.id).collect();
43	
44	        let added = new
45	            .steps
46	            .iter()
47	            .filter(|s| !old_at.contains_key(&s.skill.id))
48	            .map(|s| s.skill.clone())
49	            .collect();
50	        let removed = old
51	            .steps
52	            .iter()
53	            .filter(|s| !new_ids.contains(&s.skill.id))
54	            .map(|s| s.skill.clone())
55	            .collect();
56	
57	        // Steps in both versions, in the new order, each with its old position.
58	        let common: Vec<(&PathStep, usize)> = new
59	            .steps
60	            .iter()
61	            .filter_map(|s| old_at.get(&s.skill.id).map(|&at| (s, at)))
62	            .collect();
63	        let old_positions: Vec<usize> = common.iter().map(|&(_, at)| at).collect();
64	        let stayed = longest_increasing(&old_positions);
65	        let moved = common
66	            .iter()
67	            .enumerate()
68	            .filter(|(i, _)| !stayed.contains(i))
69	            .map(|(_, (step, _))| step.skill.clone())
70	            .collect();
71	
72	        let re_estimated = common
73	            .iter()
74	            .filter_map(|&(step, at)| {
75	                let before = old.steps.get(at)?;
76	                (before.est_minutes != step.est_minutes).then(|| Reestimate {
77	                    skill: step.skill.clone(),
78	                    from: before.est_minutes,
79	                    to: step.est_minutes,

... [4110 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\store\\paths.rs"
}
```

**Result:**

```
1	//! The `paths`, `path_steps` and `progress_events` tables.
2	//!
3	//! Writes that read first (save a new version, set a status) start with `BEGIN IMMEDIATE`,
4	//! so they take SQLite's write lock up front and wait on the busy timeout, instead of
5	//! failing when a deferred read transaction tries to upgrade.
6	
7	use sqlx::{FromRow, SqliteConnection, SqlitePool};
8	
9	use super::{StoreError, skills::SkillRow};
10	use crate::domain::{
11	    path::{Advisor, LearningPath, Minutes, PathStep, PlannedStep, StepStatus, Version},
12	    profile::ProfileId,
13	    progress::{ProgressEvent, ProgressKind},
14	    skill::SkillId,
15	};
16	
17	const BEGIN_WRITE: &str = "BEGIN IMMEDIATE";
18	
19	#[derive(FromRow)]
20	struct PathRow {
21	    id: i64,
22	    version: i64,
23	    advisor: String,
24	    fallback_reason: Option<String>,
25	}
26	
27	#[derive(FromRow)]
28	struct StepRow {
29	    #[sqlx(flatten)]
30	    skill: SkillRow,
31	    est_minutes: i64,
32	    status: String,
33	    rationale: String,
34	}
35	
36	#[derive(FromRow)]
37	struct EventRow {
38	    kind: String,
39	    version: i64,
40	    skill: Option<String>,
41	    at: String,
42	}
43	
44	impl TryFrom<StepRow> for PathStep {
45	    type Error = StoreError;
46	
47	    fn try_from(row: StepRow) -> Result<Self, Self::Error> {
48	        let minutes = u32::try_from(row.est_minutes).map_err(StoreError::corrupt)?;
49	        Ok(Self {
50	            skill: row.skill.try_into()?,
51	            est_minutes: Minutes::try_from(minutes).map_err(StoreError::corrupt)?,
52	            status: row.status.parse().map_err(StoreError::corrupt)?,
53	            rationale: row.rationale,
54	        })
55	    }
56	}
57	
58	impl TryFrom<EventRow> for ProgressEvent {
59	    type Error = StoreError;
60	
61	    fn try_from(row: EventRow) -> Result<Self, Self::Error> {
62	        Ok(Self {
63	            kind: row.kind.parse().map_err(StoreError::corrupt)?,
64	            version: Version::try_from(row.version).map_err(StoreError::corrupt)?,
65	            skill: row.skill,
66	            at: row.at,
67	        })
68	    }
69	}
70	
71	/// The result of [`set_status`].
72	#[derive(Debug, Clone, Copy, PartialEq, Eq)]
73	pub enum StatusChange {
74	    /// The profile has no path yet.
75	    NoPath,
76	    /// The latest path has no step for that skill.
77	    NoStep,
78	    /// The step already had that status; nothing was written.
79	    Unchanged,
80	    /// The status changed and an event was recorded.
81	    Changed,
82	}
83	
84	/// The latest version of `profile`'s path and the one before it.
85	///
86	/// # Errors
87	/// Returns [`StoreError`] on any database failure or an invalid stored row.
88	pub async fn latest_two(
89	    pool: &SqlitePool,
90	    profile: ProfileId,
91	) -> Result<(Option<LearningPath>, Option<LearningPath>), StoreError> {
92	    let mut conn = pool.acquire().await?;
93	    let rows: Vec<PathRow> = sqlx::query_as(
94	        "SELECT id, version, advisor, fallback_reason FROM paths
95	  
... [12160 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\http\\flow.rs"
}
```

**Result:**

```
1	//! The request flows the JSON API and the HTML pages share: load from `store`, compute
2	//! with `domain`, write back. Each returns [`AppError`], so both front ends map errors the
3	//! same way.
4	
5	use anyhow::anyhow;
6	
7	use crate::{
8	    AppState,
9	    domain::{
10	        gap::{self, Gap},
11	        path::{self, Advisor, LearningPath, StepStatus},
12	        profile::{Profile, ProfileId, SkillName},
13	        progress::PathReport,
14	        skill::SkillId,
15	    },
16	    error::AppError,
17	    store::{self, paths::StatusChange},
18	};
19	
20	/// How many recent events a path report includes.
21	const HISTORY: u32 = 8;
22	
23	/// Loads a profile, or fails with [`AppError::NotFound`].
24	pub(super) async fn find_profile(state: &AppState, id: ProfileId) -> Result<Profile, AppError> {
25	    store::profiles::find(state.pool(), id)
26	        .await?
27	        .ok_or(AppError::NotFound {
28	            entity: "profile",
29	            id: id.get(),
30	        })
31	}
32	
33	/// Loads a profile and computes its gap.
34	///
35	/// # Errors
36	/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
37	pub(super) async fn profile_with_gap(
38	    state: &AppState,
39	    id: ProfileId,
40	) -> Result<(Profile, Gap), AppError> {
41	    let profile = find_profile(state, id).await?;
42	    let gap = gap_of(state, &profile).await?;
43	    Ok((profile, gap))
44	}
45	
46	/// Computes `profile`'s gap from the graph and the user's current adds and removes.
47	async fn gap_of(state: &AppState, profile: &Profile) -> Result<Gap, AppError> {
48	    let overrides = store::gaps::overrides(state.pool(), profile.id).await?;
49	    Ok(gap::analyze(state.graph(), profile, &overrides))
50	}
51	
52	/// Adds the skill called `name` to profile `id`'s gap (or restores it), updates the path
53	/// if the profile has one, and returns the new gap.
54	///
55	/// # Errors
56	/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
57	pub(super) async fn add_to_gap(
58	    state: &AppState,
59	    id: ProfileId,
60	    name: &SkillName,
61	) -> Result<Gap, AppError> {
62	    let profile = find_profile(state, id).await?;
63	    store::gaps::add(state.pool(), id, name).await?;
64	    gap_changed(state, &profile).await
65	}
66	
67	/// Takes `skill` out of profile `id`'s gap, updates the path if the profile has one, and
68	/// returns the new gap. A skill that is only there because the user added it loses that
69	/// add; any other skill gets a remove.
70	///
71	/// # Errors
72	/// [`AppError::NotFound`] if there is no such profile or skill; [`AppError::Store`] on a
73	/// database failure.
74	pub(super) async fn remove_from_gap(
75	    state: &AppState,
76	    id: ProfileId,
77	    skill: SkillId,
78	) -> Result<Gap, AppError> {
79	    let (profile, gap) = profile_with_gap(state, id).await?;
80	    let found = if gap.is_added(skill) {
81	        store::gaps::clear(state.pool(), id, 
... [3904 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\migrations\\0003_paths_and_progress.sql"
}
```

**Result:**

```
1	-- Learning paths: append-only versions per profile, their ordered steps, and progress events.
2	-- A new plan is a new version (never an edit of an old one); only step statuses change in place.
3	
4	CREATE TABLE paths (
5	    id              INTEGER PRIMARY KEY,
6	    profile_id      INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
7	    version         INTEGER NOT NULL CHECK (version >= 1),
8	    advisor         TEXT    NOT NULL CHECK (advisor IN ('llm', 'rules')),
9	    fallback_reason TEXT CHECK (fallback_reason IS NULL OR advisor = 'rules'),
10	    created_at      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
11	    UNIQUE (profile_id, version)
12	) STRICT;
13	
14	-- path_id is covered by the primary key, profile_id by UNIQUE (profile_id, version).
15	CREATE TABLE path_steps (
16	    path_id     INTEGER NOT NULL REFERENCES paths (id) ON DELETE CASCADE,
17	    position    INTEGER NOT NULL CHECK (position >= 0),
18	    skill_id    INTEGER NOT NULL REFERENCES skills (id) ON UPDATE CASCADE,
19	    est_minutes INTEGER NOT NULL CHECK (est_minutes BETWEEN 30 AND 6000),
20	    status      TEXT    NOT NULL CHECK (status IN ('todo', 'done', 'skipped')),
21	    rationale   TEXT    NOT NULL,
22	    PRIMARY KEY (path_id, position),
23	    UNIQUE (path_id, skill_id)
24	) STRICT;
25	
26	CREATE INDEX path_steps_skill_id ON path_steps (skill_id);
27	
28	CREATE TABLE progress_events (
29	    id         INTEGER PRIMARY KEY,
30	    profile_id INTEGER NOT NULL REFERENCES profiles (id) ON DELETE CASCADE,
31	    path_id    INTEGER NOT NULL REFERENCES paths (id) ON DELETE CASCADE,
32	    skill_id   INTEGER REFERENCES skills (id) ON UPDATE CASCADE,
33	    kind       TEXT    NOT NULL CHECK (kind IN ('done', 'undone', 'skipped', 'path_changed')),
34	    at         TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
35	    CHECK ((kind = 'path_changed') = (skill_id IS NULL))
36	) STRICT;
37	
38	CREATE INDEX progress_events_profile_id ON progress_events (profile_id);
39	CREATE INDEX progress_events_path_id ON progress_events (path_id);
40	CREATE INDEX progress_events_skill_id ON progress_events (skill_id);
41
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\domain\\progress.rs"
}
```

**Result:**

```
1	//! Progress on a learning path: totals, the next step, history, and what changed.
2	
3	use std::{fmt, str::FromStr};
4	
5	use serde::Serialize;
6	
7	use super::{
8	    path::{LearningPath, PathDiff, PathStep, StepStatus, Version},
9	    skill::UnknownVariant,
10	};
11	
12	/// What happened, as recorded in `progress_events`.
13	#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
14	#[serde(rename_all = "snake_case")]
15	pub enum ProgressKind {
16	    Done,
17	    Undone,
18	    Skipped,
19	    PathChanged,
20	}
21	
22	impl ProgressKind {
23	    /// The name stored in the database.
24	    pub const fn as_str(self) -> &'static str {
25	        match self {
26	            Self::Done => "done",
27	            Self::Undone => "undone",
28	            Self::Skipped => "skipped",
29	            Self::PathChanged => "path_changed",
30	        }
31	    }
32	}
33	
34	impl From<StepStatus> for ProgressKind {
35	    /// The event for setting a step to `status`; going back to `Todo` is an undo.
36	    fn from(status: StepStatus) -> Self {
37	        match status {
38	            StepStatus::Todo => Self::Undone,
39	            StepStatus::Done => Self::Done,
40	            StepStatus::Skipped => Self::Skipped,
41	        }
42	    }
43	}
44	
45	impl fmt::Display for ProgressKind {
46	    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
47	        f.write_str(self.as_str())
48	    }
49	}
50	
51	impl FromStr for ProgressKind {
52	    type Err = UnknownVariant;
53	
54	    fn from_str(s: &str) -> Result<Self, Self::Err> {
55	        match s {
56	            "done" => Ok(Self::Done),
57	            "undone" => Ok(Self::Undone),
58	            "skipped" => Ok(Self::Skipped),
59	            "path_changed" => Ok(Self::PathChanged),
60	            other => Err(UnknownVariant {
61	                kind: "progress kind",
62	                value: other.to_owned(),
63	                expected: "done, undone, skipped or path_changed",
64	            }),
65	        }
66	    }
67	}
68	
69	/// One recorded event: a step's status changed, or a new path version was made.
70	#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
71	pub struct ProgressEvent {
72	    pub kind: ProgressKind,
73	    pub version: Version,
74	    /// The step's skill name; `None` for `PathChanged`.
75	    pub skill: Option<String>,
76	    /// UTC, ISO 8601.
77	    pub at: String,
78	}
79	
80	/// Totals for one path. Skipped steps count toward neither the time nor the steps left.
81	#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
82	pub struct Progress {
83	    pub steps: usize,
84	    pub done_steps: usize,
85	    pub skipped_steps: usize,
86	    pub total_minutes: u32,
87	    pub done_minutes: u32,
88	    pub remaining_minutes: u32,
89	    /// Share of the planned time already done, 0 to 100.
90	    pub percent: u32,
91	}
92	
93	impl From<&LearningPath> for Progress {
94	    fn from(path: &LearningPath) -> Self {
95	        let count = |status| path.steps.iter().filter(|s| s.s
... [4458 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "git diff HEAD -- src/http.rs src/http/api.rs src/http/pages.rs src/http/views.rs src/domain/profile.rs src/store.rs tests/common/mod.rs 2>/dev/null",
  "description": "Show diff of changed source files"
}
```

**Result:**

```
diff --git a/src/domain/profile.rs b/src/domain/profile.rs
index af4ab88..dc90a11 100644
--- a/src/domain/profile.rs
+++ b/src/domain/profile.rs
@@ -8,7 +8,7 @@ use std::{collections::HashSet, fmt};
 use serde::{Deserialize, Serialize};
 use thiserror::Error;
 
-use super::skill::{Skill, UnknownVariant};
+use super::skill::{Skill, SkillId, UnknownVariant};
 use value::clean_text;
 pub use value::{GoalKind, Level, SkillName, Years};
 
@@ -197,6 +197,17 @@ pub struct Goal {
     pub targets: Vec<Skill>,
 }
 
+impl Goal {
+    /// The names of the targets among `ids`, in goal order.
+    pub fn target_names(&self, ids: &[SkillId]) -> Vec<&str> {
+        self.targets
+            .iter()
+            .filter(|t| ids.contains(&t.id))
+            .map(|t| t.name.as_str())
+            .collect()
+    }
+}
+
 /// A stored skill profile.
 #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
 pub struct Profile {
@@ -240,6 +251,27 @@ mod tests {
         }
     }
 
+    #[test]
+    fn target_names_follow_goal_order() {
+        let skill = |id: i64, name: &str| Skill {
+            id: SkillId::new(id),
+            name: name.to_owned(),
+            parent: None,
+            source: crate::domain::skill::SkillSource::Graph,
+        };
+        let goal = Goal {
+            kind: GoalKind::Stack,
+            title: "Web".to_owned(),
+            targets: vec![
+                skill(9, "React.js"),
+                skill(26, "TypeScript"),
+                skill(13, "Docker"),
+            ],
+        };
+        let ids = [SkillId::new(26), SkillId::new(9)];
+        assert_eq!(goal.target_names(&ids), ["React.js", "TypeScript"]);
+    }
+
     #[test]
     fn new_profile_trims_name_and_title() {
         let profile = NewProfile::new(" Ada ", Years::default(), goal(&["Rust"]), vec![]).unwrap();
diff --git a/src/http.rs b/src/http.rs
index aadac40..5786f9f 100644
--- a/src/http.rs
+++ b/src/http.rs
@@ -1,10 +1,11 @@
 //! The HTTP layer: thin axum handlers for the JSON API and the HTML pages.
 //!
-//! Handlers parse input, call `store` and `domain` (and later `advisor`), and render.
-//! They hold no business rules.
+//! Handlers parse input, run a shared flow (`flow`: load, change, recompute through `store`
+//! and `domain`), and render JSON or HTML. They hold no business rules.
 
 mod api;
 mod extract;
+mod flow;
 mod form;
 mod pages;
 mod views;
@@ -15,16 +16,7 @@ use axum::{Json, Router, http::StatusCode, routing::get};
 use serde::Serialize;
 use tower_http::{timeout::TimeoutLayer, trace::TraceLayer};
 
-use crate::{
-    AppState,
-    domain::{
-        gap::{self, Gap},
-        profile::{Profile, ProfileId, SkillName},
-        skill::SkillId,
-    },
-    error::AppError,
-    store,
-};
+use crate::AppState;
 
 /// Requests taking longer than this get a 408.
 const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
@@ -52,69 +44,3 @@ async fn health() -> Json<Health> {
         version: env!("CARGO_PKG_VERSION"),
     })
 }
-
-/// Lo
... [14330 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\http\\views\\path.rs"
}
```

**Result:**

```
1	//! The learning-path section of a profile page: progress, the next step, the steps with
2	//! their controls, what changed since the previous version, and recent history.
3	
4	use maud::{Markup, html};
5	
6	use super::source_badge;
7	use crate::domain::{
8	    path::{Advisor, PathDiff, PathStep, StepStatus},
9	    profile::ProfileId,
10	    progress::{PathReport, ProgressEvent, ProgressKind},
11	    skill::Skill,
12	};
13	
14	/// The path for profile `id`, or a button to build it when there is none yet.
15	pub(super) fn section(id: ProfileId, report: Option<&PathReport>) -> Markup {
16	    html! {
17	        section #path {
18	            @match report {
19	                None => {
20	                    h2 { "Learning path" }
21	                    p.muted { "Turn the gap into ordered steps with time estimates, then track your progress." }
22	                    form method="post" action={ "/profiles/" (id) "/path" } {
23	                        button type="submit" { "Build my learning path" }
24	                    }
25	                },
26	                Some(report) => (path(id, report)),
27	            }
28	        }
29	    }
30	}
31	
32	fn path(id: ProfileId, report: &PathReport) -> Markup {
33	    let progress = &report.progress;
34	    html! {
35	        h2 {
36	            "Learning path " span.badge { "v" (report.path.version) } " "
37	            (advisor_badge(&report.path.produced_by))
38	        }
39	        div.bar role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=(progress.percent) {
40	            div.fill style={ "width: " (progress.percent) "%" } {}
41	        }
42	        p.muted {
43	            (progress.done_steps) " of " (progress.steps) " steps done · "
44	            (duration(progress.done_minutes)) " of " (duration(progress.total_minutes)) " · "
45	            strong { (duration(progress.remaining_minutes)) " left" }
46	            @if progress.skipped_steps > 0 { " · " (progress.skipped_steps) " skipped" }
47	        }
48	        @match (&report.next, report.path.steps.is_empty()) {
49	            (Some(next), _) => p.next {
50	                strong { "Next up: " } (next.skill.name) " (" (duration(next.est_minutes.get())) ")"
51	            },
52	            (None, true) => p.next { "Nothing to learn: the gap is empty." },
53	            (None, false) => p.next { strong { "All done." } " Every step is done or skipped." },
54	        }
55	        @if let Some(diff) = &report.changes { (changes(diff)) }
56	        ol.steps {
57	            @for step in &report.path.steps { (step_item(id, step)) }
58	        }
59	        @if !report.history.is_empty() {
60	            details {
61	                summary { "History" }
62	                ul.plain { @for event in &report.history { li { (event_line(event)) } } }
63	            }
64	        }
65	    }
66	}
67	
68	fn advisor_badge(advisor: &Advisor) -> Markup {
69	    html! {
70	        @match advisor {
71	            Advisor::Llm => span.badge.cu
... [4615 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"fn \\|StatusCode::\" tests/path_api.rs | head -50; grep -n \"Store\\|Internal\\|corrupt\" src/error.rs src/store.rs | head -20; grep -rn \"dashes\\|--\\|-\" src/domain/path* src/http/flow.rs src/store/paths.rs | head",
  "description": "Skim tests and error types"
}
```

**Result:**

```
13:async fn app_with_ada() -> Router {
16:    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
20:async fn build(app: &Router) -> Value {
22:    assert_eq!(built.status, StatusCode::CREATED, "{}", built.body);
26:fn step_names(report: &Value) -> Vec<&str> {
35:fn names(list: &Value) -> Vec<&str> {
43:async fn set(app: &Router, skill: impl std::fmt::Display, status: &str) -> Value {
47:    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
52:async fn building_a_path_orders_and_estimates_the_gap() {
78:        StatusCode::OK,
89:async fn marking_steps_moves_next_and_progress() {
110:async fn changing_the_gap_makes_a_new_version_with_a_diff() {
116:    assert_eq!(removed.status, StatusCode::OK);
141:async fn bad_path_requests_are_rejected() {
144:    assert_eq!(before.status, StatusCode::NOT_FOUND);
154:    assert_eq!(early.status, StatusCode::NOT_FOUND);
160:            StatusCode::NOT_FOUND,
165:            StatusCode::NOT_FOUND,
173:            StatusCode::NOT_FOUND,
181:            StatusCode::BAD_REQUEST,
189:            StatusCode::BAD_REQUEST,
src/error.rs:11:use crate::{domain::profile::ProfileError, store::StoreError};
src/error.rs:26:    Store(#[from] StoreError),
src/error.rs:28:    Internal(#[from] anyhow::Error),
src/error.rs:38:            Self::Store(_) | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
src/error.rs:57:            Self::Store(err) => tracing::error!(error = ?err, "store failure"),
src/error.rs:58:            Self::Internal(err) => tracing::error!(error = ?err, "internal failure"),
src/error.rs:103:        let err = AppError::Store(StoreError::Corrupt("secret detail".into()));
src/store.rs:28:pub enum StoreError {
src/store.rs:37:impl StoreError {
src/store.rs:39:    pub(crate) fn corrupt(cause: impl Into<Box<dyn StdError + Send + Sync>>) -> Self {
src/store.rs:52:/// Returns [`StoreError`] if the URL is invalid, the file can't be opened, or a migration fails.
src/store.rs:53:pub async fn connect(database_url: &str) -> Result<SqlitePool, StoreError> {
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"mod \\|pub use\" src/lib.rs src/domain.rs",
  "description": "Check module visibility"
}
```

**Result:**

```
src/lib.rs:8:pub mod config;
src/lib.rs:9:pub mod domain;
src/lib.rs:10:pub mod error;
src/lib.rs:11:mod http;
src/lib.rs:12:pub mod store;
src/lib.rs:20:pub use config::Config;
src/lib.rs:21:pub use error::AppError;
src/domain.rs:6:pub mod alias;
src/domain.rs:7:pub mod gap;
src/domain.rs:8:pub mod path;
src/domain.rs:9:pub mod profile;
src/domain.rs:10:pub mod progress;
src/domain.rs:11:pub mod skill;
```

**Tool call: `SubagentHandback`**

```
{
  "message": "I found no panics in non-test code. The new files contain no `unwrap`, `expect` or slice indexing: they use `get`, `get_mut` and `checked_div`, and every row is validated through `TryFrom` at the `store` boundary. SQL is bound everywhere, routes use `/{id}`, and body extractors come last. Since you report the gate passing, I did not re-run clippy or the tests. Findings by severity:\n\n**Bugs and correctness**\n1. `src/http/flow.rs:62-64`, `79-91` and `96-101`: the gap write and the new path version are not atomic. `store::gaps::add`, `remove` or `clear` commits first. If `paths::save_plan` then fails, the caller gets a 500 even though the gap did change, and the path is now out of date with the gap. Fix: let `save_plan` take a `&mut SqliteConnection`, then run the override write, the `exists` check and `save_plan` in one `pool.begin_with(\"BEGIN IMMEDIATE\")` transaction.\n2. `src/http/flow.rs:113-114` and `170`: the plan comes from a gap read outside the `save_plan` transaction. Two concurrent gap edits can save a version built from the older gap after a newer one. The `BEGIN IMMEDIATE` only covers the latest-version read. Fix: same as #1, compute the gap inside the transaction.\n3. `src/store/paths.rs:88-105`: `latest_two` reads the path rows and then each path's steps through a plain pooled connection. A concurrent `save_plan` can land in between, so the diff may compare against the wrong \"previous\". Fix: `let mut tx = pool.begin().await?;` and read everything through `&mut tx`.\n4. `src/domain/path.rs:226-228`: statuses carry over only from the immediately previous version. If a step is marked done in v1, dropped in v2 and re-added in v3, it comes back as `Todo`. If that is intended, state it in the doc comment. If not, carry the statuses forward from the profile's whole history.\n\n**Rule violations**\n5. `src/store/paths.rs:246-252`: the `advisor` column is parsed with an ad-hoc `match` and a `format!` string error. Elsewhere you use `FromStr` and `UnknownVariant`. Fix: add an `AdvisorKind { Llm, Rules }` enum with `FromStr` and `as_str`, then build `Advisor` from the kind plus `fallback_reason`.\n6. `src/domain/progress.rs:75-77`: `skill: Option<String>` (a display name) and `at: String` are stringly typed. Fix: use `Option<Skill>` (or `SkillId` plus the name), and a timestamp newtype `struct Timestamp(String)` parsed at the store boundary.\n7. `src/http/flow.rs:104-119`: the `# Errors` section of `build_path` leaves out `AppError::Internal`, which line 117 can return. `find_profile` (line 23) has no `# Errors` section.\n\n**Idiom nits**\n8. `src/domain/path.rs:255`: `LearningPath::next` reads like `Iterator::next`. Rename it to `next_step`.\n9. `src/domain/path/plan.rs:110-111`: \"about 10 hours\" and \"about 20 hours\" are hard-coded. They drift if `NARROW_SKILL` or `BROAD_SKILL` change. Fix: `format!(\"... about {} hours.\", NARROW_SKILL / 60)`.\n10. `src/http/pages.rs:71-72`: `show` loads the profile twice, once in `p
... [1399 more characters not shown]
```

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
