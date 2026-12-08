# Session 1, subagent 12: rust-reviewer: Review the replan fallback fix

### User

Review the uncommitted diff in ~\Desktop\proxify\skillpath-rs (run `git diff` there; build with `export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TARGET_DIR=target/gate`). Do not edit files.

Context: a live run showed that when Claude failed on a replan (a `refusal` stop), `FallbackAdvisor` saved the rules' plan, which replaced Claude's estimates and rationales with rule defaults for every step, even when the gap was unchanged (a rebuild returned 201 with a new version full of re-estimates). The fix:
1. `src/domain/path/plan.rs`: new `rule_replan(graph, goal, gap, previous)` = `rule_plan` (pure rules baseline, previous order) but a step already on `previous` keeps its estimate, rationale and skip hint (via `PlannedStep::from(&PathStep)`). `rule_plan` itself stays the rules' own estimates because `llm/wire.rs` sends it to Claude as the `rule_minutes` baseline (carrying over there broke the deadband test).
2. `src/advisor/rules.rs`: `RuleAdvisor::plan` uses `rule_replan`.
3. `src/domain/path.rs`: `LearningPath::next_version` returns `None` for the same steps whatever the advisor (it used to treat a different `produced_by` alone as a change).
4. Tests: a unit test in plan.rs, an updated test in path.rs, and `a_failed_replan_never_overwrites_claudes_steps_with_defaults` in tests/advisor_api.rs. Docs: README, docs/system-design.md, .worklog/README.md (D10 "Looking back").

Check: correctness (any caller of `RuleAdvisor::plan` / `redo_with_rules` / the mid-plan gap race in src/http/flow.rs where carrying over previous steps would be wrong; the `anchor()` rule; the moved-version path), whether ignoring the advisor in `next_version` loses anything (e.g. a Rules version followed by an identical Claude plan), idiom, naming, docs accuracy, and the project rules in AGENTS.md (no em/en dashes, 400-line limit, 60-line functions, work log under 200 lines). Report findings ranked by severity, concise, with file:line.

**Tool call: `Bash`**

```
{
  "command": "git diff HEAD -- src tests && git status --short",
  "description": "Show code diff and status"
}
```

**Result:**

```
warning: in the working copy of 'src/advisor/rules.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/domain/path/plan.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/advisor_api.rs', LF will be replaced by CRLF the next time Git touches it
diff --git a/src/advisor/rules.rs b/src/advisor/rules.rs
index 3eaf225..b37a7a6 100644
--- a/src/advisor/rules.rs
+++ b/src/advisor/rules.rs
@@ -8,9 +8,10 @@ use crate::domain::path::{self, Advisor, PlannedStep};
 pub struct RuleAdvisor;
 
 impl RuleAdvisor {
-    /// The rule plan for `request.gap`, in the previous version's order where it can be.
+    /// The rules' plan for `request.gap`: the previous version's order where it can be,
+    /// and its estimates, rationales and hints for the steps it already had.
     pub fn plan(self, request: &AdviceRequest<'_>) -> Vec<PlannedStep> {
-        path::rule_plan(
+        path::rule_replan(
             request.graph,
             &request.profile.goal,
             request.gap,
diff --git a/src/domain/path.rs b/src/domain/path.rs
index d8b195a..37b7db3 100644
--- a/src/domain/path.rs
+++ b/src/domain/path.rs
@@ -18,7 +18,7 @@ use thiserror::Error;
 
 pub use check::{MAX_TEXT, PlanViolation, ProposedStep, check_plan};
 pub use diff::{PathDiff, Reestimate};
-pub use plan::{estimate, prerequisite_order, rule_plan};
+pub use plan::{estimate, prerequisite_order, rule_plan, rule_replan};
 pub use reorder::{MoveError, StepMove};
 pub use steady::{DEADBAND_PERCENT, steady};
 
@@ -252,8 +252,9 @@ pub struct LearningPath {
 
 impl LearningPath {
     /// The version that replaces `previous` with `plan`, or `None` if nothing would change
-    /// (same advisor, same steps in the same order with the same estimates, rationales and
-    /// skip hints).
+    /// (the same steps in the same order with the same estimates, rationales and skip
+    /// hints). The advisor alone is no change: a fallback that keeps every step saves
+    /// nothing, rather than a copy whose only news is a different badge.
     /// Each step takes its status from `remembered` (the last status of each skill in any
     /// earlier version); a skill never seen before starts as `Todo`.
     pub fn next_version(
@@ -262,7 +263,7 @@ impl LearningPath {
         produced_by: Advisor,
         remembered: &HashMap<SkillId, StepStatus>,
     ) -> Option<Self> {
-        if previous.is_some_and(|p| p.produced_by == produced_by && p.has_plan(&plan)) {
+        if previous.is_some_and(|p| p.has_plan(&plan)) {
             return None;
         }
         let steps = plan
@@ -359,8 +360,11 @@ mod tests {
         let v1 = LearningPath::next_version(None, plan.clone(), Advisor::RULES, &none).unwrap();
         let same = LearningPath::next_version(Some(&v1), plan.clone(), Advisor::RULES, &none);
         assert_eq!(same, None);
-        let by_llm = LearningPath::next_version(Some(&v1), plan, Advisor::Llm, &non
... [6470 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "export PATH=\"$HOME/.cargo/bin:$PATH\"; export CARGO_TARGET_DIR=target/gate; cargo clippy --all-targets -j 2 -- -D warnings 2>&1 | tail -5 && cargo test -j 2 2>&1 | grep -E \"test result|FAILED|panicked\" ; cargo fmt --check && echo FMT_OK",
  "description": "Run clippy, tests, fmt check",
  "run_in_background": true
}
```

