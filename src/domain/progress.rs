//! Progress on a learning path: totals, the next step, history, and what changed.

use std::{fmt, str::FromStr};

use thiserror::Error;

use serde::Serialize;

use super::{
    path::{LearningPath, PathDiff, PathStep, StepStatus, Version},
    skill::{Skill, UnknownVariant},
};

/// What happened, as recorded in `progress_events`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProgressKind {
    Done,
    Undone,
    Skipped,
    PathChanged,
}

impl ProgressKind {
    /// The name stored in the database.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Undone => "undone",
            Self::Skipped => "skipped",
            Self::PathChanged => "path_changed",
        }
    }
}

impl From<StepStatus> for ProgressKind {
    /// The event for setting a step to `status`; going back to `Todo` is an undo.
    fn from(status: StepStatus) -> Self {
        match status {
            StepStatus::Todo => Self::Undone,
            StepStatus::Done => Self::Done,
            StepStatus::Skipped => Self::Skipped,
        }
    }
}

impl fmt::Display for ProgressKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ProgressKind {
    type Err = UnknownVariant;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "done" => Ok(Self::Done),
            "undone" => Ok(Self::Undone),
            "skipped" => Ok(Self::Skipped),
            "path_changed" => Ok(Self::PathChanged),
            other => Err(UnknownVariant {
                kind: "progress kind",
                value: other.to_owned(),
                expected: "done, undone, skipped or path_changed",
            }),
        }
    }
}

/// A stored time that is not a UTC timestamp of the form `YYYY-MM-DDTHH:MM:SSZ`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("not a UTC timestamp: {0:?}")]
pub struct BadTimestamp(String);

/// A UTC time as SQLite's `strftime('%Y-%m-%dT%H:%M:%SZ')` writes it
/// (`YYYY-MM-DDTHH:MM:SSZ`). Kept as text: the app only shows and orders it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Timestamp(String);

impl Timestamp {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Timestamp {
    type Error = BadTimestamp;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        // Digits everywhere except the fixed separators.
        const SHAPE: &[u8; 20] = b"0000-00-00T00:00:00Z";
        let fits = value.len() == SHAPE.len()
            && value.bytes().zip(SHAPE).all(|(byte, &want)| {
                if want == b'0' {
                    byte.is_ascii_digit()
                } else {
                    byte == want
                }
            });
        if fits {
            Ok(Self(value))
        } else {
            Err(BadTimestamp(value))
        }
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One recorded event: a step's status changed, or a new path version was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProgressEvent {
    pub kind: ProgressKind,
    pub version: Version,
    /// The step's skill; `None` for `PathChanged`.
    pub skill: Option<Skill>,
    pub at: Timestamp,
}

/// Totals for one path. Skipped steps count toward neither the time nor the steps left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub steps: usize,
    pub done_steps: usize,
    pub skipped_steps: usize,
    pub total_minutes: u32,
    pub done_minutes: u32,
    pub remaining_minutes: u32,
    /// Share of the planned time already done, 0 to 100.
    pub percent: u32,
}

impl From<&LearningPath> for Progress {
    fn from(path: &LearningPath) -> Self {
        let count = |status| path.steps.iter().filter(|s| s.status == status).count();
        let minutes = |status| -> u32 {
            path.steps
                .iter()
                .filter(|s| s.status == status)
                .map(|s| s.est_minutes.get())
                .sum()
        };
        let done_minutes = minutes(StepStatus::Done);
        let remaining_minutes = minutes(StepStatus::Todo);
        let total_minutes = done_minutes + remaining_minutes;
        Self {
            steps: path.steps.len(),
            done_steps: count(StepStatus::Done),
            skipped_steps: count(StepStatus::Skipped),
            total_minutes,
            done_minutes,
            remaining_minutes,
            percent: (done_minutes * 100).checked_div(total_minutes).unwrap_or(0),
        }
    }
}

