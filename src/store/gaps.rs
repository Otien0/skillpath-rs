//! The `gap_overrides` table: the skills a user added to or removed from a profile's gap.

use sqlx::{FromRow, SqlitePool};

use super::{
    StoreError,
    skills::{SkillRow, resolve_or_create},
};
use crate::domain::{
    gap::{GapAction, GapOverride},
    profile::{ProfileId, SkillName},
    skill::{Skill, SkillId},
};

#[derive(FromRow)]
struct OverrideRow {
    #[sqlx(flatten)]
    skill: SkillRow,
    action: String,
}

impl TryFrom<OverrideRow> for GapOverride {
    type Error = StoreError;

    fn try_from(row: OverrideRow) -> Result<Self, Self::Error> {
        Ok(Self {
            skill: row.skill.try_into()?,
            action: row.action.parse().map_err(StoreError::corrupt)?,
        })
    }
}

/// Every add and remove for `profile`'s gap, ordered by skill name.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn overrides(
    pool: &SqlitePool,
    profile: ProfileId,
) -> Result<Vec<GapOverride>, StoreError> {
    let rows: Vec<OverrideRow> = sqlx::query_as(
        "SELECT s.id, s.name, s.parent_id, s.source, o.action
         FROM gap_overrides o JOIN skills s ON s.id = o.skill_id
         WHERE o.profile_id = ? ORDER BY s.name",
    )
    .bind(profile.get())
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(GapOverride::try_from).collect()
}

/// Adds the skill called `name` to `profile`'s gap, resolving aliases and creating a
/// custom skill for a name nobody used before, in one transaction. Adding a skill the
/// user removed earlier puts it back. The profile must exist.
///
/// # Errors
/// Returns [`StoreError`] on any database failure; nothing is written in that case.
pub async fn add(
    pool: &SqlitePool,
    profile: ProfileId,
    name: &SkillName,
) -> Result<Skill, StoreError> {
    let mut tx = pool.begin().await?;
    let skill = resolve_or_create(&mut tx, name).await?;
    // A later add or remove for the same skill replaces the earlier one.
    sqlx::query(
        "INSERT INTO gap_overrides (profile_id, skill_id, action) VALUES (?, ?, ?)
         ON CONFLICT (profile_id, skill_id) DO UPDATE SET action = excluded.action",
    )
    .bind(profile.get())
    .bind(skill.id.get())
    .bind(GapAction::Add.as_str())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(skill)
}

/// Removes skill `skill` from `profile`'s gap. Returns `false`, and writes nothing, if
/// there is no such skill. The profile must exist.
///
/// # Errors
/// Returns [`StoreError`] on any database failure.
pub async fn remove(
    pool: &SqlitePool,
    profile: ProfileId,
    skill: SkillId,
) -> Result<bool, StoreError> {
    let done = sqlx::query(
        "INSERT INTO gap_overrides (profile_id, skill_id, action)
         SELECT ?, id, ? FROM skills WHERE id = ?
         ON CONFLICT (profile_id, skill_id) DO UPDATE SET action = excluded.action",
    )
    .bind(profile.get())
    .bind(GapAction::Remove.as_str())
    .bind(skill.get())
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Deletes the user's add or remove for `skill`, if any. Returns whether a row was deleted.
///
/// # Errors
/// Returns [`StoreError`] on any database failure.
pub async fn clear(
    pool: &SqlitePool,
    profile: ProfileId,
    skill: SkillId,
) -> Result<bool, StoreError> {
    let done = sqlx::query("DELETE FROM gap_overrides WHERE profile_id = ? AND skill_id = ?")
        .bind(profile.get())
        .bind(skill.get())
        .execute(pool)
        .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            profile::{GoalKind, NewGoal, NewProfile, Years},
            skill::SkillSource,
        },
        store::{profiles, test_support::pool_with_graph},
    };

    fn name(raw: &str) -> SkillName {
        SkillName::try_from(raw.to_owned()).unwrap()
    }

    async fn profile(pool: &SqlitePool) -> ProfileId {
        let goal = NewGoal {
            kind: GoalKind::Role,
            title: "Frontend".to_owned(),
            targets: vec![name("React.js")],
        };
        let new = NewProfile::new("Ada", Years::default(), goal, vec![]).unwrap();
        profiles::create(pool, &new).await.unwrap().id
    }

    #[tokio::test]
    async fn starts_with_no_overrides() {
        let (pool, _) = pool_with_graph().await;
        let id = profile(&pool).await;
        assert!(overrides(&pool, id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn adds_graph_aliases_and_custom_skills() {
        let (pool, graph) = pool_with_graph().await;
        let id = profile(&pool).await;
        let k8s = add(&pool, id, &name("k8s")).await.unwrap();
        assert_eq!(Some(&k8s), graph.find_by_name("Kubernetes"));
        let elixir = add(&pool, id, &name("Elixir")).await.unwrap();
        assert_eq!(elixir.source, SkillSource::Custom);

        let stored = overrides(&pool, id).await.unwrap();
        let expected = [
            GapOverride {
                skill: elixir,
                action: GapAction::Add,
            },
            GapOverride {
                skill: k8s,
                action: GapAction::Add,
            },
        ];
        assert_eq!(stored, expected);
    }

    #[tokio::test]
    async fn a_later_change_replaces_the_earlier_one() {
        let (pool, graph) = pool_with_graph().await;
        let id = profile(&pool).await;
        let javascript = graph.find_by_name("JavaScript").unwrap().clone();
        assert!(remove(&pool, id, javascript.id).await.unwrap());
        assert_eq!(
            overrides(&pool, id).await.unwrap()[0].action,
            GapAction::Remove
        );

        add(&pool, id, &name("javascript")).await.unwrap();
        let stored = overrides(&pool, id).await.unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].action, GapAction::Add);
    }

    #[tokio::test]
    async fn clear_deletes_the_override() {
        let (pool, _) = pool_with_graph().await;
        let id = profile(&pool).await;
        let docker = add(&pool, id, &name("Docker")).await.unwrap();
        assert!(clear(&pool, id, docker.id).await.unwrap());
        assert!(!clear(&pool, id, docker.id).await.unwrap());
        assert!(overrides(&pool, id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn removing_an_unknown_skill_writes_nothing() {
        let (pool, _) = pool_with_graph().await;
        let id = profile(&pool).await;
        assert!(!remove(&pool, id, SkillId::new(999_999)).await.unwrap());
        assert!(overrides(&pool, id).await.unwrap().is_empty());
    }
}