**Result:**

```
Command running in background with ID: bib4ng2sg. Output is being written to: ~\AppData\Local\Temp\claude\0220ae68535ec280\<id>\tasks\bib4ng2sg.output. You will be notified when it completes -- do not poll that file or sleep while waiting. Read the file only if the user asks for progress, or if you need a line it prints before you can go on, such as a server's ready line or port.
```

**Tool call: `Grep`**

```
{
  "pattern": "RuleAdvisor|redo_with_rules|rule_plan|rule_replan|next_version|fn anchor|\\.plan\\(",
  "path": "~\\Desktop\\proxify\\skillpath-rs\\src",
  "output_mode": "content"
}
```

**Result:**

```
src\advisor.rs:5://! it can fail in many ways. [`RuleAdvisor`] applies the deterministic rules (D8) and can't
src\advisor.rs:26:pub use rules::RuleAdvisor;
src\advisor.rs:53:    pub fn anchor(&self) -> Option<&'a LearningPath> {
src\advisor.rs:70:            steps: RuleAdvisor.plan(request),
src\advisor.rs:79:    pub fn redo_with_rules(self, request: &AdviceRequest<'_>) -> Self {
src\advisor\fallback.rs:78:        advisor::RuleAdvisor,
src\advisor\fallback.rs:151:    async fn every_failure_falls_back_to_the_rule_plan_with_its_reason() {
src\advisor\fallback.rs:161:        let rule_steps = RuleAdvisor.plan(&request);
src\advisor\fallback.rs:189:        let advice = FallbackAdvisor::new(RuleAdvisor).advise(&request).await;
src\advisor\fallback.rs:225:        let redone = llm.redo_with_rules(&request);
src\advisor\fallback.rs:226:        assert_eq!(redone.steps, RuleAdvisor.plan(&request));
src\advisor\fallback.rs:234:            keyless.redo_with_rules(&request).produced_by.reason(),
src\advisor\fallback.rs:253:        let path = crate::domain::path::LearningPath::next_version(
src\advisor\llm\wire.rs:223:    let steps = path::rule_plan(graph, &profile.goal, gap, last_version)
src\advisor\rules.rs:1://! [`RuleAdvisor`]: the deterministic plan (decision D8), which is also the fallback.
src\advisor\rules.rs:8:pub struct RuleAdvisor;
src\advisor\rules.rs:10:impl RuleAdvisor {
src\advisor\rules.rs:14:        path::rule_replan(
src\advisor\rules.rs:23:impl PathAdvisor for RuleAdvisor {
src\advisor\rules.rs:26:            steps: self.plan(request),
src\domain\path.rs:21:pub use plan::{estimate, prerequisite_order, rule_plan, rule_replan};
src\domain\path.rs:260:    pub fn next_version(
src\domain\path.rs:350:        let path = LearningPath::next_version(None, plan, Advisor::RULES, &HashMap::new()).unwrap();
src\domain\path.rs:360:        let v1 = LearningPath::next_version(None, plan.clone(), Advisor::RULES, &none).unwrap();
src\domain\path.rs:361:        let same = LearningPath::next_version(Some(&v1), plan.clone(), Advisor::RULES, &none);
src\domain\path.rs:363:        let by_other = LearningPath::next_version(Some(&v1), plan.clone(), Advisor::Llm, &none);
src\domain\path.rs:366:        let v2 = LearningPath::next_version(Some(&v1), longer, Advisor::Llm, &none).unwrap();
src\domain\path.rs:374:            LearningPath::next_version(None, plan, Advisor::RULES, &HashMap::new()).unwrap();
src\domain\path.rs:378:            LearningPath::next_version(Some(&v1), plan, Advisor::RULES, &v1.statuses()).unwrap();
src\domain\path\diff.rs:140:        LearningPath::next_version(None, plan, Advisor::RULES, &HashMap::new()).unwrap()
src\domain\path\plan.rs:29:pub fn rule_plan(
src\domain\path\plan.rs:57:/// The rules' replan of `previous`: [`rule_plan`], except that a step already on
src\domain\path\plan.rs:61:pub fn rule_replan(
src\domain\path\plan.rs:72:    rule_plan(graph, goal, gap, previous)
src\domain\path\plan.rs:235:        let first = rule_plan(&g, &p.goal
... [1988 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\advisor.rs"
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
30	    path::{Advisor, LearningPath, PlanViolation, PlannedStep},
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
50	    /// The previous version when the LLM made it: the plan whose estimates a new LLM plan
51	    /// keeps where nothing changed (decision D10). A rule plan is no anchor: its estimates
52	    /// are the baseline every request already carries.
53	    pub fn anchor(&self) -> Option<&'a LearningPath> {
54	        self.previous
55	            .filter(|path| path.produced_by == Advisor::Llm)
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
67	    /// The rule plan for `request`, produced by the rules with an optional fallback reason.
68	    pub fn rules(request: &AdviceRequest<'_>, reason: Option<String>) -> Self {
69	        Self {
70	            steps: RuleAdvisor.plan(request),
71	            produced_by: Advisor::Rules { reason },
72	        }
73	    }
74	
75	    /// Replaces this advice with the rule plan for `request`, whose gap differs from the
76	    /// on
... [2947 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\http\\flow.rs",
  "offset": 280,
  "limit": 140
}
```

