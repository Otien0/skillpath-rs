# Writing rules (every file, comment and commit message)

- **No em or en dashes** (U+2014, U+2013) anywhere: code, comments, docs, commit messages, UI text.
  - Ranges: "1 to 5", "P1 to P4".
  - Asides and breaks: a colon, a comma or parentheses, or split the sentence.
  - A plain hyphen is fine inside words and flags (`step-by-step`, `--all-targets`, `-D warnings`).
- Correct, well-punctuated English. Use **US spelling** consistently ("behavior", "color", "organize").
- Short sentences; active voice; say what something does, not what it "aims to" do.
- No dates, clock times or deadlines in any repo file (see AGENTS.md).
- The `style-check` hook flags dashes in edited files; `/ship-check` scans the whole repo.
