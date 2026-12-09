//! The real `LlmAdvisor` against a scripted local Messages API: the request it sends, the
//! one retry and when it is (not) made, timeouts, and each way a reply can be rejected.

mod common;

use std::time::Duration;

use common::claude::{Answer, Cut, Flaky, MockClaude, asked_steps, reply};
use reqwest::StatusCode;
use serde_json::{Value, json};
use skillpath::{
    advisor::{
        AdviceRequest, AdvisorError, ApiKeySetting, ForcedFailure, LlmAdvisor, LlmSettings,
        PathAdvisor, StopReason,
    },
    domain::{
        gap::{Gap, analyze},
        path::{Advisor, PlanViolation},
        profile::{Goal, GoalKind, Level, Profile, ProfileId, UserSkill, Years},
        skill::SkillGraph,
    },
};

struct Fixture {
    graph: SkillGraph,
    profile: Profile,
    gap: Gap,
}

impl Fixture {
    /// A Go developer heading for Next.js and Docker: the gap is JavaScript, Node.js,
    /// Next.js (each grouped under the one before) and Docker.
    fn new() -> Self {
        let graph =
            SkillGraph::from_json(include_str!("../skills.json")).expect("skills.json loads");
        let skill = |name: &str| graph.find_by_name(name).unwrap().clone();
        let profile = Profile {
            id: ProfileId::new(1),
            name: "Ada".to_owned(),
            years_experience: Years::default(),
            goal: Goal {
                kind: GoalKind::Stack,
                title: "Full-stack".to_owned(),
                targets: vec![skill("Next.js"), skill("Docker")],
            },
            skills: vec![UserSkill {
                skill: skill("Golang"),
                level: Level::try_from(4).unwrap(),
                years: Years::default(),
            }],
        };
        let gap = analyze(&graph, &profile, &[]);
        Self {
            graph,
            profile,
            gap,
        }
    }

    fn request(&self) -> AdviceRequest<'_> {
        AdviceRequest {
            graph: &self.graph,
            profile: &self.profile,
            gap: &self.gap,
            previous: None,
        }
    }
}

async fn advise(settings: LlmSettings) -> Result<skillpath::advisor::Advice, AdvisorError> {
    let fixture = Fixture::new();
    LlmAdvisor::new(settings)
        .unwrap()
        .advise(&fixture.request())
        .await
}

/// Runs the advisor against a mock with `answers`; returns the outcome and the hit count.
async fn run(answers: Vec<Answer>) -> (Result<skillpath::advisor::Advice, AdvisorError>, usize) {
    let mock = MockClaude::start(answers).await;
    let outcome = advise(mock.settings()).await;
    (outcome, mock.hits())
}

#[tokio::test]
async fn a_valid_reply_becomes_claudes_plan() {
    let mock = MockClaude::start([Answer::Plan]).await;
    let advice = advise(mock.settings()).await.unwrap();

    assert_eq!(advice.produced_by, Advisor::Llm);
    let names: Vec<&str> = advice.steps.iter().map(|s| s.skill.name.as_str()).collect();
    assert_eq!(names, ["JavaScript", "Node.js", "Next.js", "Docker"]);
    assert!(advice.steps[0].rationale.starts_with("Claude:"));
    assert_eq!(advice.steps[0].est_minutes.get(), 600, "half of 20 hours");
    assert_eq!(
        advice.steps[3].skip_reason.as_deref(),
        Some("Your Go covers most of it.")
    );
    assert_eq!(mock.hits(), 1);
}

