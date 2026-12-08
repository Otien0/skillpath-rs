# Session 1, subagent 9: rust-reviewer: Review retry and race test diff

### User

Review the uncommitted change in ~\Desktop\proxify\skillpath-rs (`git diff`; it is small). It does two things on top of commit 24b847d:
1. src/advisor/llm.rs `transport()`: non-timeout reqwest errors are now retried once (same backoff/budget path as timeouts) unless `is_builder()` or `is_decode()`. Goal: retry dropped/refused/reset connections once. Check the classification is right for reqwest 0.13 (is a mid-request connection close reported as is_request/is_connect? is anything retried that shouldn't be, e.g. TLS/cert errors, redirect errors, body serialization errors?), and that the retry stays bounded by the 45 s budget and MIN_ATTEMPT.
2. tests/common/claude.rs: new `Answer::Gated { arrived, release }` (tokio Notify) and a `Flaky` TCP front door that drops the first N connections then proxies with copy_bidirectional; new tests in tests/llm_advisor.rs (dropped once -> success, dropped twice -> Network) and tests/advisor_api.rs (gap changes while Claude is planning -> rules with GAP_CHANGED for the new gap). Check for flakiness (races, Notify permit semantics, Windows behavior, leaked tasks), and that the tests really prove what they claim. Note: both were mutation-checked (they fail when the retry or the gap check is removed).
Also check docs/rule edits (.claude/rules/llm-rules.md, README failure table, docs/system-design.md, .worklog D9) are consistent with the code, and project rules (no em/en dashes, US English, worklog under 200 lines). Gate passes (fmt, clippy -D warnings, 164 tests). Do NOT edit files or run git writes. Report findings ranked by severity with file:line and fixes; say explicitly what is fine.

**Tool call: `Bash`**

```
{
  "command": "git diff --stat && git diff -- src Cargo.toml",
  "description": "Show diff stats and code diff"
}
```

**Result:**

```
warning: in the working copy of 'tests/llm_advisor.rs', LF will be replaced by CRLF the next time Git touches it
 .claude/rules/llm-rules.md |  3 +-
 .worklog/README.md         |  6 ++--
 Cargo.toml                 |  1 +
 README.md                  |  2 +-
 docs/system-design.md      |  8 ++++--
 src/advisor/llm.rs         | 16 +++++++----
 tests/advisor_api.rs       | 59 ++++++++++++++++++++++++++++++++++++-
 tests/common/claude.rs     | 72 ++++++++++++++++++++++++++++++++++++++++++++--
 tests/llm_advisor.rs       | 29 ++++++++++++++++++-
 9 files changed, 178 insertions(+), 18 deletions(-)
diff --git a/Cargo.toml b/Cargo.toml
index ac7543e..4ea475c 100644
--- a/Cargo.toml
+++ b/Cargo.toml
@@ -23,6 +23,7 @@ tracing-subscriber = { version = "0.3.23", features = ["env-filter"] }
 [dev-dependencies]
 http-body-util = "0.1.5"
 tempfile = "3.27.0"
+tokio = { version = "1.54.1", features = ["io-util", "sync"] }
 tower = { version = "0.5.3", features = ["util"] }
 
 [lints.rust]
diff --git a/src/advisor/llm.rs b/src/advisor/llm.rs
index f10f789..7d082f9 100644
--- a/src/advisor/llm.rs
+++ b/src/advisor/llm.rs
@@ -1,7 +1,7 @@
 //! [`LlmAdvisor`]: Claude through the Messages API. Rust has no official Anthropic SDK, so
 //! this is raw HTTP with reqwest, following the API's documented error and retry contract:
-//! retry only timeouts, 429 and 5xx, honor `retry-after`, and never retry when the reply
-//! says `x-should-retry: false`.
+//! retry only timeouts, dropped connections, 429 and 5xx, honor `retry-after`, and never
+//! retry when the reply says `x-should-retry: false`.
 
 mod settings;
 mod wire;
@@ -125,18 +125,22 @@ impl LlmAdvisor {
         })
     }
 
-    /// A request that failed before an HTTP status arrived: a timeout is retried, any other
-    /// transport error (no connection, TLS) is not, since a second try won't fix it.
+    /// A request that failed without a complete reply. A timeout and a dropped connection
+    /// (refused, reset, or closed before the reply was in) are retried, as the API's own
+    /// clients do. A request we failed to build, or a body we failed to decode, is not: a
+    /// second try would fail the same way.
     fn transport(&self, error: reqwest::Error) -> Failure {
+        let retry_after = Some(self.settings.backoff);
         if error.is_timeout() {
             Failure {
                 error: AdvisorError::Timeout,
-                retry_after: Some(self.settings.backoff),
+                retry_after,
             }
         } else {
+            let dropped = !(error.is_builder() || error.is_decode());
             Failure {
                 error: AdvisorError::Network(error),
-                retry_after: None,
+                retry_after: retry_after.filter(|_| dropped),
             }
         }
     }
```

**Tool call: `Read`**

```
{
  "file_path": "~\\Desktop\\proxify\\skillpath-rs\\src\\advisor\\llm.rs"
}
```

**Result:**

```
1	//! [`LlmAdvisor`]: Claude through the Messages API. Rust has no official Anthropic SDK, so
2	//! this is raw HTTP with reqwest, following the API's documented error and retry contract:
3	//! retry only timeouts, dropped connections, 429 and 5xx, honor `retry-after`, and never
4	//! retry when the reply says `x-should-retry: false`.
5	
6	mod settings;
7	mod wire;
8	
9	use std::time::Duration;
10	
11	use reqwest::{Client, StatusCode, header::HeaderMap};
12	use tokio::time::{Instant, sleep};
13	
14	pub use settings::{ApiKey, ForcedFailure, InvalidApiKey, LlmSettings};
15	pub use wire::StopReason;
16	
17	use super::{Advice, AdviceRequest, AdvisorError, PathAdvisor};
18	use crate::domain::path::{self, Advisor};
19	
20	/// The API version this client speaks (the `anthropic-version` header).
21	const API_VERSION: &str = "<date>";
22	/// Opt-in for the server-side refusal fallback the request body asks for.
23	const FALLBACK_BETA: &str = "server-side-fallback-<date>";
24	const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
25	/// A retry needs at least this much budget left after its wait, or it isn't made.
26	const MIN_ATTEMPT: Duration = Duration::from_secs(2);
27	/// How much of an error reply body the log keeps.
28	const ERROR_DETAIL: usize = 500;
29	
30	/// Plans paths with Claude. Every failure is an [`AdvisorError`]; wrap it in a
31	/// [`FallbackAdvisor`](super::FallbackAdvisor) so a failure becomes the rule plan.
32	#[derive(Debug, Clone)]
33	pub struct LlmAdvisor {
34	    client: Client,
35	    settings: LlmSettings,
36	}
37	
38	/// A failed attempt, and whether (and after how long) to try once more.
39	struct Failure {
40	    error: AdvisorError,
41	    retry_after: Option<Duration>,
42	}
43	
44	impl LlmAdvisor {
45	    /// An advisor using `settings`.
46	    ///
47	    /// # Errors
48	    /// Returns the [`reqwest::Error`] if the HTTP client (its TLS backend) can't start.
49	    pub fn new(settings: LlmSettings) -> Result<Self, reqwest::Error> {
50	        let client = Client::builder()
51	            .connect_timeout(CONNECT_TIMEOUT)
52	            .user_agent(concat!("skillpath/", env!("CARGO_PKG_VERSION")))
53	            .build()?;
54	        Ok(Self { client, settings })
55	    }
56	
57	    /// Sends `body`, retrying once if the first failure allows it and the budget has room.
58	    async fn call(
59	        &self,
60	        key: &ApiKey,
61	        body: &wire::MessagesRequest<'_>,
62	    ) -> Result<String, AdvisorError> {
63	        let deadline = Instant::now() + self.settings.budget;
64	        let failure = match self.attempt(key, body, deadline).await {
65	            Ok(reply) => return Ok(reply),
66	            Err(failure) => failure,
67	        };
68	        let Some(wait) = failure.retry_after.filter(|&wait| {
69	            deadline.saturating_duration_since(Instant::now() + wait) >= MIN_ATTEMPT
70	        }) else {
71	            return Err(failure.error);
72	        };
73	        tracing::warn!(reason = %
... [5656 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "git diff -- tests docs README.md .claude .worklog",
  "description": "Show test and doc diffs"
}
```

**Result:**

```
warning: in the working copy of 'tests/llm_advisor.rs', LF will be replaced by CRLF the next time Git touches it
diff --git a/.claude/rules/llm-rules.md b/.claude/rules/llm-rules.md
index 9c1eb70..9b16946 100644
--- a/.claude/rules/llm-rules.md
+++ b/.claude/rules/llm-rules.md
@@ -10,7 +10,8 @@ paths:
   The result records `produced_by` (`Llm` | `Rules { reason }`), and the UI shows it.
 - `AdvisorError` variants say what happened: `MissingApiKey`, `Timeout`, `Http(status)`, `RateLimited`, `BadJson`,
   `Invalid(reason)`. Never fail a user request because the LLM failed.
-- Budget: per-attempt timeout (~20 s), **one** retry with short backoff for timeouts, 429 and 5xx only. Never retry 4xx or invalid output.
+- Budget: per-attempt timeout (~20 s), **one** retry with short backoff for timeouts, dropped connections (refused, reset,
+  closed before the reply), 429 and 5xx only. Never retry other 4xx, a request we failed to build, or invalid output.
 - Ask for JSON only, and give the exact schema in the prompt. Deserialize into a typed struct with `serde`.
   Then **validate against the gap**: every skill id must be in the gap, no duplicates, every gap skill present (or explicitly
   skipped with a reason), and estimates within sane bounds. Reject the whole response on any violation.
diff --git a/.worklog/README.md b/.worklog/README.md
index 3fa9988..a7b108b 100644
--- a/.worklog/README.md
+++ b/.worklog/README.md
@@ -185,12 +185,12 @@ The first command should list the commits for that decision. The second should s
 - **Options considered:** prose or tool use or structured JSON output; retry by status or every error; call Claude
   inside the write transaction or before it; drop skippable steps or flag them.
 - **Choice:** structured output (`output_config.format`) parsed into typed structs and checked whole by a pure
-  `check_plan`; one retry for timeouts, 429 and 5xx inside a 45 s budget, honoring `retry-after` and `x-should-retry`;
+  `check_plan`; one retry (timeouts, dropped connections, 429, 5xx) in a 45 s budget, per `retry-after`, `x-should-retry`;
   `FallbackAdvisor::advise` returns a plan, not a `Result`; advise first, then save if the gap is unchanged; a
   `skip_reason` hint, with skipping left to the user. A dev-only switch forces a timeout or bad JSON.
 - **Why:** a schema stops malformed replies and the checker stops wrong ones; an LLM call must not hold SQLite's lock.
-- **Agent's role:** the agent read the Messages API error, retry and structured-output docs and wrote the code and a
-  mock-API test suite. The user asked for P4; there was no key on this machine, so the live call is still untested.
+- **Agent's role:** the agent read the API's error, retry and output docs and wrote the code and mock-API tests. After
+  review, the user had it retry dropped connections and test the mid-plan gap race. The live call is still untested.
 - **Commits:**
 - **Looking back:**
 
diff --git a/README.md b/README.md
index d189b82..7f5bc1e 1006
... [11264 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "grep -A3 '^name = \"reqwest\"' Cargo.lock; grep -n reqwest Cargo.toml; ls ~/.cargo/registry/src/*/ | grep -E '^(reqwest|hyper-util|tokio)-[0-9]'",
  "description": "Find reqwest version and sources"
}
```

**Result:**

```
name = "reqwest"
version = "0.13.5"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "16a1cfa75cc186dd73d5818e510e042e40927bccc9c236b061cea97e1eb08029"
13:reqwest = { version = "0.13.5", features = ["json"] }
hyper-util-0.1.21
reqwest-0.13.5
tokio-1.54.1
```

**Tool call: `Bash`**

```
{
  "command": "cd ~/.cargo/registry/src/*/reqwest-0.13.5/src && grep -n \"pub fn is_\\|fn is_\\|Kind::\" error.rs | head -60; echo ---; grep -n \"crate::error::\\|error::request\\|error::body\\|error::decode\" async_impl/client.rs async_impl/response.rs async_impl/body.rs async_impl/decoder.rs | head -60",
  "description": "Inspect reqwest error classification"
}
```

**Result:**

```
97:    pub fn is_builder(&self) -> bool {
98:        matches!(self.inner.kind, Kind::Builder)
102:    pub fn is_redirect(&self) -> bool {
103:        matches!(self.inner.kind, Kind::Redirect)
107:    pub fn is_status(&self) -> bool {
110:            matches!(self.inner.kind, Kind::Status(_, _))
114:            matches!(self.inner.kind, Kind::Status(_))
119:    pub fn is_timeout(&self) -> bool {
141:                if io.kind() == io::ErrorKind::TimedOut {
152:    pub fn is_request(&self) -> bool {
153:        matches!(self.inner.kind, Kind::Request)
158:    pub fn is_connect(&self) -> bool {
176:    pub fn is_dns(&self) -> bool {
191:    pub fn is_body(&self) -> bool {
192:        matches!(self.inner.kind, Kind::Body)
196:    pub fn is_decode(&self) -> bool {
197:        matches!(self.inner.kind, Kind::Decode)
204:            Kind::Status(code) => Some(code),
209:            Kind::Status(code, _) => Some(code),
215:    pub fn is_upgrade(&self) -> bool {
216:        matches!(self.inner.kind, Kind::Upgrade)
223:        io::Error::new(io::ErrorKind::Other, self)
260:            Kind::Builder => f.write_str("builder error")?,
261:            Kind::Request => f.write_str("error sending request")?,
262:            Kind::Body => f.write_str("request or response body error")?,
263:            Kind::Decode => f.write_str("error decoding response body")?,
264:            Kind::Redirect => f.write_str("error following redirect")?,
265:            Kind::Upgrade => f.write_str("error upgrading connection")?,
267:            Kind::Status(ref code) => {
280:            Kind::Status(ref code, ref reason) => {
345:    Error::new(Kind::Builder, Some(e))
349:    Error::new(Kind::Body, Some(e))
353:    Error::new(Kind::Decode, Some(e))
357:    Error::new(Kind::Request, Some(e))
365:    Error::new(Kind::Redirect, Some(e)).with_url(url)
374:        Kind::Status(
388:    Error::new(Kind::Builder, Some(BadScheme)).with_url(url)
392:    Error::new(Kind::Builder, Some("Parsed Url is not a valid Uri")).with_url(url)
402:    Error::new(Kind::Upgrade, Some(e))
469:        let root = Error::new(Kind::Request, None::<Error>);
493:            Kind::Request => (),
500:        let orig = io::Error::new(io::ErrorKind::Other, "orly");
503:            Kind::Decode => (),
519:        let io = io::Error::new(io::ErrorKind::Other, "boom");
526:    fn is_timeout() {
532:        let io = io::Error::from(io::ErrorKind::TimedOut);
539:    fn is_dns() {
---
grep: async_impl/decoder.rs: No such file or directory
async_impl/client.rs:35:use crate::error::{self, BoxError};
async_impl/client.rs:150:        self.hyper.poll_ready(cx).map_err(crate::error::request)
async_impl/client.rs:156:        Box::pin(async move { inner.call(req).await.map_err(crate::error::request) })
async_impl/client.rs:571:                            return Err(crate::error::builder("incompatible TLS identity type"));
async_impl/client.rs:582:                            crate::error::builder("invalid minimum TLS version f
... [2714 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "cd ~/.cargo/registry/src/*/reqwest-0.13.5/src && sed -n 415,440p async_impl/response.rs; echo ---; sed -n 3110,3140p async_impl/client.rs; echo ---; grep -rn \"error::decode\\|error::body\\|error::request\" async_impl/decoder* decoder* 2>/dev/null | head; ls async_impl",
  "description": "Inspect bytes() and pending error mapping"
}
```

**Result:**

```
Ok(self)
        }
    }

    // private

    // The Response's body is an implementation detail.
    // You no longer need to get a reference to it, there are async methods
    // on the `Response` itself.
    //
    // This method is just used by the blocking API.
    #[cfg(feature = "blocking")]
    pub(crate) fn body_mut(&mut self) -> &mut ResponseBody {
        self.res.body_mut()
    }
    async fn do_bytes(self) -> crate::Result<(Bytes, Box<Url>)> {
        use http_body_util::BodyExt;

        match BodyExt::collect(self.res.into_body()).await {
            Ok(buf) => Ok((buf.to_bytes(), self.url)),
            Err(err) => Err(crate::error::decode(err).with_url(*self.url)),
        }
    }
}

impl fmt::Debug for Response {
---
            }
        }

        let res = match self.as_mut().in_flight().get_mut() {
            ResponseFuture::Default(r) => match ready!(Pin::new(r).poll(cx)) {
                Err(e) => {
                    return Poll::Ready(Err(e.if_no_url(|| self.url.clone())));
                }
                Ok(res) => res.map(super::body::boxed),
            },
            #[cfg(feature = "http3")]
            ResponseFuture::H3(r) => match ready!(Pin::new(r).poll(cx)) {
                Err(e) => {
                    return Poll::Ready(Err(crate::error::request(e).with_url(self.url.clone())));
                }
                Ok(res) => res.map(super::body::boxed),
            },
        };

        if let Some(url) = &res
            .extensions()
            .get::<tower_http::follow_redirect::RequestUri>()
        {
            self.url = match Url::parse(&url.0.to_string()) {
                Ok(url) => url,
                Err(e) => return Poll::Ready(Err(crate::error::decode(e))),
            }
        };

        let res = Response::new(
            res,
---
body.rs
client.rs
h3_client
mod.rs
multipart.rs
request.rs
response.rs
upgrade.rs
```

**Tool call: `Bash`**

```
{
  "command": "sed -n 1,40p Cargo.toml; sed -n 80,100p tests/common/claude.rs; sed -n 180,240p tests/common/claude.rs; grep -n \"default-features\\|^default\\|^\\[features\" ~/.cargo/registry/src/*/reqwest-0.13.5/Cargo.toml | head; sed -n '/^\\[features\\]/,/^$/p' ~/.cargo/registry/src/*/reqwest-0.13.5/Cargo.toml | head -15",
  "description": "Inspect Cargo.toml, mock settings and answer handler"
}
```

**Result:**

```
[package]
name = "skillpath"
version = "0.1.0"
edition = "2024"
rust-version = "1.94"
license = "Apache-2.0"

[dependencies]
anyhow = "1.0.105"
axum = { version = "0.8.9", features = ["macros"] }
axum-extra = { version = "0.12.6", default-features = false, features = ["form"] }
maud = { version = "0.27.0", features = ["axum"] }
reqwest = { version = "0.13.5", features = ["json"] }
serde = { version = "1.0.229", features = ["derive"] }
serde_json = "1.0.157"
sqlx = { version = "0.9.1", default-features = false, features = ["runtime-tokio", "sqlite-bundled", "migrate", "macros"] }
thiserror = "2.0.21"
tokio = { version = "1.54.1", features = ["macros", "rt-multi-thread", "net", "signal", "time"] }
tower-http = { version = "0.7.1", features = ["trace", "timeout"] }
tracing = "0.1.44"
tracing-subscriber = { version = "0.3.23", features = ["env-filter"] }

[dev-dependencies]
http-body-util = "0.1.5"
tempfile = "3.27.0"
tokio = { version = "1.54.1", features = ["io-util", "sync"] }
tower = { version = "0.5.3", features = ["util"] }

[lints.rust]
unsafe_code = "forbid"

[lints.clippy]
unwrap_used = "warn"
expect_used = "warn"
too_many_lines = "warn"
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { addr, mock }
    }

    /// Settings that reach this mock with a test key and short timeouts.
    pub fn settings(&self) -> LlmSettings {
        LlmSettings {
            endpoint: format!("http://{}/v1/messages", self.addr),
            attempt_timeout: Duration::from_millis(500),
            budget: Duration::from_secs(5),
            backoff: Duration::from_millis(10),
            ..LlmSettings::new(Some(ApiKey::new("sk-ant-test").unwrap()))
        }
    }

    /// Settings that reach this mock through `front` (a [`Flaky`] front door).
    pub fn settings_via(&self, front: &Flaky) -> LlmSettings {
        LlmSettings {
            endpoint: format!("http://{}/v1/messages", front.addr),
            ..self.settings()
        .iter()
        .enumerate()
        .map(|(i, step)| {
            json!({
                "skill_id": step["skill_id"],
                "minutes": step["rule_minutes"].as_u64().unwrap() / 2,
                "rationale": format!("Claude: {} builds on your Go.", step["name"].as_str().unwrap()),
                "skip_reason": (i == last).then_some("Your Go covers most of it."),
            })
        })
        .collect();
    let steps = change(steps);
    reply(&json!({ "steps": steps }).to_string(), "end_turn")
}

async fn answer(State(mock): State<Mock>, headers: HeaderMap, Json(body): Json<Value>) -> Response {
    let next = mock.script.lock().unwrap().pop_front();
    mock.received.lock().unwrap().push(Received {
        headers,
        body: body.clone(),
    });
    match next {
        Some(Answer::Plan) => Json(plan(&body, |steps| steps)).into_response(),
        Some(Answer::PlanWith(change)) => Json(plan(&body, change)).into_res
... [1494 more characters not shown]
```

**Tool call: `Grep`**

```
{
  "pattern": "GAP_CHANGED",
  "path": "~\\Desktop\\proxify\\skillpath-rs\\src",
  "output_mode": "content",
  "-C": 12
}
```

**Result:**

```
src\advisor.rs-19-pub use fallback::FallbackAdvisor;
src\advisor.rs-20-pub use llm::{ApiKey, ForcedFailure, InvalidApiKey, LlmAdvisor, LlmSettings, StopReason};
src\advisor.rs-21-pub use rules::RuleAdvisor;
src\advisor.rs-22-
src\advisor.rs-23-use crate::domain::{
src\advisor.rs-24-    gap::Gap,
src\advisor.rs-25-    path::{Advisor, PlanViolation, PlannedStep},
src\advisor.rs-26-    profile::Profile,
src\advisor.rs-27-    skill::SkillGraph,
src\advisor.rs-28-};
src\advisor.rs-29-
src\advisor.rs-30-/// The fallback reason when the gap changed while the LLM was planning for the old one.
src\advisor.rs:31:pub const GAP_CHANGED: &str = "the gap changed while Claude was planning";
src\advisor.rs-32-
src\advisor.rs-33-/// What an advisor plans from: the developer, the skill graph and the gap to close.
src\advisor.rs-34-#[derive(Debug, Clone, Copy)]
src\advisor.rs-35-pub struct AdviceRequest<'a> {
src\advisor.rs-36-    pub graph: &'a SkillGraph,
src\advisor.rs-37-    pub profile: &'a Profile,
src\advisor.rs-38-    pub gap: &'a Gap,
src\advisor.rs-39-}
src\advisor.rs-40-
src\advisor.rs-41-/// A planned path and the advisor that produced it.
src\advisor.rs-42-#[derive(Debug, Clone, PartialEq, Eq)]
src\advisor.rs-43-pub struct Advice {
--
src\advisor.rs-47-
src\advisor.rs-48-impl Advice {
src\advisor.rs-49-    /// The rule plan for `request`, produced by the rules with an optional fallback reason.
src\advisor.rs-50-    pub fn rules(request: &AdviceRequest<'_>, reason: Option<String>) -> Self {
src\advisor.rs-51-        Self {
src\advisor.rs-52-            steps: RuleAdvisor.plan(request),
src\advisor.rs-53-            produced_by: Advisor::Rules { reason },
src\advisor.rs-54-        }
src\advisor.rs-55-    }
src\advisor.rs-56-
src\advisor.rs-57-    /// Replaces this advice with the rule plan for `request`, whose gap differs from the
src\advisor.rs-58-    /// one this advice was made for. Rules keep their reason; an LLM plan for the old gap
src\advisor.rs:59:    /// becomes the rules with [`GAP_CHANGED`] as the reason.
src\advisor.rs-60-    #[must_use]
src\advisor.rs-61-    pub fn redo_with_rules(self, request: &AdviceRequest<'_>) -> Self {
src\advisor.rs-62-        let reason = match self.produced_by {
src\advisor.rs:63:            Advisor::Llm => Some(GAP_CHANGED.to_owned()),
src\advisor.rs-64-            Advisor::Rules { reason } => reason,
src\advisor.rs-65-        };
src\advisor.rs-66-        Self::rules(request, reason)
src\advisor.rs-67-    }
src\advisor.rs-68-}
src\advisor.rs-69-
src\advisor.rs-70-/// Why an advisor could not produce a plan. The message is short enough for the UI badge
src\advisor.rs-71-/// ("Rules: Claude timed out"); the source, if any, has the details for the log.
src\advisor.rs-72-#[derive(Debug, Error)]
src\advisor.rs-73-pub enum AdvisorError {
src\advisor.rs-74-    #[error("no ANTHROPIC_API_KEY set")]
src\advisor.rs-75-    MissingApiKey,
--
src\advisor\fallback.rs-183-            graph: &g,
src\advisor\fallback.rs-184-        
... [1159 more characters not shown]
```

**Tool call: `Bash`**

```
{
  "command": "export PATH=\"$HOME/.cargo/bin:$PATH\" && for i in 1 2 3 4 5; do cargo test -q --test llm_advisor --test advisor_api -- dropped gap_change_while 2>&1 | grep -E \"test result|FAILED|panicked\"; done",
  "description": "Run the new tests repeatedly for flakiness",
  "timeout": 600000
}
```

**Result:**

```
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.08s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 17 filtered out; finished in 0.05s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.08s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 17 filtered out; finished in 0.06s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.08s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 17 filtered out; finished in 0.05s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.09s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 17 filtered out; finished in 0.06s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.07s
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 17 filtered out; finished in 0.04s
```

**Tool call: `Bash`**

```
{
  "command": "wc -l .worklog/README.md; git diff | grep -nP '^\\+.*[\\x{2013}\\x{2014}]' ; echo \"dash-check-exit=$?\"; grep -n \"is_redirect\\|redirect\" src/advisor/llm.rs src/advisor/llm/*.rs | head",
  "description": "Check worklog length, dashes and redirect policy"
}
```

**Result:**

```
199 .worklog/README.md
grep: -P supports only unibyte and UTF-8 locales
warning: in the working copy of 'tests/llm_advisor.rs', LF will be replaced by CRLF the next time Git touches it
dash-check-exit=2
```

**Tool call: `Bash`**

```
{
  "command": "git diff 2>/dev/null | LC_ALL=C.UTF-8 grep -n $'^+.*\\xe2\\x80[\\x93\\x94]'; echo \"exit=$?\"",
  "description": "Scan added lines for em/en dashes"
}
```

**Result:**

```
exit=1
```

**Tool call: `Bash`**

```
{
  "command": "sed -n 72,110p src/advisor.rs; sed -n 170,190p README.md",
  "description": "Read AdvisorError and README failure table"
}
```

**Result:**

```
#[derive(Debug, Error)]
pub enum AdvisorError {
    #[error("no ANTHROPIC_API_KEY set")]
    MissingApiKey,
    #[error("Claude timed out")]
    Timeout,
    #[error("could not reach Claude")]
    Network(#[source] reqwest::Error),
    #[error("Claude is rate-limiting requests")]
    RateLimited,
    #[error("Claude answered HTTP {0}")]
    Http(StatusCode),
    #[error("Claude's reply was not the expected JSON")]
    BadJson(#[source] serde_json::Error),
    #[error("Claude stopped early ({0})")]
    Incomplete(StopReason),
    /// The violation is in the message (the badge needs it), so it is not also a source.
    #[error("Claude's plan broke a rule: {0}")]
    Invalid(PlanViolation),
}

impl From<PlanViolation> for AdvisorError {
    fn from(violation: PlanViolation) -> Self {
        Self::Invalid(violation)
    }
}

/// Something that plans the steps for a gap.
///
/// Declared with `impl Future + Send` rather than `async fn` so callers can rely on the
/// future being `Send` (an axum handler awaits it); implementations still use `async fn`.
pub trait PathAdvisor {
    /// Plans the steps for `request.gap`: every gap skill once, ancestors first.
    ///
    /// # Errors
    /// Returns an [`AdvisorError`] saying why no valid plan came back.
    fn advise(
        &self,
        request: &AdviceRequest<'_>,

**When it fails, you still get a path.** A `PathAdvisor` trait has two implementations, `LlmAdvisor` and the
deterministic `RuleAdvisor`. `FallbackAdvisor` tries Claude and, on any error, logs it and saves the rule plan tagged
with the reason, which the badge shows (for example `Rules: Claude timed out`). Its `advise` returns a plan, not a
`Result`, so an LLM failure can't fail a request. What can go wrong, and what happens:

| Failure | Retried? | Badge reason |
|---|---|---|
| No `ANTHROPIC_API_KEY` | no call made | `no ANTHROPIC_API_KEY set` |
| Attempt over 20 s, or HTTP 408 | once | `Claude timed out` |
| HTTP 429 | once, after `retry-after` if it fits the budget | `Claude is rate-limiting requests` |
| HTTP 5xx (including 529 overloaded) | once, unless `x-should-retry: false` | `Claude answered HTTP 500 Internal Server Error` |
| Other HTTP 4xx (bad key, bad request) | never | `Claude answered HTTP 401 Unauthorized` |
| Connection refused, reset or dropped | once | `could not reach Claude` |
| Refusal or token cap (`stop_reason`) | never | `Claude stopped early (refusal)` |
| Reply not JSON of the schema | never | `Claude's reply was not the expected JSON` |
| Plan breaks a rule (see below) | never | `Claude's plan broke a rule: Docker is missing` |

**Safeguards.** Each attempt has a 20 s timeout and both attempts share a 45 s budget, below the 60 s request
timeout. The reply format is a JSON schema sent as `output_config.format`, so the API enforces its shape; the reply
is then parsed into typed structs and **checked against the gap**: every step a skill in the gap, none twice, none
```

**Tool call: `Bash`**

```
{
  "command": "grep -n \"^## \\|^### \" .worklog/README.md | tail -5; sed -n 178,199p .worklog/README.md",
  "description": "Check which worklog entry was edited"
}
```

**Result:**

```
133:### D6. Parse input into domain types at the edge; every bad input is a 400
148:### D7. Gap: targets plus unknown graph ancestors; "known" means level 3 or above; overrides as upserts
166:### D8. Path: Kahn order over the gap, "first 20 hours" estimates, a version only when the plan changes
180:### D9. Advisor: Claude with checked JSON, one bounded retry, rules on any failure, no LLM call under a lock
197:## Anything else
- **Looking back:**

### D9. Advisor: Claude with checked JSON, one bounded retry, rules on any failure, no LLM call under a lock

- **When:** day 5
- **Area:** agent, domain, data
- **Context:** P4 needs Claude to personalize the path, and the scoring weighs how it behaves when the call fails.
- **Options considered:** prose or tool use or structured JSON output; retry by status or every error; call Claude
  inside the write transaction or before it; drop skippable steps or flag them.
- **Choice:** structured output (`output_config.format`) parsed into typed structs and checked whole by a pure
  `check_plan`; one retry (timeouts, dropped connections, 429, 5xx) in a 45 s budget, per `retry-after`, `x-should-retry`;
  `FallbackAdvisor::advise` returns a plan, not a `Result`; advise first, then save if the gap is unchanged; a
  `skip_reason` hint, with skipping left to the user. A dev-only switch forces a timeout or bad JSON.
- **Why:** a schema stops malformed replies and the checker stops wrong ones; an LLM call must not hold SQLite's lock.
- **Agent's role:** the agent read the API's error, retry and output docs and wrote the code and mock-API tests. After
  review, the user had it retry dropped connections and test the mid-plan gap race. The live call is still untested.
- **Commits:**
- **Looking back:**

## Anything else

Optional: known limitations, shortcuts you took because of the five-day window, or what you'd build next.
```

**Tool call: `SubagentHandback`**

````
{
  "message": "I reviewed the change against commit 24b847d. I checked the reqwest 0.13.5 source in `~/.cargo/registry/src/*/reqwest-0.13.5/src`. I ran each of the three new tests 5 times: all passed, and each test run took 0.04 to 0.09 s. No added line has an em or en dash. `.worklog/README.md` is 199 lines.\n\n## Findings, ranked by severity\n\n**1. Medium: a connection that drops in the middle of the reply body is classed as `is_decode()`, so it is never retried. The new docs say it is.** (`src/advisor/llm.rs:116` and `:140`)\n- In reqwest 0.13.5, `Response::bytes()` calls `do_bytes` (`async_impl/response.rs:430-437`). That maps *every* error from collecting the body to `crate::error::decode(err)`.\n- So a reset or EOF after the 200 headers but before the body finishes arrives as `Kind::Decode`. `transport()` excludes that case from retry.\n- The `is_decode` exclusion protects nothing: this crate never lets reqwest decode JSON (`wire::reply_text` uses serde on the bytes), and no decompression feature is enabled. On `send()`, `Decode` only comes from re-parsing a redirect URL (`client.rs:3135`).\n- A body-read timeout still counts as a timeout, because `is_timeout()` walks the source chain. Only resets and EOFs in the body are affected.\n- Fix: drop the decode exclusion, so that only a request we failed to build is final.\n  ```rust\n  let retry = (!error.is_builder()).then_some(self.settings.backoff);\n  Failure { error: AdvisorError::Network(error), retry_after: retry }\n  ```\n  Also change the doc comment at `:128-131` so it no longer mentions \"a body we failed to decode\".\n- The other option is to keep the exclusion and change the docs (\"closed before the headers arrived\"). That would make the README row and `docs/system-design.md:94` wrong as written.\n- If you take the fix, `Flaky` cannot test it, because it drops before any reply. You would need a mock answer that sends headers plus a partial body and then closes.\n\n**2. Low to medium: the race test depends on the 500 ms attempt timeout, and its comment overstates what it proves.** (`tests/advisor_api.rs:134-140` and `:151-152`)\n- `app_with(mock.settings())` sets `attempt_timeout` to 500 ms.\n- If the gap-change request takes over 500 ms (a cold SQLite file, antivirus on Windows, a loaded CI machine), the gated attempt times out. The retry then pops an empty script and gets a 500. The build reports `Rules: Claude answered HTTP 500` with 2 hits, and the test fails even though the code is correct.\n- For the same reason the comment \"with the lock held, it would wait for the build and time out\" is false. With the lock held, the build would give up after about 1 s (500 ms, retry, 500), and the gap change would then finish well inside its 5 s timeout.\n- The test still catches that regression, through the `produced_by` and `hits` assertions, but not for the stated reason.\n- Fix: give this test a long attempt timeout, so the gate can only open through `release` and the 5 s timeout i
... [4182 more characters not shown]
````

**Result:**

```
{"success":true,"message":"Report delivered to your caller."}
```
