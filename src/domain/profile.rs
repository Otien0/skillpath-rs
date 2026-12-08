//! Skill profiles: the user's skills, experience and goal.
//!
//! Input types parse into valid values or fail ("parse, don't validate", decision D6): a
//! [`NewProfile`] that exists is valid, whether it came from JSON or from the HTML form.

use std::{collections::HashSet, fmt};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::skill::{Skill, SkillId, UnknownVariant};
use value::clean_text;
pub use value::{GoalKind, Level, SkillName, Years};

mod value;

/// Most skills one profile may list.
pub const MAX_SKILLS: usize = 50;
/// Most target skills one goal may list.
pub const MAX_TARGETS: usize = 20;
const MAX_PROFILE_NAME: usize = 80;
const MAX_GOAL_TITLE: usize = 120;

/// Why profile input was rejected. Every variant is the user's mistake (HTTP 400).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProfileError {
    #[error("level must be {min} to {max}, got {0}", min = Level::MIN, max = Level::MAX)]
    LevelOutOfRange(u8),
    #[error("years must be 0 to {max}, got {0}", max = Years::MAX)]
    YearsOutOfRange(u8),
    #[error("{field} must not be empty")]
    Empty { field: &'static str },
    #[error("{field} must be at most {max} characters")]
    TooLong { field: &'static str, max: usize },
    #[error("the goal needs at least one target skill")]
    NoTargets,
    #[error("at most {max} {what} are allowed")]
    TooMany { what: &'static str, max: usize },
    #[error("skill {0:?} is listed more than once")]
    DuplicateSkill(String),
    #[error("target {0:?} is listed more than once")]
    DuplicateTarget(String),
    #[error(transparent)]
    UnknownGoalKind(#[from] UnknownVariant),
}

/// One skill the user already has, as entered.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewUserSkill {
    pub name: SkillName,
    pub level: Level,
    #[serde(default)]
    pub years: Years,
}

/// The goal as entered: its kind, a title and the skills it targets.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewGoal {
    pub kind: GoalKind,
    pub title: String,
    pub targets: Vec<SkillName>,
}

/// A valid request to create a profile. Build it with [`NewProfile::new`] or deserialize it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RawNewProfile")]
pub struct NewProfile {
    name: String,
    years_experience: Years,
    goal: NewGoal,
    skills: Vec<NewUserSkill>,
}

/// The JSON shape of [`NewProfile`] before its cross-field rules are checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNewProfile {
    name: String,
    years_experience: Years,
    goal: NewGoal,
    #[serde(default)]
    skills: Vec<NewUserSkill>,
}

impl TryFrom<RawNewProfile> for NewProfile {
    type Error = ProfileError;

    fn try_from(raw: RawNewProfile) -> Result<Self, Self::Error> {
        Self::new(&raw.name, raw.years_experience, raw.goal, raw.skills)
    }
}

impl NewProfile {
    /// Checks the rules that span fields: names and title present, at least one target,
    /// no skill or target listed twice (ignoring case), and the list limits.
    ///
    /// # Errors
    /// Returns the first [`ProfileError`] found.
    pub fn new(
        name: &str,
        years_experience: Years,
        goal: NewGoal,
        skills: Vec<NewUserSkill>,
    ) -> Result<Self, ProfileError> {
        let name = clean_text(name, "name", MAX_PROFILE_NAME)?;
        let title = clean_text(&goal.title, "goal title", MAX_GOAL_TITLE)?;
        if goal.targets.is_empty() {
            return Err(ProfileError::NoTargets);
        }
        check_limit("target skills", goal.targets.len(), MAX_TARGETS)?;
        check_limit("skills", skills.len(), MAX_SKILLS)?;
        if let Some(duplicate) = first_duplicate(&goal.targets) {
            return Err(ProfileError::DuplicateTarget(duplicate));
        }
        if let Some(duplicate) = first_duplicate(skills.iter().map(|s| &s.name)) {
            return Err(ProfileError::DuplicateSkill(duplicate));
        }

        Ok(Self {
            name,
            years_experience,
            goal: NewGoal { title, ..goal },
            skills,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn years_experience(&self) -> Years {
        self.years_experience
    }

    pub fn goal(&self) -> &NewGoal {
        &self.goal
    }

    pub fn skills(&self) -> &[NewUserSkill] {
        &self.skills
    }
}

fn check_limit(what: &'static str, count: usize, max: usize) -> Result<(), ProfileError> {
    if count > max {
        Err(ProfileError::TooMany { what, max })
    } else {
        Ok(())
    }
}

/// The first name that appears twice, compared by [`SkillName::key`] (case and aliases).
fn first_duplicate<'a>(names: impl IntoIterator<Item = &'a SkillName>) -> Option<String> {
    let mut seen = HashSet::new();
    names
        .into_iter()
        .find(|name| !seen.insert(name.key()))
        .map(|name| name.as_str().to_owned())
}

/// Identifier of a stored profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProfileId(i64);

impl ProfileId {
    pub const fn new(raw: i64) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> i64 {
        self.0
    }
}

impl fmt::Display for ProfileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A skill the user has, resolved to a graph or custom [`Skill`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserSkill {
    pub skill: Skill,
    pub level: Level,
    pub years: Years,
}

/// A stored goal, with its targets resolved to skills (in the order the user gave them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Goal {
    pub kind: GoalKind,
    pub title: String,
    pub targets: Vec<Skill>,
}

impl Goal {
    /// The names of the targets among `ids`, in goal order.
    pub fn target_names(&self, ids: &[SkillId]) -> Vec<&str> {
        self.targets
            .iter()
            .filter(|t| ids.contains(&t.id))
            .map(|t| t.name.as_str())
            .collect()
    }
}

/// A stored skill profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Profile {
    pub id: ProfileId,
    pub name: String,
    pub years_experience: Years,
    pub goal: Goal,
    pub skills: Vec<UserSkill>,
}

/// The short form of a profile, for lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfileSummary {
    pub id: ProfileId,
    pub name: String,
    pub goal_kind: GoalKind,
    pub goal_title: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill_name(name: &str) -> SkillName {
        SkillName::try_from(name.to_owned()).unwrap()
    }

