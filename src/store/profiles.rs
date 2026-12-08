//! The `profiles`, `profile_skills` and `goal_targets` tables.

use sqlx::{FromRow, SqliteConnection, SqlitePool};

use super::{
    StoreError, WriteTx,
    skills::{SkillRow, resolve_or_create},
};
use crate::domain::{
    profile::{Goal, Level, NewProfile, Profile, ProfileId, ProfileSummary, UserSkill, Years},
    skill::Skill,
};

#[derive(FromRow)]
struct ProfileRow {
    id: i64,
    name: String,
    years_experience: i64,
    goal_kind: String,
    goal_title: String,
}

#[derive(FromRow)]
struct UserSkillRow {
    #[sqlx(flatten)]
    skill: SkillRow,
    level: i64,
    years: i64,
}

fn level(raw: i64) -> Result<Level, StoreError> {
    let raw = u8::try_from(raw).map_err(StoreError::corrupt)?;
    Level::try_from(raw).map_err(StoreError::corrupt)
}

fn years(raw: i64) -> Result<Years, StoreError> {
    let raw = u8::try_from(raw).map_err(StoreError::corrupt)?;
    Years::try_from(raw).map_err(StoreError::corrupt)
}

impl TryFrom<UserSkillRow> for UserSkill {
    type Error = StoreError;

    fn try_from(row: UserSkillRow) -> Result<Self, Self::Error> {
        Ok(Self {
            skill: row.skill.try_into()?,
            level: level(row.level)?,
            years: years(row.years)?,
        })
    }
}

impl TryFrom<ProfileRow> for ProfileSummary {
    type Error = StoreError;

    fn try_from(row: ProfileRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: ProfileId::new(row.id),
            name: row.name,
            goal_kind: row.goal_kind.parse().map_err(StoreError::corrupt)?,
            goal_title: row.goal_title,
        })
    }
}

/// Stores a new profile in one transaction. Skill and target names are resolved to graph
/// skills, or created as custom skills, inside the same transaction.
///
/// # Errors
/// Returns [`StoreError`] on any database failure; nothing is written in that case.
pub async fn create(pool: &SqlitePool, new: &NewProfile) -> Result<Profile, StoreError> {
    let mut tx = WriteTx::begin(pool).await?;
    let goal = new.goal();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO profiles (name, years_experience, goal_kind, goal_title)
         VALUES (?, ?, ?, ?) RETURNING id",
    )
    .bind(new.name())
    .bind(new.years_experience().get())
    .bind(goal.kind.as_str())
    .bind(goal.title.as_str())
    .fetch_one(tx.conn())
    .await?;

    for entry in new.skills() {
        let skill = resolve_or_create(tx.conn(), &entry.name).await?;
        sqlx::query(
            "INSERT INTO profile_skills (profile_id, skill_id, level, years) VALUES (?, ?, ?, ?)",
        )
        .bind(id)
        .bind(skill.id.get())
        .bind(entry.level.get())
        .bind(entry.years.get())
        .execute(tx.conn())
        .await?;
    }

    for (position, target) in (0_i64..).zip(&goal.targets) {
        let skill = resolve_or_create(tx.conn(), target).await?;
        sqlx::query("INSERT INTO goal_targets (profile_id, skill_id, position) VALUES (?, ?, ?)")
            .bind(id)
            .bind(skill.id.get())
            .bind(position)
            .execute(tx.conn())
            .await?;
    }

    let profile = load(tx.conn(), ProfileId::new(id))
        .await?
        .ok_or_else(|| StoreError::corrupt("profile missing right after insert"))?;
    tx.commit().await?;
    Ok(profile)
}

/// Loads one profile with its skills and goal targets, or `None` if there is no such profile.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn find(pool: &SqlitePool, id: ProfileId) -> Result<Option<Profile>, StoreError> {
    let mut conn = pool.acquire().await?;
    load(&mut conn, id).await
}

