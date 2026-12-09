# Demo video script

A screen recording of 2:39, with a voiceover. The persona is a TypeScript and Node.js backend developer who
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
2. **Fresh terminal tabs.** Open two new terminal tabs for the take; don't reuse tabs from earlier runs, which
   can still hold `SKILLPATH_FORCE_LLM_FAILURE`, `BIND_ADDR` or `DATABASE_URL`. In tab A, check that
   `Test-Path env:SKILLPATH_FORCE_LLM_FAILURE` prints `False` before starting the server.
3. **Fresh database.** In the repo root, remove any old demo database (`*.db` is git-ignored):
   `Remove-Item demo.db, demo.db-shm, demo.db-wal -ErrorAction SilentlyContinue`
4. **Key from `.env`, never shown.** The app does not read `.env`, so load only the key into each terminal
   before starting a server. This prints nothing:
   `Get-Content .env | Where-Object { $_ -match '^\s*ANTHROPIC_API_KEY\s*=\s*(.+)$' } | ForEach-Object { $env:ANTHROPIC_API_KEY = $matches[1].Trim().Trim('"') }`
   Run it before recording starts, then clear the terminal (`Clear-Host`). Never open `.env` on screen.
5. **Terminal tab A (Claude, port 3000).** Run the key loader, then:
   `$env:DATABASE_URL = "sqlite://demo.db?mode=rwc"; .\target\debug\skillpath.exe`
   Wait for the `skillpath listening` line.
6. **Terminal tab B (failure, port 3001).** Only after tab A is listening, run the key loader, then:
   `$env:DATABASE_URL = "sqlite://demo.db?mode=rwc"; $env:BIND_ADDR = "127.0.0.1:3001"; $env:SKILLPATH_FORCE_LLM_FAILURE = "timeout"; .\target\debug\skillpath.exe`
   Leave this command visible in tab B (`Clear-Host` before it, not after), since shot 7 shows it.
   **To switch back:** there is no switch to flip. The 3000 server never had the failure set. Stop tab B with
   Ctrl+C, or close the tab, and keep using 3000.
7. **Browser.** One window at 1280 by 800, zoom 110%, light theme, bookmarks bar hidden. Open two tabs:
   `http://127.0.0.1:3000/` and (after shot 2, once profile 1 exists) `http://127.0.0.1:3001/profiles/1`.
8. **Editor tab** with `src/advisor.rs` open at line 90 (the doc comment of `AdvisorError`, which starts at line
   93), font size 16 or larger. Lines 90 to 153 hold the enum and the `PathAdvisor` trait (line 135); show them
   with a short scroll.
9. **Notifications off** (Windows: Focus, or Do not disturb), and close chat and mail apps.
10. **Dry run once** on a throwaway database, then repeat steps 2, 3, 5 and 6 for the take.

Form values for shot 2 (type them; the fill is sped up in editing):

| Field | Value |
|---|---|
| Name | Demo Dev |
| Years of experience | 5 |
| Goal type | Stack |
| Goal | Rust backend services |
| Targets | Rust, PostgreSQL, Docker |
| Skills you have | TypeScript 4, 5 years; Node.js 4, 5 years; SQL 2, 3 years |

## Shot table

The voiceover runs at about 150 words a minute. Each slot holds its shot's speech with at least 1 s to spare.
**Jump cuts are the default** on the three Claude waits (shots 4, 6 and 9): record each of those shots as its own
clip and cut the wait (about 5 s in rehearsal) down to about 1 s, keeping the click and the result in the clip.
Shot 2 is sped up 2 to 3 times in editing (about 30 s of typing becomes 10 to 15 s).

Shot 4 has one optional half sentence, in brackets. Claude's skip hint ("You may be able to skip this:") appeared
in neither rehearsal, so say the bracketed words only if a hint is on screen in that take; otherwise drop them and
end the sentence at "them".

