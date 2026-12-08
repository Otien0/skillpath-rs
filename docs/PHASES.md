# Phases: skillpath-rs

Requirements: [REQUIREMENTS.md](REQUIREMENTS.md). Design: [system-design.md](system-design.md). Decisions: the
[worklog](../.worklog/README.md). `TODO (Pn)` markers in the README refer to these phases.

Times are CET. Planned on Tue 8 Dec, 11:45. **Hard rules:** P5 Ship starts by **05:00 on Wed 9 Dec**, whatever
state the code is in. Submit by 08:30 (the deadline is 09:00). When a phase overruns, cut scope inside it. Never
borrow from P5.

Every phase ends with `/ship-check` green: fmt, clippy `-D warnings` and tests pass, the README is updated for what
the phase built, and any decision is logged. Then the user commits.

| Phase | Scope | Budget | Window (CET) |
|---|---|---|---|
| P0 | Foundation | done | Tue, before 12:00 |
| P1 | Skill profile + persistence | 2.5 h | Tue 12:00–14:30 |
| P2 | Gap analysis | 2.5 h | Tue 14:30–17:00 |
| P3 | Learning path + progress check | 4.5 h | Tue 17:00–21:30 |
| P4 | Agent feature + failure handling | 4 h | Tue 21:30–Wed 01:30 |
| P6 | Extensions (optional, cut first) | ≤ 3 h | Wed 01:30–04:30 |
| P5 | Ship | 3.5 h | Wed 05:00–08:30 |

The 04:30–05:00 slot is buffer. P6 is numbered last because it is the first thing cut, but it runs before P5 so that
extensions can appear in the video.

## P0: Foundation (done)
- Done: the crate scaffold with config, errors, a health route and a test (D1). Agent config: AGENTS.md, hooks,
  rules, skills and a reviewer (D2). README, requirements, this plan and the system design.

## P1: Skill profile + persistence (capability 1)
- sqlx pool and the first migration (skills, profiles, profile_skills, goal_targets). `skills.json` is loaded at startup
  into `SkillGraph` and the `skills` table.
- API to create and read a profile: skills with level 1–5 and years, years of experience, and a goal (kind, title,
  targets). Unknown skill names become custom skills. HTML form and profile page.
- **Done means:** a profile with a custom skill (for example Rust) survives a restart. Graph-loading tests cover the
  child-before-parent entries. Bad input (level 7, unknown goal kind) returns 400.

## P2: Gap analysis (capability 2)
- Pure `domain` gap function: targets plus graph ancestors, minus known skills, plus the user's adds and removes.
- `gap_overrides` table, an API and a UI to add or remove skills from the gap. Log the "known" threshold as a decision.
- **Done means:** unit tests for ancestors, the known-skill threshold, adds and removes, and custom skills. The UI shows
  the gap and changes when a skill is added or removed.

## P3: Learning path + progress check (capabilities 3 and 4)
- Deterministic ordering (ancestors first) and the rule estimate. Versioned `paths`/`path_steps`, written in one
  transaction. Mark done or undone, "what's next", `progress_events`.
- A change to the profile, gap or advisor creates version N+1, carries statuses over, and shows a `PathDiff` in the UI.
- **Done means:** a path shows total time and the next step. Marking a step done moves "next" forward. Removing a gap
  skill produces v2 with a visible diff. Tests cover ordering, carry-over and diff.

## P4: Agent feature + failure handling (capability 5)
- `PathAdvisor`, `LlmAdvisor` (Claude Messages API) and `RuleAdvisor`, plus the fallback wrapper. Timeout, one retry,
  JSON validation against the gap. The UI badge shows which advisor produced the path. A dev switch forces a failure.
- **Done means:** with a key, Claude reorders and estimates, flags skips and explains why. Without a key, or when the
  call is forced to fail, the path still appears, marked "Rules: <reason>". Tests cover every `AdvisorError` variant,
  using a stub with no network.

## P6: Extensions (optional; only if P1–P4 are done)
- Candidates, from the brief: "what to skip" from known languages (partly in P4); an agent that argues about the order;
  "20 minutes before standup" sessions that recover after a missed day.
- **Done means:** each one works, appears in the README's Extensions list, and gets a moment in the video.

## P5: Ship (starts by 05:00 Wed)
- Final `/ship-check` and a `rust-reviewer` pass, then fix anything critical. README: demo link and an accurate
  status. Worklog: every D-id filled in, the "Looking back" fields written, under 200 lines.
- Session logs exported with paths, emails and account ids removed. Demo video of 3 minutes or less showing all five
  capabilities plus the LLM failure fallback. Public repo. Submission form filled in.
- **Done means:** every box in [REQUIREMENTS.md](REQUIREMENTS.md) ticked, and submitted before 09:00 (target 08:30).
