# Demo video script

A screen recording of 2:46, with a voiceover. The persona is a TypeScript and Node.js backend developer who
moves to Rust. Every step below was run against the current code on a fresh database, with a live Claude key and
with the forced failure switch. Claude's wording and hour estimates change from run to run, so the voiceover
never reads them out.

## Blockers

None. All five capabilities and both extensions work in the rehearsal. Two behaviors to plan around:

- **Challenge the order** has two outcomes: Claude either defends the order (a **Close** button) or argues for one
  move (a move button plus **Keep my order**). Both happened in rehearsal. The script works with either.
- Two servers on one new database must start one after the other. If they start together, the first migration
  can fail with "database is locked".

## Prep checklist

1. **Build once** (a dev build, since the failure switch is refused in release builds):
   `cargo build`
2. **Fresh database.** In the repo root, remove any old demo database (`*.db` is git-ignored):
   `Remove-Item demo.db, demo.db-shm, demo.db-wal -ErrorAction SilentlyContinue`
3. **Key from `.env`, never shown.** The app does not read `.env`, so load only the key into each terminal
   before starting a server. This prints nothing:
   `Get-Content .env | Where-Object { $_ -match '^\s*ANTHROPIC_API_KEY\s*=\s*(.+)$' } | ForEach-Object { $env:ANTHROPIC_API_KEY = $matches[1].Trim().Trim('"') }`
   Run it before recording starts, then clear the terminal (`Clear-Host`). Never open `.env` on screen.
4. **Terminal tab A (Claude, port 3000).** Run the key loader, then:
   `$env:DATABASE_URL = "sqlite://demo.db?mode=rwc"; .\target\debug\skillpath.exe`
   Wait for the `skillpath listening` line.
5. **Terminal tab B (failure, port 3001).** Only after tab A is listening, run the key loader, then:
   `$env:DATABASE_URL = "sqlite://demo.db?mode=rwc"; $env:BIND_ADDR = "127.0.0.1:3001"; $env:SKILLPATH_FORCE_LLM_FAILURE = "timeout"; .\target\debug\skillpath.exe`
   Leave this command visible in tab B (`Clear-Host` before it, not after), since shot 7 shows it.
   **To switch back:** there is no switch to flip. The 3000 server never had the failure set. Stop tab B with
   Ctrl+C, or close the tab, and keep using 3000.
6. **Browser.** One window at 1280 by 800, zoom 110%, light theme, bookmarks bar hidden. Open two tabs:
   `http://127.0.0.1:3000/` and (after shot 2, once profile 1 exists) `http://127.0.0.1:3001/profiles/1`.
7. **Editor tab** with `src/advisor.rs` open at line 91 (`AdvisorError`), font size 16 or larger, so lines 91 to
   148 (the enum and the `PathAdvisor` trait) fit on one screen with a short scroll.
8. **Notifications off** (Windows: Focus, or Do not disturb), and close chat and mail apps.
9. **Dry run once** on a throwaway database, then repeat steps 2, 4 and 5 for the take.

Form values for shot 2 (type them, or paste from a note off screen):

| Field | Value |
|---|---|
| Name | Demo Dev |
| Years of experience | 5 |
| Goal type | Stack |
| Goal | Rust backend services |
| Targets | Rust, PostgreSQL, Docker |
| Skills you have | TypeScript 4, 5 years; Node.js 4, 5 years; SQL 2, 3 years |

## Shot table

The voiceover runs at about 150 words a minute. Pauses while Claude works (about 5 seconds a call in rehearsal)
are silent on screen and are already counted in the times below.

