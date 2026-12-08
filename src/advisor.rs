//! The agent feature (decision D9): an advisor turns a gap into a planned path.
//!
//! [`PathAdvisor`] has two real implementations. [`LlmAdvisor`] asks Claude to personalize
//! the order, the estimates and the rationales, and to flag steps the developer can skip;
//! it can fail in many ways. [`RuleAdvisor`] applies the deterministic rules (D8) and can't
//! fail. [`FallbackAdvisor`] puts them together so that a request never fails because the
//! LLM did: any [`AdvisorError`] is logged, and the rule plan is used, tagged with the
//! reason so the UI can show it.

mod fallback;
mod llm;
mod rules;

use std::future::Future;

use reqwest::StatusCode;
use thiserror::Error;

pub use fallback::FallbackAdvisor;
pub use llm::{ApiKey, ForcedFailure, InvalidApiKey, LlmAdvisor, LlmSettings, StopReason};
pub use rules::RuleAdvisor;

use crate::domain::{
    gap::Gap,
    path::{Advisor, LearningPath, PlanViolation, PlannedStep},
    profile::Profile,
    skill::SkillGraph,
};

/// The fallback reason when the gap changed while the LLM was planning for the old one.
pub const GAP_CHANGED: &str = "the gap changed while Claude was planning";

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

impl<'a> AdviceRequest<'a> {
    /// The previous version when the LLM made it: the plan whose estimates a new LLM plan
    /// keeps where nothing changed (decision D10). A rule plan is no anchor: its estimates
    /// are the baseline every request already carries.
    pub fn anchor(&self) -> Option<&'a LearningPath> {
        self.previous
            .filter(|path| path.produced_by == Advisor::Llm)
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
    ) -> impl Future<Output = Result<Advice, AdvisorError>> + Send;
}