**Result:**

```
280	
281	/// Logs `minutes` of study today against the step that is next on profile `id`'s path,
282	/// and returns the updated plan for today. The read and the insert are not one
283	/// transaction: a step marked done in between still gets the session, which only adds
284	/// to that skill's logged time.
285	///
286	/// # Errors
287	/// [`AppError::NotFound`] if there is no such profile or it has no path yet;
288	/// [`AppError::Conflict`] if every step is done or skipped; [`AppError::Store`] on a
289	/// database failure.
290	pub(super) async fn log_session(
291	    state: &AppState,
292	    id: ProfileId,
293	    minutes: StudyMinutes,
294	) -> Result<Today, AppError> {
295	    let path = latest_path(state, id).await?;
296	    let day = state.today();
297	    let session = StudySession::on_next_step(&path, day, minutes)?;
298	    store::sessions::record(state.pool(), id, &session).await?;
299	    today_for(state, id, &path, day).await
300	}
301	
302	/// Profile `id`'s latest path.
303	async fn latest_path(state: &AppState, id: ProfileId) -> Result<LearningPath, AppError> {
304	    find_profile(state, id).await?;
305	    store::paths::latest(state.pool(), id)
306	        .await?
307	        .ok_or_else(|| no_path(id))
308	}
309	
310	/// The error for a profile that has no path yet.
311	pub(super) fn no_path(id: ProfileId) -> AppError {
312	    AppError::NotFound {
313	        entity: "path for profile",
314	        id: id.get(),
315	    }
316	}
317	
318	/// `profile`'s gap as `tx` sees it.
319	async fn gap_in(state: &AppState, tx: &mut WriteTx, profile: &Profile) -> Result<Gap, AppError> {
320	    let overrides = store::gaps::overrides_in(tx, profile.id).await?;
321	    Ok(gap::analyze(state.graph(), profile, &overrides))
322	}
323	
324	/// Commits a gap change, then replans if the profile has a path and the gap changed.
325	/// Once the change is committed it has happened, so a failed replan is logged rather
326	/// than returned: the path is derived from the gap, and the next build catches it up.
327	async fn finish_gap_change(
328	    state: &AppState,
329	    mut tx: WriteTx,
330	    profile: &Profile,
331	    before: &Gap,
332	) -> Result<Gap, AppError> {
333	    let after = gap_in(state, &mut tx, profile).await?;
334	    let previous = store::paths::latest_in(&mut tx, profile.id).await?;
335	    tx.commit().await?;
336	    if let Some(previous) = &previous
337	        && after != *before
338	        && let Err(error) = plan_and_save(state, profile, &after, Some(previous)).await
339	    {
340	        // Debug output keeps the source chain that the client-facing message hides.
341	        tracing::error!(profile = %profile.id, error = ?error, "replan after a gap change failed");
342	    }
343	    Ok(after)
344	}
345	
346	/// Asks the advisor to plan `gap` (with no transaction open, showing it `previous`, the
347	/// latest path, so an LLM plan can keep what still fits), then saves the plan in one write
348	/// transaction. If the gap chan
... [1260 more characters not shown]
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\domain\\path\\plan.rs",
  "limit": 200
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
9	use super::{LearningPath, Minutes, PathStep, PlannedStep};
10	use crate::domain::{
11	    gap::{Gap, GapItem, GapReason},
12	    profile::{Goal, Level},
13	    skill::{Skill, SkillGraph, SkillId},
14	};
15	
16	/// Study time is planned in sessions of this many minutes.
17	pub(super) const SESSION: u32 = 30;
18	/// A broad skill (a graph root, or a custom skill): about 20 hours to get productive,
19	/// after Kaufman's "first 20 hours" of deliberate practice.
20	const BROAD_SKILL: u32 = 20 * 60;
21	/// A narrower skill grouped under a parent: about 10 hours, since it builds on the parent.
22	const NARROW_SKILL: u32 = 10 * 60;
23	
24	/// The rule-based plan for `gap`: every missing skill once, ancestors before descendants,
25	/// otherwise in the order of `previous` (the path it replaces, so an order the developer
26	/// chose survives a replan; decision D11), then in gap order (the goal's priority) for
27	/// skills new to the path. Every estimate and rationale is the rules' own, so this is
28	/// also the baseline Claude plans against.
29	pub fn rule_plan(
30	    graph: &SkillGraph,
31	    goal: &Goal,
32	    gap: &Gap,
33	    previous: Option<&LearningPath>,
34	) -> Vec<PlannedStep> {
35	    let was_at: HashMap<SkillId, usize> = previous
36	        .into_iter()
37	        .flat_map(|path| path.steps.iter())
38	        .enumerate()
39	        .map(|(at, step)| (step.skill.id, at))
40	        .collect();
41	    let mut items: Vec<&GapItem> = gap.missing.iter().collect();
42	    // A stable sort: skills new to the path keep their gap order, after the others.
43	    items.sort_by_key(|item| was_at.get(&item.skill.id).copied().unwrap_or(usize::MAX));
44	    let skills: Vec<&Skill> = items.iter().map(|item| &item.skill).collect();
45	    prerequisite_order(graph, &skills)
46	        .into_iter()
47	        .filter_map(|at| items.get(at).copied())
48	        .map(|item| PlannedStep {
49	            skill: item.skill.clone(),
50	            est_minutes: estimate(&item.skill, item.current),
51	            rationale: rationale(graph, goal, item),
52	            skip_reason: None,
53	        })
54	        .collect()
55	}
56	
57	/// The rules' replan of `previous`: [`rule_plan`], except that a step already on
58	/// `previous` keeps its estimate, rationale and skip hint. The rules know nothing new
59	/// about such a step, so a fallback never overwrites Claude's work with defaults, and an
60	/// unchanged gap gives an unchanged path. Only skills new to the path get rule estimates.
61	pub fn rule_replan(
62	    graph: &SkillGraph,
63	    goal: &Goal,
64	    gap: &Gap,
65	    previous: Option<&LearningPath>,
66	) -> Vec<PlannedStep> {
67	    let kept: HashMap<SkillId, &PathStep> = previous
68	    
... [5093 more characters not shown]
```

