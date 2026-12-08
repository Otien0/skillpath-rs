//! Daily practice (decision D10): short study sessions logged against the path, with the
//! day's focus, the streak, and a way back after missed days.
//!
//! Two findings shape the rules. Missing one opportunity does not undo a habit that is
//! forming; what hurts is missing often (Lally et al., 2010, "How are habits formed").
//! And practice spread over many sessions is remembered better than the same time in one
//! block (Cepeda et al., 2006, "Distributed practice in verbal recall tasks"). So the
//! daily target never grows to make up for a missed day: after a gap the message is
//! about coming back, not catching up.

mod day;

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use day::{BadDay, Day};

use super::{
    path::{LearningPath, Minutes, StepStatus},
    skill::{Skill, SkillId},
};

/// Minutes logged for one session: 5 to 240.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct StudyMinutes(u32);

impl StudyMinutes {
    /// The shortest session worth logging.
    pub const MIN: u32 = 5;
    /// The longest session one log may hold (four hours).
    pub const MAX: u32 = 240;
    /// The default daily target: a session that fits before the morning standup.
    pub const DAILY: Self = Self(20);

    /// The minutes as a number.
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// Session minutes outside 5 to 240.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a session must be {min} to {max} minutes, got {0}", min = StudyMinutes::MIN, max = StudyMinutes::MAX)]
pub struct BadStudyMinutes(pub u32);

impl TryFrom<u32> for StudyMinutes {
    type Error = BadStudyMinutes;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if (Self::MIN..=Self::MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(BadStudyMinutes(value))
        }
    }
}

impl From<StudyMinutes> for u32 {
    fn from(minutes: StudyMinutes) -> Self {
        minutes.0
    }
}

/// A request to log a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSession {
    pub minutes: StudyMinutes,
}

/// Time studied on one day, logged against the step that was next on the path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct StudySession {
    /// The UTC day the session was logged.
    pub day: Day,
    /// The skill of the step that was next when it was logged.
    pub skill: SkillId,
    pub minutes: StudyMinutes,
}

/// A session was logged on a path with no step left to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("every step is done or skipped, so there is no step to log time against")]
pub struct NothingToStudy;

impl StudySession {
    /// A session of `minutes` on `day`, against the step that is next on `path`.
    ///
    /// # Errors
    /// [`NothingToStudy`] if every step of `path` is done or skipped.
    pub fn on_next_step(
        path: &LearningPath,
        day: Day,
        minutes: StudyMinutes,
    ) -> Result<Self, NothingToStudy> {
        let next = path.next_step().ok_or(NothingToStudy)?;
        Ok(Self {
            day,
            skill: next.skill.id,
            minutes,
        })
    }
}

/// Where the developer stands in their daily rhythm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Rhythm {
    /// No session logged yet.
    FirstDay,
    /// Practiced today, or yesterday (so today continues the streak).
    OnTrack,
    /// Yesterday was missed: one miss is harmless, so today's session is the one to keep.
    MissedOne,
    /// Away for `days_away` days: start again at the usual size, nothing to catch up on.
    WelcomeBack { days_away: u32 },
}

/// The step to study today and the time already put into it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Focus {
    pub skill: Skill,
    pub est_minutes: Minutes,
    /// Every session logged on this skill, on any version of the path.
    pub logged_minutes: u32,
    /// The logged time has reached the estimate: a hint to mark the step done.
    pub reached_estimate: bool,
}

/// Today's plan for one developer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Today {
    /// The UTC day this plan is for.
    pub day: Day,
    /// The daily target.
    pub daily_minutes: StudyMinutes,
    /// The first step still to do; `None` once every step is done or skipped.
    pub focus: Option<Focus>,
    /// Minutes logged on `day`, on any step.
    pub logged_today: u32,
    /// Minutes still to log today to reach the daily target; 0 once it is reached.
    pub left_today: u32,
    /// Where the developer stands: a first day, on track, one missed day, or a return.
    pub rhythm: Rhythm,
    /// Days in a row with a session, ending today or yesterday.
    pub streak: u32,
    /// Study days the remaining steps need at the daily target.
    pub days_to_finish: u32,
}

