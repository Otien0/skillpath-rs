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
| `lib.rs` | `AppState` (pool, graph, advisor, clock) and `app()` router builder | no |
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
- `Profile { id, name, years_experience, goal: Goal, skills: Vec<UserSkill> }`.
- `UserSkill { skill, level: Level (1 to 5, TryFrom<u8>), years }`.
- `Goal { kind: Role | Project | Stack, title, targets: Vec<Skill> }`.
- `Gap { missing: Vec<GapItem>, known: Vec<UserSkill>, removed: Vec<Skill> }`, where
  `GapItem { skill, reason: Target | Foundation { of } | Added, current: Option<Level> }`. Built by the pure
  `domain::gap::analyze(graph, profile, overrides)`; overrides are `GapOverride { skill, action: Add | Remove }`.
- `LearningPath { version: Version, produced_by: Advisor, steps: Vec<PathStep> }`, with `Advisor = Llm | Rules { reason }`.
  `LearningPath::next_version(previous, plan, advisor, remembered)` returns `None` when nothing changed (statuses
  come from `remembered`, the last status of each skill).
- `PathStep { skill, est_minutes: Minutes (30 to 6000), status: Todo | Done | Skipped, rationale, skip_reason }`; the position is the
  index in `steps`. An advisor's output is `Vec<PlannedStep>` (a step without a status).
- `PathDiff { from_version, to_version, added, removed, moved, re_estimated }`: computed between two versions;
  `moved` excludes the longest run of steps that kept their relative order.
- `PathReport { path, next, progress: Progress, changes: Option<PathDiff>, history: Vec<ProgressEvent> }`: what the
  API returns and the page shows.
- `StudySession { day: Day, skill, minutes: StudyMinutes (5 to 240) }` and `Today { day, daily_minutes, focus,
  logged_today, left_today, rhythm: FirstDay | OnTrack | MissedOne | WelcomeBack { days_away }, streak,
  days_to_finish }`, from the pure `Today::new(path, sessions, day, daily)` (P6, D10).

## Tables (SQLite, `STRICT`; an index on each foreign key)

```
skills          id PK, name UNIQUE, parent_id → skills NULL, source CHECK(graph|custom)
profiles        id PK, name, years_experience, goal_kind CHECK(role|project|stack), goal_title, created_at
profile_skills  profile_id → profiles, skill_id → skills, level CHECK(1..5), years; PK(profile_id, skill_id)
goal_targets    profile_id → profiles, skill_id → skills; PK(profile_id, skill_id)
gap_overrides   profile_id → profiles, skill_id → skills, action CHECK(add|remove); PK(profile_id, skill_id)
paths           id PK, profile_id → profiles, version, advisor CHECK(llm|rules), fallback_reason NULL,
                created_at; UNIQUE(profile_id, version)
path_steps      id PK, path_id → paths, position, skill_id → skills, est_minutes, status CHECK(todo|done|skipped),
                rationale; UNIQUE(path_id, position)
progress_events id PK, profile_id → profiles, path_id → paths, skill_id NULL, kind CHECK(done|undone|skipped|
                path_changed), at
study_sessions  id PK, profile_id → profiles, skill_id → skills, day (YYYY-MM-DD, UTC), minutes CHECK(5 to 240)
```

Graph skills keep their ids from `skills.json` (upserted at startup; graph ids must be below 1,000,000). Custom skills
get ids from 1,000,000 up, so the two never collide. If a later `skills.json` adds a skill a user already created, the
custom row is promoted to the graph id and `ON UPDATE CASCADE` carries every profile link along. Paths are
**append-only**: a change creates a new version and never edits an old one. A new version and its steps are written in
one transaction.

## Flow

1. **Profile** (P1): create a profile with skills, levels, years and a goal with target skills. Unknown names become
   custom skills.
2. **Gap** (P2): start from the targets and add each target's graph ancestors (parents group their children). Then
   subtract the skills the user already knows well enough, apply the user's adds and removes, and return a `Gap`.
