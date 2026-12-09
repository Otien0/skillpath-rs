# skillpath-rs

**Stack: Rust** (axum 0.8 + tokio, sqlx/SQLite, maud, reqwest)

skillpath takes a developer's current skills and a goal (a role, a project or a new stack) and turns them into a
personal learning path. It finds the missing skills using the skill graph in [`skills.json`](skills.json), orders them
into steps with time estimates, tracks progress, and uses an LLM to refine the path, falling back to deterministic rules
if the LLM call fails. Built for Proxify's "Go beyond your stack" hackathon.

Demo video: <https://www.loom.com/share/bc991931ae804a40ba9f0ad9d928aec4>

> **Status:** skill profiles (P1), gap analysis (P2), the learning path with progress tracking (P3), the Claude
> advisor with its rule fallback (P4) and two extensions (P6) work end to end in the UI and the API, run live against
> Claude and against a local mock of the Messages API for the failure paths. `TODO (Pn)` marks work planned for phase *n* in
> [docs/PHASES.md](docs/PHASES.md).

## Features

| # | Capability | UI | API | Status |
|---|---|---|---|---|
| 1 | Skill profile: skills, level, years of experience, goal | `/` (form), `/profiles/{id}` | `POST /api/profiles`, `GET /api/profiles[/{id}]` | done |
| 2 | Gap analysis: missing skills from the graph, with add/remove | `/profiles/{id}` (gap section) | `GET /api/profiles/{id}/gap`, `POST .../gap/skills`, `DELETE .../gap/skills/{skill_id}` | done |
| 3 | Learning path: ordered steps with time estimates | `/profiles/{id}` (path section) | `POST /api/profiles/{id}/path`, `GET /api/profiles/{id}/path` | done |
| 4 | Progress check: done, what's next, path changes (version + diff) | `/profiles/{id}` (path section) | `PUT /api/profiles/{id}/path/steps/{skill_id}`, `GET .../path` | done |
| 5 | Agent feature: Claude personalizes the path, with a rule-based fallback | `/profiles/{id}` (advisor badge, skip hints) | `POST /api/profiles/{id}/path` (`produced_by`, `skip_reason`) | done |

**Extensions (P6, decisions D10 and D11):**
- **Steady replans.** Claude sees its own previous estimate and position for each step, and a deadband keeps a step
  exactly as it was when its new estimate moved by 25% or less. A replan's diff shows only real changes.
- **Today: 20 minutes before standup.** A daily practice section: the step to study now, a **Log minutes** button,
  the streak, a forecast of the study days left, and a target that never grows after a missed day.
  API: `GET /api/profiles/{id}/today`, `POST /api/profiles/{id}/sessions`.
- **Challenge the order.** Claude argues about your path: it defends the order or argues for one move, which is
  checked against the graph before you see it. Accepting the move saves a new version (the diff shows "Moved"); if
  Claude fails, the rules defend the order and the badge says why. API: `POST .../path/review`, `POST .../path/moves`.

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
| `ANTHROPIC_API_KEY` | none | yes (turns the Claude advisor on; a blank value counts as unset; a malformed one logs a warning and the rules plan) |
| `SKILLPATH_FORCE_LLM_FAILURE` | none | yes, dev builds only: `timeout` or `bad_json` makes every LLM call fail (refused in release builds) |