/// Every profile in creation order, in short form.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn list(pool: &SqlitePool) -> Result<Vec<ProfileSummary>, StoreError> {
    let rows: Vec<ProfileRow> = sqlx::query_as(
        "SELECT id, name, years_experience, goal_kind, goal_title FROM profiles ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(ProfileSummary::try_from).collect()
}

async fn load(conn: &mut SqliteConnection, id: ProfileId) -> Result<Option<Profile>, StoreError> {
    let row: Option<ProfileRow> = sqlx::query_as(
        "SELECT id, name, years_experience, goal_kind, goal_title FROM profiles WHERE id = ?",
    )
    .bind(id.get())
    .fetch_optional(&mut *conn)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };

    let skills: Vec<UserSkillRow> = sqlx::query_as(
        "SELECT s.id, s.name, s.parent_id, s.source, ps.level, ps.years
         FROM profile_skills ps JOIN skills s ON s.id = ps.skill_id
         WHERE ps.profile_id = ? ORDER BY ps.level DESC, s.name",
    )
    .bind(id.get())
    .fetch_all(&mut *conn)
    .await?;

    let targets: Vec<SkillRow> = sqlx::query_as(
        "SELECT s.id, s.name, s.parent_id, s.source
         FROM goal_targets g JOIN skills s ON s.id = g.skill_id
         WHERE g.profile_id = ? ORDER BY g.position",
    )
    .bind(id.get())
    .fetch_all(&mut *conn)
    .await?;

    Ok(Some(Profile {
        id,
        years_experience: years(row.years_experience)?,
        goal: Goal {
            kind: row.goal_kind.parse().map_err(StoreError::corrupt)?,
            title: row.goal_title,
            targets: targets
                .into_iter()
                .map(Skill::try_from)
                .collect::<Result<_, _>>()?,
        },
        name: row.name,
        skills: skills
            .into_iter()
            .map(UserSkill::try_from)
            .collect::<Result<_, _>>()?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::skill::SkillSource, store::test_support::pool_with_graph};

    fn new_profile() -> NewProfile {
        serde_json::from_str(
            r#"{"name": "Ada", "years_experience": 6,
                "goal": {"kind": "stack", "title": "Rust backend", "targets": ["Rust", "PostgreSQL"]},
                "skills": [{"name": "Go", "level": 4, "years": 3}, {"name": "Elixir", "level": 2}]}"#,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn create_then_find_round_trips() {
        let (pool, graph) = pool_with_graph().await;
        let created = create(&pool, &new_profile()).await.unwrap();
        let found = find(&pool, created.id).await.unwrap().unwrap();
        assert_eq!(found, created);

        assert_eq!(found.name, "Ada");
        assert_eq!(found.years_experience.get(), 6);
        let targets: Vec<&str> = found.goal.targets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(targets, ["Rust", "PostgreSQL"]);
        assert_eq!(found.goal.targets[0].source, SkillSource::Custom);
        assert_eq!(
            Some(&found.goal.targets[1]),
            graph.find_by_name("PostgreSQL")
        );

        let go = &found.skills[0];
        assert_eq!(
            (go.skill.name.as_str(), go.level.get(), go.years.get()),
            ("Golang", 4, 3)
        );
        assert_eq!(go.skill.source, SkillSource::Graph);
        assert_eq!(found.skills[1].skill.source, SkillSource::Custom);
    }

    #[tokio::test]
    async fn find_returns_none_for_an_unknown_id() {
        let (pool, _) = pool_with_graph().await;
        assert_eq!(find(&pool, ProfileId::new(999)).await.unwrap(), None);
    }

    #[tokio::test]
    async fn list_returns_summaries_in_creation_order() {
        let (pool, _) = pool_with_graph().await;
        let first = create(&pool, &new_profile()).await.unwrap();
        let second = create(&pool, &new_profile()).await.unwrap();
        let ids: Vec<ProfileId> = list(&pool).await.unwrap().iter().map(|p| p.id).collect();
        assert_eq!(ids, [first.id, second.id]);
    }
}