| # | Time | On screen | Voiceover (word for word) | Capability |
|---|---|---|---|---|
| 1 | 0:00 to 0:14 | Home page on 3000, the "New skill profile" form. | "You write TypeScript and Node, and you want to ship Rust services. Skillpath turns your skills and that goal into a step-by-step learning path. Claude plans it, and the rules take over when Claude fails." | Hook |
| 2 | 0:14 to 0:31 | Fill the form with the values above, click **Save profile**. | "First, the skill profile. Five years of experience, three skills with a level from 1 to 5 and years each, and a goal: a new stack, Rust backend services, with Rust, PostgreSQL and Docker as targets." | 1 Skill profile |
| 3 | 0:31 to 0:54 | **Gap analysis**: Rust (custom), SQL (foundation for PostgreSQL, level dots), PostgreSQL, Docker. Type `Tokio` in "Add a skill to the gap", click **Add**. Click **remove** on Docker; it moves to "Removed by you". | "The gap analysis reads a graph of 100 skills. PostgreSQL brings in SQL as its foundation, and my SQL is only level 2, so it stays. Rust is not in the graph, so it becomes a custom skill. I add Tokio, another custom skill, and remove Docker for now." | 2 Gap (add, remove) |
| 4 | 0:54 to 1:16 | Click **Build my learning path**. Wait about 5 s. "Learning path v1 Claude": steps with hours each and a rationale under each step. | "I build the path. The badge shows that Claude planned it. Each step has an estimate in hours and a reason, and the reasons use what I already know: TypeScript types, the Node event loop. The rules check Claude's plan before it is saved." | 3 Path, 5 Agent |
| 5 | 1:16 to 1:25 | Click **Done** on Rust. "Next up:" changes to Tokio. **History** shows "Done: Rust". | "Progress: I mark Rust done. Next up moves to Tokio, and the history records it." | 4 Progress (done, next) |
| 6 | 1:25 to 1:44 | Add `Redis` to the gap. Wait about 5 s. "Learning path v2 Claude", "What changed since v1", "Added: Redis". | "Now the path changes. I add Redis to the gap, and Claude replans. That is version 2, with a diff against version 1 that lists what was added, moved or re-estimated. My done step stays done." | 4 Progress (path change, diff) |
| 7 | 1:44 to 2:08 | Show terminal tab B with the `SKILLPATH_FORCE_LLM_FAILURE = "timeout"` command for 3 s. Switch to the 3001 browser tab, reload. In "Removed by you", click **restore** on Docker. The page returns at once: "Learning path v3 Rules: Claude timed out", "Added: Docker", Docker's rule rationale. | "Now the failure. This second server shares the database and makes every Claude call time out. I restore Docker. Version 3 comes back at once. The badge says Rules: Claude timed out, Docker gets a rule estimate, and Claude's earlier steps are kept, not thrown away." | 5 LLM failure and fallback |
| 8 | 2:08 to 2:18 | Back on the 3000 tab, reload. **Today**: type 20 in "Minutes studied", click **Log minutes**. The streak line and the study-day forecast appear. | "Extension one, Today: twenty minutes before standup. I log twenty minutes and get a streak and a forecast of the days left." | Extension: Today |
| 9 | 2:18 to 2:30 | Click **Challenge the order**. Wait about 5 s. The panel shows Claude's argument. Click **Keep my order** if it proposes a move, or **Close** if it defends the order. | "Extension two: Challenge the order. Claude argues about my path. It defends the order, or proposes one move that I can accept or decline." | Extension: Challenge, 5 Agent |
| 10 | 2:30 to 2:38 | Editor: `src/advisor.rs`, the `AdvisorError` enum, scroll to the `PathAdvisor` trait. | "In the code, PathAdvisor is one trait with two implementations, and every failure is a typed AdvisorError." | Code glimpse |
| 11 | 2:38 to 2:46 | Back to the path page on 3000. Text overlay: "skillpath-rs · Rust, axum, sqlx, SQLite, Claude". | "Skillpath-rs: Rust, axum, sqlx and SQLite, with Claude. Five capabilities, and a path that survives a failed call." | Close |

## Coverage check

| Requirement | Shot | Time |
|---|---|---|
| 1 Skill profile (skills, level, years, goal) | 2 | 0:14 to 0:31 |
| 2 Gap analysis from `skills.json` | 3 | 0:31 to 0:54 |
| 2 Gap: user adds a skill (custom) | 3 | 0:43 to 0:54 |
| 2 Gap: user removes a skill, then restores it | 3, 7 | 0:49, 1:54 |
| 3 Learning path, ordered, with time estimates | 4 | 0:54 to 1:16 |
| 3 LLM reasoning per step | 4 | 1:04 to 1:16 |
| 4 Progress: mark a step done | 5 | 1:16 to 1:25 |
| 4 Progress: what's next | 5 | 1:19 |
| 4 Progress: path change (new version and diff) | 6 | 1:25 to 1:44 |
| 5 Agent feature: Claude doing real work | 4, 6, 9 | 0:54, 1:25, 2:18 |
| 5 LLM failure shown live, advisor visible | 7 | 1:44 to 2:08 |
| Extension: Today (daily practice) | 8 | 2:08 to 2:18 |
| Extension: Challenge the order | 9 | 2:18 to 2:30 |
| Code glimpse (`PathAdvisor` trait, error types) | 10 | 2:30 to 2:38 |
| Close (stack, repo name) | 11 | 2:38 to 2:46 |

## Backup plan for a slow Claude call

- **Record in segments.** Shots 4, 6 and 9 each wait on one Claude call. Record each as its own clip, and cut the
  wait down to about one second with a visible jump cut. Keep the click and the result in the same clip.
- **Long wait (more than 15 s).** Let it finish: each Claude attempt stops after 20 s and the whole call after
  45 s, then the rules answer with a badge such as "Rules: Claude timed out". Do not use that take for shots 4 or 6. Reset (prep steps 2, 4 and 5) and
  record again.
- **No network or a dead key.** Shot 4 then shows a "Rules:" badge. Do not ship that take. Check the key with one
  build on the throwaway database first.
- **Challenge the order is slow or fails.** The panel then shows the rule reviewer's answer with a "Rules:" badge.
  Use it and change the shot 9 voiceover to: "If Claude fails here, the rules answer instead, and the badge says so."
- **Over time.** Cut shot 10 to 5 s and drop "and the history records it" from shot 5.

## Word count

Voiceover total: 342 words (11 shots), about 2:17 of speech at 150 words a minute. The other 29 s are
the three Claude waits (cut to about 1 s each when recorded in segments) and pauses on results.
