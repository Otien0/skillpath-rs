//! The agent feature (decision D9): an advisor turns a gap into a planned path.
//!
//! [`PathAdvisor`] has two real implementations. [`LlmAdvisor`] asks Claude to personalize
//! the order, the estimates and the rationales, and to flag steps the developer can skip;
//! it can fail in many ways. [`RuleAdvisor`] applies the deterministic rules (D8) and can't
//! fail. [`FallbackAdvisor`] puts them together so that a request never fails because the
//! LLM did: any [`AdvisorError`] is logged, and the rule plan is used, tagged with the
//! reason so the UI can show it. The same pair reviews the order of a path on request
//! ("Challenge the order", decision D11).

mod fallback;
mod llm;
mod review;
mod rules;

use std::future::Future;

use reqwest::StatusCode;
use thiserror::Error;

pub use fallback::FallbackAdvisor;
pub use llm::{
    ApiKey, ApiKeySetting, ForcedFailure, InvalidApiKey, LlmAdvisor, LlmSettings, StopReason,
};
pub use review::{
    MIN_STEPS_TO_REVIEW, Proposal, Review, ReviewRequest, ReviewViolation, worth_reviewing,
};
pub use rules::RuleAdvisor;

use crate::domain::{
    gap::Gap,
    path::{self, Advisor, LearningPath, PlanViolation, PlannedStep},
    profile::Profile,
    skill::SkillGraph,
};

/// The fallback reason when the gap changed while the LLM was planning for the old one.
pub const GAP_CHANGED: &str = "your gap or path changed while Claude was planning";

/// What an advisor plans from: the developer, the skill graph, the gap to close and the
/// developer's current path, if any.
#[derive(Debug, Clone, Copy)]
pub struct AdviceRequest<'a> {
    pub graph: &'a SkillGraph,
    pub profile: &'a Profile,
    pub gap: &'a Gap,
    /// The latest version of the path, which a new plan replaces (decision D10).
    pub previous: Option<&'a LearningPath>,
}

impl AdviceRequest<'_> {
    /// The previous version's steps whose estimates a new LLM plan keeps where nothing
    /// changed (decision D10): every step but those the rules wrote, whose estimates are
    /// the baseline every request already carries (see [`path::anchor`]).
    pub fn anchor(&self) -> Option<LearningPath> {
        let baseline = path::rule_plan(self.graph, &self.profile.goal, self.gap, None);
        path::anchor(self.previous?, &baseline)
    }
}

/// A planned path and the advisor that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advice {
    pub steps: Vec<PlannedStep>,
    pub produced_by: Advisor,
}

impl Advice {
    /// The rule plan for `request`, produced by the rules with an optional fallback reason.
    pub fn rules(request: &AdviceRequest<'_>, reason: Option<String>) -> Self {
        Self {
            steps: RuleAdvisor.plan(request),
            produced_by: Advisor::Rules { reason },
        }
    }

    /// Replaces this advice with the rule plan for `request`, whose gap differs from the
    /// one this advice was made for. Rules keep their reason; an LLM plan for the old gap
    /// becomes the rules with [`GAP_CHANGED`] as the reason.
    #[must_use]
    pub fn redo_with_rules(self, request: &AdviceRequest<'_>) -> Self {
        let reason = match self.produced_by {
            Advisor::Llm => Some(GAP_CHANGED.to_owned()),
            Advisor::Rules { reason } => reason,
        };
        Self::rules(request, reason)
    }
}

/// Why an advisor could not produce a plan. The message is short enough for the UI badge
/// ("Rules: Claude timed out"); the source, if any, has the details for the log.
#[derive(Debug, Error)]
pub enum AdvisorError {
    #[error("no ANTHROPIC_API_KEY set")]
    MissingApiKey,
    /// The key was set but malformed; startup warned and went on (decision D12).
    #[error("ANTHROPIC_API_KEY is not valid")]
    InvalidApiKey,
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
    /// Like `Invalid`, for a review of the order (decision D11).
    #[error("Claude's review broke a rule: {0}")]
    InvalidReview(ReviewViolation),
}

impl From<PlanViolation> for AdvisorError {
    fn from(violation: PlanViolation) -> Self {
        Self::Invalid(violation)
    }
}

impl From<ReviewViolation> for AdvisorError {
    fn from(violation: ReviewViolation) -> Self {
        Self::InvalidReview(violation)
    }
}

/// Something that plans the steps for a gap and argues about the order of a path.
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
    ) -> impl Future<Output = Result<Advice, AdvisorError>> + Send;

    /// Argues about the order of `request.path`: defends it, or argues for one checked move.
    ///
    /// # Errors
    /// Returns an [`AdvisorError`] saying why no valid review came back.
    fn review(
        &self,
        request: &ReviewRequest<'_>,
    ) -> impl Future<Output = Result<Review, AdvisorError>> + Send;
}
