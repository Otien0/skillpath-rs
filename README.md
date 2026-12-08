# skillpath-rs

**Stack: Rust** (axum 0.8 + tokio, sqlx/SQLite, maud, reqwest)

skillpath takes a developer's current skills and a goal (a role, a project or a new stack) and turns them into a
personal learning path. It finds the missing skills using the skill graph in [`skills.json`](skills.json), orders them
into steps with time estimates, tracks progress, and uses an LLM to refine the path, falling back to deterministic rules
if the LLM call fails. Built for Proxify's "Go beyond your stack" hackathon.

Demo video: TODO

> **Status:** skill profiles (P1), gap analysis (P2), and the learning path with progress tracking (P3) work end to end
> in the UI and the API. The LLM advisor (P4) is next. `TODO (Pn)` marks work planned for phase
> *n* in [docs/PHASES.md](docs/PHASES.md).

## Features

| # | Capability | UI | API | Status |
|---|---|---|---|---|
| 1 | Skill profile: skills, level, years of experience, goal | `/` (form), `/profiles/{id}` | `POST /api/profiles`, `GET /api/profiles[/{id}]` | done |
| 2 | Gap analysis: missing skills from the graph, with add/remove | `/profiles/{id}` (gap section) | `GET /api/profiles/{id}/gap`, `POST .../gap/skills`, `DELETE .../gap/skills/{skill_id}` | done |
| 3 | Learning path: ordered steps with time estimates | `/profiles/{id}` (path section) | `POST /api/profiles/{id}/path`, `GET /api/profiles/{id}/path` | done |
| 4 | Progress check: done, what's next, path changes (version + diff) | `/profiles/{id}` (path section) | `PUT /api/profiles/{id}/path/steps/{skill_id}`, `GET .../path` | done |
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

The profile page also shows the **gap analysis**: the skills still missing for the goal. Each row says why the skill is
there (a goal target, a foundation that groups a target in the graph, or added by you) and your current level if you
have it below level 3. Skills you know at level 3 or above are listed as already known. **remove** takes a skill out
of the gap (it moves to "Removed by you", with **restore**), and the add field puts in any skill, from the graph or new.

Below the gap, **Build my learning path** turns it into ordered steps, each with a time estimate and a one-line reason.
The section shows a progress bar, the time done and left, and **Next up**. Each step has **Done** and **Skip** (and
**Undo** once marked). After the first build, every gap change makes a new **version** when the plan changes: the
badge shows `v2`, `v3`, ..., step statuses carry over (even for a skill that left the path and came back), and **What changed since vN** lists the steps added, removed,
moved and re-estimated. **History** lists recent events. The **Rules** badge shows that the deterministic rules made
the path (the LLM advisor comes in P4).

**API.** JSON in and out; every error is `{"error": "..."}`.

| Method and path | Does | Responses |
|---|---|---|
| `GET /health` | liveness | 200 |
| `GET /api/skills` | all graph and custom skills | 200 |
| `GET /api/profiles` | profiles in short form | 200 |
| `POST /api/profiles` | create a profile | 201 + `Location`; 400 bad input; 415 not JSON |
| `GET /api/profiles/{id}` | one profile with skills and goal | 200; 404; 400 bad id |
| `GET /api/profiles/{id}/gap` | the gap: `missing`, `known`, `removed` | 200; 404 |
| `POST /api/profiles/{id}/gap/skills` | add a skill by name (`{"name": "Docker"}`), or restore a removed one | 200 + gap; 400; 404 |
| `DELETE /api/profiles/{id}/gap/skills/{skill_id}` | take a skill out of the gap | 200 + gap; 404 unknown profile or skill |
| `POST /api/profiles/{id}/path` | build the path from the current gap | 201 new version; 200 unchanged; 404 |
| `GET /api/profiles/{id}/path` | the current path: `path`, `next`, `progress`, `changes`, `history` | 200; 404 before the first build |
| `PUT /api/profiles/{id}/path/steps/{skill_id}` | set a step's status (`{"status": "done"}`, `todo` or `skipped`) | 200 + report; 400; 404 no path or step |

