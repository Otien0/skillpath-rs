//! Learning paths: ordered steps with time estimates, versioned, with per-step progress
//! (decision D8).
//!
//! A path is never edited into a different plan: a new plan becomes version N+1, and step
//! statuses carry over by skill (from any earlier version, so progress on a skill that left
//! the path and came back is kept). Only the statuses of the latest version change.

mod check;
mod diff;
mod plan;
mod reorder;
mod steady;

use std::{collections::HashMap, fmt, str::FromStr};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use check::{MAX_TEXT, PlanViolation, ProposedStep, check_plan};
pub use diff::{PathDiff, Reestimate};
pub use plan::{estimate, prerequisite_order, rule_plan, rule_replan};
pub use reorder::{MoveError, StepMove};
pub use steady::{DEADBAND_PERCENT, anchor, steady};

use super::skill::{Skill, SkillId, UnknownVariant};

/// A value a path can't hold.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PathError {
    #[error("an estimate must be {min} to {max} minutes, got {0}", min = Minutes::MIN, max = Minutes::MAX)]
    MinutesOutOfRange(u32),
    #[error("version must be 1 or more, got {0}")]
    BadVersion(i64),
}

/// Minutes of focused study for one step: 30 (one session) to 6,000 (100 hours).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Minutes(u32);

impl Minutes {
    pub const MIN: u32 = 30;
    pub const MAX: u32 = 6_000;

    /// `raw` clamped into the allowed range.
    pub const fn saturating(raw: u32) -> Self {
        if raw < Self::MIN {
            Self(Self::MIN)
        } else if raw > Self::MAX {
            Self(Self::MAX)
        } else {
            Self(raw)
        }
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl TryFrom<u32> for Minutes {
    type Error = PathError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if (Self::MIN..=Self::MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(PathError::MinutesOutOfRange(value))
        }
    }
}

impl From<Minutes> for u32 {
    fn from(minutes: Minutes) -> Self {
        minutes.0
    }
}

/// A path's version number: 1 for the first path of a profile, then 2, 3, ...
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Version(u32);

impl Version {
    pub const FIRST: Self = Self(1);

    pub const fn get(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

impl TryFrom<i64> for Version {
    type Error = PathError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        u32::try_from(value)
            .ok()
            .filter(|&v| v >= 1)
            .map(Self)
            .ok_or(PathError::BadVersion(value))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Where a step stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepStatus {
    #[default]
    Todo,
    Done,
    Skipped,
}

impl StepStatus {
    /// The lowercase name used in the database, in JSON and in forms.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Done => "done",
            Self::Skipped => "skipped",
        }
    }
}

impl fmt::Display for StepStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for StepStatus {
    type Err = UnknownVariant;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "todo" => Ok(Self::Todo),
            "done" => Ok(Self::Done),
            "skipped" => Ok(Self::Skipped),
            other => Err(UnknownVariant {
                kind: "step status",
                value: other.to_owned(),
                expected: "todo, done or skipped",
            }),
        }
    }
}

/// A request to set one step's status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepUpdate {
    pub status: StepStatus,
}

/// Who produced a path: the LLM, or the deterministic rules (with the reason, when the
/// rules stood in for a failed LLM call).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Advisor {
    Llm,
    Rules { reason: Option<String> },
}

impl Advisor {
    /// The rules, chosen directly rather than as a fallback.
    pub const RULES: Self = Self::Rules { reason: None };

    /// Rebuilds an advisor from its stored name (`paths.advisor`) and fallback reason.
    ///
    /// # Errors
    /// Returns [`UnknownVariant`] for a name other than `llm` or `rules`.
    pub fn from_stored(name: &str, reason: Option<String>) -> Result<Self, UnknownVariant> {
        match name {
            "llm" => Ok(Self::Llm),
            "rules" => Ok(Self::Rules { reason }),
            other => Err(UnknownVariant {
                kind: "advisor",
                value: other.to_owned(),
                expected: "llm or rules",
            }),
        }
    }