/// Everything a reader needs about a profile's current path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PathReport {
    pub path: LearningPath,
    pub next: Option<PathStep>,
    pub progress: Progress,
    /// What changed from the previous version; `None` for version 1.
    pub changes: Option<PathDiff>,
    /// Recent events, newest first.
    pub history: Vec<ProgressEvent>,
}

impl PathReport {
    /// The report for `path`, compared with `previous` (the version before it, if any).
    pub fn new(
        path: LearningPath,
        previous: Option<&LearningPath>,
        history: Vec<ProgressEvent>,
    ) -> Self {
        Self {
            next: path.next_step().cloned(),
            progress: Progress::from(&path),
            changes: previous.map(|old| PathDiff::between(old, &path)),
            path,
            history,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::domain::{
        path::{Advisor, Minutes, PlannedStep},
        skill::{Skill, SkillId, SkillSource},
    };

    fn step(id: i64, minutes: u32) -> PlannedStep {
        PlannedStep {
            skill: Skill {
                id: SkillId::new(id),
                name: format!("skill {id}"),
                parent: None,
                source: SkillSource::Graph,
            },
            est_minutes: Minutes::try_from(minutes).unwrap(),
            rationale: String::new(),
            skip_reason: None,
        }
    }

    fn path() -> LearningPath {
        let plan = vec![step(1, 600), step(2, 300), step(3, 100)];
        LearningPath::next_version(None, plan, Advisor::RULES, &HashMap::new()).unwrap()
    }

    #[test]
    fn progress_counts_done_time_and_ignores_skipped_steps() {
        let mut path = path();
        path.steps[0].status = StepStatus::Done;
        path.steps[2].status = StepStatus::Skipped;
        let progress = Progress::from(&path);
        assert_eq!(progress.done_steps, 1);
        assert_eq!(progress.skipped_steps, 1);
        assert_eq!(progress.total_minutes, 900);
        assert_eq!(progress.remaining_minutes, 300);
        assert_eq!(progress.percent, 66);
    }

    #[test]
    fn an_empty_path_is_zero_percent_done() {
        let path =
            LearningPath::next_version(None, vec![], Advisor::RULES, &HashMap::new()).unwrap();
        assert_eq!(Progress::from(&path).percent, 0);
        assert_eq!(PathReport::new(path, None, vec![]).next, None);
    }

    #[test]
    fn the_report_names_the_next_step_and_the_changes() {
        let mut v1 = path();
        v1.steps[0].status = StepStatus::Done;
        let v2 = LearningPath::next_version(
            Some(&v1),
            vec![step(1, 600)],
            Advisor::RULES,
            &v1.statuses(),
        )
        .unwrap();
        let report = PathReport::new(v2, Some(&v1), vec![]);
        assert_eq!(report.next, None, "the only step left is done");
        let changes = report.changes.unwrap();
        assert_eq!(changes.removed.len(), 2);
        assert_eq!(changes.from_version, Version::FIRST);
    }

    #[test]
    fn timestamps_must_be_utc_iso_8601() {
        // Shape only: the store reads what SQLite wrote, so no calendar check is needed.
        let ok = Timestamp::try_from("0000-00-00T00:00:00Z".to_owned()).unwrap();
        assert_eq!(ok.as_str(), "0000-00-00T00:00:00Z");
        for bad in [
            "0000-00-00 00:00:00",
            "0000-00-00T00:00:00+01:00",
            "yesterday",
            "",
        ] {
            assert!(
                Timestamp::try_from(bad.to_owned()).is_err(),
                "{bad:?} accepted"
            );
        }
    }

    #[test]
    fn kinds_follow_the_new_status_and_round_trip() {
        assert_eq!(ProgressKind::from(StepStatus::Todo), ProgressKind::Undone);
        for kind in [ProgressKind::Done, ProgressKind::PathChanged] {
            assert_eq!(kind.as_str().parse::<ProgressKind>().unwrap(), kind);
        }
    }
}
