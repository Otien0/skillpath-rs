//! Moving one step of a path (decision D11): what "Challenge the order" proposes and the
//! developer applies. The graph rule still holds: no step may come before a step that
//! groups it. Only a step still to do can move; done and skipped steps are history.

use std::collections::HashMap;

use serde::Deserialize;
use thiserror::Error;

use super::{LearningPath, PlannedStep, StepStatus};
use crate::domain::skill::{SkillGraph, SkillId};

/// Why a move can't be made.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MoveError {
    /// The skill to move, or to move before, has no step on the path.
    #[error("skill {0} has no step on this path")]
    NoStep(SkillId),
    /// The step to move, or the step to move before, is done or skipped: history stays put.
    #[error("{0} is already done or skipped, so it stays where it is")]
    NotTodo(String),
    /// The move would put a step before a step that groups it in the graph.
    #[error("{skill} can't come before {prerequisite}, which groups it")]
    OutOfOrder { skill: String, prerequisite: String },
}

/// A move of one step: `skill` goes right before `before`, or last when `before` is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepMove {
    #[serde(rename = "skill_id")]
    pub skill: SkillId,
    pub before: Option<SkillId>,
}

impl StepMove {
    /// The steps of `path` with this move made, every estimate, rationale and skip hint
    /// kept. Moving a step to where it already is gives the same steps back.
    ///
    /// # Errors
    /// [`MoveError::NoStep`] if `skill` or `before` has no step on `path`;
    /// [`MoveError::NotTodo`] if either step is done or skipped; [`MoveError::OutOfOrder`]
    /// if the move puts a step before one that groups it in `graph`.
    pub fn apply(
        self,
        graph: &SkillGraph,
        path: &LearningPath,
    ) -> Result<Vec<PlannedStep>, MoveError> {
        let from = to_do_step(path, self.skill)?;
        if let Some(before) = self.before {
            to_do_step(path, before)?;
        }
        let mut steps: Vec<PlannedStep> = path.steps.iter().map(PlannedStep::from).collect();
        if self.before == Some(self.skill) {
            return Ok(steps);
        }
        let moving = steps.remove(from);
        let to = match self.before {
            None => steps.len(),
            Some(before) => steps
                .iter()
                .position(|step| step.skill.id == before)
                .ok_or(MoveError::NoStep(before))?,
        };
        steps.insert(to, moving);
        check_order(graph, &steps)?;
        Ok(steps)
    }

    /// Whether this move leaves `path` in the order it already has.
    ///
    /// # Errors
    /// Any [`MoveError`] that [`apply`](Self::apply) returns.
    pub fn changes_nothing(
        self,
        graph: &SkillGraph,
        path: &LearningPath,
    ) -> Result<bool, MoveError> {
        let moved = self.apply(graph, path)?;
        Ok(moved
            .iter()
            .map(|step| step.skill.id)
            .eq(path.steps.iter().map(|step| step.skill.id)))
    }
}

/// The position of `skill`'s step on `path`, which must still be to do.
fn to_do_step(path: &LearningPath, skill: SkillId) -> Result<usize, MoveError> {
    let (at, step) = path
        .steps
        .iter()
        .enumerate()
        .find(|(_, step)| step.skill.id == skill)
        .ok_or(MoveError::NoStep(skill))?;
    if step.status == StepStatus::Todo {
        Ok(at)
    } else {
        Err(MoveError::NotTodo(step.skill.name.clone()))
    }
}

