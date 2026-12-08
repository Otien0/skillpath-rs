# Phases: skillpath-rs

Requirements: [REQUIREMENTS.md](REQUIREMENTS.md). Design: [system-design.md](system-design.md). Decisions: the
[worklog](../.worklog/README.md). `TODO (Pn)` markers in the README refer to these phases.

**Rules:** phases run in the order below. When a phase overruns, cut scope inside it. Never cut P5 Ship.

Every phase ends with `/ship-check` green: fmt, clippy `-D warnings` and tests pass, the README is updated for what
the phase built, and any decision is logged. Then the user commits.

| Order | Phase | Scope |
|---|---|---|
| 1 | P0 | Foundation (done) |
| 2 | P1 | Skill profile + persistence (done) |
| 3 | P2 | Gap analysis (done) |
| 4 | P3 | Learning path + progress check (done) |
| 5 | P4 | Agent feature + failure handling (done) |
| 6 | P6 | Extensions (optional, cut first) |
| 7 | P5 | Ship |

P6 is numbered last because it is the first thing cut, but it runs before P5 so that
extensions can appear in the video.

## P0: Foundation (done)
- Done: the crate scaffold with config, errors, a health route and a test (D1). Agent config: AGENTS.md, hooks,
  rules, skills and a reviewer (D2). README, requirements, this plan and the system design.

## P1: Skill profile + persistence (capability 1; done)
- sqlx pool and the first migration (skills, profiles, profile_skills, goal_targets). `skills.json` is loaded at startup
  into `SkillGraph` and the `skills` table.
- API to create and read a profile: skills with level 1 to 5 and years, years of experience, and a goal (kind, title,
  targets). Unknown skill names become custom skills. HTML form and profile page.
- **Done means:** a profile with a custom skill (for example Rust) survives a restart. Graph-loading tests cover the
  child-before-parent entries. Bad input (level 7, unknown goal kind) returns 400.

## P2: Gap analysis (capability 2; done)
- Pure `domain` gap function: targets plus graph ancestors, minus known skills, plus the user's adds and removes.
- `gap_overrides` table, an API and a UI to add or remove skills from the gap. Log the "known" threshold as a decision.
- **Done means:** unit tests for ancestors, the known-skill threshold, adds and removes, and custom skills. The UI shows
  the gap and changes when a skill is added or removed.

## P3: Learning path + progress check (capabilities 3 and 4; done)
- Deterministic ordering (ancestors first) and the rule estimate. Versioned `paths`/`path_steps`, written in one
  transaction. Mark done or undone, "what's next", `progress_events`.
- A change to the profile, gap or advisor creates version N+1, carries statuses over, and shows a `PathDiff` in the UI.
- **Done means:** a path shows total time and the next step. Marking a step done moves "next" forward. Removing a gap
  skill produces v2 with a visible diff. Tests cover ordering, carry-over and diff.

## P4: Agent feature + failure handling (capability 5; done)
- `PathAdvisor`, `LlmAdvisor` (Claude Messages API) and `RuleAdvisor`, plus the fallback wrapper. Timeout, one retry,
  JSON validation against the gap. The UI badge shows which advisor produced the path. A dev switch forces a failure.
- **Done means:** with a key, Claude reorders and estimates, flags skips and explains why. Without a key, or when the
  call is forced to fail, the path still appears, marked "Rules: <reason>". Tests cover every `AdvisorError` variant,
  using a stub with no network.
- Done: D9. Claude plans through structured JSON output, checked against the gap; the fallback, retry and timeout
  paths run against a local mock of the Messages API. Run live with a key: a 5-step path in about 7 s, then a gap
  change replanned by Claude as v2 with its diff.

## P6: Extensions (done; D10, D11)
- Candidates, from the brief: "what to skip" from known languages (partly in P4); an agent that argues about the order;
  "20 minutes before standup" sessions that recover after a missed day.
- Built: steady replans (Claude sees its previous plan, and a deadband keeps steps that only drifted) and daily
  practice ("Today": focus, logged minutes, streak, a kind return after missed days), and "Challenge the order"
  (Claude argues for one checked move or defends the order; the rules defend it on any failure).
- **Done means:** each one works, appears in the README's Extensions list, and gets a moment in the video.

## P5: Ship
- Final `/ship-check` and a `rust-reviewer` pass, then fix anything critical. README: demo link and an accurate
  status. Worklog: every D-id filled in, the "Looking back" fields written, under 200 lines.
- Session logs exported with paths, emails and account ids removed. Demo video of 3 minutes or less showing all five
  capabilities plus the LLM failure fallback. Public repo. Submission form filled in.
- **Done means:** every box in [REQUIREMENTS.md](REQUIREMENTS.md) ticked, and the entry submitted.
