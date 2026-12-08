//! Keeping a replanned path steady (decision D10). An LLM asked twice gives slightly
//! different estimates and wording even when nothing changed, and every such wobble would
//! show as a re-estimate in the diff. A deadband (the dead zone a thermostat uses so it
//! doesn't switch on and off around its set point) separates that noise from real change:
//! a step whose new estimate stays close to the old one keeps the old step as it was.

use std::collections::HashMap;

use super::{LearningPath, PathStep, PlannedStep};
use crate::domain::skill::SkillId;

/// The steps of `previous` that a new LLM plan stays close to: all but those the rules
/// wrote (equal to the rules' own estimate and rationale in `baseline`), whose estimates
/// every request already carries as its baseline. A version saved by a fallback can hold
/// both kinds, so this is decided per step. `None` if no step is left.
pub fn anchor(previous: &LearningPath, baseline: &[PlannedStep]) -> Option<LearningPath> {
    let by_rules: HashMap<SkillId, &PlannedStep> =
        baseline.iter().map(|step| (step.skill.id, step)).collect();
    let steps: Vec<PathStep> = previous
        .steps
        .iter()
        .filter(|step| {
            !by_rules.get(&step.skill.id).is_some_and(|rule| {
                rule.est_minutes == step.est_minutes && rule.rationale == step.rationale
            })
        })
        .cloned()
        .collect();
    (!steps.is_empty()).then(|| LearningPath {
        version: previous.version,
        produced_by: previous.produced_by.clone(),
        steps,
    })
}

/// How far a new estimate may move, in percent of the old one, and still count as noise.
pub const DEADBAND_PERCENT: u32 = 25;

/// `plan` with every step that only drifted from `previous` put back as it was.
///
/// A step is put back (estimate, rationale and skip hint) when `previous` has a step for
/// the same skill, the step still has (or still lacks) a skip hint, and the new estimate
/// is within [`DEADBAND_PERCENT`] of the old one. The order and every other step are
/// kept, so a real change (a new skill, a large re-estimate, a new skip hint) still shows.
pub fn steady(plan: Vec<PlannedStep>, previous: &LearningPath) -> Vec<PlannedStep> {
    let before: HashMap<SkillId, &PathStep> = previous
        .steps
        .iter()
        .map(|step| (step.skill.id, step))
        .collect();
    plan.into_iter()
        .map(|step| match before.get(&step.skill.id) {
            Some(old) if only_drifted(old, &step) => PlannedStep {
                skill: step.skill,
                est_minutes: old.est_minutes,
                rationale: old.rationale.clone(),
                skip_reason: old.skip_reason.clone(),
            },
            _ => step,
        })
        .collect()
}

/// Whether `new` differs from `old` by no more than noise.
fn only_drifted(old: &PathStep, new: &PlannedStep) -> bool {
    let (from, to) = (old.est_minutes.get(), new.est_minutes.get());
    // Both are at most `Minutes::MAX`, so neither product can overflow.
    old.skip_reason.is_some() == new.skip_reason.is_some()
        && from.abs_diff(to) * 100 <= from * DEADBAND_PERCENT
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        path::{Advisor, Minutes, StepStatus, Version},
        skill::{Skill, SkillSource},
    };

    fn skill(id: i64) -> Skill {
        Skill {
            id: SkillId::new(id),
            name: format!("Skill {id}"),
            parent: None,
            source: SkillSource::Graph,
        }
    }

    fn planned(id: i64, minutes: u32, text: &str, skip: Option<&str>) -> PlannedStep {
        PlannedStep {
            skill: skill(id),
            est_minutes: Minutes::try_from(minutes).unwrap(),
            rationale: text.to_owned(),
            skip_reason: skip.map(str::to_owned),
        }
    }

    /// A version made of `steps`, the first one done.
    fn previous(steps: Vec<PlannedStep>) -> LearningPath {
        LearningPath {
            version: Version::FIRST,
            produced_by: Advisor::Llm,
            steps: steps
                .into_iter()
                .enumerate()
                .map(|(i, s)| PathStep {
                    skill: s.skill,
                    est_minutes: s.est_minutes,
                    status: if i == 0 {
                        StepStatus::Done
                    } else {
                        StepStatus::Todo
                    },
                    rationale: s.rationale,
                    skip_reason: s.skip_reason,
                })
                .collect(),
        }
    }

    #[test]
    fn a_step_that_only_drifted_is_put_back_as_it_was() {
        let old = previous(vec![planned(1, 1200, "old words", Some("you know Go"))]);
        // 1,500 is exactly 25% more: still noise.
        let plan = vec![planned(1, 1500, "new words", Some("Go transfers"))];
        assert_eq!(
            steady(plan, &old),
            vec![planned(1, 1200, "old words", Some("you know Go"))]
        );
        let plan = vec![planned(1, 900, "new words", Some("Go transfers"))];
        assert_eq!(steady(plan, &old)[0].est_minutes.get(), 1200);
    }

    #[test]
    fn only_steps_the_rules_did_not_write_anchor_a_replan() {
        let baseline = vec![
            planned(1, 1200, "rule words", None),
            planned(2, 600, "rule words", None),
        ];
        let mixed = previous(vec![
            planned(1, 600, "Claude's words", Some("you know Go")),
            planned(2, 600, "rule words", None),
        ]);
        let kept = anchor(&mixed, &baseline).unwrap();
        assert_eq!(kept.steps.len(), 1, "the rule-written step is no anchor");
        assert_eq!(kept.steps[0].rationale, "Claude's words");
        assert_eq!(kept.version, mixed.version);

        let rules_only = previous(baseline.clone());
        assert_eq!(anchor(&rules_only, &baseline), None);
    }

    #[test]
    fn a_change_beyond_the_band_is_kept() {
        let old = previous(vec![planned(1, 1200, "old", None)]);
        let more = vec![planned(1, 1530, "new", None)];
        assert_eq!(steady(more.clone(), &old), more);
        let less = vec![planned(1, 870, "new", None)];
        assert_eq!(steady(less.clone(), &old), less);
    }

    #[test]
    fn a_skip_hint_that_appears_or_goes_is_a_real_change() {
        let old = previous(vec![
            planned(1, 600, "old", None),
            planned(2, 600, "old", Some("Go")),
        ]);
        let plan = vec![
            planned(1, 600, "new", Some("Go")),
            planned(2, 600, "new", None),
        ];
        assert_eq!(steady(plan.clone(), &old), plan);
    }

    #[test]
    fn new_steps_and_the_new_order_are_left_alone() {
        let old = previous(vec![
            planned(1, 600, "one", None),
            planned(2, 600, "two", None),
        ]);
        let plan = vec![
            planned(3, 300, "three", None),
            planned(2, 630, "two again", None),
            planned(1, 570, "one again", None),
        ];
        assert_eq!(
            steady(plan, &old),
            vec![
                planned(3, 300, "three", None),
                planned(2, 600, "two", None),
                planned(1, 600, "one", None),
            ]
        );
    }
}
