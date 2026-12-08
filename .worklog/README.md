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

Check your links before you submit:

```
git log --grep="Decision: D4" --oneline
git log --oneline -- .worklog/README.md
```

The first command should list the commits for that decision. The second should show this file growing over the five days, not appearing in one commit at the end.

## About your build

| | |
|---|---|
| Stack you built in | Rust (axum, tokio, sqlx/SQLite, reqwest) |
| Interface (API, CLI, UI, other) | JSON API + small server-rendered HTML UI |
| Coding agent(s) and model(s) | Claude Code (Claude Opus 5.5) |
| LLM used in the agent feature | Claude via the Anthropic Messages API |
| Extensions built, if any | |

## Decisions

### D1. One Rust binary: axum + tokio, sqlx on SQLite, lib/bin split

- **When:** day 5
- **Area:** architecture, tooling
- **Context:** Rust is far from my home stack. I need a shape that shows all five
  capabilities in a demo and reads as idiomatic Rust to reviewers.
- **Options considered:** a CLI only (simplest, but weak to demo progress and path diffs); actix-web vs axum
  for HTTP; SQLite through sqlx vs diesel vs in-memory state only.
- **Choice:** one binary serving a JSON API and a few server-rendered pages. Uses axum on tokio and sqlx with SQLite (one
  file, embedded migrations). Uses reqwest for the LLM. `thiserror` for typed domain errors, with `anyhow` only at the edges (`main`, and `AppError::Internal`
  for unexpected failures, which are logged and never shown to clients).
  All logic lives in the library crate, so tests drive the router with `tower::ServiceExt::oneshot`, with no socket.
- **Why:** axum is the tokio team's framework with the least macro magic, so handlers stay plain async fns.
  sqlx keeps SQL visible and needs no ORM DSL. SQLite means zero setup for judges running it locally. Trade-off:
  no compile-time-checked queries (they need a DB at build time). I'll use runtime queries plus tests.
  Lints enforce the house rules: `unsafe_code = forbid`, `clippy::unwrap_used`/`expect_used` warn
  (allowed in tests via `clippy.toml`), and CI-style `clippy -D warnings`.
- **Agent's role:** I chose Rust and the overall plan (CLAUDE.md). The agent scaffolded the crate and picked
  current crate versions via `cargo add`. It found that reqwest 0.13 renamed `rustls-tls` (now the default
  TLS backend) and deduplicated the `target` ignore rule cargo appended.
- **Commits:** `696e234`
- **Looking back:**

### D2. Agent config in-repo: AGENTS.md, path-scoped rules, enforcing hooks, skills and a reviewer

- **When:** day 5
- **Area:** agent setup, tooling
- **Context:** I'm working in an unfamiliar stack, and judges score idiomatic Rust. I need the agent to
  write idiomatic Rust by default, and some rules can't depend on the agent remembering them: the git history must stay
  intact and secrets must stay out of the repo.
- **Options considered:** one big CLAUDE.md with every rule; rules only, with no enforcement; AGENTS.md as the single
  source (tool-neutral), with `CLAUDE.md` = `@AGENTS.md`, rules in `.claude/rules/` scoped by `paths:`, and hooks for the
  non-negotiables.
- **Choice:** the third option. Hooks are Node scripts (`guard-bash`, `guard-secrets`, `cargo-check`) that block with
  exit code 2. Rules for Rust, axum, sqlx, LLM and the worklog. Skills `add-endpoint`, `add-migration`, `ship-check`, and a
  read-only `rust-reviewer` subagent. `git add`/`commit`/`push` need approval; I commit by hand.
- **Why:** path-scoped rules load only when matching files are touched, which keeps context small. Hooks are
  deterministic, while prompts are not. Node runs the same in Git Bash and PowerShell on Windows. Trade-offs: the regex
  guards are heuristic and can be bypassed, and `cargo check` after each `.rs` edit costs a few seconds.
