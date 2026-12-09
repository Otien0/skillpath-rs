//! [`LlmAdvisor`]: Claude through the Messages API. Rust has no official Anthropic SDK, so
//! this is raw HTTP with reqwest, following the API's documented error and retry contract:
//! retry only timeouts, dropped connections, 429 and 5xx, honor `retry-after`, and never
//! retry when the reply says `x-should-retry: false`.

mod reply;
mod review;
mod settings;
mod wire;

use std::time::Duration;

use reqwest::{Client, StatusCode, header::HeaderMap};
use serde::Serialize;
use tokio::time::{Instant, sleep};

pub use reply::StopReason;
pub use settings::{ApiKey, ApiKeySetting, ForcedFailure, InvalidApiKey, LlmSettings};

use super::{Advice, AdviceRequest, AdvisorError, PathAdvisor, Review, ReviewRequest};
use crate::domain::path::{self, Advisor};

/// The API version this client speaks (the `anthropic-version` header).
const API_VERSION: &str = "2026-10-21";
/// Opt-in for the server-side refusal fallback the request body asks for.
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// A retry needs at least this much budget left after its wait, or it isn't made.
const MIN_ATTEMPT: Duration = Duration::from_secs(2);
/// How much of an error reply body the log keeps.
const ERROR_DETAIL: usize = 500;

/// Plans paths with Claude. Every failure is an [`AdvisorError`]; wrap it in a
/// [`FallbackAdvisor`](super::FallbackAdvisor) so a failure becomes the rule plan.
#[derive(Debug, Clone)]
pub struct LlmAdvisor {
    client: Client,
    settings: LlmSettings,
}

/// A failed attempt, and whether (and after how long) to try once more.
struct Failure {
    error: AdvisorError,
    retry_after: Option<Duration>,
}

