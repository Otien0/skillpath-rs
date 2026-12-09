# Session 1, subagent 14: rust-reviewer: Review malformed-key change

### User

Review the uncommitted Rust change in <repo> (run `git diff -- src tests` to see it). Goal of the change (decision D12): a set but malformed ANTHROPIC_API_KEY must no longer stop startup. Instead `ApiKeySetting` (Unset, Invalid, Set(ApiKey)) replaces `Option<ApiKey>` in `LlmSettings`; `Config::from_lookup` uses `ApiKeySetting::from_raw`; `ConfigError::InvalidApiKey` is gone; `AppState::init` in src/lib.rs logs a warning without the value; `LlmAdvisor` returns the new `AdvisorError::InvalidApiKey` ("ANTHROPIC_API_KEY is not valid") so `FallbackAdvisor` uses the rules with that badge; fallback logging treats it quietly like MissingApiKey. Tests: settings unit test, config unit test, tests/advisor_api.rs (page badge), tests/llm_advisor.rs (merged no-key test, file must stay at or under 400 lines total), tests/review_api.rs (cases moved into a helper to stay under the 60-line function limit).

fmt, clippy -D warnings and all 221 tests already pass (use `export PATH="$HOME/.cargo/bin:$PATH"; export CARGO_TARGET_DIR=target/gate` and `-j 4` if you build). Do not edit files. Report only real problems: correctness, idiom, naming, docs that are now false (grep for docs/comments still describing an invalid key as a startup error, e.g. in src/config.rs, src/advisor/llm/settings.rs, README.md), dead code (is `InvalidApiKey` struct still needed?), and anything that could leak the key. Keep the report short, ranked by severity, with file:line.

**Tool call: `Bash`**

```
{
  "command": "git diff -- src tests"
}
```

**Result:**

```
warning: in the working copy of 'src/advisor.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/advisor/fallback.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/advisor/llm.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/advisor/llm/settings.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/config.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'src/lib.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/advisor_api.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/common/claude.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/common/mod.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/llm_advisor.rs', LF will be replaced by CRLF the next time Git touches it
warning: in the working copy of 'tests/review_api.rs', LF will be replaced by CRLF the next time Git touches it
diff --git a/src/advisor.rs b/src/advisor.rs
index 23f5eec..8a54b19 100644
--- a/src/advisor.rs
+++ b/src/advisor.rs
@@ -19,7 +19,9 @@ use reqwest::StatusCode;
 use thiserror::Error;
 
 pub use fallback::FallbackAdvisor;
-pub use llm::{ApiKey, ForcedFailure, InvalidApiKey, LlmAdvisor, LlmSettings, StopReason};
+pub use llm::{
+    ApiKey, ApiKeySetting, ForcedFailure, InvalidApiKey, LlmAdvisor, LlmSettings, StopReason,
+};
 pub use review::{
     MIN_STEPS_TO_REVIEW, Proposal, Review, ReviewRequest, ReviewViolation, worth_reviewing,
 };
@@ -91,6 +93,9 @@ impl Advice {
 pub enum AdvisorError {
     #[error("no ANTHROPIC_API_KEY set")]
     MissingApiKey,
+    /// The key was set but malformed; startup warned and went on (decision D12).
+    #[error("ANTHROPIC_API_KEY is not valid")]
+    InvalidApiKey,
     #[error("Claude timed out")]
     Timeout,
     #[error("could not reach Claude")]
diff --git a/src/advisor/fallback.rs b/src/advisor/fallback.rs
index bf9ecb5..d155de4 100644
--- a/src/advisor/fallback.rs
+++ b/src/advisor/fallback.rs
@@ -52,9 +52,13 @@ impl<P: PathAdvisor> FallbackAdvisor<P> {
     }
 }
 
-/// Logs why the primary advisor failed: quietly when it is simply off (no key).
+/// Logs why the primary advisor failed: quietly when it is simply off (no usable key;
+/// startup already said so).
 fn log_failure(error: &AdvisorError, message: &'static str) {
-    if matches!(error, AdvisorError::MissingApiKey) {
+    if matches!(
+        error,
+        AdvisorError::MissingApiKey | AdvisorError::InvalidApiKey
+    ) {
         tracing::debug!(reason = %error, "LLM advisor off; using the rules");
     } else {
         tracing::warn!(reason = %error, detail = %causes(error), "{message}");
@@ -138,8 +142,9 @@ mod tests {
     }
 
  
... [17520 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cat -n src/advisor/llm/settings.rs | sed -n 1,60p; grep -rn \"InvalidApiKey\\|ApiKey::new\\|api_key\\b\" src tests --include=*.rs | grep -v \"^src/advisor/llm/settings.rs:1[4-9][0-9]\"; grep -rn -i \"ANTHROPIC_API_KEY\" README.md docs src | grep -iv \"^docs/REQ\" | head -40"
}
```

**Result:**

