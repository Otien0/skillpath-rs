# Work log

Record the decisions that shaped your solution, and why you made them. Pick real choices you had to weigh, not every small step. Judges and reviewers read this alongside your code, demo and agent files.

Keep it short: a few lines per field is enough. Don't put your name or other personal details in this file.

## Linking decisions to your git history

Every decision must be traceable in your commits. Follow these three rules:

1. **Give each decision an ID**: `D1`, `D2`, `D3`, and so on, in the order you make them.
2. **Log it when you make it.** Add the entry to this file in the same commit as the first code that carries the decision out, or in an earlier commit. Don't write the log at the end.
3. **Tag every commit that carries the decision out** with a trailer on the last line of the commit message:

   ```
   Add retry wrapper for outbound HTTP calls

   Decision: D4
   ```

   A commit that carries out more than one decision gets one trailer line per decision.

Don't squash, rebase or force-push your history, because that removes the link between this log and your code.

## About your build

| | |
|---|---|
| Stack you built in | Rust (axum, tokio, sqlx/SQLite, reqwest) |
| Interface (API, CLI, UI, other) | JSON API + small server-rendered HTML UI |
| Coding agent(s) and model(s) | Claude Code (Claude Opus 5.5) |
| LLM used in the agent feature | Claude via the Anthropic Messages API |
| Extensions built, if any | Steady replans (estimate deadband), daily practice ("Today"), "Challenge the order" |

## Decisions

### D1. One Rust binary: axum + tokio, sqlx on SQLite, lib/bin split

- **When:** day 5
- **Area:** architecture, tooling
- **Context:** Rust is far from my home stack. The shape must demo all five capabilities and read as idiomatic Rust.
- **Options considered:** a CLI only (weak for demos); actix-web or axum; sqlx on SQLite, diesel, or memory only.
- **Choice:** one binary, JSON API plus pages: axum on tokio, sqlx with SQLite, reqwest for the LLM, `thiserror` per
  module, `anyhow` only at the edges. Logic lives in the library crate, so tests drive the router with `oneshot`.
- **Why:** axum keeps handlers plain async fns, sqlx keeps SQL visible, and SQLite needs no setup for judges.
  Trade-off: runtime-checked queries. Lints: `unsafe_code = forbid`; `unwrap` and `expect` warn outside tests.
- **Agent's role:** I chose Rust. The agent scaffolded current versions and caught reqwest 0.13's TLS feature rename.
- **Commits:** `696e234`
- **Looking back:** held up: the lib/bin split let integration tests drive the real router on in-memory SQLite.

### D2. Agent config in-repo: AGENTS.md, path-scoped rules, enforcing hooks, skills and a reviewer

- **When:** day 5
- **Area:** agent setup, tooling
- **Context:** idiomatic Rust must be the default, and rules like intact history and no secrets can't rest on memory.
- **Options considered:** one big CLAUDE.md; unenforced rules; AGENTS.md plus path-scoped rules and blocking hooks.
- **Choice:** the third: Node hooks (`guard-bash`, `guard-secrets`, `cargo-check`) that block with exit code 2; rules
  for Rust, axum, sqlx, LLM and the worklog; three skills; a read-only `rust-reviewer` subagent. I commit by hand.
- **Why:** scoped rules load only when needed and hooks are deterministic. Trade-off: regex guards are heuristic.
- **Agent's role:** I set the structure. The agent wrote the files, tested each hook both ways, found Git Bash lacks cargo.
- **Commits:** `234ac7e`, `87044c9`
- **Looking back:** worth it: the reviewer caught real bugs before commits (replan churn, a silent fallback).

### D3. Code shape: four modules, traits only for real variation, size limits, no dashes

- **When:** day 5
- **Area:** architecture, code quality
- **Context:** idiom is scored; agent-written code tends toward long files, layering traits, DTO copies and dashes.
- **Options considered:** layers (repository and service traits, DTOs per layer); a flat crate; four inward modules.
- **Choice:** `domain` (pure), `advisor` (`PathAdvisor`: LLM and rules), `store` (plain sqlx functions), `http` (thin
  handlers and UI); at most 400 non-test lines per file and 60 per function; no em or en dashes; US spelling.
- **Why:** fewer abstractions read as idiomatic Rust; the one trait has a real job. Trade-off: store tests use SQLite.
- **Agent's role:** I set the rules. The agent wired them into hooks and `/ship-check`; the lint fires at 61 lines, not 60.
- **Commits:** `f6fbdd2`
- **Looking back:** held: the 400-line rule forced two splits (`wire.rs`, `flow.rs`) that made clearer modules.

