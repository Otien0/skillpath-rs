# CLAUDE.md: skillpath-rs

Hackathon entry for "Go beyond your stack" (Proxify). The full brief is in `docs/CHALLENGE.md`; read it first.
**Stack: Rust** (assigned distance: far). The deadline is Wed 9 Dec 2026, 09:00 CET. Scope tightly.

## What we are building
A service that takes a developer's skills and a goal (a role, a project or a new stack) and returns a personal
learning path to work through step by step. The demo video (3 minutes or less) must show all five working:
1. **Skill profile**: skills, level, years of experience, goal.
2. **Gap analysis**: missing skills for the goal, starting from `skills.json`; the user can add or remove skills.
3. **Learning path**: ordered steps with time estimates.
4. **Progress check**: mark a step done, show what's next, and what happens when the path changes (new version + diff).
5. **Agent feature**: an LLM doing real work.

Scoring: the five capabilities working, then **how idiomatic the Rust is**, then **how well the agent feature works, including when an LLM call fails**.

## Facts about skills.json (checked)
- 100 skills `{id, name, parent_id}`, 40 roots, unique ids and names, no dangling parents, max depth 2 (e.g. JavaScript → Node.js → Next.js).
- Not topologically ordered (Jira and Microsoft Power Platform appear before their parents): load everything, then link.
- `parent_id` means "is grouped under", not a strict prerequisite (Kotlin sits under Android; Jest/Cypress/JSON under JavaScript).
- **Rust and Elixir are NOT in the graph.** Custom skills (gap "add") are required, not optional.

## Planned architecture
- `axum` + `tokio` HTTP, `serde`, `sqlx` with SQLite (single file, migrations), `thiserror` for errors, `reqwest` for the LLM,
  a small server-rendered HTML UI for the demo plus JSON API.
- Entities: `Skill` (graph | custom), `Profile`, `UserSkill` (level 1–5, years), `Goal` enum (Role / Project / Stack + target skills),
  `Gap`, `LearningPath` (versioned), `PathStep` (skill, order, est_minutes, status, rationale), `ProgressEvent`.
- Gap + ordering are deterministic and unit-tested (topological: ancestors before descendants).
- Agent feature: `PathAdvisor` trait. `LlmAdvisor` (Claude: reorders, estimates time, flags skippable steps that transfer from
  known languages, gives a rationale) and `RuleAdvisor` (deterministic fallback). Timeout, a bounded retry, and validation of the
  LLM's JSON against the gap (reject unknown skills). On any failure, fall back and **show in the UI which advisor produced the path**.
- API key only from the `ANTHROPIC_API_KEY` environment variable; `.env` is gitignored. Never store secrets in the repo, logs or DB.

## Working rules (from the brief)
- Decision log: `.worklog/README.md`. Each real decision gets an ID (D1, D2...), is logged **in the same commit as its first code
  or earlier**, and every commit carrying it ends with a trailer line `Decision: Dn`. Keep it under 200 lines. Delete the template's example before submitting.
- Never squash, rebase or force-push.
- README must name the stack and explain how to run it locally.
- Before submitting, strip paths, emails and account ids from any session logs included.
- Idiomatic Rust: `cargo fmt`, `cargo clippy -- -D warnings`, `Result` + `?`, no `unwrap()` outside tests.

## Environment
- Windows, MSVC Rust toolchain via rustup (installed during setup; verify with `cargo --version`).