impl Today {
    /// Today's plan for `path`, given every session logged so far and today's date.
    ///
    /// Time logged on a step counts against its estimate, so a half-studied step needs only
    /// its other half. The daily target stays `daily` whatever happened before.
    pub fn new(
        path: &LearningPath,
        sessions: &[StudySession],
        day: Day,
        daily: StudyMinutes,
    ) -> Self {
        let mut per_skill: HashMap<SkillId, u32> = HashMap::new();
        for session in sessions {
            *per_skill.entry(session.skill).or_default() += session.minutes.get();
        }
        let logged = |skill: SkillId| per_skill.get(&skill).copied().unwrap_or(0);

        let focus = path.next_step().map(|step| {
            let logged_minutes = logged(step.skill.id);
            Focus {
                skill: step.skill.clone(),
                est_minutes: step.est_minutes,
                logged_minutes,
                reached_estimate: logged_minutes >= step.est_minutes.get(),
            }
        });
        let remaining: u32 = path
            .steps
            .iter()
            .filter(|step| step.status == StepStatus::Todo)
            .map(|step| step.est_minutes.get().saturating_sub(logged(step.skill.id)))
            .sum();
        let logged_today = sessions
            .iter()
            .filter(|s| s.day == day)
            .map(|s| s.minutes.get())
            .sum();
        let days: BTreeSet<Day> = sessions.iter().map(|s| s.day).collect();

        Self {
            day,
            daily_minutes: daily,
            focus,
            logged_today,
            left_today: daily.get().saturating_sub(logged_today),
            rhythm: rhythm(days.last().copied(), day),
            streak: streak(&days, day),
            days_to_finish: remaining.div_ceil(daily.get()),
        }
    }
}

/// The rhythm on `day`, given the last day with a session.
fn rhythm(last: Option<Day>, day: Day) -> Rhythm {
    let Some(last) = last else {
        return Rhythm::FirstDay;
    };
    match day.days_since(last) {
        // A session dated after today (a clock change) still counts as recent.
        ..=1 => Rhythm::OnTrack,
        2 => Rhythm::MissedOne,
        gap => Rhythm::WelcomeBack {
            days_away: u32::try_from(gap - 1).unwrap_or(u32::MAX),
        },
    }
}

