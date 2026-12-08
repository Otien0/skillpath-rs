//! [`RuleAdvisor`]: the deterministic plan (decision D8), which is also the fallback.

use super::{Advice, AdviceRequest, AdvisorError, PathAdvisor};
use crate::domain::path::{self, Advisor, PlannedStep};

/// The gap in prerequisite order with rule-of-thumb estimates. It can't fail.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuleAdvisor;

impl RuleAdvisor {
    /// The rule plan for `request.gap`.
    pub fn plan(self, request: &AdviceRequest<'_>) -> Vec<PlannedStep> {
        path::rule_plan(request.graph, &request.profile.goal, request.gap)
    }
}

impl PathAdvisor for RuleAdvisor {
    async fn advise(&self, request: &AdviceRequest<'_>) -> Result<Advice, AdvisorError> {
        Ok(Advice {
            steps: self.plan(request),
            produced_by: Advisor::RULES,
        })
    }
}