**Tool call: `Grep`**

```
{
  "pattern": "pub\\(super\\) async fn|pub async fn",
  "path": "~\\Desktop\\proxify\\skillpath-rs\\src\\http\\flow.rs",
  "output_mode": "content"
}
```

**Result:**

```
55:pub(super) async fn find_profile(state: &AppState, id: ProfileId) -> Result<Profile, AppError> {
68:pub(super) async fn profile_with_gap(
84:pub(super) async fn add_to_gap(
103:pub(super) async fn remove_from_gap(
132:pub(super) async fn build_path(state: &AppState, id: ProfileId) -> Result<Built, AppError> {
148:pub(super) async fn review_path(state: &AppState, id: ProfileId) -> Result<Review, AppError> {
170:pub(super) async fn move_step(
203:pub(super) async fn set_step(
227:pub(super) async fn report_of(
244:pub(super) async fn today_of(state: &AppState, id: ProfileId) -> Result<Today, AppError> {
253:pub(super) async fn page_of(state: &AppState, id: ProfileId) -> Result<ProfilePage, AppError> {
290:pub(super) async fn log_session(
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\http\\flow.rs",
  "limit": 280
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
70	    id: ProfileId,
71	) -> Result<(Profile, Gap), AppError> {
72	    let profile = find_profile(state, id).await?;
73	    let overrides = store::gaps::overrides(state.pool(), id).await?;
74	    let gap = gap::analyze(state.graph(), &profile, &overrides);
75	    Ok((profile, gap))
76	}
77	
78	/// Adds the skill called `name` to profile `id`'s gap (o
... [8511 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat \"~/AppData/Local/Temp/claude/0220ae68535ec280/<id>/tasks/bib4ng2sg.output\"; grep -n \"pub.*async fn\" src/store/profiles.rs; grep -n \"route(\" src/http/*.rs | head -30; grep -n \"impl From<&PathStep>\" -A12 src/domain/path.rs; wc -l .worklog/README.md; git diff HEAD -- README.md docs .worklog | grep -nP \"[\\x{2013}\\x{2014}]\"; echo dash_done",
  "description": "Check results, routes, profile updates, dashes"
}
```

