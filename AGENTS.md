# AGENTS.md: skillpath-rs

Hackathon entry for "Go beyond your stack" (Proxify). **Stack: Rust** (distance: far). Scope tightly.
Read these first:
- `docs/REQUIREMENTS.md`: the single source of requirements and the submission checklist.
- `docs/system-design.md`: modules, entities, tables, flow and LLM failure handling (the target design).
- `docs/PHASES.md`: phases P0 to P6 with done-means criteria.

## What we are building
A service that takes a developer's skills and a goal (a role, a project or a new stack) and returns a personal
learning path to work through step by step. The demo video (3 minutes or less) must show all five working:
1. **Skill profile**: skills, level, years of experience, goal.
2. **Gap analysis**: missing skills for the goal, starting from `skills.json`; the user can add or remove skills.
3. **Learning path**: ordered steps with time estimates.
4. **Progress check**: mark a step done, show what's next, and what happens when the path changes (new version + diff).
5. **Agent feature**: an LLM doing real work.

Scoring: the five capabilities working, then **how idiomatic the Rust is**, then **how well the agent feature works,
including when an LLM call fails**.

## Facts about skills.json (checked)
- 100 skills `{id, name, parent_id}`, 40 roots, unique ids and names, no dangling parents, max depth 2.
- Not topologically ordered (Jira and Microsoft Power Platform come before their parents): load everything, then link.
- `parent_id` means "is grouped under", not a strict prerequisite (Kotlin sits under Android).
- **Rust and Elixir are NOT in the graph.** Custom skills (gap "add") are required.

## Architecture
- `axum` 0.8 + `tokio`, `sqlx` with SQLite (one file, embedded migrations), `thiserror`, `reqwest` for the LLM,
  a small server-rendered HTML UI plus a JSON API. All logic in the library crate; `main.rs` only wires things up.
- Module layout (separation of concerns, details in `.claude/rules/rust-rules.md`):
  - `domain/`: pure logic and types. No `axum`, `sqlx` or `reqwest` imports.
  - `advisor/`: the `PathAdvisor` trait with its LLM and rule implementations.
  - `store/`: everything sqlx (pool, migrations, queries, row mapping).
  - `http/`: thin axum handlers and the HTML UI.
  Dependencies point inward: `http`, `store` and `advisor` depend on `domain`, never the reverse.
- Entities: `Skill` (graph | custom), `Profile`, `UserSkill` (level 1 to 5, years), `Goal` enum (Role / Project / Stack +
  target skills), `Gap`, `LearningPath` (versioned), `PathStep` (skill, order, est_minutes, status, rationale), `ProgressEvent`.
- Gap and ordering are deterministic and unit-tested (topological: ancestors before descendants).
- Agent feature: `PathAdvisor` trait, with `LlmAdvisor` (Claude) and `RuleAdvisor` (deterministic fallback). The UI
  always shows which advisor produced the path. Details: `.claude/rules/llm-rules.md`.

## House rules
- **Git is the user's job.** Never `git add`, `commit` or `push`. When a task is done, hand over a commit message
  (with `Decision: Dn` trailers) and nothing else. **No `Co-Authored-By` or other AI attribution lines.**
- History is never rewritten: no squash, rebase, amend, force-push or `reset --hard` (enforced by a hook).
- Decisions: `.worklog/README.md`, logged in the same commit as their first code. See `.claude/rules/worklog-rules.md`.
- Secrets only from the environment (`ANTHROPIC_API_KEY`). Never in the repo, logs, DB, or `.env` reads/writes.
- **File size:** at most 400 lines of code per `.rs` file, not counting the `#[cfg(test)]` module. Split into a
  module folder before reaching it. Functions over 60 lines trip `clippy::too_many_lines`.
- **Traits only for real variation:** a trait needs more than one real implementation (like `PathAdvisor`). No
  repository or service traits just for layering, and no duplicated DTOs without a reason.
- **Writing:** no em or en dashes in any file or commit message. Write ranges as "1 to 5", and use colons, commas or
  parentheses instead. Correct, well-punctuated US English. Details in `.claude/rules/writing-rules.md`.
- **No dates, clock times or deadlines in any repo file.** (Work-log "When: day N" is the template's format.)
- **README stays true.** Update `README.md` in the same change as each feature it describes. Document only what
  exists and was run; unbuilt parts stay `TODO (Pn)` (n = phase in `docs/PHASES.md`). No invented commands, routes or env vars.
- Done means: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` all pass (`/ship-check`).
- On Windows, Git Bash may lack cargo on `PATH`: prefix commands with `export PATH="$HOME/.cargo/bin:$PATH"`.
  A cold build is heavy; use `-j 2` if a build gets killed.

## Agent config map
- `.claude/rules/`: Rust, axum, sqlx, LLM, worklog and writing rules (most are path-scoped and load when matching
  files are touched).
- `.claude/skills/`: `add-endpoint`, `add-migration`, `ship-check`.
- `.claude/agents/rust-reviewer.md`: idiomatic-Rust review before handing over a commit message.
- `.claude/hooks/`: `guard-bash` (history rewrites, `.env` reads), `guard-secrets` (secret writes),
  `cargo-check` (fmt + check after every `.rs` edit), `style-check` (dashes, 400-line limit).