- **Agent's role:** I set the structure and constraints (the file list, Rust-specific, written fresh). The agent read
  the current Claude Code docs (hooks, skills, sub-agents, memory, permissions), and checked axum 0.8, tower-http and sqlx
  details (`/{id}` routes, `TimeoutLayer::with_status_code`, sqlx's defaults for foreign keys and WAL).
  Then it wrote the files and tested every hook with block and allow cases, including a deliberately broken crate. It found that
  Git Bash lacks cargo on `PATH`, so the check hook adds it. The guard hook also blocked one of the agent's own test commands.
- **Commits:** `234ac7e`, `87044c9`
- **Looking back:**

### D3. Code shape: four modules, traits only for real variation, size limits, no dashes

- **When:** day 5
- **Area:** architecture, code quality
- **Context:** judges score idiomatic Rust. Agent-written code tends to grow long files, layer-for-layer traits
  and duplicated DTOs, and its prose habitually uses typographic dashes.
- **Options considered:** classic layered design (repository and service traits, separate DTOs per layer); a flat
  module with no rules; four modules with inward dependencies and traits only where there are two real implementations.
- **Choice:** `domain` (pure, no axum, sqlx or reqwest), `advisor` (`PathAdvisor` with LLM and rule implementations),
  `store` (plain sqlx functions, no repository trait), `http` (thin handlers and UI). At most 400 lines of non-test
  code per file; `clippy::too_many_lines` at 60. No em or en dashes anywhere; US spelling.
- **Why:** fewer abstractions read as more idiomatic Rust, and the one trait we keep has a real job (the LLM fallback).
  Limits keep files reviewable. Trade-off: no mock seam for the store, so store code is tested against in-memory SQLite.
- **Agent's role:** I set the rules. The agent wired them into AGENTS.md, the rules, a new `style-check` hook and
  `/ship-check`, renamed `db` to `store` across the docs, and proved the lint fires at 61 body lines and not at 60.
  The agent's own tool input turned escape codes into literal dashes twice; the new hook caught it.
- **Commits:** `f6fbdd2`
- **Looking back:**

### D4. Server-rendered HTML with maud

- **When:** day 5
- **Area:** interface
- **Context:** the demo needs a UI for all five capabilities; the JSON API alone is hard to show on video.
- **Options considered:** a JS single-page app; askama templates (Jinja-like files); maud (`html!` macro in Rust).
- **Choice:** maud 0.27 with its `axum` feature, plus a few lines of inline CSS. No JavaScript.
- **Why:** markup is type-checked Rust, escapes interpolated text by default, and needs no template files or build
  step. It shares `axum-core` 0.5 with axum 0.8, so `Markup` is a response directly. Trade-off: large pages
  must be split into small functions (60-line lint), and designers can't edit templates.
- **Agent's role:** the agent compared options from the maud and askama docs and confirmed the `axum-core` version
  match in the resolved dependency tree before choosing.
- **Commits:** `fe1a1a2`
- **Looking back:**

### D5. Persistence: bundled SQLite, graph synced parents first, custom skills by case-insensitive name

- **When:** day 5
- **Area:** data
- **Context:** profiles must survive restarts, and skills outside the graph (Rust, Elixir) must work like graph skills.
- **Options considered:** in-memory state; a JSON file; SQLite via sqlx. For custom skills: a separate table, or
  one `skills` table with a `source` column.
- **Choice:** sqlx 0.9 with only `sqlite-bundled` (the `sqlite` umbrella adds extension loading). One `skills` table:
  graph rows upserted parent-first at startup (the file lists some children first); unknown names become `custom`
  rows, unique by `COLLATE NOCASE`, ids from 1,000,000; sync promotes a custom row the graph later gains (`ON UPDATE
  CASCADE`). Numbered migrations, so no dates in the repo. Aliases ("Go" to "Golang") map names before lookup.
- **Why:** zero setup for judges (SQLite is compiled in), real foreign keys and `CHECK`s back the domain rules, and
  one table lets later phases treat both skill kinds alike. Trade-off: SQLite's NOCASE folds ASCII only, so the
  domain uses ASCII case folding too.
- **Agent's role:** the agent read the sqlx 0.9 changelog and source (bundling, `SqlSafeStr`, migration names). The
  `rust-reviewer` subagent caught that custom ids could collide with future graph ids, which led to the reserved range
  and promotion. A smoke test showed "Go" becoming a custom skill (the graph says "Golang"), which led to aliases.
- **Commits:** `fe1a1a2`
- **Looking back:**

### D6. Parse input into domain types at the edge; every bad input is a 400

- **When:** day 5
- **Area:** architecture, API
- **Context:** P1 requires bad input (level 7, unknown goal kind) to return 400. axum's `Json` returns 422 for
  data errors, and validation scattered across handlers is easy to miss.
- **Options considered:** raw request DTOs validated in handlers; domain types that can't hold invalid values,
  deserialized directly.
- **Choice:** newtypes with `#[serde(try_from)]` (`Level`, `Years`, `SkillName`) and `NewProfile` built through one
  constructor that also checks duplicates and limits; `deny_unknown_fields`. An `ApiJson` extractor
  (`#[derive(FromRequest)]` via `Json`) turns any rejection into our JSON error with 400.
- **Why:** "parse, don't validate": once a `NewProfile` exists it is valid, and the API and the HTML form share
  the same constructor. Trade-off: serde error messages are less friendly than hand-written ones.
- **Agent's role:** the agent confirmed the 422 default in axum's rejection source and used the documented
  derive pattern rather than a hand-written extractor.
- **Commits:** `fe1a1a2`
- **Looking back:**

### D7. Gap: targets plus unknown graph ancestors; "known" means level 3 or above; overrides as upserts

- **When:** day 5
- **Area:** domain, data
- **Context:** P2 needs a deterministic gap from the graph, a "known well enough" threshold, and user adds and removes.
- **Options considered:** threshold level 2, 3 or 4, or years-based; targets only, or targets plus graph ancestors;
  storing the final gap, or storing only the user's overrides and recomputing.
- **Choice:** a pure `gap::analyze(graph, profile, overrides)`. Each target pulls in its unknown ancestors, root first;
  a known target needs none. Known means level 3 ("competent", stage 3 of 5 in the Dreyfus model); weaker skills stay
  in the gap with their level. `gap_overrides` keeps one add or remove per skill (upsert); adds come last by name, a
  removed target drops its foundations, and removing an add deletes it.
- **Why:** gap analysis compares a required level with the current one, so we show both. Storing only overrides keeps
  the gap correct if the graph changes, and ancestors first gives P3 a valid order for free.
- **Agent's role:** the agent researched the Dreyfus stages and gap analysis, proposed level 3, and wrote the code and
  tests. The `rust-reviewer` subagent found three edge cases, all fixed with tests. The user asked for P2.
- **Commits:** `86c6a72`
- **Looking back:**

### D8. Path: Kahn order over the gap, "first 20 hours" estimates, a version only when the plan changes

- **When:** day 5
- **Area:** domain, data, UI
- **Context:** P3 needs ordered steps with time estimates, progress, and a visible change when the path changes.
- **Options considered:** order by name or by goal priority; flat or level-based estimates; a new version on every gap
  change or only when the plan differs; "moved" by position or by relative order.
- **Choice:** Kahn's algorithm with a min-heap on gap index; 20 hours per broad skill and 10 under a parent, cut by
  level, in 30-minute sessions; `next_version` returns `None` for an equal plan; "moved" skips the longest kept run.
- **Why:** goal priority holds wherever prerequisites allow, estimates are explainable, and one moved step is one move.
- **Agent's role:** the agent researched Kaufman's 20 hours, Kahn's algorithm and list-diff moves, then wrote it all.
- **Commits:** (fill in after you commit)
- **Looking back:**

## Anything else

Optional: known limitations, shortcuts you took because of the five-day window, or what you'd build next.