#[tokio::test]
async fn the_request_follows_the_messages_api_contract() {
    let mock = MockClaude::start([Answer::Plan]).await;
    advise(mock.settings()).await.unwrap();
    let sent = mock.first();

    assert_eq!(sent.headers["x-api-key"], "sk-ant-test");
    assert_eq!(sent.headers["anthropic-version"], "2026-10-21");
    assert_eq!(sent.body["model"], LlmSettings::MODEL);
    assert_eq!(sent.body["output_config"]["format"]["type"], "json_schema");
    assert_eq!(
        sent.body["output_config"]["format"]["schema"]["additionalProperties"],
        false
    );
    assert!(sent.body.get("temperature").is_none());

    let steps = asked_steps(&sent.body);
    let names: Vec<&str> = steps.iter().map(|s| s["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["JavaScript", "Node.js", "Next.js", "Docker"]);
    assert_eq!(
        steps[2]["after"],
        json!([steps[0]["skill_id"], steps[1]["skill_id"]])
    );
    assert_eq!(steps[3]["after"], json!([]));
}

#[tokio::test]
async fn a_rate_limit_is_retried_once_after_retry_after() {
    let (outcome, hits) = run(vec![
        Answer::Status(429, &[("retry-after", "0")]),
        Answer::Plan,
    ])
    .await;
    assert_eq!(outcome.unwrap().produced_by, Advisor::Llm);
    assert_eq!(hits, 2);
}

#[tokio::test]
async fn server_errors_get_one_retry_only() {
    let (outcome, hits) = run(vec![Answer::Status(529, &[]), Answer::Status(500, &[])]).await;
    assert!(
        matches!(
            outcome,
            Err(AdvisorError::Http(StatusCode::INTERNAL_SERVER_ERROR))
        ),
        "{outcome:?}"
    );
    assert_eq!(hits, 2);
}

#[tokio::test]
async fn two_rate_limits_report_rate_limiting() {
    let (outcome, hits) = run(vec![Answer::Status(429, &[]), Answer::Status(429, &[])]).await;
    assert!(
        matches!(outcome, Err(AdvisorError::RateLimited)),
        "{outcome:?}"
    );
    assert_eq!(hits, 2);
}

#[tokio::test]
async fn x_should_retry_false_stops_the_retry() {
    let (outcome, hits) = run(vec![
        Answer::Status(503, &[("x-should-retry", "false")]),
        Answer::Plan,
    ])
    .await;
    assert!(matches!(
        outcome,
        Err(AdvisorError::Http(StatusCode::SERVICE_UNAVAILABLE))
    ));
    assert_eq!(hits, 1);
}

#[tokio::test]
async fn a_retry_after_beyond_the_budget_is_not_waited_for() {
    let (outcome, hits) = run(vec![
        Answer::Status(429, &[("retry-after", "60")]),
        Answer::Plan,
    ])
    .await;
    assert!(matches!(outcome, Err(AdvisorError::RateLimited)));
    assert_eq!(hits, 1);
}

#[tokio::test]
async fn client_errors_are_never_retried() {
    for code in [400, 401, 404] {
        let (outcome, hits) = run(vec![Answer::Status(code, &[]), Answer::Plan]).await;
        assert!(
            matches!(outcome, Err(AdvisorError::Http(status)) if status.as_u16() == code),
            "{outcome:?}"
        );
        assert_eq!(hits, 1, "HTTP {code}");
    }
}

#[tokio::test]
async fn a_slow_reply_times_out_and_is_retried_once() {
    let mock = MockClaude::start([Answer::Hang, Answer::Hang]).await;
    let settings = LlmSettings {
        attempt_timeout: Duration::from_millis(150),
        ..mock.settings()
    };
    let started = std::time::Instant::now();
    let outcome = advise(settings).await;

    assert!(matches!(outcome, Err(AdvisorError::Timeout)), "{outcome:?}");
    assert_eq!(mock.hits(), 2);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "bounded by the timeouts"
    );
}

#[tokio::test]
async fn the_budget_bounds_both_attempts() {
    let mock = MockClaude::start([Answer::Hang, Answer::Hang]).await;
    let settings = LlmSettings {
        attempt_timeout: Duration::from_secs(10),
        budget: Duration::from_millis(300),
        ..mock.settings()
    };
    let started = std::time::Instant::now();
    let outcome = advise(settings).await;

    assert!(matches!(outcome, Err(AdvisorError::Timeout)), "{outcome:?}");
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn a_refusal_is_reported_and_not_retried() {
    let (outcome, hits) = run(vec![Answer::Body(reply("", "refusal")), Answer::Plan]).await;
    assert!(
        matches!(outcome, Err(AdvisorError::Incomplete(StopReason::Refusal))),
        "{outcome:?}"
    );
    assert_eq!(hits, 1);
}

#[tokio::test]
async fn a_truncated_reply_is_incomplete() {
    let (outcome, _) = run(vec![Answer::Body(reply("{\"steps\": [", "max_tokens"))]).await;
    assert!(matches!(
        outcome,
        Err(AdvisorError::Incomplete(StopReason::MaxTokens))
    ));
}

#[tokio::test]
async fn a_reply_that_is_not_the_schema_is_bad_json() {
    for text in [
        "Sure! Here is your plan.",
        r#"{"steps": [{"skill_id": 1}]}"#,
    ] {
        let (outcome, hits) = run(vec![Answer::Body(reply(text, "end_turn")), Answer::Plan]).await;
        assert!(
            matches!(outcome, Err(AdvisorError::BadJson(_))),
            "{text}: {outcome:?}"
        );
        assert_eq!(hits, 1, "invalid output is never retried");
    }
    let (outcome, _) = run(vec![Answer::Body(json!({"unexpected": true}))]).await;
    assert!(matches!(outcome, Err(AdvisorError::BadJson(_))));
}

#[tokio::test]
async fn a_plan_that_breaks_the_rules_is_rejected_whole() {
    fn drop_docker(mut steps: Vec<Value>) -> Vec<Value> {
        steps.pop();
        steps
    }
    fn child_first(mut steps: Vec<Value>) -> Vec<Value> {
        steps.swap(0, 1);
        steps
    }
    fn invent(mut steps: Vec<Value>) -> Vec<Value> {
        steps[0]["skill_id"] = json!(999_999);
        steps
    }
    fn too_long(mut steps: Vec<Value>) -> Vec<Value> {
        steps[0]["minutes"] = json!(9_000);
        steps
    }
    /// A change to Claude's steps, and the violation it must cause.
    type Case = (fn(Vec<Value>) -> Vec<Value>, fn(&PlanViolation) -> bool);

    let cases: [Case; 4] = [
        (drop_docker, |v| {
            *v == PlanViolation::Missing("Docker".into())
        }),
        (child_first, |v| {
            matches!(v, PlanViolation::OutOfOrder { .. })
        }),
        (invent, |v| matches!(v, PlanViolation::UnknownSkill(_))),
        (too_long, |v| {
            matches!(v, PlanViolation::Minutes { minutes: 9_000, .. })
        }),
    ];
    for (change, expected) in cases {
        let (outcome, hits) = run(vec![Answer::PlanWith(change), Answer::Plan]).await;
        match outcome {
            Err(AdvisorError::Invalid(violation)) => assert!(expected(&violation), "{violation}"),
            other => panic!("expected an invalid plan, got {other:?}"),
        }
        assert_eq!(hits, 1);
    }
}

#[tokio::test]
async fn no_usable_key_means_no_call() {
    let mock = MockClaude::start([Answer::Plan]).await;
    for (api_key, reason) in [
        (ApiKeySetting::Unset, "no ANTHROPIC_API_KEY set"),
        (ApiKeySetting::Invalid, "ANTHROPIC_API_KEY is not valid"),
    ] {
        let mut settings = mock.settings();
        settings.api_key = api_key;
        assert_eq!(advise(settings).await.unwrap_err().to_string(), reason);
    }
    assert_eq!(mock.hits(), 0);
}

#[tokio::test]
async fn a_dropped_connection_is_retried_once() {
    let mock = MockClaude::start([Answer::Plan]).await;
    let front = Flaky::start(mock.addr, 1, Cut::BeforeReply).await;

    let advice = advise(mock.settings_via(&front)).await.unwrap();

    assert_eq!(advice.produced_by, Advisor::Llm);
    assert_eq!(front.dropped(), 1);
    assert_eq!(mock.hits(), 1, "the retry got through");
}

#[tokio::test]
async fn a_reply_cut_off_mid_body_is_retried_once() {
    let mock = MockClaude::start([Answer::Plan]).await;
    let front = Flaky::start(mock.addr, 1, Cut::MidBody).await;

    let advice = advise(mock.settings_via(&front)).await.unwrap();

    assert_eq!(advice.produced_by, Advisor::Llm);
    assert_eq!(front.dropped(), 1);
    assert_eq!(mock.hits(), 1, "the retry got through");
}

#[tokio::test]
async fn a_connection_dropped_twice_is_a_network_error() {
    let mock = MockClaude::start([Answer::Plan]).await;
    let front = Flaky::start(mock.addr, 2, Cut::BeforeReply).await;

    let outcome = advise(mock.settings_via(&front)).await;

    assert!(
        matches!(outcome, Err(AdvisorError::Network(_))),
        "{outcome:?}"
    );
    assert_eq!(front.dropped(), 2, "one retry, no more");
    assert_eq!(mock.hits(), 0);
}

#[tokio::test]
async fn an_unreachable_endpoint_is_a_network_error() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let mock = MockClaude::start([]).await;
    let settings = LlmSettings {
        endpoint: format!("http://{addr}/v1/messages"),
        // Windows takes about 2 s to refuse a closed port; let the refusal arrive first.
        attempt_timeout: Duration::from_secs(10),
        budget: Duration::from_secs(15),
        ..mock.settings()
    };
    let outcome = advise(settings).await;
    assert!(
        matches!(outcome, Err(AdvisorError::Network(_))),
        "{outcome:?}"
    );
}

#[tokio::test]
async fn forced_failures_never_reach_the_api() {
    let mock = MockClaude::start([Answer::Plan, Answer::Plan]).await;
    let forced = |failure| LlmSettings {
        force_failure: Some(failure),
        ..mock.settings()
    };
    assert!(matches!(
        advise(forced(ForcedFailure::Timeout)).await,
        Err(AdvisorError::Timeout)
    ));
    assert!(matches!(
        advise(forced(ForcedFailure::BadJson)).await,
        Err(AdvisorError::BadJson(_))
    ));
    assert_eq!(mock.hits(), 0);
}
