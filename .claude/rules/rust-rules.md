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
- Make invalid states unrepresentable: enums over string flags; newtypes for ids/levels (`SkillId(i64)`, `Level` 1–5
  with `TryFrom<u8>`). Parse at the boundary, trust inside.
- Borrow in arguments (`&str`, `&[T]`, `impl IntoIterator`), own in struct fields. Clone only where it is cheap or needed.
- Derive what fits: `Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize`. Implement `From`/`TryFrom`/`Display`
  rather than ad-hoc `to_x()` helpers.
- Iterators over index loops; `BTreeMap` when output order must be deterministic (paths, diffs, tests).

**Naming (Rust API Guidelines)**
- `snake_case` fns/modules, `UpperCamelCase` types, `SCREAMING_SNAKE` consts. Conversions: `as_` (cheap borrow),
  `to_` (expensive), `into_` (consuming). Getters have no `get_` prefix. Constructors `new` / `with_x` / `from_x`.

**Modules and tests**
- One concept per module; `pub(crate)` by default, `pub` only for what tests or `main` need. `mod.rs`-free layout.
- Unit tests in `#[cfg(test)] mod tests` beside the code; HTTP tests in `tests/` via `tower::ServiceExt::oneshot`.
- Doc comment (`///`) on every `pub` item that isn't self-evident; say what errors it returns.
