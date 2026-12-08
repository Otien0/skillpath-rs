//! The `study_sessions` table: minutes studied per day, against a path step's skill.

use sqlx::{FromRow, SqlitePool};

use super::StoreError;
use crate::domain::{
    practice::{StudyMinutes, StudySession},
    profile::ProfileId,
    skill::SkillId,
};

#[derive(FromRow)]
struct SessionRow {
    day: String,
    skill_id: i64,
    minutes: i64,
}

impl TryFrom<SessionRow> for StudySession {
    type Error = StoreError;

    fn try_from(row: SessionRow) -> Result<Self, Self::Error> {
        let minutes = u32::try_from(row.minutes).map_err(StoreError::corrupt)?;
        Ok(Self {
            day: row.day.parse().map_err(StoreError::corrupt)?,
            skill: SkillId::new(row.skill_id),
            minutes: StudyMinutes::try_from(minutes).map_err(StoreError::corrupt)?,
        })
    }
}

/// Records `session` for `profile`. The profile and the skill must exist.
///
/// # Errors
/// Returns [`StoreError`] on any database failure.
pub async fn record(
    pool: &SqlitePool,
    profile: ProfileId,
    session: &StudySession,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO study_sessions (profile_id, skill_id, day, minutes) VALUES (?, ?, ?, ?)",
    )
    .bind(profile.get())
    .bind(session.skill.get())
    .bind(session.day.to_string())
    .bind(session.minutes.get())
    .execute(pool)
    .await?;
    Ok(())
}

/// Every session `profile` logged, oldest first.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn list(pool: &SqlitePool, profile: ProfileId) -> Result<Vec<StudySession>, StoreError> {
    let rows: Vec<SessionRow> = sqlx::query_as(
        "SELECT day, skill_id, minutes FROM study_sessions
         WHERE profile_id = ? ORDER BY day, id",
    )
    .bind(profile.get())
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(StudySession::try_from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::practice::Day;

    #[test]
    fn a_stored_row_becomes_a_session_or_a_corrupt_error() {
        let row = |day: &str, minutes| SessionRow {
            day: day.to_owned(),
            skill_id: 7,
            minutes,
        };
        let session = StudySession::try_from(row("1970-01-02", 20)).unwrap();
        assert_eq!(session.day, Day::from_unix_days(1));
        assert_eq!(session.minutes.get(), 20);
        assert!(matches!(
            StudySession::try_from(row("1970-02-30", 20)),
            Err(StoreError::Corrupt(_))
        ));
        assert!(matches!(
            StudySession::try_from(row("1970-01-02", -5)),
            Err(StoreError::Corrupt(_))
        ));
    }
}