**Result:**

```
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.79s
test result: ok. 140 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.19s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.38s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.11s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.18s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.62s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
FMT_OK

[exited with code 0]
71:pub async fn create(pool: &SqlitePool, new: &NewProfile) -> Result<Profile, StoreError> {
119:pub async fn find(pool: &SqlitePool, id: ProfileId) -> Result<Option<Profile>, StoreError> {
128:pub async fn list(pool: &SqlitePool) -> Result<Vec<ProfileSummary>, StoreError> {
src/http/api.rs:32:        .route("/api/skills", get(list_skills))
src/http/api.rs:33:        .route("/api/profiles", get(list_profiles).post(create_profile))
src/http/api.rs:34:        .route("/api/profiles/{id}", get(get_profile))
src/http/api.rs:35:        .route("/api/profiles/{id}/gap", get(get_gap))
src/http/api.rs:36:        .route("/api/profiles/{id}/gap/skills", post(add_gap_skill))
src/http/api.rs:37:        .route(
src/http/api.rs:41:        .route("/api/profiles/{id}/path", get(get_path).post(build_path))
src/http/api.rs:42:        .route(
src/http/api.rs:46:        .route("/api/profiles/{id}/path/review", post(review_path))
src/http/api.rs:47:        .route("/api/profiles/{id}/path/moves", post(move_step))
src/http/api.rs:48:        .route("/api/profiles/{id}/today", get(get_today))
src/http/api.rs:49:        .route("/api/profiles/{id}/sessions", post(log_session))
src/http/pages.rs:30:        .route("/", get(index))
src/http/pages.rs:31:        .route("/profiles", post(create))
src/http/pages.rs:32:        .route("/profiles/{id}", get(show))
src/http/pages.rs:33:        .route("/profiles/{id}/gap/skills", post(add_gap_skill))
src/http/pages.rs:34:        .route(
src/http/pages.rs:38:        .route("/profiles/{id}/path", post(build_path))
src/http/pages.rs:39:        .route(
src/http/pages.rs:43:        .route("/profiles/{id}/sessions", post(log_session))
src/http/pages.rs:44:        .route("/profiles/{id}/path/review", post(review_path))
src/http/pages.rs:
... [680 more characters not shown]
```

**Tool call: `Grep`**

```
{
  "pattern": "Foundation|Added|Target",
  "path": "~\\Desktop\\proxify\\skillpath-rs\\src\\domain\\gap.rs",
  "output_mode": "content",
  "head_limit": 40
}
```

**Result:**