/// Consecutive days with a session, counting back from `day` (or from yesterday, when
/// today has no session yet: the streak is still alive until today ends).
fn streak(days: &BTreeSet<Day>, day: Day) -> u32 {
    let start = if days.contains(&day) {
        day
    } else {
        day.previous()
    };
    let mut count = 0;
    let mut at = start;
    while days.contains(&at) {
        count += 1;
        at = at.previous();
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::path::{Advisor, PathStep, Version};
    use crate::domain::skill::SkillSource;

    fn step(id: i64, minutes: u32, status: StepStatus) -> PathStep {
        PathStep {
            skill: Skill {
                id: SkillId::new(id),
                name: format!("Skill {id}"),
                parent: None,
                source: SkillSource::Graph,
            },
            est_minutes: Minutes::try_from(minutes).unwrap(),
            status,
            rationale: "why".to_owned(),
            skip_reason: None,
        }
    }

    /// Skill 1 done (60 min), skill 2 to do (90 min), skill 3 to do (120 min).
    fn path() -> LearningPath {
        LearningPath {
            version: Version::FIRST,
            produced_by: Advisor::RULES,
            steps: vec![
                step(1, 60, StepStatus::Done),
                step(2, 90, StepStatus::Todo),
                step(3, 120, StepStatus::Todo),
            ],
        }
    }

    /// "Today" in these tests; `day(-1)` is yesterday.
    fn day(offset: i64) -> Day {
        Day::from_unix_days(20_000 + offset)
    }

    fn session(offset: i64, skill: i64, minutes: u32) -> StudySession {
        StudySession {
            day: day(offset),
            skill: SkillId::new(skill),
            minutes: StudyMinutes::try_from(minutes).unwrap(),
        }
    }

    fn plan(sessions: &[StudySession]) -> Today {
        Today::new(&path(), sessions, day(0), StudyMinutes::DAILY)
    }

    #[test]
    fn a_first_day_focuses_on_the_next_step_and_forecasts_the_rest() {
        let today = plan(&[]);
        assert_eq!(today.rhythm, Rhythm::FirstDay);
        assert_eq!(today.streak, 0);
        let focus = today.focus.unwrap();
        assert_eq!(focus.skill.id, SkillId::new(2));
        assert_eq!((focus.logged_minutes, focus.reached_estimate), (0, false));
        assert_eq!((today.logged_today, today.left_today), (0, 20));
        assert_eq!(today.days_to_finish, 11, "210 minutes at 20 a day");
    }

    #[test]
    fn logged_time_counts_against_the_step_and_the_day() {
        let sessions = [session(-1, 2, 60), session(0, 2, 30)];
        let today = plan(&sessions);
        let focus = today.focus.unwrap();
        assert_eq!(focus.logged_minutes, 90);
        assert!(focus.reached_estimate);
        assert_eq!((today.logged_today, today.left_today), (30, 0));
        assert_eq!(
            today.days_to_finish, 6,
            "only the 120 minutes of skill 3 are left"
        );
        assert_eq!((today.rhythm, today.streak), (Rhythm::OnTrack, 2));
    }

    #[test]
    fn the_streak_survives_until_today_ends() {
        let sessions = [session(-2, 2, 20), session(-1, 2, 20)];
        let today = plan(&sessions);
        assert_eq!((today.rhythm, today.streak), (Rhythm::OnTrack, 2));
    }

    #[test]
    fn one_missed_day_is_named_but_the_target_stays_the_same() {
        let sessions = [session(-3, 2, 20), session(-2, 2, 20)];
        let today = plan(&sessions);
        assert_eq!((today.rhythm, today.streak), (Rhythm::MissedOne, 0));
        assert_eq!(today.left_today, 20, "no catching up");
    }

    #[test]
    fn a_longer_gap_welcomes_the_developer_back() {
        let sessions = [session(-12, 2, 20)];
        let today = plan(&sessions);
        assert_eq!(today.rhythm, Rhythm::WelcomeBack { days_away: 11 });
        assert_eq!(today.left_today, 20);
    }

    #[test]
    fn a_finished_path_has_no_focus_and_nothing_left() {
        let mut finished = path();
        for step in &mut finished.steps {
            step.status = StepStatus::Done;
        }
        let today = Today::new(&finished, &[], day(0), StudyMinutes::DAILY);
        assert_eq!(today.focus, None);
        assert_eq!(today.days_to_finish, 0);
    }

    #[test]
    fn a_session_goes_to_the_next_step_or_nowhere() {
        let session = StudySession::on_next_step(&path(), day(0), StudyMinutes::DAILY).unwrap();
        assert_eq!(session.skill, SkillId::new(2), "skill 1 is done");
        let mut finished = path();
        for step in &mut finished.steps {
            step.status = StepStatus::Skipped;
        }
        assert_eq!(
            StudySession::on_next_step(&finished, day(0), StudyMinutes::DAILY),
            Err(NothingToStudy)
        );
    }

    #[test]
    fn session_minutes_have_bounds() {
        assert_eq!(StudyMinutes::try_from(4), Err(BadStudyMinutes(4)));
        assert_eq!(StudyMinutes::try_from(241), Err(BadStudyMinutes(241)));
        assert_eq!(StudyMinutes::try_from(5).map(StudyMinutes::get), Ok(5));
        let parsed: Result<NewSession, _> = serde_json::from_str(r#"{"minutes": 0}"#);
        assert!(parsed.is_err());
    }
}