    /// The name stored in `paths.advisor`.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Llm => "llm",
            Self::Rules { .. } => "rules",
        }
    }

    /// The fallback reason, if the rules stood in for the LLM.
    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Llm => None,
            Self::Rules { reason } => reason.as_deref(),
        }
    }
}

/// A step as an advisor plans it, before it has a status. `skip_reason` is set when the
/// advisor thinks the developer can skip or skim the step, and says why; skipping stays
/// the developer's call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlannedStep {
    pub skill: Skill,
    pub est_minutes: Minutes,
    pub rationale: String,
    pub skip_reason: Option<String>,
}

impl From<&PathStep> for PlannedStep {
    /// The step as planned, without its status.
    fn from(step: &PathStep) -> Self {
        Self {
            skill: step.skill.clone(),
            est_minutes: step.est_minutes,
            rationale: step.rationale.clone(),
            skip_reason: step.skip_reason.clone(),
        }
    }
}

/// One step of a stored path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PathStep {
    pub skill: Skill,
    pub est_minutes: Minutes,
    pub status: StepStatus,
    pub rationale: String,
    pub skip_reason: Option<String>,
}

/// One version of a profile's learning path. Steps are in learning order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LearningPath {
    pub version: Version,
    pub produced_by: Advisor,
    pub steps: Vec<PathStep>,
}

impl LearningPath {
    /// The version that replaces `previous` with `plan`, or `None` if nothing would change:
    /// the same steps in the same order with the same estimates, rationales and skip hints,
    /// from the same advisor or from the rules. So a fallback that keeps every step saves
    /// nothing (not a copy whose only news is its badge), while Claude planning the same
    /// steps after a fallback does save a version, and the badge says Claude again.
    /// Each step takes its status from `remembered` (the last status of each skill in any
    /// earlier version); a skill never seen before starts as `Todo`.
    pub fn next_version(
        previous: Option<&Self>,
        plan: Vec<PlannedStep>,
        produced_by: Advisor,
        remembered: &HashMap<SkillId, StepStatus>,
    ) -> Option<Self> {
        let same_or_fallback =
            |p: &Self| p.produced_by == produced_by || produced_by != Advisor::Llm;
        if previous.is_some_and(|p| p.has_plan(&plan) && same_or_fallback(p)) {
            return None;
        }
        let steps = plan
            .into_iter()
            .map(|step| PathStep {
                status: remembered.get(&step.skill.id).copied().unwrap_or_default(),
                skill: step.skill,
                est_minutes: step.est_minutes,
                rationale: step.rationale,
                skip_reason: step.skip_reason,
            })
            .collect();
        Some(Self {
            version: previous.map_or(Version::FIRST, |p| p.version.next()),
            produced_by,
            steps,
        })
    }

    fn has_plan(&self, plan: &[PlannedStep]) -> bool {
        self.steps.len() == plan.len()
            && self.steps.iter().zip(plan).all(|(step, planned)| {
                step.skill.id == planned.skill.id
                    && step.est_minutes == planned.est_minutes
                    && step.rationale == planned.rationale
                    && step.skip_reason == planned.skip_reason
            })
    }

    /// How many steps are still to do.
    pub fn steps_to_do(&self) -> usize {
        self.steps
            .iter()
            .filter(|step| step.status == StepStatus::Todo)
            .count()
    }

    /// The first step still to do.
    pub fn next_step(&self) -> Option<&PathStep> {
        self.steps.iter().find(|s| s.status == StepStatus::Todo)
    }