```
82:    Target,
84:    Foundation { of: Vec<SkillId> },
85:    /// Added by the user.
86:    Added,
106:    /// Targets and foundations the user already knows, so the gap leaves them out.
121:            .any(|item| item.skill.id == skill && item.reason == GapReason::Added)
186:            reason: GapReason::Added,
212:                if let Some((_, GapReason::Foundation { of: targets })) = self.items.get_mut(at) {
216:            None => self.push(skill, GapReason::Foundation { of: vec![of] }),
225:                    *reason = GapReason::Target;
228:            None => self.push(skill, GapReason::Target),
315:            GapReason::Foundation { of: vec![next] }
317:        assert_eq!(gap.missing[2].reason, GapReason::Target);
331:        assert_eq!(gap.missing[0].reason, GapReason::Foundation { of });
340:        assert_eq!(gap.missing[0].reason, GapReason::Target);
371:        assert_eq!(gap.missing[0].reason, GapReason::Target);
407:        assert_eq!(gap.missing[1].reason, GapReason::Target);
408:        assert_eq!(gap.missing[2].reason, GapReason::Added);
451:        let reason = GapReason::Foundation {
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\domain\\gap.rs",
  "offset": 130,
  "limit": 105
}
```

**Result:**

```
130	/// asked to work on it); a remove for a skill outside the gap is ignored; and a removed
131	/// target brings no foundations, since nothing in the gap needs them.
132	pub fn analyze(graph: &SkillGraph, profile: &Profile, overrides: &[GapOverride]) -> Gap {
133	    let held: HashMap<SkillId, &UserSkill> =
134	        profile.skills.iter().map(|s| (s.skill.id, s)).collect();
135	    let is_known = |id: SkillId| held.get(&id).filter(|s| s.level >= Gap::KNOWN_LEVEL);
136	    let action_of: HashMap<SkillId, GapAction> =
137	        overrides.iter().map(|o| (o.skill.id, o.action)).collect();
138	    let is_removed = |id: SkillId| action_of.get(&id) == Some(&GapAction::Remove);
139	
140	    let mut needed = Needed::default();
141	    let mut known = Known::default();
142	    for target in &profile.goal.targets {
143	        if let Some(user_skill) = is_known(target.id) {
144	            known.insert(user_skill);
145	            continue;
146	        }
147	        let ancestors = if is_removed(target.id) {
148	            Vec::new()
149	        } else {
150	            graph.ancestors(target.id)
151	        };
152	        for ancestor in ancestors {
153	            match is_known(ancestor.id) {
154	                Some(user_skill) => known.insert(user_skill),
155	                None => needed.foundation(ancestor, target.id),
156	            }
157	        }
158	        needed.target(target);
159	    }
160	
161	    let current = |id: SkillId| held.get(&id).map(|s| s.level);
162	
163	    let (removed, kept): (Vec<_>, Vec<_>) = needed
164	        .items
165	        .into_iter()
166	        .partition(|(skill, _)| is_removed(skill.id));
167	
168	    let mut added: Vec<&Skill> = overrides
169	        .iter()
170	        .filter(|o| o.action == GapAction::Add && !needed.index.contains_key(&o.skill.id))
171	        .map(|o| &o.skill)
172	        .collect();
173	    added.sort_by_cached_key(|skill| name_key(&skill.name));
174	    let mut known = known.skills;
175	    known.retain(|user_skill| !added.iter().any(|skill| skill.id == user_skill.skill.id));
176	
177	    let missing = kept
178	        .into_iter()
179	        .map(|(skill, reason)| GapItem {
180	            current: current(skill.id),
181	            skill,
182	            reason,
183	        })
184	        .chain(added.into_iter().map(|skill| GapItem {
185	            skill: skill.clone(),
186	            reason: GapReason::Added,
187	            current: current(skill.id),
188	        }))
189	        .collect();
190	
191	    let mut removed: Vec<Skill> = removed.into_iter().map(|(skill, _)| skill).collect();
192	    removed.sort_by_cached_key(|skill| name_key(&skill.name));
193	
194	    Gap {
195	        missing,
196	        known,
197	        removed,
198	    }
199	}
200	
201	/// The skills the goal needs, in first-seen order, with one entry per skill.
202	#[derive(Default)]
203	struct Needed {
204	    items: Vec<(Skill, GapReason)>,
205	    index: HashMap<SkillId, usize>,
206	}
207	
208	impl 
... [1085 more characters not shown]
```

**Tool call: `Grep`**

```
{
  "pattern": "anchor\\(|steady\\(|last_version",
  "path": "~\\Desktop\\proxify\\skillpath-rs\\src\\advisor",
  "output_mode": "content",
  "-B": 2,
  "-A": 4
}
```

**Result:**