**No API key is needed.** Without one, the rule-based advisor plans every path and the badge says
`Rules: no ANTHROPIC_API_KEY set`. With a key (from the [Claude Console](https://platform.claude.com/)), Claude plans
it. Set the key in your shell, never in a file in the repo:

```powershell
$env:ANTHROPIC_API_KEY = "<your key>"; cargo run
```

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
moved and re-estimated. **History** lists recent events. A badge says who planned the version: **Claude**, or **Rules: <reason>** when the
rules stood in (no key, a timeout, a rejected plan, ...). A step Claude thinks you can skip says **You may be able to
skip this:** and why; skipping stays your call.

Once there is a path, **Today** sits above it: the step to focus on, the minutes logged on it against its estimate, and
a field to **Log minutes** (20 a day by default, sized to fit before a standup). It shows your streak, and after a
missed day it says so kindly and keeps the target at 20 minutes: one missed day doesn't break a habit (Lally et al.,
2010), and spaced practice beats cramming (Cepeda et al., 2006), so there is nothing to catch up on. Once the logged
time reaches a step's estimate, it suggests marking the step done. Days are UTC days.

With two or more steps left, **Challenge the order** asks Claude to argue about the path. The panel shows its argument
and, when it argues for a move, a button such as **Move Redis before SQL** next to **Keep my order**. Accepting saves a
new version, so "What changed" lists the move. A move can never put a step before one that groups it, or move a step
that is already done. The new version keeps the advisor badge of the one it reorders, and a later replan starts from
your order: the rules keep it wherever the graph allows, and Claude receives the steps in that order.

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
| `POST /api/profiles/{id}/path` | build the path from the current gap (asks Claude; the rules on any failure) | 201 new version; 200 unchanged (with `fallback_reason` if Claude failed); 404 |
| `GET /api/profiles/{id}/path` | the current path: `path`, `next`, `progress`, `changes`, `history` | 200; 404 before the first build |
| `PUT /api/profiles/{id}/path/steps/{skill_id}` | set a step's status (`{"status": "done"}`, `todo` or `skipped`) | 200 + report; 400; 404 no path or step |
| `GET /api/profiles/{id}/today` | today's plan: `focus`, `logged_today`, `left_today`, `rhythm`, `streak`, `days_to_finish` | 200; 404 before the first build |
| `POST /api/profiles/{id}/sessions` | log study time on the next step (`{"minutes": 20}`, 5 to 240) | 201 + today; 400; 404; 409 every step done or skipped |
| `POST /api/profiles/{id}/path/review` | Claude argues about the order: `argument`, `proposal` (one move or null), `produced_by` | 200 (the rules on any failure); 404 before the first build |
| `POST /api/profiles/{id}/path/moves` | move a step still to do (`{"skill_id": 19, "before": 92}`; no `before`: last) | 201 new version; 200 already there; 400 done step or out of order; 404 |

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

**What Claude does.** Building or replanning a path sends Claude (`claude-opus-5-5`, Messages API) your goal, your
skills with levels, and the gap in its valid rule order with the rule estimates. Claude returns the plan for *you*:
the order (within the ancestors-first rule), minutes per step based on what you already know, a one or two sentence
rationale per step, and a `skip_reason` for steps a skill you know transfers to. The UI shows the **Claude** badge and
the skip hints; the API returns `produced_by` and `skip_reason`.

**When it fails, you still get a path.** A `PathAdvisor` trait has two implementations, `LlmAdvisor` and the
deterministic `RuleAdvisor`. `FallbackAdvisor` tries Claude and, on any error, logs it and saves the rule plan tagged
with the reason, which the badge shows (for example `Rules: Claude timed out`). Its `advise` returns a plan, not a
`Result`, so an LLM failure can't fail a request. On a replan, the rules keep every step still in the gap as it was
and estimate only new skills, and a fallback with the same steps saves no version, so a failed rebuild of an
unchanged gap changes nothing. It still says why: the API reply carries `fallback_reason` (and a build posted from a
page shows the reason above the path: "Claude's rebuild failed, so the rules checked your path: nothing changed").
What can go wrong, and what happens:

| Failure | Retried? | Badge reason |
|---|---|---|
| No `ANTHROPIC_API_KEY` | no call made | `no ANTHROPIC_API_KEY set` |
| Malformed `ANTHROPIC_API_KEY` (not a usable header value); startup warns without the value and goes on | no call made | `ANTHROPIC_API_KEY is not valid` |
| Attempt over 20 s, or HTTP 408 | once | `Claude timed out` |
| HTTP 429 | once, after `retry-after` if it fits the budget | `Claude is rate-limiting requests` |
| HTTP 5xx (including 529 overloaded) | once, unless `x-should-retry: false` | `Claude answered HTTP 500 Internal Server Error` |
| Other HTTP 4xx (bad key, bad request) | never | `Claude answered HTTP 401 Unauthorized` |
| Connection refused, reset or cut off mid-reply | once | `could not reach Claude` |
| Refusal or token cap (`stop_reason`) | never | `Claude stopped early (refusal)` |
| Reply not JSON of the schema | never | `Claude's reply was not the expected JSON` |
| Plan breaks a rule (see below) | never | `Claude's plan broke a rule: Docker is missing` |

**Steady replans (decision D10).** A replan shows Claude each step's position and minutes in the previous version
(for the steps Claude wrote) and asks it to keep them unless something that bears on the step changed. A pure deadband
(`domain::path::steady`) then guarantees it: a step whose new estimate is within 25% of the old one, with its skip hint
unchanged, keeps its old estimate, rationale and hint. So adding Docker shows "Added: Docker", not four re-estimates;
a real change (twice the time, a new skip hint) still shows. A step the rules wrote is never an anchor. The band holds even when a
small change was justified; profiles can't be edited yet, so a step's own inputs don't change between replans.

**Challenge the order (decision D11).** The same advisor pair reviews the order on request. Claude gets your path in
its current order (status, estimate, skip hint, and the steps each one must follow) and returns, in a JSON schema, a
verdict (`move` or `keep`), an argument, and for a move the step and the step it should come before. The move is
checked by the pure `StepMove::apply`, the same check a manual move gets. Any failure, a move that breaks the order
included, gives the rules' review instead (they defend the order), with the reason on the badge, for example
`Rules: Claude's review broke a rule: PostgreSQL can't come before SQL, which groups it`.

**Safeguards.** Each attempt has a 20 s timeout and both attempts share a 45 s budget, below the 60 s request
timeout. The reply format is a JSON schema sent as `output_config.format`, so the API enforces its shape; the reply
is then parsed into typed structs and **checked against the gap**: every step a skill in the gap, none twice, none
missing, no skill before one that groups it in the graph, 30 to 6000 minutes, a non-blank rationale. One violation
rejects the whole plan. The key is read once at startup into a type whose `Debug` output is redacted; prompts and the
key are never logged. The Claude call runs before the database write transaction opens, so it never holds SQLite's
write lock; if the gap changed or another version was saved meanwhile (a move, another build), the rules plan the gap
as it is now from the latest version, so nothing saved meanwhile is undone.

**Simulating a failure (for the demo).** In a dev build, start the app with a forced failure and build a path:

```powershell
$env:SKILLPATH_FORCE_LLM_FAILURE = "timeout"; cargo run    # or "bad_json"
```

The path appears as usual with the badge `Rules: Claude timed out` (or `Rules: Claude's reply was not the expected
JSON`, produced by the real reply parser). Without a key, the badge reads `Rules: no ANTHROPIC_API_KEY set`. On a
profile whose path Claude already built, a gap change gives a new version with that badge, and a rebuild through
`POST /api/profiles/{id}/path` keeps the path and returns the reason as `fallback_reason`.

## Architecture

Dependencies point inward to `domain`:
- `src/domain/`: pure types and rules. `skill.rs` (the `SkillGraph`, built in two passes because `skills.json` lists
  some children before their parents), `profile.rs` (`Level`, `Years`, `SkillName`, `GoalKind`, `NewProfile`),
  `gap.rs` (the pure `analyze` function), `alias.rs` (common names such as "Go" mapped to graph names), `path.rs`
  (`LearningPath`, versions, statuses) with `path/plan.rs` (order and estimates), `path/check.rs` (checking a
  proposed plan against the gap), `path/steady.rs` (the replan deadband), `path/reorder.rs` (checked moves) and `path/diff.rs`, `progress.rs` (totals,
  events, the report), and `practice.rs` (daily sessions, streak and rhythm) with `practice/day.rs` (UTC calendar days).
- `src/store/`: SQLite via sqlx. Connection and migrations (`store.rs`), graph sync and custom-skill resolution
  (`skills.rs`), profiles (`profiles.rs`), gap adds and removes (`gaps.rs`), path versions, statuses and events
  (`paths.rs`), study sessions (`sessions.rs`). Plain async functions, no repository traits.
- `src/advisor/`: the `PathAdvisor` trait (plan and review), `RuleAdvisor`, `LlmAdvisor` (`llm.rs`: HTTP, timeout,
  retry; `llm/wire.rs`: prompt, schema, plan parsing; `llm/review.rs`: the same for reviews; `llm/reply.rs`: the
  reply envelope; `llm/settings.rs`: key,
  model, budget), `review.rs` (reviews and their checks) and `FallbackAdvisor`.
- `src/http/`: thin axum handlers. The flows both share (`flow.rs`, with building and saving a path in
  `flow/build.rs`), the JSON API (`api.rs`), HTML pages (`pages.rs`) and their maud views (`views.rs`,
  `views/gap.rs`, `views/path.rs`, `views/review.rs`, `views/today.rs`), and extractors that turn every bad input
  into a 400 (`extract.rs`).
- `src/lib.rs`: `AppState::init` (load graph, open database, sync, set up the advisor) and `app()`. `src/main.rs` only wires them up.
- `migrations/`: numbered SQL migrations, embedded in the binary. `tests/`: integration tests through the router,
  plus `llm_advisor.rs`, which runs the real `LlmAdvisor` against a scripted local Messages API (`tests/common/claude.rs`).

Full target design: [docs/system-design.md](docs/system-design.md).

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
- [`agent-logs/`](agent-logs/): the Claude Code session as Markdown (`session-1.md`, plus `subagents/` for each
  `rust-reviewer` and web-fetch run): every user message, agent reply, tool call and result, and hook block.
  [`scripts/export_sessions.py`](scripts/export_sessions.py) writes it from the raw transcripts with
  `python scripts/export_sessions.py`. It keeps the conversation and drops account, organization, credential and
  cost records, images and hidden reasoning. In the text it replaces API keys, the repo's local path (as `<repo>`,
  in any slash style or escaping), home paths, email addresses, ids, dates and clock times, and truncates long tool
  output. Real names (such as a test profile's) become "Demo Dev": list them one per line in
  `scripts/scrub-names.txt`, which is git-ignored so the names stay off the repo.

## License

[Apache-2.0](LICENSE)