| # | Time | On screen | Voiceover (word for word) | Capability |
|---|---|---|---|---|
| 1 | 0:00 to 0:15 | Home page on 3000, the "New skill profile" form. | "You write TypeScript and Node, and you want to ship Rust services. Skillpath turns your skills and that goal into a step-by-step learning path. Claude plans it, and the rules take over when Claude fails." | Hook |
| 2 | 0:15 to 0:32 | Fill the form with the values above, sped up 2 to 3 times. Click **Save profile**; the saved profile page appears at normal speed. | "The skill profile: five years of experience, three skills with a level from 1 to 5 and years each, and a goal. The goal is a new stack, Rust backend services, with Rust, PostgreSQL and Docker as targets." | 1 Skill profile |
| 3 | 0:32 to 0:53 | **Gap analysis**: Rust (custom), SQL (foundation for PostgreSQL, level dots), PostgreSQL, Docker. Type `Tokio` in "Add a skill to the gap", click **Add**. Click **remove** on Docker; it moves to "Removed by you". | "The gap analysis reads a graph of 100 skills. PostgreSQL brings in SQL as its foundation, and my SQL is only level 2, so it stays. Rust is not in the graph, so it becomes a custom skill. I add Tokio, another custom skill, and remove Docker for now." | 2 Gap (add, remove) |
| 4 | 0:53 to 1:16 | Click **Build my learning path**; jump cut over the wait. "Learning path v1 Claude". Move the cursor down the steps (hours and reason each), then to the total line above them ("0 of N steps done · 0 h of X h · X h left"), then to a "You may be able to skip this:" hint if one is there. | "I build the path, and the badge shows that Claude planned it. The steps come in order, each with an estimate in hours and Claude's reason. The total time sits above them[, and a hint marks a step I may be able to skip]. The rules check Claude's plan before it is saved." | 3 Path, 5 Agent |
| 5 | 1:16 to 1:25 | Click **Done** on the first step, whatever it is. "Next up:" changes to the following step. **History** shows the "Done:" event. | "Progress: I mark the first step done. Next up moves to the following step, and the history records it." | 4 Progress (done, next) |
| 6 | 1:25 to 1:41 | Add `Redis` to the gap; jump cut over the wait. "Learning path v2 Claude", "What changed since v1", "Added: Redis". | "Now the path changes. I add Redis to the gap, and Claude replans. That is version 2, with a diff against version 1 that lists what was added, moved or re-estimated. My done step stays done." | 4 Progress (path change, diff) |
| 7 | 1:41 to 2:01 | Show terminal tab B with the `SKILLPATH_FORCE_LLM_FAILURE = "timeout"` command for 3 s. Switch to the 3001 browser tab, reload. In "Removed by you", click **restore** on Docker. The page returns at once: "Learning path v3 Rules: Claude timed out", "Added: Docker", Docker's rule rationale. | "Now the failure. This second server shares the database and makes every Claude call time out. I restore Docker. Version 3 comes back at once. The badge says Rules: Claude timed out, Docker gets a rule estimate, and Claude's earlier steps are kept, not thrown away." | 5 LLM failure and fallback |
| 8 | 2:01 to 2:11 | Back on the 3000 tab, reload. **Today**: type 20 in "Minutes studied", click **Log minutes**. The streak line and the study-day forecast appear. | "Extension one, Today: twenty minutes before standup. I log twenty minutes and get a streak and a forecast of the days left." | Extension: Today |
| 9 | 2:11 to 2:22 | Click **Challenge the order**; jump cut over the wait. The panel shows Claude's argument. Click **Keep my order** if it proposes a move, or **Close** if it defends the order. | "Extension two: Challenge the order. Claude argues about my path. It defends the order, or proposes one move that I can accept or decline." | Extension: Challenge, 5 Agent |
| 10 | 2:22 to 2:30 | Editor: `src/advisor.rs`, the `AdvisorError` enum, scroll to the `PathAdvisor` trait. | "In the code, PathAdvisor is one trait with two implementations, and every failure is a typed AdvisorError." | Code glimpse |
| 11 | 2:30 to 2:39 | Back to the path page on 3000. Text overlay: "skillpath-rs · github.com/Otien0/skillpath-rs · Rust, axum, sqlx, SQLite, Claude". | "Skillpath-rs: Rust, axum, sqlx and SQLite, with Claude. Five capabilities, and a path that survives a failed call." | Close |

