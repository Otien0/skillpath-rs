//! Checking a plan that an advisor (the LLM) proposes against the gap it was asked about
//! (decision D9). Every rule is a hard constraint: one violation rejects the whole plan,
//! and the caller falls back to the rule plan. The advisor may reorder, re-estimate,
//! explain and flag skips; it can't invent, drop or repeat a skill, or put a skill before
//! one that groups it in the graph.

use std::collections::{HashMap, HashSet};

use thiserror::Error;

use super::{Minutes, PlannedStep, plan::SESSION};
use crate::domain::{
    gap::Gap,
    skill::{Skill, SkillGraph, SkillId},
};

/// The longest rationale or skip reason accepted, in characters.
pub const MAX_TEXT: usize = 400;

/// One step as an advisor proposes it, before it is checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposedStep {
    pub skill: SkillId,
    pub minutes: u32,
    pub rationale: String,
    pub skip_reason: Option<String>,
}

/// Why a proposed plan was rejected. The message names the first problem found.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlanViolation {
    #[error("skill {0} is not in the gap")]
    UnknownSkill(SkillId),
    #[error("{0} appears more than once")]
    Duplicate(String),
    #[error("{0} is missing")]
    Missing(String),
    #[error("{skill} comes before {prerequisite}, which groups it")]
    OutOfOrder { skill: String, prerequisite: String },
    #[error("{skill} gets {minutes} minutes, outside {min} to {max}", min = Minutes::MIN, max = Minutes::MAX)]
    Minutes { skill: String, minutes: u32 },
    #[error("{0} has no rationale")]
    NoRationale(String),
    #[error("{0} has a text over {MAX_TEXT} characters")]
    TooLong(String),
}

/// Turns `proposed` into a plan for `gap`, or rejects it.
///
/// Each step must name a skill in the gap, once, after every graph ancestor that is also
/// in the gap; every gap skill must appear. Minutes must be within [`Minutes`] bounds and
/// are rounded up to whole study sessions. Texts are trimmed; a blank skip reason means
/// "don't skip".
///
/// # Errors
/// Returns the first [`PlanViolation`] found.
pub fn check_plan(
    graph: &SkillGraph,
    gap: &Gap,
    proposed: Vec<ProposedStep>,
) -> Result<Vec<PlannedStep>, PlanViolation> {
    let in_gap: HashMap<SkillId, &Skill> = gap
        .missing
        .iter()
        .map(|item| (item.skill.id, &item.skill))
        .collect();
    let mut placed = HashSet::with_capacity(proposed.len());
    let mut plan = Vec::with_capacity(proposed.len());

    for step in proposed {
        let skill = *in_gap
            .get(&step.skill)
            .ok_or(PlanViolation::UnknownSkill(step.skill))?;
        if !placed.insert(skill.id) {
            return Err(PlanViolation::Duplicate(skill.name.clone()));
        }
        let waiting = graph
            .ancestors(skill.id)
            .into_iter()
            .find(|a| in_gap.contains_key(&a.id) && !placed.contains(&a.id));
        if let Some(prerequisite) = waiting {
            return Err(PlanViolation::OutOfOrder {
                skill: skill.name.clone(),
                prerequisite: prerequisite.name.clone(),
            });
        }
        let minutes = Minutes::try_from(step.minutes).map_err(|_| PlanViolation::Minutes {
            skill: skill.name.clone(),
            minutes: step.minutes,
        })?;
        let rationale = text(&step.rationale, skill)?
            .ok_or_else(|| PlanViolation::NoRationale(skill.name.clone()))?;
        let skip_reason = text(step.skip_reason.as_deref().unwrap_or_default(), skill)?;
        plan.push(PlannedStep {
            skill: skill.clone(),
            est_minutes: Minutes::saturating(minutes.get().div_ceil(SESSION) * SESSION),
            rationale,
            skip_reason,
        });
    }

    match gap.missing.iter().find(|i| !placed.contains(&i.skill.id)) {
        Some(item) => Err(PlanViolation::Missing(item.skill.name.clone())),
        None => Ok(plan),
    }
}