/// Every step after each step that groups it (its graph ancestors on the path).
fn check_order(graph: &SkillGraph, steps: &[PlannedStep]) -> Result<(), MoveError> {
    let at: HashMap<SkillId, usize> = steps
        .iter()
        .enumerate()
        .map(|(i, step)| (step.skill.id, i))
        .collect();
    for (i, step) in steps.iter().enumerate() {
        let later = graph
            .ancestors(step.skill.id)
            .into_iter()
            .find(|ancestor| at.get(&ancestor.id).is_some_and(|&j| j > i));
        if let Some(prerequisite) = later {
            return Err(MoveError::OutOfOrder {
                skill: step.skill.name.clone(),
                prerequisite: prerequisite.name.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::path::{Advisor, Minutes, PathStep, Version};

    fn graph() -> SkillGraph {
        SkillGraph::from_json(include_str!("../../../skills.json")).unwrap()
    }

    /// Docker, SQL, PostgreSQL (grouped under SQL), Redis; the first one done.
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
            produced_by: Advisor::Llm,
            steps,
        }
    }

    fn id(graph: &SkillGraph, name: &str) -> SkillId {
        graph.find_by_name(name).unwrap().id
    }

    fn names(steps: &[PlannedStep]) -> Vec<&str> {
        steps.iter().map(|s| s.skill.name.as_str()).collect()
    }

    #[test]
    fn a_step_moves_before_another_or_to_the_end() {
        let g = graph();
        let p = path(&g);
        let redis_first = StepMove {
            skill: id(&g, "Redis"),
            before: Some(id(&g, "SQL")),
        };
        let steps = redis_first.apply(&g, &p).unwrap();
        assert_eq!(names(&steps), ["Docker", "Redis", "SQL", "PostgreSQL"]);
        assert_eq!(steps[1].rationale, "why Redis", "the step moves whole");

        let sql_last = StepMove {
            skill: id(&g, "PostgreSQL"),
            before: None,
        };
        let steps = sql_last.apply(&g, &p).unwrap();
        assert_eq!(names(&steps), ["Docker", "SQL", "Redis", "PostgreSQL"]);
    }

    #[test]
    fn no_step_may_move_before_the_step_that_groups_it() {
        let g = graph();
        let p = path(&g);
        let child_first = StepMove {
            skill: id(&g, "PostgreSQL"),
            before: Some(id(&g, "SQL")),
        };
        let parent_last = StepMove {
            skill: id(&g, "SQL"),
            before: None,
        };
        let expected = MoveError::OutOfOrder {
            skill: "PostgreSQL".to_owned(),
            prerequisite: "SQL".to_owned(),
        };
        assert_eq!(child_first.apply(&g, &p), Err(expected.clone()));
        assert_eq!(parent_last.apply(&g, &p), Err(expected));
    }

    #[test]
    fn only_a_step_still_to_do_moves_and_both_steps_must_exist() {
        let g = graph();
        let p = path(&g);
        let done = StepMove {
            skill: id(&g, "Docker"),
            before: None,
        };
        assert_eq!(
            done.apply(&g, &p),
            Err(MoveError::NotTodo("Docker".to_owned()))
        );
        let kubernetes = id(&g, "Kubernetes");
        let missing = StepMove {
            skill: kubernetes,
            before: None,
        };
        assert_eq!(missing.apply(&g, &p), Err(MoveError::NoStep(kubernetes)));
        let bad_target = StepMove {
            skill: id(&g, "Redis"),
            before: Some(kubernetes),
        };
        assert_eq!(bad_target.apply(&g, &p), Err(MoveError::NoStep(kubernetes)));
    }

    #[test]
    fn no_step_may_move_before_a_step_that_is_done() {
        let g = graph();
        let p = path(&g);
        let before_done = StepMove {
            skill: id(&g, "Redis"),
            before: Some(id(&g, "Docker")),
        };
        assert_eq!(
            before_done.apply(&g, &p),
            Err(MoveError::NotTodo("Docker".to_owned()))
        );
    }

    #[test]
    fn a_move_to_where_the_step_is_changes_nothing() {
        let g = graph();
        let p = path(&g);
        let unchanged = names(
            &StepMove {
                skill: id(&g, "Redis"),
                before: None,
            }
            .apply(&g, &p)
            .unwrap(),
        )
        .join(",");
        assert_eq!(unchanged, "Docker,SQL,PostgreSQL,Redis");
        let onto_itself = StepMove {
            skill: id(&g, "SQL"),
            before: Some(id(&g, "SQL")),
        };
        assert_eq!(onto_itself.changes_nothing(&g, &p), Ok(true));
        let already_next = StepMove {
            skill: id(&g, "SQL"),
            before: Some(id(&g, "PostgreSQL")),
        };
        assert_eq!(already_next.changes_nothing(&g, &p), Ok(true));
        let real = StepMove {
            skill: id(&g, "Redis"),
            before: Some(id(&g, "SQL")),
        };
        assert_eq!(real.changes_nothing(&g, &p), Ok(false));
        assert_eq!(
            names(&onto_itself.apply(&g, &p).unwrap()).join(","),
            unchanged
        );
    }
}
