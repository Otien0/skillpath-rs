//! The Messages API wire format for path advice: the prompt, the JSON schema Claude's
//! reply must follow (sent as `output_config.format`, so the API enforces it), and the
//! typed parsing of the reply. No I/O here.

use std::{
    collections::{HashMap, HashSet},
    fmt,
};

use serde::{Deserialize, Serialize, Serializer, ser};
use serde_json::{Value, json};

use crate::{
    advisor::{AdviceRequest, AdvisorError},
    domain::{
        gap::{GapItem, GapReason},
        path::{self, LearningPath, MAX_TEXT, Minutes, ProposedStep},
        profile::Goal,
        skill::SkillId,
    },
};

/// Room for adaptive thinking plus a plan of a few dozen steps; well under the model's cap.
const MAX_TOKENS: u32 = 16_000;
/// Planning a short list is a modest task: low effort keeps an attempt inside its timeout.
const EFFORT: &str = "low";

/// A reply cut off mid-JSON, for the forced `bad_json` failure.
pub(super) const TRUNCATED_REPLY: &str = r#"{"steps": [{"skill_id": 1, "minutes": "#;

const SYSTEM: &str = "\
You plan personal learning paths for software developers. You receive JSON with the \
developer's goal, years of experience, the skills they already know (level 1 to 5) and \
`steps`: the skills they still need, in a valid baseline order, each with a rule-of-thumb \
estimate (`rule_minutes`).

Return the same steps as a plan for this developer, as JSON with one key, `steps`: an array \
of objects with exactly these keys:
- `skill_id` (integer): a `skill_id` from the input. Include every input step exactly once. \
Never add, drop or repeat a skill.
- `minutes` (integer, 30 to 6000): realistic focused study time for this developer to become \
productive in the skill. Adjust the baseline for what they already know.
- `rationale` (string, one or two sentences, under 300 characters): addressed to the \
developer as \"you\"; say why the step is here and why the estimate fits them.
- `skip_reason` (string or null): only when the developer can likely skip or skim the step \
because a skill they know transfers; name that skill. Otherwise null.

Order: a step must come after every `skill_id` in its `after` list. Within that rule, order \
for the shortest route to the goal, building on what the developer knows.

Some steps have `previous`: the step's position and estimate in the plan you made for this \
developer last time, which they track their progress against. Keep that estimate, and the \
relative order of those steps, unless something in the input that bears on the step changed \
(for example a new step it builds on, or a new known skill that transfers).";

/// The request body for one advice call.
#[derive(Serialize)]
pub(super) struct MessagesRequest<'a> {
    model: &'a str,
    max_tokens: u32,
    system: &'static str,
    messages: [UserMessage<'a>; 1],
    output_config: OutputConfig,
    /// Server-side refusal fallback: a declined request is retried on another model.
    fallbacks: &'static str,
}

#[derive(Serialize)]
struct UserMessage<'a> {
    role: &'static str,
    content: JsonText<Context<'a>>,
}

#[derive(Serialize)]
struct OutputConfig {
    effort: &'static str,
    format: Format,
}

#[derive(Serialize)]
struct Format {
    #[serde(rename = "type")]
    kind: &'static str,
    schema: Value,
}

/// Serializes as a string holding the JSON of `T` (a message's text), so a failure
/// surfaces as a serialization error, not a panic.
struct JsonText<T>(T);

impl<T: Serialize> Serialize for JsonText<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = serde_json::to_string(&self.0).map_err(ser::Error::custom)?;
        serializer.serialize_str(&text)
    }
}

/// The request for `request`, asking `model`.
pub(super) fn request_body<'a>(model: &'a str, request: &AdviceRequest<'a>) -> MessagesRequest<'a> {
    MessagesRequest {
        model,
        max_tokens: MAX_TOKENS,
        system: SYSTEM,
        messages: [UserMessage {
            role: "user",
            content: JsonText(context(request)),
        }],
        output_config: OutputConfig {
            effort: EFFORT,
            format: Format {
                kind: "json_schema",
                schema: schema(),
            },
        },
        fallbacks: "default",
    }
}

/// The JSON schema of the reply. Structured outputs allow no numeric bounds, so the
/// bounds are in the prompt and enforced by [`path::check_plan`].
fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "steps": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "skill_id": {"type": "integer"},
                        "minutes": {"type": "integer"},
                        "rationale": {"type": "string"},
                        "skip_reason": {"anyOf": [{"type": "string"}, {"type": "null"}]},
                    },
                    "required": ["skill_id", "minutes", "rationale", "skip_reason"],
                    "additionalProperties": false,
                },
            },
        },
        "required": ["steps"],
        "additionalProperties": false,
    })
}

#[derive(Serialize)]
struct Context<'a> {
    goal: GoalView<'a>,
    years_of_experience: u8,
    known_skills: Vec<KnownView<'a>>,
    steps: Vec<StepView<'a>>,
}

#[derive(Serialize)]
struct GoalView<'a> {
    kind: &'static str,
    title: &'a str,
    targets: Vec<&'a str>,
}

#[derive(Serialize)]
struct KnownView<'a> {
    name: &'a str,
    level: u8,
    years: u8,
}

#[derive(Serialize)]
struct StepView<'a> {
    skill_id: SkillId,
    name: &'a str,
    /// The broader skill that groups this one in the graph, if any.
    group: Option<&'a str>,
    why: String,
    current_level: Option<u8>,
    rule_minutes: u32,
    /// Steps that must come first (graph ancestors that are also steps).
    after: Vec<SkillId>,
    /// The step in the LLM's previous plan, if there is one (decision D10).
    #[serde(skip_serializing_if = "Option::is_none")]
    previous: Option<PreviousView>,
}

