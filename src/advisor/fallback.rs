//! [`FallbackAdvisor`]: the LLM first, the rules on any failure.

use std::error::Error;

use super::{
    Advice, AdviceRequest, AdvisorError, PathAdvisor, Review, ReviewRequest, worth_reviewing,
};

/// Tries `primary` (the LLM) and, on any [`AdvisorError`], logs it and returns the rule
/// plan tagged `Rules { reason }` with the error's message. Its [`advise`](Self::advise)
/// can't fail, which is how "a request never fails because the LLM did" is enforced by
/// the type rather than by convention.
#[derive(Debug, Clone)]
pub struct FallbackAdvisor<P> {
    primary: P,
}

impl<P: PathAdvisor> FallbackAdvisor<P> {
    /// Falls back to the rules whenever `primary` fails.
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
                log_failure(&error, "LLM advice failed; using the rules");
                Advice::rules(request, Some(error.to_string()))
            }
        }
    }

    /// The primary advisor's review of the order, or the rules' review if it failed. With
    /// fewer than two steps to do there is nothing to argue about, so the primary isn't asked.
    pub async fn review(&self, request: &ReviewRequest<'_>) -> Review {
        if !worth_reviewing(request.path) {
            return Review::rules(request, None);
        }
        match self.primary.review(request).await {
            Ok(review) => review,
            Err(error) => {
                log_failure(&error, "LLM review failed; the rules defend the order");
                Review::rules(request, Some(error.to_string()))
            }
        }
    }
}

/// Logs why the primary advisor failed: quietly when it is simply off (no usable key;
/// startup already said so).
fn log_failure(error: &AdvisorError, message: &'static str) {
    if matches!(
        error,
        AdvisorError::MissingApiKey | AdvisorError::InvalidApiKey
    ) {
        tracing::debug!(reason = %error, "LLM advisor off; using the rules");
    } else {
        tracing::warn!(reason = %error, detail = %causes(error), "{message}");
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

        async fn review(&self, _: &ReviewRequest<'_>) -> Result<Review, AdvisorError> {
            Err((self.0)())
        }
    }

    /// An advisor that panics if called: proves a path doesn't reach the primary.
    struct Unreachable;

    impl PathAdvisor for Unreachable {
        async fn advise(&self, _: &AdviceRequest<'_>) -> Result<Advice, AdvisorError> {
            unreachable!("the primary advisor must not be called")
        }

        async fn review(&self, _: &ReviewRequest<'_>) -> Result<Review, AdvisorError> {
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
    const FAILURES: [fn() -> AdvisorError; 8] = [
        || AdvisorError::MissingApiKey,
        || AdvisorError::InvalidApiKey,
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

    #[tokio::test]
    async fn every_review_failure_leaves_the_rules_defending_the_order() {
        let g = graph();
        let p = profile(&g, &["Next.js", "Docker"]);
        let gap = analyze(&g, &p, &[]);
        let advice = Advice::rules(
            &AdviceRequest {
                graph: &g,
                profile: &p,
                gap: &gap,
                previous: None,
            },
            None,
        );
        let path = crate::domain::path::LearningPath::next_version(
            None,
            advice.steps,
            Advisor::RULES,
            &std::collections::HashMap::new(),
        )
        .unwrap();
        let request = ReviewRequest {
            graph: &g,
            profile: &p,
            path: &path,
        };
        for failure in FAILURES {
            let expected = failure().to_string();
            let review = FallbackAdvisor::new(Failing(failure))
                .review(&request)
                .await;
            assert_eq!(review, Review::rules(&request, Some(expected)));
            assert_eq!(review.proposal, None);
        }

        let mut nearly_done = path.clone();
        for step in nearly_done.steps.iter_mut().skip(1) {
            step.status = crate::domain::path::StepStatus::Done;
        }
        let request = ReviewRequest {
            path: &nearly_done,
            ..request
        };
        let review = FallbackAdvisor::new(Unreachable).review(&request).await;
        assert_eq!(
            review.produced_by,
            Advisor::RULES,
            "one step left: nothing to argue"
        );
    }
}
