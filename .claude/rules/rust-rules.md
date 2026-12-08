---
paths:
  - "**/*.rs"
  - "Cargo.toml"
---
# Rust rules (judges score idiom)

**Errors**
- Typed errors with `thiserror` per module (`GraphError`, `AdvisorError`...); `#[from]` for wrapping, `#[source]` to keep the chain.
- `anyhow` only at the edges: `main.rs` and `AppError::Internal`. Never return `anyhow::Error` from domain code.
- `Result` + `?` everywhere. No `unwrap`/`expect`/`panic!` outside tests (clippy enforces it); no `unsafe` (forbidden).
- Error messages are lowercase, no trailing period (std convention).

**Types and ownership**
- Make invalid states unrepresentable: enums over string flags; newtypes for ids/levels (`SkillId(i64)`, `Level` 1 to 5
  with `TryFrom<u8>`). Parse at the boundary, trust inside.
- Borrow in arguments (`&str`, `&[T]`, `impl IntoIterator`), own in struct fields. Clone only where it is cheap or needed.
- Derive what fits: `Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize`. Implement `From`/`TryFrom`/`Display`
  rather than ad-hoc `to_x()` helpers.
- Iterators over index loops; `BTreeMap` when output order must be deterministic (paths, diffs, tests).

**Naming (Rust API Guidelines)**
- `snake_case` fns/modules, `UpperCamelCase` types, `SCREAMING_SNAKE` consts. Conversions: `as_` (cheap borrow),
  `to_` (expensive), `into_` (consuming). Getters have no `get_` prefix. Constructors `new` / `with_x` / `from_x`.

**Separation of concerns**
- `domain/` is pure: no `axum`, `sqlx`, `reqwest` or `tokio` imports, no I/O. It is tested with plain unit tests.
- `advisor/`: the `PathAdvisor` trait plus `LlmAdvisor` and `RuleAdvisor`. `store/`: all sqlx code. `http/`: thin
  handlers and the HTML UI. Dependencies point inward to `domain`.
- A trait needs more than one real implementation. No repository or service traits just for layering: `store` exposes
  plain `async fn`s that take `&SqlitePool` or a transaction. A test stub alone doesn't justify a trait (except
  `PathAdvisor`, which has two real implementations anyway).
- Separate HTTP DTOs only when the wire shape differs from the domain type. Otherwise derive `Serialize` on the
  domain type and use it directly.

**Size**
- At most **400 lines of code per `.rs` file**, not counting the `#[cfg(test)]` module (kept at the end of the file).
  Split into a module folder (`foo.rs` plus `foo/bar.rs`) before reaching it. The `style-check` hook flags it.
- Functions over 60 lines fail `clippy::too_many_lines` (threshold in `clippy.toml`): extract helpers.

**Modules and tests**
- One concept per module; `pub(crate)` by default, `pub` only for what tests or `main` need. `mod.rs`-free layout.
- Unit tests in `#[cfg(test)] mod tests` beside the code; HTTP tests in `tests/` via `tower::ServiceExt::oneshot`.
- Doc comment (`///`) on every `pub` item that isn't self-evident; say what errors it returns.