Word counts against the slots (150 words a minute is 2.5 words a second):

| # | Words | Speech | Slot | Spare |
|---|---|---|---|---|
| 1 | 35 | 14.0 s | 15 s | 1.0 s |
| 2 | 38 | 15.2 s | 17 s | 1.8 s |
| 3 | 49 | 19.6 s | 21 s | 1.4 s |
| 4 | 53 (41 without the bracket) | 21.2 s | 23 s | 1.8 s |
| 5 | 19 | 7.6 s | 9 s | 1.4 s |
| 6 | 36 | 14.4 s | 16 s | 1.6 s |
| 7 | 46 | 18.4 s | 20 s | 1.6 s |
| 8 | 22 | 8.8 s | 10 s | 1.2 s |
| 9 | 24 | 9.6 s | 11 s | 1.4 s |
| 10 | 17 | 6.8 s | 8 s | 1.2 s |
| 11 | 18 | 7.2 s | 9 s | 1.8 s |

## Coverage check

| Requirement | Shot | Time |
|---|---|---|
| 1 Skill profile (skills, level, years, goal) | 2 | 0:15 to 0:32 |
| 2 Gap analysis from `skills.json` | 3 | 0:32 to 0:53 |
| 2 Gap: user adds a skill (custom) | 3 | 0:47 to 0:53 |
| 2 Gap: user removes a skill, then restores it | 3, 7 | 0:51, 1:48 |
| 3 Learning path, ordered, with time estimates and total | 4 | 0:53 to 1:16 |
| 3 LLM reasoning per step | 4 | 1:00 to 1:06 |
| 4 Progress: mark a step done | 5 | 1:16 to 1:25 |
| 4 Progress: what's next | 5 | 1:19 |
| 4 Progress: path change (new version and diff) | 6 | 1:25 to 1:41 |
| 5 Agent feature: Claude doing real work | 4, 6, 9 | 0:53, 1:25, 2:11 |
| 5 LLM failure shown live, advisor visible | 7 | 1:41 to 2:01 |
| Extension: Today (daily practice) | 8 | 2:01 to 2:11 |
| Extension: Challenge the order | 9 | 2:11 to 2:22 |
| Code glimpse (`PathAdvisor` trait, error types) | 10 | 2:22 to 2:30 |
| Close (stack, repo name and URL) | 11 | 2:30 to 2:39 |

## Backup plan for a slow Claude call

- **Long wait (more than 15 s).** Let it finish: each Claude attempt stops after 20 s and the whole call after
  45 s, then the rules answer with a badge such as "Rules: Claude timed out". Do not use that take
  for shots 4 or 6. Reset (prep steps 2, 3, 5 and 6) and record again.
- **No network or a dead key.** Shot 4 then shows a "Rules:" badge. Do not ship that take. Check the key with one
  build on the throwaway database first.
- **Challenge the order is slow or fails.** The panel then shows the rule reviewer's answer with a "Rules:" badge.
  Use it and change the shot 9 voiceover to: "If Claude fails here, the rules answer instead, and the badge says so."
- **A take runs long.** Drop "and the history records it" from shot 5 (5 words, 2 s) and close shot 9 sooner.

## Word count

Voiceover total: 357 words (11 shots), or 345 without the optional half sentence in shot 4. That is about 2:23
of speech at 150 words a minute, in a runtime of 2:39 (the sum of the slots, with the Claude waits cut to about 1 s).
