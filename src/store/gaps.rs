//! The `gap_overrides` table: the skills a user added to or removed from a profile's gap.

use sqlx::{FromRow, SqliteConnection, SqlitePool};

use super::{
    StoreError, WriteTx,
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
    let mut conn = pool.acquire().await?;
    load(&mut conn, profile).await
}

/// [`overrides`], read inside `tx` so a change and the replan that follows see the same gap.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn overrides_in(
    tx: &mut WriteTx,
    profile: ProfileId,
) -> Result<Vec<GapOverride>, StoreError> {
    load(tx.conn(), profile).await
}

/// Adds the skill called `name` to `profile`'s gap, resolving aliases and creating a
/// custom skill for a name nobody used before. Adding a skill the user removed earlier
/// puts it back. The profile must exist.
///
/// # Errors
/// Returns [`StoreError`] on any database failure.
pub async fn add(
    tx: &mut WriteTx,
    profile: ProfileId,
    name: &SkillName,
) -> Result<Skill, StoreError> {
    let skill = resolve_or_create(tx.conn(), name).await?;
    // A later add or remove for the same skill replaces the earlier one.
    sqlx::query(
        "INSERT INTO gap_overrides (profile_id, skill_id, action) VALUES (?, ?, ?)
         ON CONFLICT (profile_id, skill_id) DO UPDATE SET action = excluded.action",
    )
    .bind(profile.get())
    .bind(skill.id.get())
    .bind(GapAction::Add.as_str())
    .execute(tx.conn())
    .await?;
    Ok(skill)
}

/// Removes skill `skill` from `profile`'s gap. Returns `false`, and writes nothing, if
/// there is no such skill. The profile must exist.
///
/// # Errors
/// Returns [`StoreError`] on any database failure.
pub async fn remove(
    tx: &mut WriteTx,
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
    .execute(tx.conn())
    .await?;
    Ok(done.rows_affected() > 0)
}

/// Deletes the user's add or remove for `skill`, if any. Returns whether a row was deleted.
///
/// # Errors
/// Returns [`StoreError`] on any database failure.
pub async fn clear(
    tx: &mut WriteTx,
    profile: ProfileId,
    skill: SkillId,
) -> Result<bool, StoreError> {
    let done = sqlx::query("DELETE FROM gap_overrides WHERE profile_id = ? AND skill_id = ?")
        .bind(profile.get())
        .bind(skill.get())
        .execute(tx.conn())
        .await?;
    Ok(done.rows_affected() > 0)
}

async fn load(
    conn: &mut SqliteConnection,
    profile: ProfileId,
) -> Result<Vec<GapOverride>, StoreError> {
    let rows: Vec<OverrideRow> = sqlx::query_as(
        "SELECT s.id, s.name, s.parent_id, s.source, o.action
         FROM gap_overrides o JOIN skills s ON s.id = o.skill_id
         WHERE o.profile_id = ? ORDER BY s.name",
    )
    .bind(profile.get())
    .fetch_all(conn)
    .await?;
    rows.into_iter().map(GapOverride::try_from).collect()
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
        let mut tx = WriteTx::begin(&pool).await.unwrap();
        let k8s = add(&mut tx, id, &name("k8s")).await.unwrap();
        assert_eq!(Some(&k8s), graph.find_by_name("Kubernetes"));
        let elixir = add(&mut tx, id, &name("Elixir")).await.unwrap();
        assert_eq!(elixir.source, SkillSource::Custom);
        assert_eq!(overrides_in(&mut tx, id).await.unwrap().len(), 2);
        tx.commit().await.unwrap();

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
        let mut tx = WriteTx::begin(&pool).await.unwrap();
        assert!(remove(&mut tx, id, javascript.id).await.unwrap());
        assert_eq!(
            overrides_in(&mut tx, id).await.unwrap()[0].action,
            GapAction::Remove
        );
        add(&mut tx, id, &name("javascript")).await.unwrap();
        tx.commit().await.unwrap();

        let stored = overrides(&pool, id).await.unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].action, GapAction::Add);
    }

    #[tokio::test]
    async fn clear_deletes_the_override() {
        let (pool, _) = pool_with_graph().await;
        let id = profile(&pool).await;
        let mut tx = WriteTx::begin(&pool).await.unwrap();
        let docker = add(&mut tx, id, &name("Docker")).await.unwrap();
        assert!(clear(&mut tx, id, docker.id).await.unwrap());
        assert!(!clear(&mut tx, id, docker.id).await.unwrap());
        tx.commit().await.unwrap();
        assert!(overrides(&pool, id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn removing_an_unknown_skill_writes_nothing() {
        let (pool, _) = pool_with_graph().await;
        let id = profile(&pool).await;
        let mut tx = WriteTx::begin(&pool).await.unwrap();
        assert!(!remove(&mut tx, id, SkillId::new(999_999)).await.unwrap());
        tx.commit().await.unwrap();
        assert!(overrides(&pool, id).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_dropped_transaction_writes_nothing() {
        let (pool, _) = pool_with_graph().await;
        let id = profile(&pool).await;
        let mut tx = WriteTx::begin(&pool).await.unwrap();
        add(&mut tx, id, &name("Docker")).await.unwrap();
        drop(tx);
        assert!(overrides(&pool, id).await.unwrap().is_empty());
    }
}
