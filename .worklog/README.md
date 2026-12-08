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

- **When:** day 5 (late start; one day left, so scope is tight)
- **Area:** architecture, tooling
- **Context:** Rust is far from my home stack and I have about one day. I need a shape that shows all five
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
- **Context:** I'm working in an unfamiliar stack against a deadline, and judges score idiomatic Rust. I need the agent to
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
- **Commits:** (fill in after you commit)
- **Looking back:**

## Anything else

Optional: known limitations, shortcuts you took because of the five-day window, or what you'd build next.