### D4. Server-rendered HTML with maud

- **When:** day 5
- **Area:** interface
- **Context:** the demo needs a UI for all five capabilities; the JSON API alone is hard to show on video.
- **Options considered:** a JS single-page app; askama templates (Jinja-like files); maud (`html!` macro in Rust).
- **Choice:** maud 0.27 with its `axum` feature, plus a few lines of inline CSS. No JavaScript.
- **Why:** type-checked, escaped markup and no template files; `Markup` is an axum response. Trade-off: small views.
- **Agent's role:** the agent compared the maud and askama docs and confirmed the `axum-core` match before choosing.
- **Commits:** `fe1a1a2`
- **Looking back:** right call: no JavaScript, and every form posts and redirects, so `oneshot` tests cover each page.

### D5. Persistence: bundled SQLite, graph synced parents first, custom skills by case-insensitive name

- **When:** day 5
- **Area:** data
- **Context:** profiles must survive restarts, and skills outside the graph (Rust, Elixir) must work like graph skills.
- **Options considered:** in-memory state, a JSON file or SQLite; custom skills in a table of their own or not.
- **Choice:** sqlx 0.9 with only `sqlite-bundled`; one `skills` table with graph rows upserted parent-first and unknown
  names as `custom` rows (`COLLATE NOCASE`, ids from 1,000,000, promoted if the graph gains them); numbered
  migrations, so no dates in the repo; aliases ("Go" to "Golang") map names before lookup.
- **Why:** zero setup, and `CHECK`s and foreign keys back the domain. Trade-off: NOCASE folds ASCII case only.
- **Agent's role:** the agent read the sqlx 0.9 changelog and source. The reviewer caught custom ids that could collide
  with graph ids (hence the reserved range); a smoke test showed "Go" turning custom (hence the aliases).
- **Commits:** `fe1a1a2`
- **Looking back:** held up; the aliases mattered more than expected (a smoke test turned "Go" into a custom skill).

### D6. Parse input into domain types at the edge; every bad input is a 400

- **When:** day 5
- **Area:** architecture, API
- **Context:** bad input (level 7, unknown goal kind) must return 400; axum's `Json` returns 422 for data errors.
- **Options considered:** raw DTOs validated in handlers; domain types that can't hold invalid values, deserialized.
- **Choice:** newtypes with `#[serde(try_from)]` and one `NewProfile` constructor (duplicates, limits);
  `deny_unknown_fields`; an `ApiJson` extractor turns any rejection into our JSON error with 400.
- **Why:** parse, don't validate: a `NewProfile` is valid once it exists, for the API and the form alike.
- **Agent's role:** the agent confirmed the 422 default in axum's source and used the documented derive pattern.
- **Commits:** `fe1a1a2`
- **Looking back:** held: every bad input is a 400 with one JSON shape, and the form reuses the API's constructors.

### D7. Gap: targets plus unknown graph ancestors; "known" means level 3 or above; overrides as upserts

- **When:** day 5
- **Area:** domain, data
- **Context:** P2 needs a deterministic gap from the graph, a "known well enough" threshold, and user adds and removes.
- **Options considered:** known at level 2, 3 or 4; targets with or without ancestors; storing the gap or overrides.
- **Choice:** a pure `gap::analyze(graph, profile, overrides)`: each target pulls in its unknown ancestors, root first.
  Known means level 3 ("competent" in the Dreyfus model). `gap_overrides` keeps one add or remove per skill; adds come
  last, a removed target drops its foundations, and removing an add deletes it.
- **Why:** gap analysis compares a required level with the current one, so we show both. Storing only overrides keeps
  the gap correct if the graph changes, and ancestors first gives P3 a valid order for free.
- **Agent's role:** the agent researched the Dreyfus stages and proposed level 3; the reviewer found three edge cases.
- **Commits:** `86c6a72`
- **Looking back:** held; storing overrides, not the gap, keeps the gap a pure function of profile, overrides and graph.

### D8. Path: Kahn order over the gap, "first 20 hours" estimates, a version only when the plan changes

- **When:** day 5
- **Area:** domain, data, UI
- **Context:** P3 needs ordered steps with time estimates, progress, and a visible change when the path changes.
- **Options considered:** name or goal order; flat or level-based estimates; a version per change or per new plan.
- **Choice:** Kahn's algorithm with a min-heap on gap index; 20 hours per broad skill and 10 under a parent, cut by
  level, in 30-minute sessions; `next_version` returns `None` for an equal plan; "moved" skips the longest kept run.
