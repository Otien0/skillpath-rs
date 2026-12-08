---
paths:
  - "src/http/**/*.rs"
  - "src/routes.rs"
  - "src/lib.rs"
  - "tests/**/*.rs"
---
# axum 0.8 rules

- Path params use `/{id}` and `/{*rest}`. The old `/:id` syntax panics at startup in 0.8.
- Handlers are plain `async fn`s returning `Result<impl IntoResponse, AppError>`. Map errors in one place
  (`AppError: IntoResponse`) and never build error responses by hand in handlers.
- Extractor order: `State`, `Path`, `Query` first; the body extractor (`Json`, `Form`) **last**. Only one body extractor per handler.
- Shared state: one `AppState` (`Clone`, `Arc` inside) via `State<AppState>`. No globals, no `Extension` for app state.
- Custom extractors implement `FromRequestParts` as a native `async fn` (no `#[async_trait]` in 0.8).
  `Option<T>` extraction needs `OptionalFromRequestParts`.
- Keep handlers thin: parse, call `domain` or `store`, render. Business rules belong in `domain/`.
- Middleware: `tower_http::trace::TraceLayer`, plus `TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, d)`
  (`TimeoutLayer::new` is deprecated). The LLM call has its own shorter timeout inside the advisor.
- JSON API under `/api/...`; HTML pages at the top level. Validate input into domain types before using it.
- Every route gets a `oneshot` test in `tests/`: status code, plus the key fields of the body.