/// `raw` trimmed, or `None` if blank.
fn text(raw: &str, skill: &Skill) -> Result<Option<String>, PlanViolation> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        Ok(None)
    } else if trimmed.chars().count() > MAX_TEXT {
        Err(PlanViolation::TooLong(skill.name.clone()))
    } else {
        Ok(Some(trimmed.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gap::{GapItem, GapReason};

    fn graph() -> SkillGraph {
        SkillGraph::from_json(include_str!("../../../skills.json")).unwrap()
    }

    /// A gap holding the named graph skills, in that order.
    fn gap(graph: &SkillGraph, names: &[&str]) -> Gap {
        Gap {
            missing: names
                .iter()
                .map(|name| GapItem {
                    skill: graph.find_by_name(name).unwrap().clone(),
                    reason: GapReason::Target,
                    current: None,
                })
                .collect(),
            known: Vec::new(),
            removed: Vec::new(),
        }
    }

    fn step(graph: &SkillGraph, name: &str, minutes: u32) -> ProposedStep {
        ProposedStep {
            skill: graph.find_by_name(name).unwrap().id,
            minutes,
            rationale: format!("Learn {name}."),
            skip_reason: None,
        }
    }

    fn names(plan: &[PlannedStep]) -> Vec<&str> {
        plan.iter().map(|s| s.skill.name.as_str()).collect()
    }

    #[test]
    fn a_valid_reordering_is_accepted_and_rounded_to_sessions() {
        let g = graph();
        let gap = gap(&g, &["JavaScript", "Node.js", "Docker"]);
        let mut docker = step(&g, "Docker", 250);
        docker.skip_reason = Some("  You know containers from Go work.  ".to_owned());
        let proposed = vec![docker, step(&g, "JavaScript", 600), step(&g, "Node.js", 30)];

        let plan = check_plan(&g, &gap, proposed).unwrap();

        assert_eq!(names(&plan), ["Docker", "JavaScript", "Node.js"]);
        assert_eq!(
            plan[0].est_minutes.get(),
            270,
            "250 rounds up to 9 sessions"
        );
        assert_eq!(
            plan[0].skip_reason.as_deref(),
            Some("You know containers from Go work.")
        );
        assert_eq!(plan[1].skip_reason, None);
    }

    #[test]
    fn a_skill_outside_the_gap_is_rejected() {
        let g = graph();
        let gap = gap(&g, &["Docker"]);
        let proposed = vec![step(&g, "Docker", 60), step(&g, "Kubernetes", 60)];
        let kubernetes = g.find_by_name("Kubernetes").unwrap().id;
        assert_eq!(
            check_plan(&g, &gap, proposed),
            Err(PlanViolation::UnknownSkill(kubernetes))
        );
    }

    #[test]
    fn a_repeated_skill_is_rejected() {
        let g = graph();
        let gap = gap(&g, &["Docker"]);
        let proposed = vec![step(&g, "Docker", 60), step(&g, "Docker", 90)];
        assert_eq!(
            check_plan(&g, &gap, proposed),
            Err(PlanViolation::Duplicate("Docker".to_owned()))
        );
    }

    #[test]
    fn a_dropped_skill_is_rejected() {
        let g = graph();
        let gap = gap(&g, &["Docker", "Git"]);
        assert_eq!(
            check_plan(&g, &gap, vec![step(&g, "Git", 60)]),
            Err(PlanViolation::Missing("Docker".to_owned()))
        );
    }

    #[test]
    fn a_child_before_its_parent_is_rejected() {
        let g = graph();
        let gap = gap(&g, &["JavaScript", "Node.js"]);
        let proposed = vec![step(&g, "Node.js", 60), step(&g, "JavaScript", 60)];
        assert_eq!(
            check_plan(&g, &gap, proposed),
            Err(PlanViolation::OutOfOrder {
                skill: "Node.js".to_owned(),
                prerequisite: "JavaScript".to_owned(),
            })
        );
    }

    #[test]
    fn a_parent_outside_the_gap_does_not_constrain_the_order() {
        let g = graph();
        let gap = gap(&g, &["Node.js"]);
        assert!(check_plan(&g, &gap, vec![step(&g, "Node.js", 60)]).is_ok());
    }

    #[test]
    fn minutes_out_of_bounds_are_rejected() {
        let g = graph();
        let gap = gap(&g, &["Docker"]);
        for minutes in [0, 29, 6_001] {
            assert_eq!(
                check_plan(&g, &gap, vec![step(&g, "Docker", minutes)]),
                Err(PlanViolation::Minutes {
                    skill: "Docker".to_owned(),
                    minutes
                })
            );
        }
    }

    #[test]
    fn blank_or_overlong_texts_are_rejected() {
        let g = graph();
        let gap = gap(&g, &["Docker"]);
        let mut blank = step(&g, "Docker", 60);
        blank.rationale = "   ".to_owned();
        assert_eq!(
            check_plan(&g, &gap, vec![blank]),
            Err(PlanViolation::NoRationale("Docker".to_owned()))
        );

        let mut long = step(&g, "Docker", 60);
        long.skip_reason = Some("x".repeat(MAX_TEXT + 1));
        assert_eq!(
            check_plan(&g, &gap, vec![long]),
            Err(PlanViolation::TooLong("Docker".to_owned()))
        );
    }

    #[test]
    fn an_empty_gap_takes_an_empty_plan() {
        let g = graph();
        assert_eq!(check_plan(&g, &gap(&g, &[]), Vec::new()), Ok(Vec::new()));
    }
}
