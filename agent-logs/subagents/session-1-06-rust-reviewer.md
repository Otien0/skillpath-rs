# Session 1, subagent 6: rust-reviewer: Review P2 gap analysis code

### User

Review the uncommitted P2 (gap analysis) changes in ~\Desktop\proxify\skillpath-rs for idiomatic Rust, correctness and the project rules in AGENTS.md and .claude/rules/*. Do NOT edit files and do NOT run git add/commit. Use `git diff` and `git status` (new untracked files: src/domain/gap.rs, src/store/gaps.rs, src/http/views/gap.rs, migrations/0002_gap_overrides.sql, tests/gap_api.rs). Changed: src/domain/skill.rs (ancestors), src/domain/profile/value.rs (Level::COMPETENT), src/lib.rs (graph in AppState), src/http.rs (profile_with_gap, gap_of, find_profile helpers), src/http/api.rs, src/http/pages.rs, src/http/views.rs, tests/pages.rs, tests/common/mod.rs, src/store.rs.

Design intent: domain::gap::analyze is pure; targets pull in unknown graph ancestors root-first; known = level >= 3; overrides (add/remove, upsert per skill) applied after; adds come last sorted by name; remove of a non-gap skill is accepted and ignored by analyze. In Git Bash prefix cargo with `export PATH="$HOME/.cargo/bin:$PATH"` and use -j 4. The gate already passes (fmt, clippy -D warnings, 84 tests).

Report concrete findings ranked by severity (bug, rule violation, idiom nit), each with file:line and a suggested fix. Keep it under 500 words.

**Tool call: `Bash`**

```
{
  "command": "git diff HEAD -- src tests migrations | head -900; cat migrations/0002_gap_overrides.sql",
  "description": "Show code diff"
}
```

**Result:**

```
warning: in the working copy of 'src/domain.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/domain/skill.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/pages.rs', LF will be replaced by CRLF the next time Git touches it
diff --git a/src/domain.rs b/src/domain.rs
index 40720ea..7ca9f95 100644
--- a/src/domain.rs
+++ b/src/domain.rs
@@ -4,5 +4,6 @@
 //! modules depend on this module, never the other way round.
 
 pub mod alias;
+pub mod gap;
 pub mod profile;
 pub mod skill;
diff --git a/src/domain/profile/value.rs b/src/domain/profile/value.rs
index ecc5cc1..1484e5b 100644
--- a/src/domain/profile/value.rs
+++ b/src/domain/profile/value.rs
@@ -37,6 +37,11 @@ impl Level {
     pub const MIN: u8 = 1;
     pub const MAX: u8 = 5;
 
+    /// Level 3, "competent": the third of the five Dreyfus stages (novice, advanced beginner,
+    /// competent, proficient, expert). From here on, a skill counts as known for the gap
+    /// analysis (decision D7).
+    pub const COMPETENT: Self = Self(3);
+
     pub const fn get(self) -> u8 {
         self.0
     }
diff --git a/src/domain/skill.rs b/src/domain/skill.rs
index 8121fd0..02b94b2 100644
--- a/src/domain/skill.rs
+++ b/src/domain/skill.rs
@@ -208,6 +208,20 @@ impl SkillGraph {
             .and_then(|id| self.skills.get(id))
     }
 
+    /// The graph ancestors of `id`, root first (empty for a root, or for a skill the graph
+    /// doesn't have, such as a custom one). Terminates because `from_raw` rejects cycles.
+    pub fn ancestors(&self, id: SkillId) -> Vec<&Skill> {
+        let mut chain: Vec<&Skill> = std::iter::successors(
+            self.get(id)
+                .and_then(|s| s.parent)
+                .and_then(|p| self.get(p)),
+            |s| s.parent.and_then(|p| self.get(p)),
+        )
+        .collect();
+        chain.reverse();
+        chain
+    }
+
     pub fn len(&self) -> usize {
         self.skills.len()
     }
diff --git a/src/http.rs b/src/http.rs
index be536e5..5252a17 100644
--- a/src/http.rs
+++ b/src/http.rs
@@ -1,6 +1,6 @@
 //! The HTTP layer: thin axum handlers for the JSON API and the HTML pages.
 //!
-//! Handlers parse input, call `store` (and later `domain` and `advisor`), and render.
+//! Handlers parse input, call `store` and `domain` (and later `advisor`), and render.
 //! They hold no business rules.
 
 mod api;
@@ -15,7 +15,15 @@ use axum::{Json, Router, http::StatusCode, routing::get};
 use serde::Serialize;
 use tower_http::{timeout::TimeoutLayer, trace::TraceLayer};
 
-use crate::AppState;
+use crate::{
+    AppState,
+    domain::{
+        gap::{self, Gap},
+        profile::{Profile, ProfileId},
+    },
+    error::AppError,
+    store,
+};
 
 /// Requests taking longer than this get a 408.
 const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
@@ -43,3 +51,29 @@ async fn health() -> Json<Health> {
         version: env!("CARGO_PKG_VERSION"),
   
... [13508 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\domain\\gap.rs"
}
```

**Result:**

```
1	//! Gap analysis: the skills a profile still needs for its goal (decision D7).
2	//!
3	//! Starting from the goal's targets, each target pulls in its graph ancestors (a parent
4	//! groups its children, so it is the foundation to learn first). Skills the user knows at
5	//! [`Level::COMPETENT`] or above drop out; then the user's own adds and removes apply.
6	//! Pure and deterministic: the same inputs always give the same gap, in the same order.
7	
8	use std::{
9	    collections::{HashMap, HashSet},
10	    fmt,
11	    str::FromStr,
12	};
13	
14	use serde::{Deserialize, Serialize};
15	
16	use super::{
17	    profile::{Level, Profile, SkillName, UserSkill},
18	    skill::{Skill, SkillGraph, SkillId, UnknownVariant, name_key},
19	};
20	
21	/// What the user did to one skill of the gap.
22	#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
23	#[serde(rename_all = "lowercase")]
24	pub enum GapAction {
25	    /// Put a skill into the gap that the goal alone wouldn't need.
26	    Add,
27	    /// Take a skill out of the gap although the goal needs it.
28	    Remove,
29	}
30	
31	impl GapAction {
32	    pub const fn as_str(self) -> &'static str {
33	        match self {
34	            Self::Add => "add",
35	            Self::Remove => "remove",
36	        }
37	    }
38	}
39	
40	impl fmt::Display for GapAction {
41	    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
42	        f.write_str(self.as_str())
43	    }
44	}
45	
46	impl FromStr for GapAction {
47	    type Err = UnknownVariant;
48	
49	    fn from_str(s: &str) -> Result<Self, Self::Err> {
50	        match s {
51	            "add" => Ok(Self::Add),
52	            "remove" => Ok(Self::Remove),
53	            other => Err(UnknownVariant {
54	                kind: "gap action",
55	                value: other.to_owned(),
56	                expected: "add or remove",
57	            }),
58	        }
59	    }
60	}
61	
62	/// A request to add a skill to a gap, by name: a graph name, an alias or a new custom skill.
63	#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
64	#[serde(deny_unknown_fields)]
65	pub struct NewGapSkill {
66	    pub name: SkillName,
67	}
68	
69	/// A user's add or remove for one skill of one profile's gap.
70	#[derive(Debug, Clone, PartialEq, Eq)]
71	pub struct GapOverride {
72	    pub skill: Skill,
73	    pub action: GapAction,
74	}
75	
76	/// Why a skill is in the gap.
77	#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
78	#[serde(tag = "kind", rename_all = "snake_case")]
79	pub enum GapReason {
80	    /// One of the goal's target skills.
81	    Target,
82	    /// A graph ancestor of these targets (in goal order): the grouping skill to learn first.
83	    Foundation { of: Vec<SkillId> },
84	    /// Added by the user.
85	    Added,
86	}
87	
88	/// One skill to learn or strengthen.
89	#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
90	pub struct GapItem {
91	    pub skill: Skill,
92	    pub reason: GapReason,
93	    /// The user's current level, 
... [12282 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\store\\gaps.rs"
}
```

**Result:**

```
1	//! The `gap_overrides` table: the skills a user added to or removed from a profile's gap.
2	
3	use sqlx::{FromRow, SqlitePool};
4	
5	use super::{
6	    StoreError,
7	    skills::{SkillRow, resolve_or_create},
8	};
9	use crate::domain::{
10	    gap::{GapAction, GapOverride},
11	    profile::{ProfileId, SkillName},
12	    skill::{Skill, SkillId},
13	};
14	
15	#[derive(FromRow)]
16	struct OverrideRow {
17	    #[sqlx(flatten)]
18	    skill: SkillRow,
19	    action: String,
20	}
21	
22	impl TryFrom<OverrideRow> for GapOverride {
23	    type Error = StoreError;
24	
25	    fn try_from(row: OverrideRow) -> Result<Self, Self::Error> {
26	        Ok(Self {
27	            skill: row.skill.try_into()?,
28	            action: row.action.parse().map_err(StoreError::corrupt)?,
29	        })
30	    }
31	}
32	
33	/// Every add and remove for `profile`'s gap, ordered by skill name.
34	///
35	/// # Errors
36	/// Returns [`StoreError`] on any database failure or an invalid stored row.
37	pub async fn overrides(
38	    pool: &SqlitePool,
39	    profile: ProfileId,
40	) -> Result<Vec<GapOverride>, StoreError> {
41	    let rows: Vec<OverrideRow> = sqlx::query_as(
42	        "SELECT s.id, s.name, s.parent_id, s.source, o.action
43	         FROM gap_overrides o JOIN skills s ON s.id = o.skill_id
44	         WHERE o.profile_id = ? ORDER BY s.name",
45	    )
46	    .bind(profile.get())
47	    .fetch_all(pool)
48	    .await?;
49	    rows.into_iter().map(GapOverride::try_from).collect()
50	}
51	
52	/// Adds the skill called `name` to `profile`'s gap, resolving aliases and creating a
53	/// custom skill for a name nobody used before, in one transaction. Adding a skill the
54	/// user removed earlier puts it back. The profile must exist.
55	///
56	/// # Errors
57	/// Returns [`StoreError`] on any database failure; nothing is written in that case.
58	pub async fn add(
59	    pool: &SqlitePool,
60	    profile: ProfileId,
61	    name: &SkillName,
62	) -> Result<Skill, StoreError> {
63	    let mut tx = pool.begin().await?;
64	    let skill = resolve_or_create(&mut tx, name).await?;
65	    // A later add or remove for the same skill replaces the earlier one.
66	    sqlx::query(
67	        "INSERT INTO gap_overrides (profile_id, skill_id, action) VALUES (?, ?, ?)
68	         ON CONFLICT (profile_id, skill_id) DO UPDATE SET action = excluded.action",
69	    )
70	    .bind(profile.get())
71	    .bind(skill.id.get())
72	    .bind(GapAction::Add.as_str())
73	    .execute(&mut *tx)
74	    .await?;
75	    tx.commit().await?;
76	    Ok(skill)
77	}
78	
79	/// Removes skill `skill` from `profile`'s gap. Returns `false`, and writes nothing, if
80	/// there is no such skill. The profile must exist.
81	///
82	/// # Errors
83	/// Returns [`StoreError`] on any database failure.
84	pub async fn remove(
85	    pool: &SqlitePool,
86	    profile: ProfileId,
87	    skill: SkillId,
88	) -> Result<bool, StoreError> {
89	    let done = sqlx::query(
90	        "INSERT INTO gap_overrides (profile_id, sk
... [3337 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\http\\views\\gap.rs"
}
```

**Result:**

```
1	//! The gap section of a profile page: what to learn, what is known, and what was removed.
2	
3	use maud::{Markup, html};
4	
5	use super::{level_dots, source_badge};
6	use crate::domain::{
7	    gap::{Gap, GapItem, GapReason},
8	    profile::{Level, Profile},
9	    skill::{Skill, SkillId},
10	};
11	
12	/// The gap for `profile`, with a remove button per skill, a restore button per removed
13	/// skill, and a form to add any skill (`#skill-names` suggests names from the graph).
14	pub(super) fn section(profile: &Profile, gap: &Gap) -> Markup {
15	    let base = format!("/profiles/{}/gap/skills", profile.id);
16	    html! {
17	        section #gap {
18	            h2 { "Gap analysis" }
19	            p.muted {
20	                "Your goal's target skills, plus the skills that group them in the graph (learn those first). "
21	                "Skills you know at level " (Gap::KNOWN_LEVEL.get()) " or above are left out."
22	            }
23	            @if gap.missing.is_empty() {
24	                p { strong { "Nothing missing." } " You know every skill this goal needs." }
25	            } @else {
26	                p { strong { (gap.missing.len()) " skills to learn" } }
27	                table {
28	                    tr { th { "Skill" } th { "Why" } th { "You now" } th {} }
29	                    @for item in &gap.missing { (missing_row(item, &profile.goal.targets, &base)) }
30	                }
31	            }
32	            @if !gap.known.is_empty() {
33	                h3 { "Already known" }
34	                ul.chips {
35	                    @for user_skill in &gap.known {
36	                        li { (user_skill.skill.name) " " span.dots { (level_dots(user_skill.level.get())) } }
37	                    }
38	                }
39	            }
40	            @if !gap.removed.is_empty() {
41	                h3 { "Removed by you" }
42	                ul.chips {
43	                    @for skill in &gap.removed {
44	                        li {
45	                            s { (skill.name) } " "
46	                            form.inline method="post" action=(base) {
47	                                input type="hidden" name="name" value=(skill.name);
48	                                button.link type="submit" { "restore" }
49	                            }
50	                        }
51	                    }
52	                }
53	            }
54	            form.add method="post" action=(base) {
55	                label for="gap-name" { "Add a skill to the gap (a name not in the graph becomes a custom skill)" }
56	                div.inline-field {
57	                    input #gap-name name="name" list="skill-names" required placeholder="Docker";
58	                    button type="submit" { "Add" }
59	                }
60	            }
61	        }
62	    }
63	}
64	
65	fn missing_row(item: &GapItem, targets: &[Skill], base: &str) -> Markup {
66	    html! {
67	        tr {
68	            td { (item.skill.name) " " (source_badge(&
... [2125 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"fn \\|assert_eq!(.*status\" tests/gap_api.rs | head -40; grep -n \"targets\" src/domain/profile/*.rs | head -20; grep -n \"D7\" .worklog/README.md | head; git diff HEAD --stat -- README.md docs",
  "description": "Inspect tests, target dedupe, worklog"
}
```

**Result:**

```
13:fn names(list: &Value) -> Vec<&str> {
26:async fn app_with_ada() -> axum::Router {
29:    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
34:async fn the_gap_lists_targets_after_their_foundations() {
37:    assert_eq!(gap.status, StatusCode::OK);
52:async fn competent_skills_leave_the_gap_and_weaker_ones_show_their_level() {
65:async fn adding_and_removing_skills_changes_the_gap() {
73:    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
82:    assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
104:async fn adding_an_unknown_name_creates_a_custom_skill() {
118:async fn bad_gap_requests_are_rejected() {
154:        assert_eq!(response.status, status, "{}", response.body);
169:### D7. Gap: targets plus unknown graph ancestors; "known" means level 3 or above; overrides as upserts
 README.md             | 33 ++++++++++++++++++++++++++++-----
 docs/PHASES.md        |  2 +-
 docs/REQUIREMENTS.md  |  2 +-
 docs/system-design.md |  6 ++++--
 4 files changed, 34 insertions(+), 9 deletions(-)
```

**Tool call: `Grep`**

```
{
  "pattern": "dedup|HashSet|seen|duplicate",
  "path": "~\\Desktop\\proxify\\skillpath-rs\\src",
  "output_mode": "content"
}
```

**Result:**

```
src\domain\alias.rs:2://! "Golang", "Postgres" for "PostgreSQL"). Without this, they would become duplicate
src\domain\gap.rs:9:    collections::{HashMap, HashSet},
src\domain\gap.rs:182:/// The skills the goal needs, in first-seen order, with one entry per skill.
src\domain\gap.rs:215:/// Known skills the goal touches, each once, in first-seen order.
src\domain\gap.rs:219:    seen: HashSet<SkillId>,
src\domain\gap.rs:224:        if self.seen.insert(user_skill.skill.id) {
src\domain\profile.rs:6:use std::{collections::HashSet, fmt};
src\domain\profile.rs:114:        if let Some(duplicate) = first_duplicate(&goal.targets) {
src\domain\profile.rs:115:            return Err(ProfileError::DuplicateTarget(duplicate));
src\domain\profile.rs:117:        if let Some(duplicate) = first_duplicate(skills.iter().map(|s| &s.name)) {
src\domain\profile.rs:118:            return Err(ProfileError::DuplicateSkill(duplicate));
src\domain\profile.rs:155:fn first_duplicate<'a>(names: impl IntoIterator<Item = &'a SkillName>) -> Option<String> {
src\domain\profile.rs:156:    let mut seen = HashSet::new();
src\domain\profile.rs:159:        .find(|name| !seen.insert(name.key()))
src\domain\profile.rs:257:    fn new_profile_rejects_duplicates_ignoring_case() {
src\domain\profile.rs:266:    fn new_profile_treats_an_alias_as_a_duplicate() {
src\domain\skill.rs:147:    /// Returns a [`GraphError`] for invalid JSON, empty or duplicate names, duplicate ids,
src\domain\skill.rs:310:        let mut seen = std::collections::HashSet::new();
src\domain\skill.rs:314:                    seen.contains(&parent),
src\domain\skill.rs:319:            seen.insert(skill.id);
src\domain\skill.rs:321:        assert_eq!(seen.len(), graph.len());
src\domain\skill.rs:338:    fn rejects_duplicate_ids_and_names() {
```

**Tool call: `SubagentHandback`**

```
{
  "message": "I found no panics in non-test code, no swallowed errors and no SQL injection risk. Every query binds its parameters, the add runs in one transaction, and no sqlx types reach `domain/`. I didn't re-run clippy or the tests because you said the gate passes. Findings by severity:\n\n**Medium (logic)**\n\n1. `src/domain/gap.rs:151-155`: an add for a skill the user already knows (level 3 or above, and a target or ancestor) is not in `needed.index`. So it shows up twice: in `missing` as `Added` and in `known`. The doc at 119-120 says \"overrides can never make the gap inconsistent\", which this breaks. Fix: drop added ids from `known` before returning:\n   `known.skills.retain(|s| !added.iter().any(|a| a.id == s.skill.id));`\n   Or document that an explicit add wins, and add a test either way.\n\n2. `src/domain/gap.rs:146-149`: removing a target leaves its foundations in place. The reason still says \"foundation for React.js\" even though React.js is gone (the view's `target_names` at `views/gap.rs:100` still finds it in `goal.targets`). Either prune foundations whose `of` targets are all removed, or keep them on purpose and log that in D7. Add a test for whichever you choose.\n\n**Low (rules and robustness)**\n\n3. `src/domain/gap.rs:193,204`: indexing `self.items[at]` is non-test code that could panic. It is safe by invariant, but the brief asks for none. Fix:\n   `if let Some((_, GapReason::Foundation { of: t })) = self.items.get_mut(at) { t.push(of) }`\n   For line 204, use `if let Some(item) = self.items.get_mut(at) { item.1 = GapReason::Target }`.\n\n4. `src/http/api.rs:89-107` and `src/http/pages.rs:70-95`: the API and page handlers repeat the same three steps: find the profile, change the gap in the store, then map the store result to `NotFound { entity: \"skill\", .. }`. Move that into helpers in `http.rs`, next to `gap_of`:\n   `async fn remove_from_gap(state: &AppState, id: ProfileId, skill: SkillId) -> Result<Profile, AppError>`\n   Then each handler is one call plus a render.\n\n5. `src/store/gaps.rs:84-100`: removing a skill that is only in the gap because the user added it writes a `remove` row. The skill then disappears without being listed under \"Removed by you\", so it has no restore button, and a stale row stays in the table. You may accept this as \"remove of a non-gap skill is ignored\", but deleting the row is cleaner: `DELETE FROM gap_overrides WHERE profile_id = ? AND skill_id = ? AND action = 'add'` when the skill isn't needed. Otherwise, say in the doc that removing an add just hides it.\n\n6. `src/http/api.rs:89-91` and `src/http/pages.rs:75-77`: the profile is checked first and the write happens later in a separate statement. If the profile were deleted in between, the foreign key would fail and surface as a 500 `Store` error instead of a 404. There is no delete route yet, so this can't happen today. Worth noting, or map the foreign-key violation to `NotFound` in `StoreError`.\n\n**Nits**\n\n7. `src/domain/ga
... [769 more characters not shown]
```

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
