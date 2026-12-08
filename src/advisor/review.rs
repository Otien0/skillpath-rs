//! "Challenge the order" (decision D11): an advisor argues about the order of a path. The
//! LLM either defends the current order or argues for one move, which is checked like
//! any move ([`StepMove::apply`]) before the developer sees it. The rules always defend
//! the order: it is theirs, or a valid one they can't improve on.

use serde::Serialize;
use thiserror::Error;

use crate::domain::{
    path::{Advisor, LearningPath, MAX_TEXT, MoveError, StepMove},
    profile::Profile,
    skill::{Skill, SkillGraph, SkillId},
};

/// What a review looks at: the developer and their current path.
#[derive(Debug, Clone, Copy)]
pub struct ReviewRequest<'a> {
    pub graph: &'a SkillGraph,
    pub profile: &'a Profile,
    pub path: &'a LearningPath,
}

/// The fewest steps still to do that leave an order to argue about.
pub const MIN_STEPS_TO_REVIEW: usize = 2;

/// Whether `path` has an order worth arguing about (two or more steps still to do).
pub fn worth_reviewing(path: &LearningPath) -> bool {
    path.steps_to_do() >= MIN_STEPS_TO_REVIEW
}

/// An argument about the order of a path, with at most one proposed move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Review {
    /// Addressed to the developer: why the order works, or why the move beats it.
    pub argument: String,
    /// The move argued for, already checked against the path; `None` defends the order.
    pub proposal: Option<Proposal>,
    pub produced_by: Advisor,
}

/// A checked move: `skill` right before `before`, or last when `before` is `None`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Proposal {
    pub skill: Skill,
    pub before: Option<Skill>,
}

/// The move to send back when the developer accepts the proposal.
impl From<&Proposal> for StepMove {
    fn from(proposal: &Proposal) -> Self {
        Self {
            skill: proposal.skill.id,
            before: proposal.before.as_ref().map(|skill| skill.id),
        }
    }
}

/// Why an LLM review was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReviewViolation {
    #[error("the argument is blank or over {MAX_TEXT} characters")]
    Argument,
    #[error("it proposed a move without naming the step")]
    NoStep,
    #[error("it proposed a move that changes nothing")]
    NoChange,
    #[error(transparent)]
    Move(#[from] MoveError),
}

impl Review {
    /// The rules' review of `request.path`, with an optional fallback reason.
    pub fn rules(request: &ReviewRequest<'_>, reason: Option<String>) -> Self {
        let argument = if worth_reviewing(request.path) {
            "Keep this order. Every step comes after the skills that group it, and the rest \
             follows your goal's priority, so the rules see no move that gets you there sooner."
        } else {
            "Fewer than two steps are left to do, so there is no order to argue about."
        };
        Self {
            argument: argument.to_owned(),
            proposal: None,
            produced_by: Advisor::Rules { reason },
        }
    }

    /// An LLM review: `argument`, and `step_move` if it argues for one, checked against
    /// `request.path`.
    ///
    /// # Errors
    /// A [`ReviewViolation`] if the argument is blank or too long, or the move is invalid.
    pub fn checked(
        request: &ReviewRequest<'_>,
        argument: &str,
        step_move: Option<StepMove>,
    ) -> Result<Self, ReviewViolation> {
        let argument = argument.trim();
        if argument.is_empty() || argument.chars().count() > MAX_TEXT {
            return Err(ReviewViolation::Argument);
        }
        let proposal = match step_move {
            None => None,
            Some(step_move) => {
                if step_move.changes_nothing(request.graph, request.path)? {
                    return Err(ReviewViolation::NoChange);
                }
                Some(Proposal {
                    skill: step_skill(request.path, step_move.skill)?,
                    before: step_move
                        .before
                        .map(|before| step_skill(request.path, before))
                        .transpose()?,
                })
            }
        };
        Ok(Self {
            argument: argument.to_owned(),
            proposal,
            produced_by: Advisor::Llm,
        })
    }
}

fn step_skill(path: &LearningPath, id: SkillId) -> Result<Skill, MoveError> {
    path.steps
        .iter()
        .find(|step| step.skill.id == id)
        .map(|step| step.skill.clone())
        .ok_or(MoveError::NoStep(id))
}