```sh
# bash: create a profile (Rust is not in the graph, so it becomes a custom skill)
curl -i -X POST http://127.0.0.1:3000/api/profiles -H 'Content-Type: application/json' \
  -d '{"name":"Ada","years_experience":6,"goal":{"kind":"stack","title":"Rust backend","targets":["Rust","PostgreSQL"]},"skills":[{"name":"Go","level":4,"years":3}]}'

curl http://127.0.0.1:3000/api/profiles/1
curl http://127.0.0.1:3000/api/skills

# the gap, then add Docker and remove SQL (graph id 92) from it
curl http://127.0.0.1:3000/api/profiles/1/gap
curl -X POST http://127.0.0.1:3000/api/profiles/1/gap/skills -H 'Content-Type: application/json' -d '{"name":"Docker"}'
curl -X DELETE http://127.0.0.1:3000/api/profiles/1/gap/skills/92

# build the path, mark PostgreSQL (graph id 14) done, then read the report
curl -X POST http://127.0.0.1:3000/api/profiles/1/path
curl -X PUT http://127.0.0.1:3000/api/profiles/1/path/steps/14 -H 'Content-Type: application/json' -d '{"status":"done"}'
curl http://127.0.0.1:3000/api/profiles/1/path
```

```powershell
# PowerShell
$body = '{"name":"Ada","years_experience":6,"goal":{"kind":"stack","title":"Rust backend","targets":["Rust","PostgreSQL"]},"skills":[{"name":"Go","level":4,"years":3}]}'
Invoke-RestMethod -Method Post -Uri http://127.0.0.1:3000/api/profiles -ContentType 'application/json' -Body $body
Invoke-RestMethod http://127.0.0.1:3000/api/profiles/1
Invoke-RestMethod http://127.0.0.1:3000/api/profiles/1/gap | ConvertTo-Json -Depth 6
Invoke-RestMethod -Method Post -Uri http://127.0.0.1:3000/api/profiles/1/gap/skills -ContentType 'application/json' -Body '{"name":"Docker"}'
Invoke-RestMethod -Method Delete -Uri http://127.0.0.1:3000/api/profiles/1/gap/skills/92
Invoke-RestMethod -Method Post -Uri http://127.0.0.1:3000/api/profiles/1/path | ConvertTo-Json -Depth 8
Invoke-RestMethod -Method Put -Uri http://127.0.0.1:3000/api/profiles/1/path/steps/14 -ContentType 'application/json' -Body '{"status":"done"}'
```

Validation: `level` is 1 to 5, years are 0 to 60, `goal.kind` is `role`, `project` or `stack`, a goal needs at least one
target, a skill or target may not appear twice (ignoring case), and unknown fields are rejected. Skill names match
the graph ignoring case, and common aliases map to the graph's spelling (`Go` is stored as `Golang`, `Postgres` as
`PostgreSQL`, `k8s` as `Kubernetes`); any other name becomes a custom skill. A level of 7, for
example, returns 400 with `skills[0].level: level must be 1 to 5, got 7`.

How the gap is computed (decision D7): start from the goal's targets; before each target, add its graph ancestors
that you don't know yet (root first), since a parent groups its children; for Ada above that puts SQL before
PostgreSQL. A skill counts as known at level 3 ("competent", the third of the five Dreyfus stages), and a known target
needs no foundations. Then your removes take skills out (a removed target brings no foundations) and your adds come last, by name;
adding a skill you already know moves it into the gap, and removing a skill you added simply drops the add. Custom
skills have no ancestors. The result is deterministic, and every foundation comes before the skills it groups.

How the path is planned (decision D8): the steps follow the gap, reordered only where a graph ancestor must come
before its descendants (Kahn's algorithm, with ties broken by gap order, so the goal's priority holds). A broad skill
(a graph root, or a custom skill) is estimated at **20 hours**, after Josh Kaufman's "first 20 hours" of deliberate
practice; a narrower skill under a parent at **10 hours**. Level 1 cuts that to 75%, level 2 to 50%, and an added
skill you already know (level 3 or above) to 25%; every estimate is rounded up to 30-minute sessions. Skipped steps
count toward neither the total nor the time left. A new version is stored only when the plan differs; "moved" in the
diff leaves out the longest run of steps that kept their order, so moving one step to the front is one move.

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
  some children before their parents), `profile.rs` (`Level`, `Years`, `SkillName`, `GoalKind`, `NewProfile`),
  `gap.rs` (the pure `analyze` function), `alias.rs` (common names such as "Go" mapped to graph names), `path.rs`
  (`LearningPath`, versions, statuses) with `path/plan.rs` (order and estimates) and `path/diff.rs`, and
  `progress.rs` (totals, events, the report).
- `src/store/`: SQLite via sqlx. Connection and migrations (`store.rs`), graph sync and custom-skill resolution
  (`skills.rs`), profiles (`profiles.rs`), gap adds and removes (`gaps.rs`), path versions, statuses and events
  (`paths.rs`). Plain async functions, no repository traits.
- `src/http/`: thin axum handlers. The flows both share (`flow.rs`), the JSON API (`api.rs`), HTML pages (`pages.rs`)
  and their maud views (`views.rs`, `views/gap.rs`, `views/path.rs`),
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
