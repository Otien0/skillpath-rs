# skillpath-rs

**Stack: Rust** (axum + tokio, sqlx/SQLite, reqwest).

A service that takes a developer's skills and a goal (a role, a project or a new stack) and returns a
personal learning path to work through step by step. Built for Proxify's "Go beyond your stack" hackathon;
the brief is in [docs/CHALLENGE.md](docs/CHALLENGE.md) and the decision log in [.worklog/README.md](.worklog/README.md).

## Run it locally

Requires a stable Rust toolchain (`rustup`, edition 2024).

```sh
cp .env.example .env        # optional; every setting has a default
cargo run                   # serves on http://127.0.0.1:3000
curl http://127.0.0.1:3000/health
```

Configuration comes from environment variables (see `.env.example`). The LLM key is read only from
`ANTHROPIC_API_KEY` and is never stored in the repo, logs or database.

## Develop

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
