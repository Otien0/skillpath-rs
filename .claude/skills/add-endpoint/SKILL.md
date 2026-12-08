---
name: add-endpoint
description: Add an axum route the idiomatic way (handler, typed input/output, AppError, oneshot test). Use when adding or changing any HTTP or JSON API route.
argument-hint: "<METHOD> <path> <what it does>"
---
Add the endpoint: $ARGUMENTS

1. **Domain first.** If the endpoint needs new logic, put it in `src/domain/` as a pure function with unit tests.
   Handlers never hold business rules.
2. **Types.** Request: a `#[derive(Deserialize)]` struct, converted into domain types with `TryFrom` (bad input
   becomes `AppError::BadRequest`). Response: the domain type if it already derives `Serialize` with the right
   shape; a separate view struct only when the wire shape differs. Never serialize `store` row structs directly.
3. **Handler** in `src/http/` (or the module for that resource):
   `async fn name(State(state): State<AppState>, Path(id): Path<i64>, Json(body): Json<Req>) -> Result<Json<Resp>, AppError>`.
   Body extractor last. Use `?` and no `unwrap`.
4. **Route.** Register it in the router with axum 0.8 syntax (`/api/profiles/{id}`). JSON goes under `/api`.
5. **Test** in `tests/`: build `app(state)` with an in-memory DB, send it with `.oneshot(Request::...)`, and assert the
   status and key body fields. Add one test for the error case (404 or 400).
6. Run `/ship-check`, then hand over a commit message (no `Co-Authored-By`).
