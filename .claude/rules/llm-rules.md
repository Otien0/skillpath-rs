---
paths:
  - "src/advisor/**/*.rs"
---
# LLM / agent-feature rules (scored: "how well it works, including when an LLM call fails")

- One trait: `PathAdvisor` with an `async fn advise(&self, req: &AdviceRequest) -> Result<Advice, AdvisorError>`, and
  `review` (argue about the order, at most one checked move) with the same fallback rules.
  Implementations: `LlmAdvisor` (Claude Messages API via `reqwest`) and `RuleAdvisor` (deterministic, never fails).
- A `FallbackAdvisor` (or a function) tries the LLM, and on **any** `AdvisorError` logs it and uses `RuleAdvisor`.
  The result records `produced_by` (`Llm` | `Rules { reason }`), and the UI shows it.
- `AdvisorError` variants say what happened: `MissingApiKey`, `Timeout`, `Http(status)`, `RateLimited`, `BadJson`,
  `Invalid(reason)`. Never fail a user request because the LLM failed.
- Budget: per-attempt timeout (~20 s), **one** retry with short backoff for timeouts, dropped connections (refused, reset,
  cut off mid-reply), 429 and 5xx only. Never retry other 4xx, a request we failed to build, or invalid output.
- Ask for JSON only, and give the exact schema in the prompt. Deserialize into a typed struct with `serde`.
  Then **validate against the gap**: every skill id must be in the gap, no duplicates, every gap skill present (or explicitly
  skipped with a reason), and estimates within sane bounds. Reject the whole response on any violation.
- The LLM may reorder steps, estimate minutes, flag skippable steps (transfer from known languages) and give a rationale.
  It never invents skills. The deterministic topological order is a constraint it must respect.
- Key only from `ANTHROPIC_API_KEY`, read at startup into a type whose `Debug` impl redacts it. Never log prompts with
  user data at `info` or higher, and never log the key.
- Model id and endpoint live in one place (config). Use a current Claude model id.
- Test the fallback without the network: a stub advisor that returns each error variant, and an assertion that the rule path is used.
- Make failure demoable: `SKILLPATH_FORCE_LLM_FAILURE=timeout|bad_json` (dev only) to show the fallback on video.
