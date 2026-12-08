---
name: ship-check
description: Pre-commit gate for skillpath-rs. Runs fmt, clippy -D warnings and tests, scans for secrets, checks the worklog, then drafts the commit message. Use before saying a task is done.
---
Run every step and report each result as pass or fail. Stop at the first failure and fix it, then start again.
Set PATH first if needed: `export PATH="$HOME/.cargo/bin:$PATH"`.

1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test` (add `-j 2` if the build is killed)
4. **Secrets scan** over the tracked and new files (`git ls-files -co --exclude-standard`). Grep for `sk-ant-`,
   `API_KEY=` followed by a value, `BEGIN .*PRIVATE KEY`, and `ghp_`. Check that `.env` is untracked and
   that `git status` shows no `*.db` files.
5. **Idiom scan** of `src/`: no `unwrap(`/`expect(` outside `#[cfg(test)]`, and no `println!` (use `tracing`).
   No `axum`, `sqlx` or `reqwest` imports under `src/domain`. Use the `rust-reviewer` agent for a deeper pass on
   large changes.
5a. **Style scan** of every tracked and new file, including the commit message you are about to hand over:
   (`git ls-files -c` still lists files deleted but not yet committed, so both scans skip missing files.)
   - No em or en dashes. Check with
     `node -e "const f=require('fs');let n=0;for(const p of process.argv.slice(1))if(f.existsSync(p))f.readFileSync(p,'utf8').split('\n').forEach((l,i)=>{if(/[\u2013\u2014]/.test(l)){n++;console.log(p+':'+(i+1))}});process.exit(n?1:0)" $(git ls-files -co --exclude-standard)`
   - No `.rs` file over 400 lines of code before its `#[cfg(test)]` module. Check with
     `for f in $(git ls-files -co --exclude-standard '*.rs'); do [ -f "$f" ] || continue; n=$(awk '/^[[:space:]]*#\[cfg\(test\)\]/{exit} END{print NR}' "$f"); [ "$n" -gt 400 ] && echo "$f: $n"; done`
6. **Worklog**: if the change carries a decision, `.worklog/README.md` has the entry and stays under 200 lines.
   Check with `wc -l .worklog/README.md`.
7. **README**: if the change adds or changes a feature, route, command or env var, `README.md` documents it, and its
   `TODO (Pn)` markers are up to date. Run any new README command once to confirm it works.
8. **Hand over** a commit message: an imperative subject of 72 characters or fewer, a short body explaining why,
   and `Decision: Dn` trailers. **Never** add `Co-Authored-By`. **Do not** run git add, commit or push yourself:
   the user commits.
