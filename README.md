# skillpath-rs

**Stack: Rust** (axum 0.8 + tokio, sqlx/SQLite, reqwest)

skillpath takes a developer's current skills and a goal (a role, a project or a new stack) and turns them into a
personal learning path. It finds the missing skills using the skill graph in [`skills.json`](skills.json), orders them
into steps with time estimates, tracks progress, and uses an LLM to refine the path, falling back to deterministic rules
if the LLM call fails. Built for Proxify's "Go beyond your stack" hackathon.

Demo video: TODO

> **Status:** early. Only the service skeleton and a health check exist so far. `TODO (Pn)` marks work
> planned for phase *n* in [docs/PHASES.md](docs/PHASES.md).

## Features

| # | Capability | UI | API | Status |
|---|---|---|---|---|
| 1 | Skill profile: skills, level, years of experience, goal | TODO | TODO | TODO (P1) |
| 2 | Gap analysis: missing skills from the graph, with add/remove | TODO | TODO | TODO (P2) |
| 3 | Learning path: ordered steps with time estimates | TODO | TODO | TODO (P3) |
| 4 | Progress check: done, what's next, path changes (version + diff) | TODO | TODO | TODO (P3) |
| 5 | Agent feature: LLM refines the path, with a rule-based fallback | TODO | TODO | TODO (P4) |

**Extensions:** none yet (TODO (P6)).

## Quick start

**Prerequisites**
- Rust **1.94 or newer** (edition 2024; sqlx 0.9 requires 1.94; `rust-version` in `Cargo.toml` enforces it). Install via [rustup](https://rustup.rs). Developed on 1.100.
- Windows: the MSVC toolchain, which needs the Visual Studio C++ build tools (rustup's installer offers them).

**Run**

```sh
cargo run
```

Then open <http://127.0.0.1:3000/health>, which returns `{"status":"ok","version":"0.1.0"}`.

**Configuration.** Settings are read from environment variables. [`.env.example`](.env.example) lists them, but
the service **does not load a `.env` file yet**, so set variables in your shell:

```sh
# bash
BIND_ADDR=127.0.0.1:8080 cargo run
```

```powershell
# PowerShell
$env:BIND_ADDR = "127.0.0.1:8080"; cargo run
```

| Variable | Default | Used today |
|---|---|---|
| `BIND_ADDR` | `127.0.0.1:3000` | yes (an invalid value stops startup with an error) |
| `RUST_LOG` | `info` | yes (`tracing` filter, e.g. `info,skillpath=debug`) |
| `DATABASE_URL` | `sqlite://skillpath.db?mode=rwc` | parsed, not used yet: TODO (P1) |
| `SKILLS_PATH` | `skills.json` | parsed, not used yet: TODO (P2) |
| `ANTHROPIC_API_KEY` | none | not read yet: TODO (P4) |

**No API key is needed.** The LLM feature isn't built yet. Once it is, running without a key will use the rule-based
advisor: TODO (P4).

**Database:** no database is created yet. SQLite with embedded migrations is planned: TODO (P1).

## Using it

**UI:** TODO (P1–P3).

**API:** the only route today is the health check:

```sh
curl http://127.0.0.1:3000/health
```

Unknown routes return `404`. Profile, gap, path and progress routes: TODO (P1–P3).

## Agent feature and failure handling

TODO (P4). Planned design, from [docs/system-design.md](docs/system-design.md):
- **What the LLM does:** reorders and estimates steps, flags steps you can skip because you already know a similar
  language, and explains why.
- **`PathAdvisor` trait:** an LLM advisor (Claude), with a deterministic rule advisor as the fallback on any failure.
- **Safeguards:** a per-call timeout, one bounded retry, and validation of the LLM's JSON against the gap. Unknown skills
  are rejected.
- **Visibility:** the UI and API show which advisor produced the path.
- **Simulating a failure:** documented here once built.

## Architecture

Current modules:
- `src/main.rs`: logging, config, TCP listener, graceful shutdown (Ctrl-C).
- `src/lib.rs`: `AppState` and `app()`, which builds the router (tests call it directly).
- `src/config.rs`: `Config` from environment variables, with typed `ConfigError`.
- `src/error.rs`: `AppError`, which maps to HTTP status codes plus a JSON `{"error": ...}` body.
- `src/routes.rs`: the routes (`GET /health`).
- `tests/health.rs`: integration test via `tower::ServiceExt::oneshot`, with no socket.

Planned: `domain` (pure logic), `db` (sqlx), `http` (axum + HTML), `advisor` (LLM + rules).
Full target design (entities, tables, flow, failure handling): [docs/system-design.md](docs/system-design.md).

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Lints forbid `unsafe` and flag `unwrap`/`expect` outside tests ([`Cargo.toml`](Cargo.toml), [`clippy.toml`](clippy.toml)).

## Agent setup and process

- [`AGENTS.md`](AGENTS.md): project instructions for coding agents ([`CLAUDE.md`](CLAUDE.md) imports it).
- [`.claude/`](.claude/): hooks (guard git history and secrets, run `cargo fmt` + `cargo check` after edits),
  path-scoped rules, skills (`add-endpoint`, `add-migration`, `ship-check`) and a `rust-reviewer` subagent.
- [`.worklog/README.md`](.worklog/README.md): the decision log (D1, D2, ...), linked to commits via `Decision: Dn` trailers.
- [`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md): requirements and submission checklist (single source).
- [`docs/PHASES.md`](docs/PHASES.md): build phases, "done means" criteria and time budgets.

## License

[Apache-2.0](LICENSE)
