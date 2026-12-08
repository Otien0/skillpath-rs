# skillpath-rs

**Stack: Rust** (axum 0.8 + tokio, sqlx/SQLite, maud, reqwest)

skillpath takes a developer's current skills and a goal (a role, a project or a new stack) and turns them into a
personal learning path. It finds the missing skills using the skill graph in [`skills.json`](skills.json), orders them
into steps with time estimates, tracks progress, and uses an LLM to refine the path, falling back to deterministic rules
if the LLM call fails. Built for Proxify's "Go beyond your stack" hackathon.

Demo video: TODO

> **Status:** skill profiles (P1) work end to end in the UI and the API. `TODO (Pn)` marks work planned for phase
> *n* in [docs/PHASES.md](docs/PHASES.md).

## Features

| # | Capability | UI | API | Status |
|---|---|---|---|---|
| 1 | Skill profile: skills, level, years of experience, goal | `/` (form), `/profiles/{id}` | `POST /api/profiles`, `GET /api/profiles[/{id}]` | done |
| 2 | Gap analysis: missing skills from the graph, with add/remove | TODO | TODO | TODO (P2) |
| 3 | Learning path: ordered steps with time estimates | TODO | TODO | TODO (P3) |
| 4 | Progress check: done, what's next, path changes (version + diff) | TODO | TODO | TODO (P3) |
| 5 | Agent feature: LLM refines the path, with a rule-based fallback | TODO | TODO | TODO (P4) |

**Extensions:** none yet (TODO (P6)).

## Quick start

**Prerequisites**
- Rust **1.94 or newer** (edition 2024; sqlx 0.9 requires 1.94; `rust-version` in `Cargo.toml` enforces it). Install via [rustup](https://rustup.rs). Developed on 1.100.
- Windows: the MSVC toolchain, which needs the Visual Studio C++ build tools (rustup's installer offers them).
- Nothing else: SQLite is compiled into the binary.

**Run**

```sh
cargo run
```

Then open <http://127.0.0.1:3000/>. On startup the service creates `skillpath.db` if it doesn't exist, applies the
embedded migrations, and loads the 100 skills from `skills.json` into it.

**Configuration.** Settings are read from environment variables. [`.env.example`](.env.example) lists them, but
the service **does not load a `.env` file**, so set variables in your shell:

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
| `DATABASE_URL` | `sqlite://skillpath.db?mode=rwc` | yes (`sqlite::memory:` for a throwaway database) |
| `SKILLS_PATH` | `skills.json` | yes (an invalid graph stops startup with an error) |
| `ANTHROPIC_API_KEY` | none | not read yet: TODO (P4) |

**No API key is needed.** The LLM feature isn't built yet. Once it is, running without a key will use the rule-based
advisor: TODO (P4).

## Using it

**UI.** The home page lists profiles and has a form for a new one: name, years of experience, a goal (role, project
or stack, plus a title) and comma-separated target skills, then up to six skills you have, each with a level
(1 to 5) and years. Skill names autocomplete from the graph; any name not in the graph (Rust, for example) becomes a
**custom** skill, marked as such on the profile page. Mistakes re-show the form with the error and your input kept.

**API.** JSON in and out; every error is `{"error": "..."}`.

| Method and path | Does | Responses |
|---|---|---|
| `GET /health` | liveness | 200 |
| `GET /api/skills` | all graph and custom skills | 200 |
| `GET /api/profiles` | profiles in short form | 200 |
| `POST /api/profiles` | create a profile | 201 + `Location`; 400 bad input; 415 not JSON |
| `GET /api/profiles/{id}` | one profile with skills and goal | 200; 404; 400 bad id |

```sh
# bash: create a profile (Rust is not in the graph, so it becomes a custom skill)
curl -i -X POST http://127.0.0.1:3000/api/profiles -H 'Content-Type: application/json' \
  -d '{"name":"Ada","years_experience":6,"goal":{"kind":"stack","title":"Rust backend","targets":["Rust","PostgreSQL"]},"skills":[{"name":"Go","level":4,"years":3}]}'

curl http://127.0.0.1:3000/api/profiles/1
curl http://127.0.0.1:3000/api/skills
```

```powershell
# PowerShell
$body = '{"name":"Ada","years_experience":6,"goal":{"kind":"stack","title":"Rust backend","targets":["Rust","PostgreSQL"]},"skills":[{"name":"Go","level":4,"years":3}]}'
Invoke-RestMethod -Method Post -Uri http://127.0.0.1:3000/api/profiles -ContentType 'application/json' -Body $body
Invoke-RestMethod http://127.0.0.1:3000/api/profiles/1
```

Validation: `level` is 1 to 5, years are 0 to 60, `goal.kind` is `role`, `project` or `stack`, a goal needs at least one
target, a skill or target may not appear twice (ignoring case), and unknown fields are rejected. Skill names match
the graph ignoring case, and common aliases map to the graph's spelling (`Go` is stored as `Golang`, `Postgres` as
`PostgreSQL`, `k8s` as `Kubernetes`); any other name becomes a custom skill. A level of 7, for
example, returns 400 with `skills[0].level: level must be 1 to 5, got 7`.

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

Dependencies point inward to `domain`:
- `src/domain/`: pure types and rules. `skill.rs` (the `SkillGraph`, built in two passes because `skills.json` lists
  some children before their parents) and `profile.rs` (`Level`, `Years`, `SkillName`, `GoalKind`, `NewProfile`).
- `src/store/`: SQLite via sqlx. Connection and migrations (`store.rs`), graph sync and custom-skill resolution
  (`skills.rs`), profiles (`profiles.rs`). Plain async functions, no repository traits.
- `src/http/`: thin axum handlers. JSON API (`api.rs`), HTML pages (`pages.rs`) and their maud views (`views.rs`),
  and extractors that turn every bad input into a 400 (`extract.rs`).
- `src/lib.rs`: `AppState::init` (load graph, open database, sync) and `app()`. `src/main.rs` only wires them up.
- `migrations/`: numbered SQL migrations, embedded in the binary. `tests/`: integration tests through the router.

Planned: `advisor` (LLM + rules). Full target design: [docs/system-design.md](docs/system-design.md).

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Lints forbid `unsafe`, flag `unwrap`/`expect` outside tests, and cap functions at 60 lines
([`Cargo.toml`](Cargo.toml), [`clippy.toml`](clippy.toml)). Tests use in-memory SQLite, plus a temporary file to
prove profiles survive a restart.

## Agent setup and process

- [`AGENTS.md`](AGENTS.md): project instructions for coding agents ([`CLAUDE.md`](CLAUDE.md) imports it).
- [`.claude/`](.claude/): hooks (guard git history and secrets, run `cargo fmt` + `cargo check` after edits, flag
  dashes and oversized files), path-scoped rules, skills (`add-endpoint`, `add-migration`, `ship-check`) and a
  `rust-reviewer` subagent.
- [`.worklog/README.md`](.worklog/README.md): the decision log (D1, D2, ...), linked to commits via `Decision: Dn` trailers.
- [`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md): requirements and submission checklist (single source).
- [`docs/PHASES.md`](docs/PHASES.md): build phases and done-means criteria.

## License

[Apache-2.0](LICENSE)