    fn goal(targets: &[&str]) -> NewGoal {
        NewGoal {
            kind: GoalKind::Stack,
            title: " Rust backend ".into(),
            targets: targets.iter().map(|t| skill_name(t)).collect(),
        }
    }

    fn user_skill(name: &str, level: u8) -> NewUserSkill {
        NewUserSkill {
            name: skill_name(name),
            level: Level::try_from(level).unwrap(),
            years: Years::default(),
        }
    }

    #[test]
    fn target_names_follow_goal_order() {
        let skill = |id: i64, name: &str| Skill {
            id: SkillId::new(id),
            name: name.to_owned(),
            parent: None,
            source: crate::domain::skill::SkillSource::Graph,
        };
        let goal = Goal {
            kind: GoalKind::Stack,
            title: "Web".to_owned(),
            targets: vec![
                skill(9, "React.js"),
                skill(26, "TypeScript"),
                skill(13, "Docker"),
            ],
        };
        let ids = [SkillId::new(26), SkillId::new(9)];
        assert_eq!(goal.target_names(&ids), ["React.js", "TypeScript"]);
    }

    #[test]
    fn new_profile_trims_name_and_title() {
        let profile = NewProfile::new(" Ada ", Years::default(), goal(&["Rust"]), vec![]).unwrap();
        assert_eq!(profile.name(), "Ada");
        assert_eq!(profile.goal().title, "Rust backend");
    }

    #[test]
    fn new_profile_needs_a_target() {
        let err = NewProfile::new("Ada", Years::default(), goal(&[]), vec![]);
        assert_eq!(err, Err(ProfileError::NoTargets));
    }

    #[test]
    fn new_profile_rejects_duplicates_ignoring_case() {
        let skills = vec![user_skill("Go", 3), user_skill("go", 4)];
        let err = NewProfile::new("Ada", Years::default(), goal(&["Rust"]), skills);
        assert_eq!(err, Err(ProfileError::DuplicateSkill("go".into())));
        let err = NewProfile::new("Ada", Years::default(), goal(&["Rust", "RUST"]), vec![]);
        assert_eq!(err, Err(ProfileError::DuplicateTarget("RUST".into())));
    }

    #[test]
    fn new_profile_treats_an_alias_as_a_duplicate() {
        let skills = vec![user_skill("Golang", 3), user_skill("Go", 4)];
        let err = NewProfile::new("Ada", Years::default(), goal(&["Rust"]), skills);
        assert_eq!(err, Err(ProfileError::DuplicateSkill("Go".into())));
    }

    #[test]
    fn deserializes_valid_json() {
        let json = r#"{"name": "Ada", "years_experience": 6,
            "goal": {"kind": "stack", "title": "Rust backend", "targets": ["Rust"]},
            "skills": [{"name": "Go", "level": 4, "years": 3}]}"#;
        let profile: NewProfile = serde_json::from_str(json).unwrap();
        assert_eq!(profile.skills()[0].level.get(), 4);
    }

    #[test]
    fn json_with_bad_values_is_rejected() {
        let base = |skills: &str, kind: &str| {
            format!(
                r#"{{"name": "Ada", "years_experience": 6, "goal": {{"kind": "{kind}",
                "title": "T", "targets": ["Rust"]}}, "skills": {skills}}}"#
            )
        };
        let level_7 = base(r#"[{"name": "Go", "level": 7}]"#, "stack");
        let err = serde_json::from_str::<NewProfile>(&level_7).unwrap_err();
        assert!(err.to_string().contains("level must be 1 to 5"), "{err}");
        assert!(serde_json::from_str::<NewProfile>(&base("[]", "boss")).is_err());
        let extra = base(r#"[{"name": "Go", "level": 3, "extra": 1}]"#, "stack");
        assert!(serde_json::from_str::<NewProfile>(&extra).is_err());
    }
}