- **Why:** goal priority holds wherever prerequisites allow, estimates are explainable, and one moved step is one move.
- **Agent's role:** the agent researched Kaufman's 20 hours, Kahn's algorithm and list-diff moves, then wrote it all.
- **Commits:** `2773b14`
- **Looking back:** mostly held; `next_version` later had to drop a fallback's copy of an unchanged plan.

### D9. Advisor: Claude with checked JSON, one bounded retry, rules on any failure, no LLM call under a lock

- **When:** day 5
- **Area:** agent, domain, data
- **Context:** P4 needs Claude to personalize the path, and the scoring weighs how it behaves when the call fails.
- **Options considered:** prose, tool use or structured output; what to retry; calling Claude inside the lock or not.
- **Choice:** structured output parsed into typed structs and checked whole by pure `check_plan`; one retry (timeouts,
  dropped connections, 429, 5xx) honoring `retry-after` and `x-should-retry`, 45 s cap; `FallbackAdvisor` returns a
  plan, never a `Result`; advise, then save if the gap is unchanged; a `skip_reason` hint; a dev switch forces failures.
- **Why:** a schema stops malformed replies and the checker stops wrong ones; an LLM call must not hold SQLite's lock.
- **Agent's role:** the agent wrote it from the API docs; the user had it retry dropped connections and test the race.
- **Commits:** `24b847d`, `f51e036`, `ebd364c`
- **Looking back:** the final review found a silent failed rebuild and a move race; both are fixed and tested.

### D10. Extensions: steady replans (Claude sees its last plan, plus a deadband) and daily practice

- **When:** day 5
- **Area:** agent, domain, data, UI
- **Context:** live replans re-estimated unchanged steps (noisy diffs); the brief suggests standup-sized sessions.
- **Options considered:** prompt, deadband or both; after a miss, raise the target or not; a date crate or Hinnant.
- **Choice:** Claude sees each step's previous position and minutes (from an LLM version only), and pure `path::steady`
  puts back a step whose estimate moved by 25% or less with its skip hint unchanged. `study_sessions` per UTC day;
  pure `practice::today` gives the focus, streak, rhythm and days left; a miss never raises the 20-minute target.
- **Why:** the prompt reduces drift and the band guarantees a diff shows only real change. One miss doesn't break a
  habit (Lally et al., 2010); spaced practice beats cramming (Cepeda et al., 2006).
- **Agent's role:** the user asked for the drift fix first; the agent researched, designed and mutation-tested both.
- **Commits:** `208a52d`, `bbb58a3`
- **Looking back:** live, a failed replan swapped Claude's estimates for rule defaults; `rule_replan` now keeps them.

### D11. "Challenge the order": Claude argues for one checked move, and the rules defend the order

- **When:** day 5
- **Area:** agent, domain, UI
- **Context:** the brief's third extension idea: an agent that argues about the order of the path.
- **Options considered:** a free-form critique; Claude reorders the whole path; one move the developer can accept.
- **Choice:** `PathAdvisor::review` returns an argument and at most one move, checked by pure `StepMove::apply`. It
  saves a version that keeps its advisor tag (diff: "Moved"), and later rule replans keep the developer's order.
- **Why:** one move is easy to judge and to check, and any failure, an invalid move included, leaves the rules
  defending the order with the reason on the badge, like every other LLM call here.
- **Agent's role:** the user asked for it after P6; the agent designed, built and mutation-tested it.
- **Commits:** `3940c4b`
- **Looking back:** Claude often defends a sound order, which is honest; a poor order gets a move it can justify.

### D12. A malformed API key starts the app on the rules instead of stopping it

- **When:** day 5
- **Area:** agent, configuration
- **Context:** a set but malformed `ANTHROPIC_API_KEY` stopped startup, so one bad paste took the whole app down.
- **Options considered:** stop startup (as before); treat it as unset, silently; start on the rules with its own reason.
- **Choice:** `ApiKeySetting` (`Unset`, `Invalid`, `Set`) replaces `Option<ApiKey>`. Startup logs a warning without
  the value, and every plan and review falls back with the badge `Rules: ANTHROPIC_API_KEY is not valid`.
- **Why:** no LLM problem may stop the app, a bad key included; the enum never holds the bad value, and the badge says why.
- **Agent's role:** the user asked for it; the agent designed the enum, added the tests and ran the app with a bad key.
- **Commits:** added in a later change (a commit can't name its own hash).
- **Looking back:** too new to judge; the live run showed the badge, and the log line carried no part of the key.