    /// Each step's skill with its status: what a later version should remember.
    pub fn statuses(&self) -> HashMap<SkillId, StepStatus> {
        self.steps.iter().map(|s| (s.skill.id, s.status)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::skill::SkillSource;

    pub(super) fn skill(id: i64, name: &str) -> Skill {
        Skill {
            id: SkillId::new(id),
            name: name.to_owned(),
            parent: None,
            source: SkillSource::Graph,
        }
    }

    pub(super) fn planned(id: i64, name: &str, minutes: u32) -> PlannedStep {
        PlannedStep {
            skill: skill(id, name),
            est_minutes: Minutes::try_from(minutes).unwrap(),
            rationale: format!("learn {name}"),
            skip_reason: None,
        }
    }

    #[test]
    fn minutes_and_versions_reject_values_out_of_range() {
        assert_eq!(Minutes::try_from(29), Err(PathError::MinutesOutOfRange(29)));
        assert_eq!(Minutes::saturating(10).get(), Minutes::MIN);
        assert_eq!(Minutes::saturating(9_999).get(), Minutes::MAX);
        assert_eq!(Version::try_from(0), Err(PathError::BadVersion(0)));
        assert_eq!(Version::try_from(2).unwrap().get(), 2);
    }

    #[test]
    fn the_first_version_starts_all_todo() {
        let plan = vec![planned(1, "SQL", 600), planned(2, "PostgreSQL", 300)];
        let path = LearningPath::next_version(None, plan, Advisor::RULES, &HashMap::new()).unwrap();
        assert_eq!(path.version, Version::FIRST);
        assert!(path.steps.iter().all(|s| s.status == StepStatus::Todo));
        assert_eq!(path.next_step().unwrap().skill.name, "SQL");
    }

    #[test]
    fn the_same_plan_makes_no_new_version() {
        let plan = vec![planned(1, "SQL", 600)];
        let none = HashMap::new();
        let v1 = LearningPath::next_version(None, plan.clone(), Advisor::RULES, &none).unwrap();
        let same = LearningPath::next_version(Some(&v1), plan.clone(), Advisor::RULES, &none);
        assert_eq!(same, None);
        let fallback = Advisor::Rules {
            reason: Some("Claude timed out".to_owned()),
        };
        let by_llm = LearningPath::next_version(Some(&v1), plan.clone(), Advisor::Llm, &none)
            .expect("Claude's plan replaces a rule plan, even with the same steps");
        let copy = LearningPath::next_version(Some(&by_llm), plan.clone(), fallback, &none);
        assert_eq!(copy, None, "a fallback that keeps every step saves nothing");
        let longer = vec![planned(1, "SQL", 900)];
        let v2 = LearningPath::next_version(Some(&v1), longer, Advisor::Llm, &none).unwrap();
        assert_eq!(v2.version.get(), 2);
    }

    #[test]
    fn a_new_version_carries_statuses_over_by_skill() {
        let plan = vec![planned(1, "SQL", 600), planned(2, "PostgreSQL", 300)];
        let mut v1 =
            LearningPath::next_version(None, plan, Advisor::RULES, &HashMap::new()).unwrap();
        v1.steps[0].status = StepStatus::Done;
        let plan = vec![planned(3, "Docker", 600), planned(1, "SQL", 600)];
        let v2 =
            LearningPath::next_version(Some(&v1), plan, Advisor::RULES, &v1.statuses()).unwrap();
        assert_eq!(v2.version.get(), 2);
        assert_eq!(v2.steps[0].status, StepStatus::Todo);
        assert_eq!(v2.steps[1].status, StepStatus::Done);
        assert_eq!(v2.next_step().unwrap().skill.name, "Docker");
    }

    #[test]
    fn statuses_round_trip_through_text() {
        for status in [StepStatus::Todo, StepStatus::Done, StepStatus::Skipped] {
            assert_eq!(status.as_str().parse::<StepStatus>().unwrap(), status);
        }
        assert!("finished".parse::<StepStatus>().is_err());
    }

    #[test]
    fn advisors_serialize_with_a_kind_tag() {
        let json = serde_json::to_value(Advisor::RULES).unwrap();
        assert_eq!(json, serde_json::json!({"kind": "rules", "reason": null}));
        assert_eq!(Advisor::Llm.as_str(), "llm");
        let fallback = Advisor::from_stored("rules", Some("timeout".to_owned())).unwrap();
        assert_eq!(fallback.reason(), Some("timeout"));
        assert!(Advisor::from_stored("oracle", None).is_err());
    }
}
