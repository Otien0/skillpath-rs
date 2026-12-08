# Requirements: "Go beyond your stack"

The single source of requirements, merged from both official sources: the starter-kit README (the original brief,
now retired) and the challenge page in the Proxify Hackathons app. Where they differ, the stricter one wins.
Tick items as they are verified. Design: `docs/system-design.md`. Plan: `docs/PHASES.md`.

**Stack:** Rust (distance: far). **Deadline:** Wed 9 Dec 2026, 09:00 CET. Results: Mon 14 Dec 2026, 12:00 CET.
Every entry is reviewed by the 2 judges assigned to this challenge. Questions: `#hackathon-2026` in the Proxify network Slack.

## The service

Takes a developer's current skills and a goal (a role, a project or a new stack) and returns a personal
learning path they can work through step by step.

## Core capabilities (all five must run on screen in the demo video)

| # | Capability | Must (merged from both sources) | Done |
|---|---|---|---|
| 1 | Skill profile | Store the user's skills, **levels**, **experience** and **goal** (role, project or new stack). | [ ] |
| 2 | Gap analysis | List the skills missing for the goal, **starting from the skill graph** (`skills.json`). Skills can be **added or removed**. | [ ] |
| 3 | Learning path | Show the steps to get the missing skills **and how long they'll take** (the challenge page requires time estimates). | [ ] |
| 4 | Progress check | Tell when a step is **done**, **what comes next**, and **what happens if the path changes**. | [ ] |
| 5 | Agent feature | An LLM doing **real work** in the service; show how it changes the experience. | [ ] |

## How it's scored

1. The video shows the five capabilities working (gate).
2. **How idiomatic the code is** in the stack (Rust).
3. **How well the agent feature works, including when an LLM call fails.** The fallback must be visible in the demo.

Extensions add no points, but break ties between shortlisted entries. Show each one in the video.

## Ideas from the challenge page (good extension candidates)

- Tell the user what to **skip** because they already know it from another language.
- An agent that **argues with you about the order** of the steps.
- A path that **fits into the 20 minutes before standup** and **still works after a day you missed**.

## Interface

Any interface: API, CLI or UI. The README must explain how to run it locally.

## Submission checklist

| Item | What is needed | Done |
|---|---|---|
| Repository | Link to the code in our own **public** repo. | [ ] |
| README | Names the stack (Rust) and explains how to run it locally. | [ ] |
| Stack | "Rust", entered in the submission form. | [ ] |
| Demo video | **3 minutes or less**, screen recording only, all five capabilities (and any extensions) running. Hosted anywhere (YouTube, Vimeo, Loom...), link sent. | [ ] |
| Decision log | `.worklog/README.md`: main decisions and why, using the template, **under 200 lines**. Delete the example block. | [ ] |
| Agent files | Agent config as it lives in the repo (`AGENTS.md`, `CLAUDE.md`, `.claude/`), plus session logs. **Strip paths, emails, account IDs.** Without session logs, the agentic engineering practice is not reviewed. | [ ] |
| Git history | Untouched: no squash, rebase or force-push. Decision commits carry `Decision: Dn` trailers. | [ ] |

### Decision log linking (from the worklog template)

- IDs `D1`, `D2`... in order. Log each **when it is made**: in the same commit as its first code, or earlier.
- Every commit that carries a decision ends with a `Decision: Dn` trailer (one line per decision).
- Check before submitting: `git log --grep="Decision: D1" --oneline` lists that decision's commits, and
  `git log --oneline -- .worklog/README.md` shows the log growing over the days, not appearing at the end.

### Where and how to submit

Fill in the challenge page in the Proxify Hackathons app **before Wed 9 Dec, 09:00 CET**. Form fields:
Project name · Short summary · Full description · Repository link · Demo video · Stack built in.

### Starter-kit files kept in this repo

`skills.json` (the skill graph), `.worklog/README.md` (work log template), `STACK_TIERS.md` (stack tiers table).

## Rules

- Solo. Coding agents are required (own tools and subscriptions; a paid plan isn't required). Needs git and a signed-in coding agent.
- No client code or client data in the repo, video or examples.
- First commit after kick-off. Public templates, generators, libraries, plugins and skills are fine; our own earlier code
  is not (unless it's a public plugin or skill that other people already use). **Agent config is written fresh for this repo.**
- Must be built in an assigned stack (Rust), or the entry is discarded.
- **Never keep a secret:** no keys, tokens or `.env` values in the repo, the logs or the data the service stores.