```
1	//! How [`LlmAdvisor`](super::LlmAdvisor) reaches Claude: key, endpoint, model and budget.
     2	//! The model id and endpoint live here and nowhere else.
     3	
     4	use std::{fmt, str::FromStr, time::Duration};
     5	
     6	use reqwest::header::HeaderValue;
     7	use thiserror::Error;
     8	
     9	use crate::domain::skill::UnknownVariant;
    10	
    11	/// The Claude API key. Its `Debug` output is redacted, it has no `Display` or `Serialize`,
    12	/// and the header value it holds is marked sensitive, so it can't leak into logs.
    13	#[derive(Clone)]
    14	pub struct ApiKey(HeaderValue);
    15	
    16	/// The key is blank or holds characters an HTTP header can't carry. The message never
    17	/// contains the key.
    18	#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
    19	#[error("ANTHROPIC_API_KEY is not a usable key")]
    20	pub struct InvalidApiKey;
    21	
    22	impl ApiKey {
    23	    /// Parses a key, trimming surrounding whitespace.
    24	    ///
    25	    /// # Errors
    26	    /// Returns [`InvalidApiKey`] if `raw` is blank or not a valid header value.
    27	    pub fn new(raw: &str) -> Result<Self, InvalidApiKey> {
    28	        let raw = raw.trim();
    29	        if raw.is_empty() {
    30	            return Err(InvalidApiKey);
    31	        }
    32	        let mut value = HeaderValue::from_str(raw).map_err(|_| InvalidApiKey)?;
    33	        value.set_sensitive(true);
    34	        Ok(Self(value))
    35	    }
    36	
    37	    /// The `x-api-key` header value.
    38	    pub(super) const fn as_header(&self) -> &HeaderValue {
    39	        &self.0
    40	    }
    41	}
    42	
    43	impl fmt::Debug for ApiKey {
    44	    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    45	        f.write_str("ApiKey(<redacted>)")
    46	    }
    47	}
    48	
    49	/// `ANTHROPIC_API_KEY` as read at startup. A key that is set but can't be used is a
    50	/// state of its own, not a startup error: the rules plan every path and the badge says why.
    51	#[derive(Debug, Clone)]
    52	pub enum ApiKeySetting {
    53	    /// Not set, or blank.
    54	    Unset,
    55	    /// Set, but not a value an HTTP header can carry. The value itself is not kept.
    56	    Invalid,
    57	    Set(ApiKey),
    58	}
    59	
    60	impl ApiKeySetting {
src/advisor/fallback.rs:60:        AdvisorError::MissingApiKey | AdvisorError::InvalidApiKey
src/advisor/fallback.rs:147:        || AdvisorError::InvalidApiKey,
src/advisor/llm/settings.rs:20:pub struct InvalidApiKey;
src/advisor/llm/settings.rs:26:    /// Returns [`InvalidApiKey`] if `raw` is blank or not a valid header value.
src/advisor/llm/settings.rs:27:    pub fn new(raw: &str) -> Result<Self, InvalidApiKey> {
src/advisor/llm/settings.rs:30:            return Err(InvalidApiKey);
src/advisor/llm/settings.rs:32:        let mut value = HeaderValue::from_str(raw).map_err(|_| InvalidApiKey)?;
src/advisor/llm/settings.rs:66:            Some(raw) => ApiKey::new(
... [3647 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "wc -l tests/llm_advisor.rs src/advisor/llm/settings.rs; sed -n 105,125p docs/system-design.md; grep -rn -i \"invalid.*key\\|malformed\\|InvalidApiKey\\|usable key\\|start.*refus\\|refuse.*start\" docs README.md .claude/rules src/main.rs | head -30; grep -n \"D12\" -A12 .worklog/README.md | head -30; sed -n 1,10p src/config.rs; sed -n 55,90p src/config.rs"
}
```

**Result:**

