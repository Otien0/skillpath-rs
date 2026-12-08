//! The Messages API wire format for "Challenge the order" (decision D11): the prompt, the
//! reply schema, and the reply turned into a checked [`Review`]. No I/O here.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::wire::{self, Developer, MessagesRequest};
use crate::{
    advisor::{AdvisorError, Review, ReviewRequest, ReviewViolation},
    domain::{
        path::{StepMove, StepStatus},
        skill::SkillId,
    },
};

const SYSTEM: &str = "\
You review the order of a software developer's learning path, and you argue about it. You \
receive JSON with the developer's goal, years of experience, the skills they know (level 1 \
to 5) and `steps`: their path in its current order, each with its status, estimate in \
minutes, any skip hint, and `after` (steps that must come before it).

Look for the one move that would most help this developer: reaching the goal sooner, an \
earlier win that builds momentum, or a step that makes the next one easier. If no move \
clearly beats the current order, defend it. Do not argue for a move just to have one.

Return JSON with exactly these keys:
- `verdict`: \"move\" or \"keep\".
- `argument` (string, two or three sentences, under 400 characters): addressed to the \
developer as \"you\". For a move, say why it beats the current order and what it costs. For \
keep, say why the current order already works.
- `skill_id` (integer or null): for a move, the `skill_id` of the step to move; it must have \
status \"todo\". Null for keep.
- `place_before` (integer or null): for a move, the `skill_id` of the step it should come \
right before, or null to put it last. Null for keep.

A move must leave every step after every `skill_id` in its `after` list.";

#[derive(Serialize)]
pub(super) struct ReviewContext<'a> {
    #[serde(flatten)]
    developer: Developer<'a>,
    steps: Vec<StepView<'a>>,
}

#[derive(Serialize)]
struct StepView<'a> {
    skill_id: SkillId,
    name: &'a str,
    status: StepStatus,
    minutes: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    skip_reason: Option<&'a str>,
    /// Steps that must come first (graph ancestors that are also on the path).
    after: Vec<SkillId>,
}

/// The review request for `request`, asking `model`.
pub(super) fn request_body<'a>(
    model: &'a str,
    request: &ReviewRequest<'a>,
) -> MessagesRequest<'a, ReviewContext<'a>> {
    wire::messages_request(model, SYSTEM, context(request), schema())
}

/// What Claude sees: the developer and their path in its current order.
fn context<'a>(request: &ReviewRequest<'a>) -> ReviewContext<'a> {
    let ReviewRequest {
        graph,
        profile,
        path,
    } = *request;
    let on_path: HashSet<SkillId> = path.steps.iter().map(|step| step.skill.id).collect();
    let steps = path
        .steps
        .iter()
        .map(|step| StepView {
            skill_id: step.skill.id,
            name: &step.skill.name,
            status: step.status,
            minutes: step.est_minutes.get(),
            skip_reason: step.skip_reason.as_deref(),
            after: graph
                .ancestors(step.skill.id)
                .into_iter()
                .map(|ancestor| ancestor.id)
                .filter(|id| on_path.contains(id))
                .collect(),
        })
        .collect();
    ReviewContext {
        developer: wire::developer(profile),
        steps,
    }
}