impl LlmAdvisor {
    /// An advisor using `settings`.
    ///
    /// # Errors
    /// Returns the [`reqwest::Error`] if the HTTP client (its TLS backend) can't start.
    pub fn new(settings: LlmSettings) -> Result<Self, reqwest::Error> {
        let client = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .user_agent(concat!("skillpath/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self { client, settings })
    }

    /// Claude's reply text for `body`, or the failure the settings force (dev builds only).
    async fn reply<C: Serialize + Sync>(
        &self,
        body: &wire::MessagesRequest<'_, C>,
    ) -> Result<String, AdvisorError> {
        match self.settings.force_failure {
            Some(ForcedFailure::Timeout) => {
                tracing::info!("forced LLM failure: timeout");
                Err(AdvisorError::Timeout)
            }
            Some(ForcedFailure::BadJson) => {
                tracing::info!("forced LLM failure: bad_json");
                Ok(wire::TRUNCATED_REPLY.to_owned())
            }
            None => match &self.settings.api_key {
                ApiKeySetting::Set(key) => self.call(key, body).await,
                ApiKeySetting::Unset => Err(AdvisorError::MissingApiKey),
                ApiKeySetting::Invalid => Err(AdvisorError::InvalidApiKey),
            },
        }
    }

    /// Sends `body`, retrying once if the first failure allows it and the budget has room.
    async fn call<C: Serialize + Sync>(
        &self,
        key: &ApiKey,
        body: &wire::MessagesRequest<'_, C>,
    ) -> Result<String, AdvisorError> {
        let deadline = Instant::now() + self.settings.budget;
        let failure = match self.attempt(key, body, deadline).await {
            Ok(reply) => return Ok(reply),
            Err(failure) => failure,
        };
        let Some(wait) = failure.retry_after.filter(|&wait| {
            deadline.saturating_duration_since(Instant::now() + wait) >= MIN_ATTEMPT
        }) else {
            return Err(failure.error);
        };
        tracing::warn!(reason = %failure.error, wait_ms = wait.as_millis(), "Claude call failed; retrying once");
        sleep(wait).await;
        self.attempt(key, body, deadline)
            .await
            .map_err(|failure| failure.error)
    }

    /// One request, bounded by the attempt timeout and what is left of the budget.
    async fn attempt<C: Serialize + Sync>(
        &self,
        key: &ApiKey,
        body: &wire::MessagesRequest<'_, C>,
        deadline: Instant,
    ) -> Result<String, Failure> {
        let timeout = self
            .settings
            .attempt_timeout
            .min(deadline.saturating_duration_since(Instant::now()));
        let started = Instant::now();
        let response = self
            .client
            .post(&self.settings.endpoint)
            .timeout(timeout)
            .header("x-api-key", key.as_header())
            .header("anthropic-version", API_VERSION)
            .header("anthropic-beta", FALLBACK_BETA)
            .json(body)
            .send()
            .await
            .map_err(|e| self.transport(e))?;

        let status = response.status();
        let request_id = header(response.headers(), "request-id")
            .unwrap_or("-")
            .to_owned();
        if !status.is_success() {
            let failure = self.status_failure(status, response.headers());
            // Error bodies carry `error.type` and `error.message`, never the key.
            let body = response.text().await.unwrap_or_default();
            let detail: String = body.chars().take(ERROR_DETAIL).collect();
            tracing::warn!(%status, request_id, %detail, "Claude answered with an error");
            return Err(failure);
        }
        let bytes = response.bytes().await.map_err(|e| self.transport(e))?;
        tracing::info!(
            request_id,
            elapsed_ms = started.elapsed().as_millis(),
            "Claude answered"
        );
        reply::reply_text(&bytes).map_err(|error| Failure {
            error,
            retry_after: None,
        })
    }

    /// A request that failed without a complete reply. A timeout and a dropped connection
    /// (refused, reset, or closed before or during the reply; reqwest reports a body cut
    /// off mid-read as a decode error) are retried, as the API's own clients do. A request
    /// we failed to build and a redirect error are not: a second try would fail the same
    /// way. TLS failures look like connection errors, so they get the one bounded retry.
    fn transport(&self, error: reqwest::Error) -> Failure {
        if error.is_timeout() {
            return Failure {
                error: AdvisorError::Timeout,
                retry_after: Some(self.settings.backoff),
            };
        }
        let retryable = !(error.is_builder() || error.is_redirect());
        Failure {
            error: AdvisorError::Network(error),
            retry_after: retryable.then_some(self.settings.backoff),
        }
    }

    /// An error status. 408 counts as a timeout and 429 as rate limiting; those and 5xx
    /// are retried unless `x-should-retry: false` says otherwise. Other 4xx never are.
    fn status_failure(&self, status: StatusCode, headers: &HeaderMap) -> Failure {
        let error = match status {
            StatusCode::REQUEST_TIMEOUT => AdvisorError::Timeout,
            StatusCode::TOO_MANY_REQUESTS => AdvisorError::RateLimited,
            _ => AdvisorError::Http(status),
        };
        let retryable = matches!(
            status,
            StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS
        ) || status.is_server_error();
        let allowed = header(headers, "x-should-retry") != Some("false");
        let wait = header(headers, "retry-after")
            .and_then(|secs| secs.trim().parse().ok())
            .map_or(self.settings.backoff, Duration::from_secs);
        Failure {
            error,
            retry_after: (retryable && allowed).then_some(wait),
        }
    }
}

impl PathAdvisor for LlmAdvisor {
    async fn advise(&self, request: &AdviceRequest<'_>) -> Result<Advice, AdvisorError> {
        let anchor = request.anchor();
        let body = wire::request_body(&self.settings.model, request, anchor.as_ref());
        let reply = self.reply(&body).await?;
        let proposed = wire::parse_plan(&reply)?;
        let mut steps = path::check_plan(request.graph, request.gap, proposed)?;
        if let Some(anchor) = &anchor {
            steps = path::steady(steps, anchor);
        }
        Ok(Advice {
            steps,
            produced_by: Advisor::Llm,
        })
    }

    async fn review(&self, request: &ReviewRequest<'_>) -> Result<Review, AdvisorError> {
        let body = review::request_body(&self.settings.model, request);
        let reply = self.reply(&body).await?;
        review::parse_review(&reply, request)
    }
}

/// A header's value as text, if present and printable.
fn header<'h>(headers: &'h HeaderMap, name: &str) -> Option<&'h str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}
