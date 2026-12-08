//! The HTML profile form: its raw fields and their conversion into a [`NewProfile`].

use serde::Deserialize;
use thiserror::Error;

use crate::domain::profile::{
    GoalKind, Level, NewGoal, NewProfile, NewUserSkill, ProfileError, SkillName, Years,
};

/// How many skill rows the form shows.
pub(crate) const SKILL_ROWS: usize = 6;

/// The profile form as submitted. Every field is text, so the form always deserializes and
/// mistakes are shown on the re-rendered form instead of an extractor error page.
/// Skill rows arrive as repeated `skill`, `level` and `years` keys (`axum_extra`'s `Form`).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct ProfileForm {
    pub(crate) name: String,
    pub(crate) years_experience: String,
    pub(crate) goal_kind: String,
    pub(crate) goal_title: String,
    pub(crate) targets: String,
    pub(crate) skill: Vec<String>,
    pub(crate) level: Vec<String>,
    pub(crate) years: Vec<String>,
}

/// Why the form could not become a profile. Only form text can be "not a number"; every
/// other rule is the domain's [`ProfileError`], shared with the JSON API.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub(crate) enum FormError {
    #[error("{field} must be a whole number, got {value:?}")]
    NotANumber { field: &'static str, value: String },
    #[error("{field} {value} is out of range")]
    OutOfRange { field: &'static str, value: i64 },
    #[error("skill row {row} has a level or years but no skill name")]
    MissingSkillName { row: usize },
    #[error(transparent)]
    Profile(#[from] ProfileError),
}

impl TryFrom<&ProfileForm> for NewProfile {
    type Error = FormError;

    /// Applies the same rules as the JSON API, through [`NewProfile::new`].
    fn try_from(form: &ProfileForm) -> Result<Self, Self::Error> {
        let goal = NewGoal {
            kind: form
                .goal_kind
                .parse::<GoalKind>()
                .map_err(ProfileError::from)?,
            title: form.goal_title.clone(),
            targets: form
                .targets
                .split(',')
                .filter(|name| !name.trim().is_empty())
                .map(|name| SkillName::try_from(name.to_owned()))
                .collect::<Result<_, _>>()?,
        };
        let years_experience = years_or_zero(Some(&form.years_experience), "years of experience")?;
        Ok(Self::new(
            &form.name,
            years_experience,
            goal,
            skill_rows(form)?,
        )?)
    }
}

/// The filled skill rows. A row with no name is skipped if it is entirely blank, and an
/// error if it has a level or years, so nothing the user typed is silently dropped.
fn skill_rows(form: &ProfileForm) -> Result<Vec<NewUserSkill>, FormError> {
    let rows = form.skill.len().max(form.level.len()).max(form.years.len());
    let mut skills = Vec::new();
    for row in 0..rows {
        let (name, level, years) = (
            cell(&form.skill, row),
            cell(&form.level, row),
            cell(&form.years, row),
        );
        if name.is_empty() {
            if level.is_empty() && years.is_empty() {
                continue;
            }
            return Err(FormError::MissingSkillName { row: row + 1 });
        }
        skills.push(NewUserSkill {
            name: SkillName::try_from(name.to_owned())?,
            level: Level::try_from(number(level, "level")?)?,
            years: years_or_zero(Some(years), "years")?,
        });
    }
    Ok(skills)
}

/// The trimmed text of one form cell; a missing cell reads as blank.
fn cell(column: &[String], row: usize) -> &str {
    column.get(row).map_or("", |s| s.trim())
}

/// Parses a required whole number that must fit the domain's `u8` fields.
fn number(raw: &str, field: &'static str) -> Result<u8, FormError> {
    let value: i64 = raw.trim().parse().map_err(|_| FormError::NotANumber {
        field,
        value: raw.to_owned(),
    })?;
    u8::try_from(value).map_err(|_| FormError::OutOfRange { field, value })
}

/// Parses an optional years field; blank means zero.
fn years_or_zero(raw: Option<&str>, field: &'static str) -> Result<Years, FormError> {
    match raw.map(str::trim) {
        None | Some("") => Ok(Years::default()),
        Some(text) => Ok(Years::try_from(number(text, field)?)?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form() -> ProfileForm {
        ProfileForm {
            name: "Ada".into(),
            years_experience: "6".into(),
            goal_kind: "stack".into(),
            goal_title: "Rust backend".into(),
            targets: "Rust, PostgreSQL, ".into(),
            skill: vec!["Go".into(), String::new()],
            level: vec!["4".into(), String::new()],
            years: vec![String::new(), String::new()],
        }
    }

    #[test]
    fn converts_a_filled_form_and_skips_blank_rows() {
        let new = NewProfile::try_from(&form()).unwrap();
        assert_eq!(new.years_experience().get(), 6);
        assert_eq!(new.goal().targets.len(), 2);
        assert_eq!(new.skills().len(), 1);
        assert_eq!(new.skills()[0].years, Years::default());
    }

    #[test]
    fn reports_bad_levels_with_the_domain_message() {
        let level_7 = ProfileForm {
            level: vec!["7".into()],
            ..form()
        };
        assert_eq!(
            NewProfile::try_from(&level_7),
            Err(FormError::Profile(ProfileError::LevelOutOfRange(7)))
        );
        let missing = ProfileForm {
            level: vec![],
            ..form()
        };
        assert!(matches!(
            NewProfile::try_from(&missing),
            Err(FormError::NotANumber { field: "level", .. })
        ));
    }

    #[test]
    fn reports_numbers_outside_u8_as_out_of_range() {
        let huge = ProfileForm {
            level: vec!["300".into()],
            ..form()
        };
        assert_eq!(
            NewProfile::try_from(&huge),
            Err(FormError::OutOfRange {
                field: "level",
                value: 300
            })
        );
        let negative = ProfileForm {
            years_experience: "-1".into(),
            ..form()
        };
        assert!(matches!(
            NewProfile::try_from(&negative),
            Err(FormError::OutOfRange { value: -1, .. })
        ));
        let words = ProfileForm {
            years_experience: "six".into(),
            ..form()
        };
        assert!(matches!(
            NewProfile::try_from(&words),
            Err(FormError::NotANumber { .. })
        ));
    }

    #[test]
    fn a_row_with_a_level_but_no_name_is_an_error() {
        let orphan = ProfileForm {
            skill: vec!["Go".into(), " ".into()],
            level: vec!["4".into(), "3".into()],
            ..form()
        };
        assert_eq!(
            NewProfile::try_from(&orphan),
            Err(FormError::MissingSkillName { row: 2 })
        );
    }

    #[test]
    fn rejects_an_unknown_goal_kind() {
        let boss = ProfileForm {
            goal_kind: "boss".into(),
            ..form()
        };
        assert!(matches!(
            NewProfile::try_from(&boss),
            Err(FormError::Profile(ProfileError::UnknownGoalKind(_)))
        ));
    }
}