3. **Path** (P3): a deterministic topological order (Kahn's algorithm: ancestors before descendants, otherwise gap
   order, which is the goal's priority) with rule-based estimates (D8). The advisor (P4) may then refine the order, estimates, skips and rationale within the constraints.
4. **Progress** (P3): mark a step done, skipped or back to do. "Next" is the first step still `Todo`. The first path
   is built on request; after that, changing the gap (or later the advisor) creates version N+1 when the plan differs. Statuses carry over by skill, `progress_events` records `path_changed`,
   and the UI shows the `PathDiff`.

## LLM failure handling (P4; scored; decision D9)

- `PathAdvisor::advise(&AdviceRequest) -> Result<Advice, AdvisorError>` (declared as `impl Future + Send`).
  `RuleAdvisor` can't fail. `FallbackAdvisor<P>` calls `LlmAdvisor` and, on **any** error, logs it and returns the rule
  plan tagged `Advisor::Rules { reason }`. Its own `advise` returns `Advice`, not a `Result`. An empty gap skips the LLM.
- `AdvisorError`: `MissingApiKey | Timeout | Network | RateLimited | Http(status) | BadJson | Incomplete(stop_reason)
  | Invalid(PlanViolation) | InvalidReview(ReviewViolation)`. `Network` (no connection) and `Incomplete` (a refusal
  or the token cap) were added in P4, `InvalidReview` in P6.
- Request: raw HTTP to the Messages API (no official Rust SDK), `anthropic-version: 2026-10-21`, model
  `claude-opus-5-5` at low effort, the reply schema in `output_config.format`, and server-side refusal fallbacks.
- Budget: 20 s per attempt, 45 s for everything, under the 60 s request timeout. **One** retry, only for timeouts
  (including 408), dropped connections (refused, reset, cut off mid-reply), 429 and 5xx; it waits `retry-after`
  (else 1 s), is skipped unless 2 s of budget remain after the wait, and never happens when the reply says
  `x-should-retry: false`. A refusal, other 4xx, a request we failed to build, a redirect or invalid output never is.
- Validation (`domain::path::check_plan`, pure): every skill in the gap, no duplicates, every gap skill present, no
  skill before a graph ancestor that is in the gap, 30 to 6000 minutes (rounded up to 30-minute sessions), a
  non-blank rationale and texts under 400 characters. Any violation rejects the **whole** plan.
- Skips: a step may carry a `skip_reason` (stored in `path_steps.skip_reason`). It is a hint shown in the UI; the
  step's status stays the developer's call.
- Transactions: the advisor runs with no transaction open, so an LLM call never holds SQLite's write lock. The save
  then checks, inside its write transaction, that the gap and the latest version are unchanged; if not, the rules
  plan the current gap from the latest version (so a move saved meanwhile stays). A gap
  change commits first and the replan follows (the path is derived data; a failed or cancelled replan is logged, and
  the next build catches it up).
- Visibility: `paths.advisor` and `fallback_reason` are stored. The UI shows a badge ("Claude" or "Rules: <reason>")
  and the API returns `produced_by`. A failed rebuild that saves nothing still says why: `Built::Unchanged` carries
  the reason when the path's badge doesn't show it, as `fallback_reason` in the API and a notice on the page.
- Secrets: the key is read only from `ANTHROPIC_API_KEY` into `ApiKey` (redacted `Debug`, a sensitive header value),
  never logged or stored. Prompts are not logged.
- Demo: `SKILLPATH_FORCE_LLM_FAILURE=timeout|bad_json`, dev builds only (a release build refuses to start with it).
- Tests: a stub per error variant for the fallback, and the real `LlmAdvisor` against a scripted local Messages API
  (retry, budget, refusal, bad JSON, rule violations, no key or an invalid key, connections dropped before and during the reply,
  refused connections, forced failures), and
  an end-to-end race: the gap changes while Claude is planning, and the save falls back to the rules for the new gap.

## Extensions (P6; decision D10)

- Steady replans: `AdviceRequest.previous` carries the latest version. `anchor()` (pure `path::anchor`) keeps its
  steps except those the rules wrote (equal to the rules' own estimate and rationale), decided per step because a
  fallback version can hold both. The prompt shows each anchored step's previous position and minutes, and after
  `check_plan` the pure `path::steady` restores any anchored step whose estimate moved by 25% or less with its skip
  hint unchanged. The rules' `rule_replan` keeps the previous order and every step still in the gap, so a fallback
  never swaps Claude's estimates for defaults; `next_version` saves no fallback whose steps are all the same.
  Known limit: a kept rule step keeps its rationale, so "Groups A and B" can outlive a removed target B.
  The band applies whatever the reason for the move; a profile can't be edited yet, so the inputs that would justify a
  small re-estimate (a new known skill, a level change) can't change under a step today.
- Daily practice: sessions are logged against the next `Todo` step on the current UTC day. The clock is read once per
  request through `AppState::today` (a plain `fn() -> Day` that tests pin; the domain gets a `Day`); `Day` converts with Hinnant's public-domain civil-date
  algorithms, round-trip tested over 800 years. `Today::new` counts logged time against each step's estimate,
  keeps the streak alive until the day ends, and never raises the daily target after a miss.

- Challenge the order (D11): `PathAdvisor::review(&ReviewRequest { graph, profile, path })` returns a `Review
  { argument, proposal: Option<Proposal { skill, before }>, produced_by }`. `RuleAdvisor` defends the order;
  `FallbackAdvisor::review` uses it on any `AdvisorError` (`InvalidReview(ReviewViolation)` for a bad argument or
  move) and skips the LLM with fewer than two steps to do. A proposal is checked by the pure `StepMove::apply` (only
  a `Todo` step moves, never before a graph ancestor on the path), which `POST .../path/moves` runs again on apply.
  The moved version keeps its `produced_by`; `rule_plan(.., previous)` starts a replan from the previous order.

## Open decisions (each gets a D-id in the worklog when made)

- None for P3 and P4: the gap's "known" threshold is D7, ordering and estimates are D8, the advisor design is D9.
- How a role or stack goal picks its target skills: user-picked from the graph, presets, or suggested by the LLM (P1/P4).