```
src\advisor\llm.rs-202-        let proposed = wire::parse_plan(&reply)?;
src\advisor\llm.rs-203-        let mut steps = path::check_plan(request.graph, request.gap, proposed)?;
src\advisor\llm.rs:204:        if let Some(anchor) = request.anchor() {
src\advisor\llm.rs:205:            steps = path::steady(steps, anchor);
src\advisor\llm.rs-206-        }
src\advisor\llm.rs-207-        Ok(Advice {
src\advisor\llm.rs-208-            steps,
src\advisor\llm.rs-209-            produced_by: Advisor::Llm,
--
src\advisor\llm\wire.rs-211-        profile,
src\advisor\llm\wire.rs-212-        gap,
src\advisor\llm\wire.rs:213:        previous: last_version,
src\advisor\llm\wire.rs-214-    } = *request;
src\advisor\llm\wire.rs:215:    let previous = previous_steps(request.anchor());
src\advisor\llm\wire.rs-216-    let items: HashMap<SkillId, &GapItem> = gap
src\advisor\llm\wire.rs-217-        .missing
src\advisor\llm\wire.rs-218-        .iter()
src\advisor\llm\wire.rs-219-        .map(|item| (item.skill.id, item))
--
src\advisor\llm\wire.rs-221-    let in_gap: HashSet<SkillId> = items.keys().copied().collect();
src\advisor\llm\wire.rs-222-
src\advisor\llm\wire.rs:223:    let steps = path::rule_plan(graph, &profile.goal, gap, last_version)
src\advisor\llm\wire.rs-224-        .into_iter()
src\advisor\llm\wire.rs-225-        .filter_map(|step| items.get(&step.skill.id).map(|item| (step, *item)))
src\advisor\llm\wire.rs-226-        .map(|(step, item)| StepView {
src\advisor\llm\wire.rs-227-            skill_id: item.skill.id,
```

**Tool call: `Bash`**

```
{
  "command": "sed -n 1,60p src/domain/path/steady.rs; grep -n \"a_rule_path_is_no_anchor_for_claude\" -A40 tests/advisor_api.rs | head -50; git diff HEAD -- README.md docs .worklog",
  "description": "Read steady, anchor test, doc diff"
}
```

**Result:**

```
//! Keeping a replanned path steady (decision D10). An LLM asked twice gives slightly
//! different estimates and wording even when nothing changed, and every such wobble would
//! show as a re-estimate in the diff. A deadband (the dead zone a thermostat uses so it
//! doesn't switch on and off around its set point) separates that noise from real change:
//! a step whose new estimate stays close to the old one keeps the old step as it was.

use std::collections::HashMap;

use super::{LearningPath, PathStep, PlannedStep};
use crate::domain::skill::SkillId;

/// How far a new estimate may move, in percent of the old one, and still count as noise.
pub const DEADBAND_PERCENT: u32 = 25;

/// `plan` with every step that only drifted from `previous` put back as it was.
///
/// A step is put back (estimate, rationale and skip hint) when `previous` has a step for
/// the same skill, the step still has (or still lacks) a skip hint, and the new estimate
/// is within [`DEADBAND_PERCENT`] of the old one. The order and every other step are
/// kept, so a real change (a new skill, a large re-estimate, a new skip hint) still shows.
pub fn steady(plan: Vec<PlannedStep>, previous: &LearningPath) -> Vec<PlannedStep> {
    let before: HashMap<SkillId, &PathStep> = previous
        .steps
        .iter()
        .map(|step| (step.skill.id, step))
        .collect();
    plan.into_iter()
        .map(|step| match before.get(&step.skill.id) {
            Some(old) if only_drifted(old, &step) => PlannedStep {
                skill: step.skill,
                est_minutes: old.est_minutes,
                rationale: old.rationale.clone(),
                skip_reason: old.skip_reason.clone(),
            },
            _ => step,
        })
        .collect()
}

/// Whether `new` differs from `old` by no more than noise.
fn only_drifted(old: &PathStep, new: &PlannedStep) -> bool {
    let (from, to) = (old.est_minutes.get(), new.est_minutes.get());
    // Both are at most `Minutes::MAX`, so neither product can overflow.
    old.skip_reason.is_some() == new.skip_reason.is_some()
        && from.abs_diff(to) * 100 <= from * DEADBAND_PERCENT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        path::{Advisor, Minutes, StepStatus, Version},
        skill::{Skill, SkillSource},
    };

    fn skill(id: i64) -> Skill {
        Skill {
            id: SkillId::new(id),
            name: format!("Skill {id}"),
            parent: None,
336:async fn a_rule_path_is_no_anchor_for_claude() {
337-    let mock = MockClaude::start([
338-        Answer::Status(500, &[]),
339-        Answer::Status(500, &[]),
340-        Answer::PlanWith(drifted),
341-    ])
342-    .await;
343-    let app = app_with(mock.settings()).await;
344-    let v1 = build(&app).await;
345-    assert_eq!(v1["path"]["produced_by"]["kind"], "rules");
346-
347-    let added = send(
348-        &app,
349-        post_json("/api/profiles/1/gap/skills", r#"{"name": "Docker"}"#),
350-    )
351- 
... [4025 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "git diff HEAD | LC_ALL=C.UTF-8 grep -n $'\\xe2\\x80[\\x93\\x94]' ; echo \"exit $?\"; grep -n \"pub const RULES\" -A3 src/domain/path.rs",
  "description": "Check diff for em/en dashes, RULES constant"
}
```

