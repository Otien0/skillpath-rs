# Worklog rules (`.worklog/README.md`)

- A real decision (a choice between at least two options that shapes the code) gets the next ID: D1, D2, ...
- Log it **in the same change as its first code, or earlier**. Never batch-write the log at the end.
- Fill every template field (When, Area, Context, Options considered, Choice, Why, Agent's role, Commits, Looking back).
  "Agent's role" is honest: what the agent did, and where the user steered or overruled it.
- The user commits. Hand over a commit message whose last lines are one `Decision: Dn` trailer per decision it
  carries out. No `Co-Authored-By` line. A commit can't contain its own hash, so "Commits:" is filled in a later change.
- Keep the file under 200 lines: a few lines per field, no code blocks.
- Kick-off was 4 Dec 2026 (day 1), so 8 Dec is day 5.
