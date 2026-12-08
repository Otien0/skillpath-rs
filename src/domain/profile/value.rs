//! Value types for profile input: each one can only hold a valid value.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

use super::ProfileError;
use crate::domain::{
    alias,
    skill::{UnknownVariant, name_key},
};

const MAX_SKILL_NAME: usize = 60;

/// Trims `raw` and checks it is non-empty and not longer than `max` characters.
pub(super) fn clean_text(
    raw: &str,
    field: &'static str,
    max: usize,
) -> Result<String, ProfileError> {
    let text = raw.trim();
    if text.is_empty() {
        Err(ProfileError::Empty { field })
    } else if text.chars().count() > max {
        Err(ProfileError::TooLong { field, max })
    } else {
        Ok(text.to_owned())
    }
}

/// Proficiency in a skill, from 1 (beginner) to 5 (expert).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Level(u8);

impl Level {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 5;

    /// Level 3, "competent": the third of the five Dreyfus stages (novice, advanced beginner,
    /// competent, proficient, expert). From here on, a skill counts as known for the gap
    /// analysis (decision D7).
    pub const COMPETENT: Self = Self(3);

    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Level {
    type Error = ProfileError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if (Self::MIN..=Self::MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(ProfileError::LevelOutOfRange(value))
        }
    }
}

impl From<Level> for u8 {
    fn from(level: Level) -> Self {
        level.0
    }
}

/// Whole years of experience, from 0 to 60.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(try_from = "u8", into = "u8")]
pub struct Years(u8);

impl Years {
    pub const MAX: u8 = 60;

    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Years {
    type Error = ProfileError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if value <= Self::MAX {
            Ok(Self(value))
        } else {
            Err(ProfileError::YearsOutOfRange(value))
        }
    }
}

impl From<Years> for u8 {
    fn from(years: Years) -> Self {
        years.0
    }
}

/// A skill name as a user typed it: trimmed, 1 to 60 characters.
///
/// It may name a graph skill or a new custom one; the store resolves which.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct SkillName(String);

impl SkillName {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The key two names for the same skill share: case-insensitive, with aliases
    /// resolved, so "Go" and "golang" count as the same skill.
    pub fn key(&self) -> String {
        name_key(alias::canonical(&self.0))
    }
}

impl TryFrom<String> for SkillName {
    type Error = ProfileError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        clean_text(&value, "skill name", MAX_SKILL_NAME).map(Self)
    }
}

impl From<SkillName> for String {
    fn from(name: SkillName) -> Self {
        name.0
    }
}

impl fmt::Display for SkillName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What the user is aiming for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GoalKind {
    /// A job role, such as "backend engineer".
    Role,
    /// A concrete project to build.
    Project,
    /// A new technology stack to learn.
    Stack,
}

impl GoalKind {
    pub const ALL: [Self; 3] = [Self::Role, Self::Project, Self::Stack];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Project => "project",
            Self::Stack => "stack",
        }
    }
}

impl fmt::Display for GoalKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GoalKind {
    type Err = UnknownVariant;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == s.trim())
            .ok_or_else(|| UnknownVariant {
                kind: "goal kind",
                value: s.to_owned(),
                expected: "role, project or stack",
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill_name(name: &str) -> SkillName {
        SkillName::try_from(name.to_owned()).unwrap()
    }

    #[test]
    fn level_accepts_only_1_to_5() {
        assert!(Level::try_from(0).is_err());
        assert_eq!(Level::try_from(1).map(Level::get), Ok(1));
        assert_eq!(Level::try_from(5).map(Level::get), Ok(5));
        assert_eq!(Level::try_from(7), Err(ProfileError::LevelOutOfRange(7)));
    }

    #[test]
    fn years_accepts_only_0_to_60() {
        assert_eq!(Years::try_from(0).map(Years::get), Ok(0));
        assert_eq!(Years::try_from(61), Err(ProfileError::YearsOutOfRange(61)));
    }

    #[test]
    fn skill_names_are_trimmed_and_bounded() {
        assert_eq!(skill_name("  Rust ").as_str(), "Rust");
        assert!(SkillName::try_from("   ".to_owned()).is_err());
        assert!(SkillName::try_from("x".repeat(61)).is_err());
    }

    #[test]
    fn goal_kind_parses_known_kinds_only() {
        assert_eq!("stack".parse::<GoalKind>(), Ok(GoalKind::Stack));
        assert!("boss".parse::<GoalKind>().is_err());
    }
}