**Result:**

```
warning: in the working copy of '.worklog/README.md', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/advisor/rules.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/domain/path/plan.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/advisor_api.rs', LF will be replaced by CRLF the next time Git touches it
exit 1
177:    pub const RULES: Self = Self::Rules { reason: None };
178-
179-    /// Rebuilds an advisor from its stored name (`paths.advisor`) and fallback reason.
180-    ///
```

**Tool call: `SubagentHandback`**

```
{
  "message": "I reviewed the change in `~\\Desktop\\proxify\\skillpath-rs`. It fixes the reported bug, but it creates the same problem one step later, and it changes three behaviours you may not want.\n\n**Checks:** clippy (`--all-targets -D warnings`) is clean, `cargo fmt --check` passes, and `cargo test` passes (all suites, 0 failures). The diff has no em or en dashes. `plan.rs` stays well under 400 lines of non-test code, and no function nears 60 lines. `.worklog/README.md` is at 199 lines: it passes, but one more line breaks the under-200 rule.\n\n**Findings, most severe first**\n\n1. **High: a fallback version now carries Claude's steps, but `anchor()` still ignores it.**\n   - Where: `src/advisor.rs:50-56`, used at `src/advisor/llm.rs:204` and `src/advisor/llm/wire.rs:215`.\n   - `anchor()` filters on `produced_by == Advisor::Llm`. Its doc says a rule plan's estimates \"are the baseline every request already carries\", and that stops being true after this change.\n   - What happens:\n     - v1 is planned by Claude.\n     - The user adds Docker and Claude fails. v2 is a `Rules` version holding Claude's steps plus Docker.\n     - The next rebuild with Claude working gets `anchor() == None`. The prompt has no `previous` minutes and `steady` is skipped.\n     - Every step is re-estimated freely. That is the churn this change was meant to stop, one version later.\n   - `produced_by` can no longer tell you where a step came from. Fix: anchor on any previous version, and let `steady` skip steps that equal the rules' baseline, e.g. `pub fn anchor(&self) -> Option<&'a LearningPath> { self.previous }`. Then rework `a_rule_path_is_no_anchor_for_claude` so it only covers a pure-rules path. Also add a test for the sequence above: Llm, then a failed replan with a gap change, then Claude again, asserting `re_estimated == []`.\n\n2. **Medium: `next_version` now ignores the advisor in both directions, so a fallback badge can stick after Claude recovers.**\n   - Where: `src/domain/path.rs:266`.\n   - Today a Rules-then-Claude plan with identical steps is rare, because Claude's rationales differ from the rules' text. Once finding 1 is fixed, `steady` can rebuild every step exactly. The result is `None`, and the UI keeps showing \"Rules: Claude refused\" even though Claude just succeeded.\n   - Also, `Advisor::Rules { reason }` compares the reason too. The old check therefore saved a new version when the reason changed, and the new one does not. This is minor.\n   - Fix: only suppress a copy when the new plan is the fallback:\n     `if previous.is_some_and(|p| p.has_plan(&plan) && (p.produced_by == produced_by || !matches!(produced_by, Advisor::Llm)))`\n   - Then update the `by_other` assertion at `path.rs:363-364` so that Rules-to-Llm with the same steps does create v2.\n\n3. **Medium: rule-written rationales can now go stale, which is a regression when Claude is off.**\n   - Where: `src/domain/path/plan.rs:61-79`.\n   - `rationale()` (`plan.r
... [3248 more characters not shown]
```

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
