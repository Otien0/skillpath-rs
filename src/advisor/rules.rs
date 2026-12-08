//! [`RuleAdvisor`]: the deterministic plan (decision D8), which is also the fallback.

use super::{Advice, AdviceRequest, AdvisorError, PathAdvisor, Review, ReviewRequest};
use crate::domain::path::{self, Advisor, PlannedStep};

/// The gap in prerequisite order with rule-of-thumb estimates. It can't fail.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuleAdvisor;

impl RuleAdvisor {
    /// The rule plan for `request.gap`, in the previous version's order where it can be.
    pub fn plan(self, request: &AdviceRequest<'_>) -> Vec<PlannedStep> {
        path::rule_plan(
            request.graph,
            &request.profile.goal,
            request.gap,
            request.previous,
        )
    }
}

impl PathAdvisor for RuleAdvisor {
    async fn advise(&self, request: &AdviceRequest<'_>) -> Result<Advice, AdvisorError> {
        Ok(Advice {
            steps: self.plan(request),
            produced_by: Advisor::RULES,
        })
    }

    /// The rules defend the order: no move, and no fallback reason.
    async fn review(&self, request: &ReviewRequest<'_>) -> Result<Review, AdvisorError> {
        Ok(Review::rules(request, None))
    }
}