```
400 tests/llm_advisor.rs
  192 src/advisor/llm/settings.rs
  592 total
  non-blank rationale and texts under 400 characters. Any violation rejects the **whole** plan.
- Skips: a step may carry a `skip_reason` (stored in `path_steps.skip_reason`). It is a hint shown in the UI; the
  step's status stays the developer's call.
- Transactions: the advisor runs with no transaction open, so an LLM call never holds SQLite's write lock. The save
  then checks, inside its write transaction, that the gap and the latest version are unchanged; if not, the rules
  plan the current gap from the latest version (so a move saved meanwhile stays). A gap
  change commits first and the replan follows (the path is derived data; a failed or cancelled replan is logged, and
  the next build catches it up).
- Visibility: `paths.advisor` and `fallback_reason` are stored. The UI shows a badge ("Claude" or "Rules: <reason>")
  and the API returns `produced_by`. A failed rebuild that saves nothing still says why: `Built::Unchanged` carries
  the reason when the path's badge doesn't show it, as `fallback_reason` in the API and a notice on the page.
- Secrets: the key is read only from `ANTHROPIC_API_KEY` into `ApiKey` (redacted `Debug`, a sensitive header value),
  never logged or stored. Prompts are not logged.
- Demo: `SKILLPATH_FORCE_LLM_FAILURE=timeout|bad_json`, dev builds only (a release build refuses to start with it).
- Tests: a stub per error variant for the fallback, and the real `LlmAdvisor` against a scripted local Messages API
  (retry, budget, refusal, bad JSON, rule violations, no key, connections dropped before and during the reply,
  refused connections, forced failures), and
  an end-to-end race: the gap changes while Claude is planning, and the save falls back to the rules for the new gap.

## Extensions (P6; decision D10)

docs/system-design.md:118:- Demo: `SKILLPATH_FORCE_LLM_FAILURE=timeout|bad_json`, dev builds only (a release build refuses to start with it).
README.md:70:| `ANTHROPIC_API_KEY` | none | yes (turns the Claude advisor on; a blank value counts as unset; a malformed one logs a warning and the rules plan) |
README.md:205:| Malformed `ANTHROPIC_API_KEY` (not a usable header value); startup warns without the value and goes on | no call made | `ANTHROPIC_API_KEY is not valid` |
188:### D12. A malformed API key starts the app on the rules instead of stopping it
189-
190-- **When:** day 5
191-- **Area:** agent, configuration
192-- **Context:** a set but malformed `ANTHROPIC_API_KEY` stopped startup, so one bad paste took the whole app down.
193-- **Options considered:** stop startup (as before); treat it as unset, silently; start on the rules with its own reason.
194-- **Choice:** `ApiKeySetting` (`Unset`, `Invalid`, `Set`) replaces `Option<ApiKey>`. Startup logs a warning without
195-  the value, and every plan and review falls back with the badge `Rules: ANTHROPIC_API_KEY is not valid`.
196-- **Why:** no LLM problem may stop the app, a bad key in
... [2106 more characters not shown]
```

**Tool call: `SubagentHandback`**

```
{
  "message": "I found no blocking problems in the D12 change. Nothing new can leak the key: `ApiKeySetting::Invalid` holds no data, the warning in `src/lib.rs` logs no value, and the badge text is a fixed string. Every path with an unusable key falls back to `RuleAdvisor` and records the reason. I did not rebuild; I read the diff and searched the docs.\n\nRanked findings:\n\n1. **Medium: a key that is set but not valid UTF-8 still counts as \"no key\" (`src/config.rs:53`, used at `:69`).** `from_env` calls `env::var(key).ok()`, so `VarError::NotUnicode` becomes `None`, then `ApiKeySetting::Unset`. Startup then logs \"LLM advisor off (no ANTHROPIC_API_KEY)\" and the badge says `no ANTHROPIC_API_KEY set`. Both contradict D12 and the README row at `README.md:205`, which say a set but malformed key gets its own badge. This was true before the change too, but D12 now promises otherwise. Fix: map that error to `Invalid` for this one key, for example in `from_env`:\n   `Err(VarError::NotUnicode(_)) if key == \"ANTHROPIC_API_KEY\" => Some(\"\\u{0}\".into())`\n   A cleaner option is to make `from_lookup` take `Fn(&str) -> Result<String, VarError>` and turn `NotUnicode` into `ApiKeySetting::Invalid` at that one spot.\n\n2. **Low: no warning about a bad key when the failure switch is on (`src/lib.rs:99-110`).** The match arm `(Some(failure), _)` comes first, so with `SKILLPATH_FORCE_LLM_FAILURE` set and a malformed key, the \"not valid\" warning never prints. This only affects dev builds. Fix: log the key state in its own `match &llm.api_key`, and log the forced failure separately.\n\n3. **Low: a public item has no doc (`src/advisor/llm/settings.rs:57`).** `ApiKeySetting::Set(ApiKey)` is the only variant without one. Suggested doc: `/// A usable key; the LLM advisor is on.`\n\n4. **Low: leftover duplication (`src/advisor/llm/settings.rs:16-35`).** `InvalidApiKey` is still needed, because the public `ApiKey::new` returns it and tests call `ApiKey::new`. So it is not dead code. But `from_raw` (line 66) throws its message away with `map_or`, so \"ANTHROPIC_API_KEY is not a usable key\" now never appears anywhere. It also differs in wording from `AdvisorError::InvalidApiKey`, which says \"ANTHROPIC_API_KEY is not valid\". The trimming and blank check in `ApiKey::new` (lines 28-31) also repeat what `from_raw` (line 65) already does. Fix: give the struct the same wording, `#[error(\"ANTHROPIC_API_KEY is not valid\")]`, or leave it as is; the duplicate check is harmless.\n\n5. **Nit: the design doc's test list is out of date (`docs/system-design.md:120`).** The list of LLM failure tests says \"no key\" but not \"an invalid key\". Nothing in it is false. Fix: write \"no key or an invalid key\".\n\nDocs and comments that I checked and found accurate: the doc comment on `from_env` in `src/config.rs:47-52`, the module doc in `src/config.rs`, `README.md:70` and `:205`, the work log entry for D12, and the doc on `ApiKeySetting`. Nothing still says an invalid key stops
... [537 more characters not shown]
```

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