#[derive(Debug, Clone, Copy, Serialize)]
struct PreviousView {
    /// From 1, in the previous plan's order.
    position: usize,
    minutes: u32,
}

/// What Claude sees: the developer and the steps in the rule plan's (valid) order.
fn context<'a>(request: &AdviceRequest<'a>) -> Context<'a> {
    let AdviceRequest {
        graph,
        profile,
        gap,
        previous: _,
    } = *request;
    let previous = previous_steps(request.anchor());
    let items: HashMap<SkillId, &GapItem> = gap
        .missing
        .iter()
        .map(|item| (item.skill.id, item))
        .collect();
    let in_gap: HashSet<SkillId> = items.keys().copied().collect();

    let steps = path::rule_plan(graph, &profile.goal, gap)
        .into_iter()
        .filter_map(|step| items.get(&step.skill.id).map(|item| (step, *item)))
        .map(|(step, item)| StepView {
            skill_id: item.skill.id,
            name: &item.skill.name,
            group: item
                .skill
                .parent
                .and_then(|id| graph.get(id))
                .map(|p| p.name.as_str()),
            why: why(&profile.goal, &item.reason),
            current_level: item.current.map(|l| l.get()),
            rule_minutes: step.est_minutes.get(),
            after: graph
                .ancestors(item.skill.id)
                .into_iter()
                .map(|a| a.id)
                .filter(|id| in_gap.contains(id))
                .collect(),
            previous: previous.get(&item.skill.id).copied(),
        })
        .collect();

    Context {
        goal: GoalView {
            kind: profile.goal.kind.as_str(),
            title: &profile.goal.title,
            targets: profile
                .goal
                .targets
                .iter()
                .map(|s| s.name.as_str())
                .collect(),
        },
        years_of_experience: profile.years_experience.get(),
        known_skills: profile
            .skills
            .iter()
            .map(|s| KnownView {
                name: &s.skill.name,
                level: s.level.get(),
                years: s.years.get(),
            })
            .collect(),
        steps,
    }
}

/// Each step of `anchor` (the LLM's previous plan, if any) by skill.
fn previous_steps(anchor: Option<&LearningPath>) -> HashMap<SkillId, PreviousView> {
    anchor
        .into_iter()
        .flat_map(|path| path.steps.iter())
        .zip(1..)
        .map(|(step, position)| {
            let minutes = step.est_minutes.get();
            (step.skill.id, PreviousView { position, minutes })
        })
        .collect()
}

fn why(goal: &Goal, reason: &GapReason) -> String {
    match reason {
        GapReason::Target => "a target skill of the goal".to_owned(),
        GapReason::Foundation { of } => {
            format!("groups the targets {}", goal.target_names(of).join(", "))
        }
        GapReason::Added => "the developer added it".to_owned(),
    }
}

/// Why Claude stopped. Only `EndTurn` means a finished reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    Refusal,
    /// Any other reason, a missing one, or a finished reply with no text.
    #[serde(other)]
    Other,
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EndTurn => "end_turn",
            Self::MaxTokens => "max_tokens",
            Self::Refusal => "refusal",
            Self::Other => "unexpected reply",
        })
    }
}

/// The parts of a Messages API reply that matter here.
#[derive(Deserialize)]
struct MessageReply {
    content: Vec<Block>,
    stop_reason: Option<StopReason>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Block {
    Text {
        text: String,
    },
    /// Thinking and any other block kinds.
    #[serde(other)]
    Other,
}

/// The JSON text of a successful reply.
///
/// # Errors
/// [`AdvisorError::BadJson`] if the body isn't a Messages reply; [`AdvisorError::Incomplete`]
/// if Claude stopped for any reason other than finishing (a refusal, the token cap) or sent
/// no text.
pub(super) fn reply_text(body: &[u8]) -> Result<String, AdvisorError> {
    let reply: MessageReply = serde_json::from_slice(body).map_err(AdvisorError::BadJson)?;
    match reply.stop_reason.unwrap_or(StopReason::Other) {
        StopReason::EndTurn => {}
        other => return Err(AdvisorError::Incomplete(other)),
    }
    reply
        .content
        .into_iter()
        .find_map(|block| match block {
            Block::Text { text } => Some(text),
            Block::Other => None,
        })
        .ok_or(AdvisorError::Incomplete(StopReason::Other))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanReply {
    steps: Vec<StepReply>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepReply {
    skill_id: SkillId,
    minutes: u32,
    rationale: String,
    skip_reason: Option<String>,
}

/// The steps Claude proposed, typed but not yet checked against the gap.
///
/// # Errors
/// [`AdvisorError::BadJson`] if `text` isn't JSON of the schema's shape.
pub(super) fn parse_plan(text: &str) -> Result<Vec<ProposedStep>, AdvisorError> {
    let reply: PlanReply = serde_json::from_str(text).map_err(AdvisorError::BadJson)?;
    Ok(reply
        .steps
        .into_iter()
        .map(|step| ProposedStep {
            skill: step.skill_id,
            minutes: step.minutes,
            rationale: step.rationale,
            skip_reason: step.skip_reason,
        })
        .collect())
}

/// Keeps the prompt's numbers in step with the checker's.
const _: () = assert!(Minutes::MIN == 30 && Minutes::MAX == 6_000 && MAX_TEXT >= 300);