/// The JSON schema of the reply.
fn schema() -> Value {
    let id_or_null = json!({"anyOf": [{"type": "integer"}, {"type": "null"}]});
    json!({
        "type": "object",
        "properties": {
            "verdict": {"type": "string", "enum": ["move", "keep"]},
            "argument": {"type": "string"},
            "skill_id": id_or_null,
            "place_before": id_or_null,
        },
        "required": ["verdict", "argument", "skill_id", "place_before"],
        "additionalProperties": false,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Verdict {
    Move,
    Keep,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewReply {
    verdict: Verdict,
    argument: String,
    skill_id: Option<SkillId>,
    place_before: Option<SkillId>,
}

/// Claude's review in `text`, checked against `request.path`.
///
/// # Errors
/// [`AdvisorError::BadJson`] if `text` isn't JSON of the schema's shape;
/// [`AdvisorError::InvalidReview`] if the argument or the move breaks a rule.
pub(super) fn parse_review(
    text: &str,
    request: &ReviewRequest<'_>,
) -> Result<Review, AdvisorError> {
    let reply: ReviewReply = serde_json::from_str(text).map_err(AdvisorError::BadJson)?;
    let step_move = match reply.verdict {
        Verdict::Keep => None,
        Verdict::Move => Some(StepMove {
            skill: reply.skill_id.ok_or(ReviewViolation::NoStep)?,
            before: reply.place_before,
        }),
    };
    Ok(Review::checked(request, &reply.argument, step_move)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        path::{Advisor, LearningPath, Minutes, MoveError, PathStep, Version},
        profile::{Goal, GoalKind, Profile, ProfileId, Years},
        skill::SkillGraph,
    };

    fn graph() -> SkillGraph {
        SkillGraph::from_json(include_str!("../../../skills.json")).unwrap()
    }

    fn profile() -> Profile {
        Profile {
            id: ProfileId::new(1),
            name: "Ada".to_owned(),
            years_experience: Years::default(),
            goal: Goal {
                kind: GoalKind::Stack,
                title: "Backend".to_owned(),
                targets: Vec::new(),
            },
            skills: Vec::new(),
        }
    }

    /// Docker (done), SQL, PostgreSQL (grouped under SQL), Redis.
    fn path(graph: &SkillGraph) -> LearningPath {
        let steps = ["Docker", "SQL", "PostgreSQL", "Redis"]
            .iter()
            .enumerate()
            .map(|(i, name)| PathStep {
                skill: graph.find_by_name(name).unwrap().clone(),
                est_minutes: Minutes::try_from(600).unwrap(),
                status: if i == 0 {
                    StepStatus::Done
                } else {
                    StepStatus::Todo
                },
                rationale: format!("why {name}"),
                skip_reason: None,
            })
            .collect();
        LearningPath {
            version: Version::FIRST,
            produced_by: Advisor::Rules { reason: None },
            steps,
        }
    }

    fn id(graph: &SkillGraph, name: &str) -> i64 {
        graph.find_by_name(name).unwrap().id.get()
    }

    /// A reply with `verdict`, an argument, and the two ids (`null` when `None`).
    fn reply(verdict: &str, argument: &str, skill: Option<i64>, before: Option<i64>) -> String {
        json!({
            "verdict": verdict,
            "argument": argument,
            "skill_id": skill,
            "place_before": before,
        })
        .to_string()
    }

    #[test]
    fn claude_sees_each_step_with_the_steps_that_must_come_first() {
        let g = graph();
        let (p, path) = (profile(), path(&g));
        let request = ReviewRequest {
            graph: &g,
            profile: &p,
            path: &path,
        };
        let context = serde_json::to_value(context(&request)).unwrap();
        let steps = context["steps"].as_array().unwrap();
        assert_eq!(steps[0]["status"], "done");
        assert_eq!(steps[2]["name"], "PostgreSQL");
        assert_eq!(steps[2]["after"], json!([id(&g, "SQL")]));
        assert_eq!(steps[3]["after"], json!([]), "Redis waits for nothing");
    }

    #[test]
    fn a_keep_defends_the_order_and_a_valid_move_becomes_a_proposal() {
        let g = graph();
        let (p, path) = (profile(), path(&g));
        let request = ReviewRequest {
            graph: &g,
            profile: &p,
            path: &path,
        };
        let keep = parse_review(&reply("keep", "  It works.  ", None, None), &request).unwrap();
        assert_eq!(keep.argument, "It works.");
        assert_eq!(keep.proposal, None);
        assert_eq!(keep.produced_by, Advisor::Llm);

        let text = reply(
            "move",
            "Redis first is a quick win.",
            Some(id(&g, "Redis")),
            Some(id(&g, "SQL")),
        );
        let proposal = parse_review(&text, &request).unwrap().proposal.unwrap();
        assert_eq!(proposal.skill.name, "Redis");
        assert_eq!(proposal.before.map(|s| s.name).as_deref(), Some("SQL"));
    }

    #[test]
    fn a_review_that_breaks_a_rule_is_rejected() {
        let g = graph();
        let (p, path) = (profile(), path(&g));
        let request = ReviewRequest {
            graph: &g,
            profile: &p,
            path: &path,
        };
        let violation = |text: String| match parse_review(&text, &request) {
            Err(AdvisorError::InvalidReview(violation)) => violation,
            other => panic!("expected a violation, got {other:?}"),
        };
        let (sql, postgres) = (id(&g, "SQL"), id(&g, "PostgreSQL"));

        assert_eq!(
            violation(reply("keep", " ", None, None)),
            ReviewViolation::Argument
        );
        let too_long = "a".repeat(crate::domain::path::MAX_TEXT + 1);
        assert_eq!(
            violation(reply("keep", &too_long, None, None)),
            ReviewViolation::Argument
        );
        assert_eq!(
            violation(reply("move", "Why.", None, Some(sql))),
            ReviewViolation::NoStep
        );
        assert_eq!(
            violation(reply("move", "Why.", Some(sql), Some(postgres))),
            ReviewViolation::NoChange,
            "SQL already sits right before PostgreSQL"
        );
        assert!(matches!(
            violation(reply("move", "Why.", Some(postgres), Some(sql))),
            ReviewViolation::Move(MoveError::OutOfOrder { .. })
        ));
        assert!(matches!(
            violation(reply("move", "Why.", Some(id(&g, "Docker")), None)),
            ReviewViolation::Move(MoveError::NotTodo(_))
        ));
        assert!(matches!(
            violation(reply("move", "Why.", Some(id(&g, "Kubernetes")), None)),
            ReviewViolation::Move(MoveError::NoStep(_))
        ));
    }

    #[test]
    fn a_reply_off_the_schema_is_bad_json() {
        let g = graph();
        let (p, path) = (profile(), path(&g));
        let request = ReviewRequest {
            graph: &g,
            profile: &p,
            path: &path,
        };
        for text in [
            "Keep the order: it works.",
            r#"{"verdict": "swap", "argument": "Fine.", "skill_id": null, "place_before": null}"#,
            r#"{"verdict": "keep", "argument": "Fine.", "skill_id": null, "place_before": null, "extra": 1}"#,
        ] {
            assert!(
                matches!(parse_review(text, &request), Err(AdvisorError::BadJson(_))),
                "{text}"
            );
        }
    }
}
