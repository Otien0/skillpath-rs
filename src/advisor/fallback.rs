//! [`FallbackAdvisor`]: the LLM first, the rules on any failure.

use std::error::Error;

use super::{Advice, AdviceRequest, AdvisorError, PathAdvisor};

/// Tries `primary` (the LLM) and, on any [`AdvisorError`], logs it and returns the rule
/// plan tagged `Rules { reason }` with the error's message. Its [`advise`](Self::advise)
/// can't fail, which is how "a request never fails because the LLM did" is enforced by
/// the type rather than by convention.
#[derive(Debug, Clone)]
pub struct FallbackAdvisor<P> {
    primary: P,
}

impl<P: PathAdvisor> FallbackAdvisor<P> {
    pub const fn new(primary: P) -> Self {
        Self { primary }
    }

    /// The primary advisor's plan, or the rule plan if it failed. An empty gap needs no
    /// advice, so it never reaches the primary.
    pub async fn advise(&self, request: &AdviceRequest<'_>) -> Advice {
        if request.gap.missing.is_empty() {
            return Advice::rules(request, None);
        }
        match self.primary.advise(request).await {
            Ok(advice) => advice,
            Err(error) => {
                if matches!(error, AdvisorError::MissingApiKey) {
                    tracing::debug!(reason = %error, "LLM advisor off; using the rules");
                } else {
                    tracing::warn!(reason = %error, detail = %causes(&error), "LLM advice failed; using the rules");
                }
                Advice::rules(request, Some(error.to_string()))
            }
        }
    }
}

/// `error`'s source chain, joined with ": " (empty when it has no source).
fn causes(error: &dyn Error) -> String {
    let mut chain = Vec::new();
    let mut next = error.source();
    while let Some(cause) = next {
        chain.push(cause.to_string());
        next = cause.source();
    }
    chain.join(": ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        advisor::RuleAdvisor,
        domain::{
            gap::{Gap, analyze},
            path::{Advisor, PlanViolation},
            profile::{Goal, GoalKind, Profile, ProfileId, Years},
            skill::SkillGraph,
        },
    };

    /// An advisor that always fails the same way, built fresh per call (most variants
    /// aren't `Clone`).
    struct Failing(fn() -> AdvisorError);

    impl PathAdvisor for Failing {
        async fn advise(&self, _: &AdviceRequest<'_>) -> Result<Advice, AdvisorError> {
            Err((self.0)())
        }
    }

    /// An advisor that panics if called: proves a path doesn't reach the primary.
    struct Unreachable;

    impl PathAdvisor for Unreachable {
        async fn advise(&self, _: &AdviceRequest<'_>) -> Result<Advice, AdvisorError> {
            unreachable!("the primary advisor must not be called")
        }
    }

    fn graph() -> SkillGraph {
        SkillGraph::from_json(include_str!("../../skills.json")).unwrap()
    }

    fn profile(graph: &SkillGraph, targets: &[&str]) -> Profile {
        Profile {
            id: ProfileId::new(1),
            name: "Ada".to_owned(),
            years_experience: Years::default(),
            goal: Goal {
                kind: GoalKind::Stack,
                title: "Goal".to_owned(),
                targets: targets
                    .iter()
                    .map(|n| graph.find_by_name(n).unwrap().clone())
                    .collect(),
            },
            skills: Vec::new(),
        }
    }

    fn json_error() -> AdvisorError {
        AdvisorError::BadJson(serde_json::from_str::<u8>("{").unwrap_err())
    }

    /// Every error variant that can be built without a network.
    const FAILURES: [fn() -> AdvisorError; 7] = [
        || AdvisorError::MissingApiKey,
        || AdvisorError::Timeout,
        || AdvisorError::RateLimited,
        || AdvisorError::Http(reqwest::StatusCode::INTERNAL_SERVER_ERROR),
        json_error,
        || AdvisorError::Incomplete(crate::advisor::StopReason::Refusal),
        || AdvisorError::Invalid(PlanViolation::Missing("Docker".to_owned())),
    ];

    #[tokio::test]
    async fn every_failure_falls_back_to_the_rule_plan_with_its_reason() {
        let g = graph();
        let p = profile(&g, &["Next.js", "Docker"]);
        let gap: Gap = analyze(&g, &p, &[]);
        let request = AdviceRequest {
            graph: &g,
            profile: &p,
            gap: &gap,
            previous: None,
        };
        let rule_steps = RuleAdvisor.plan(&request);

        for failure in FAILURES {
            let expected = failure().to_string();
            let advice = FallbackAdvisor::new(Failing(failure))
                .advise(&request)
                .await;
            assert_eq!(advice.steps, rule_steps, "{expected}");
            assert_eq!(
                advice.produced_by,
                Advisor::Rules {
                    reason: Some(expected)
                }
            );
        }
    }

    #[tokio::test]
    async fn a_successful_primary_is_used_as_is() {
        let g = graph();
        let p = profile(&g, &["Docker"]);
        let gap = analyze(&g, &p, &[]);
        let request = AdviceRequest {
            graph: &g,
            profile: &p,
            gap: &gap,
            previous: None,
        };
        let advice = FallbackAdvisor::new(RuleAdvisor).advise(&request).await;
        assert_eq!(advice.produced_by, Advisor::RULES);
        assert_eq!(advice.steps.len(), 1);
    }

    #[tokio::test]
    async fn an_empty_gap_never_reaches_the_primary() {
        let g = graph();
        let p = profile(&g, &[]);
        let gap = analyze(&g, &p, &[]);
        let request = AdviceRequest {
            graph: &g,
            profile: &p,
            gap: &gap,
            previous: None,
        };
        let advice = FallbackAdvisor::new(Unreachable).advise(&request).await;
        assert_eq!(advice, Advice::rules(&request, None));
        assert!(advice.steps.is_empty());
    }

    #[test]
    fn llm_advice_for_an_old_gap_becomes_the_rules_with_a_reason() {
        let g = graph();
        let p = profile(&g, &["Docker"]);
        let gap = analyze(&g, &p, &[]);
        let request = AdviceRequest {
            graph: &g,
            profile: &p,
            gap: &gap,
            previous: None,
        };
        let llm = Advice {
            steps: Vec::new(),
            produced_by: Advisor::Llm,
        };
        let redone = llm.redo_with_rules(&request);
        assert_eq!(redone.steps, RuleAdvisor.plan(&request));
        assert_eq!(
            redone.produced_by.reason(),
            Some(crate::advisor::GAP_CHANGED)
        );

        let keyless = Advice::rules(&request, Some("no key".to_owned()));
        assert_eq!(
            keyless.redo_with_rules(&request).produced_by.reason(),
            Some("no key")
        );
    }
}
