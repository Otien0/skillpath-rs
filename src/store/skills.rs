//! The `skills` table: graph skills synced from `skills.json`, plus custom skills users add.

use sqlx::{FromRow, SqliteConnection, SqlitePool};

use super::{StoreError, WriteTx};
use crate::domain::{
    alias,
    profile::SkillName,
    skill::{Skill, SkillGraph, SkillId},
};

/// A row of `skills`, before conversion into a domain [`Skill`].
#[derive(Debug, FromRow)]
pub(crate) struct SkillRow {
    pub(super) id: i64,
    pub(super) name: String,
    pub(super) parent_id: Option<i64>,
    pub(super) source: String,
}

impl TryFrom<SkillRow> for Skill {
    type Error = StoreError;

    fn try_from(row: SkillRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: SkillId::new(row.id),
            name: row.name,
            parent: row.parent_id.map(SkillId::new),
            source: row.source.parse().map_err(StoreError::corrupt)?,
        })
    }
}

/// Upserts every graph skill in one transaction, parents first so the `parent_id`
/// foreign key holds on every row (`skills.json` lists some children first).
///
/// If a user already added a custom skill that the graph now has (same name), the custom
/// row is promoted to the graph id; `ON UPDATE CASCADE` moves every profile link with it.
///
/// # Errors
/// Returns [`StoreError`] on any database failure; nothing is written in that case.
pub async fn sync_graph(pool: &SqlitePool, graph: &SkillGraph) -> Result<(), StoreError> {
    let mut tx = WriteTx::begin(pool).await?;
    for skill in graph.parent_first() {
        sqlx::query("UPDATE skills SET id = ? WHERE name = ? AND source = 'custom'")
            .bind(skill.id.get())
            .bind(skill.name.as_str())
            .execute(tx.conn())
            .await?;
        sqlx::query(
            "INSERT INTO skills (id, name, parent_id, source) VALUES (?, ?, ?, 'graph')
             ON CONFLICT (id) DO UPDATE
             SET name = excluded.name, parent_id = excluded.parent_id, source = 'graph'",
        )
        .bind(skill.id.get())
        .bind(skill.name.as_str())
        .bind(skill.parent.map(SkillId::get))
        .execute(tx.conn())
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Returns the skill with this name (ignoring ASCII case, and mapping common aliases such
/// as "Go" to the graph's "Golang"), creating it as a custom skill if neither the graph nor an earlier user has it. Custom ids start at
/// [`SkillId::CUSTOM_START`], so they never collide with graph ids.
///
/// Takes a connection so callers can run it inside their own transaction.
///
/// # Errors
/// Returns [`StoreError`] on any database failure.
pub(crate) async fn resolve_or_create(
    conn: &mut SqliteConnection,
    name: &SkillName,
) -> Result<Skill, StoreError> {
    let name = alias::canonical(name.as_str());
    sqlx::query(
        "INSERT INTO skills (id, name, source)
         SELECT coalesce(max(id) + 1, ?), ?, 'custom' FROM skills WHERE id >= ?
         ON CONFLICT (name) DO NOTHING",
    )
    .bind(SkillId::CUSTOM_START)
    .bind(name)
    .bind(SkillId::CUSTOM_START)
    .execute(&mut *conn)
    .await?;
    let row: SkillRow =
        sqlx::query_as("SELECT id, name, parent_id, source FROM skills WHERE name = ?")
            .bind(name)
            .fetch_one(&mut *conn)
            .await?;
    row.try_into()
}

/// Every skill, graph and custom, ordered by name.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn list(pool: &SqlitePool) -> Result<Vec<Skill>, StoreError> {
    let rows: Vec<SkillRow> =
        sqlx::query_as("SELECT id, name, parent_id, source FROM skills ORDER BY name")
            .fetch_all(pool)
            .await?;
    rows.into_iter().map(Skill::try_from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::skill::SkillSource, store::test_support::pool_with_graph};

    fn name(raw: &str) -> SkillName {
        SkillName::try_from(raw.to_owned()).unwrap()
    }

    #[tokio::test]
    async fn sync_stores_the_whole_graph_and_is_idempotent() {
        let (pool, graph) = pool_with_graph().await;
        sync_graph(&pool, &graph).await.unwrap();
        let skills = list(&pool).await.unwrap();
        assert_eq!(skills.len(), graph.len());
        assert!(skills.iter().all(|s| s.source == SkillSource::Graph));
    }

    #[tokio::test]
    async fn resolves_graph_skills_ignoring_case() {
        let (pool, graph) = pool_with_graph().await;
        let mut conn = pool.acquire().await.unwrap();
        let sql = resolve_or_create(&mut conn, &name("sql")).await.unwrap();
        assert_eq!(Some(&sql), graph.find_by_name("SQL"));
    }

    #[tokio::test]
    async fn resolves_aliases_to_the_graph_skill() {
        let (pool, graph) = pool_with_graph().await;
        let mut conn = pool.acquire().await.unwrap();
        let go = resolve_or_create(&mut conn, &name("go")).await.unwrap();
        assert_eq!(go.name, "Golang");
        assert_eq!(go.source, SkillSource::Graph);
        assert_eq!(Some(&go), graph.find_by_name("Go"));
    }

    #[tokio::test]
    async fn creates_a_custom_skill_once() {
        let (pool, graph) = pool_with_graph().await;
        let mut conn = pool.acquire().await.unwrap();
        let rust = resolve_or_create(&mut conn, &name("Rust")).await.unwrap();
        assert_eq!(rust.source, SkillSource::Custom);
        assert_eq!(rust.id.get(), SkillId::CUSTOM_START);
        let elixir = resolve_or_create(&mut conn, &name("Elixir")).await.unwrap();
        assert_eq!(elixir.id.get(), SkillId::CUSTOM_START + 1);
        assert_eq!(rust.parent, None);
        let again = resolve_or_create(&mut conn, &name("RUST")).await.unwrap();
        assert_eq!(again, rust);
        drop(conn);
        assert_eq!(list(&pool).await.unwrap().len(), graph.len() + 2);
    }

    #[tokio::test]
    async fn a_graph_that_gains_a_custom_skill_promotes_it_and_keeps_profile_links() {
        let (pool, _) = pool_with_graph().await;
        let new: crate::domain::profile::NewProfile = serde_json::from_str(
            r#"{"name": "Ada", "years_experience": 1,
                "goal": {"kind": "stack", "title": "T", "targets": ["Rust"]},
                "skills": [{"name": "rust", "level": 2}]}"#,
        )
        .unwrap();
        let profile = crate::store::profiles::create(&pool, &new).await.unwrap();
        assert_eq!(profile.goal.targets[0].source, SkillSource::Custom);

        let grown = SkillGraph::from_json(
            r#"[{"id": 7, "name": "Systems", "parent_id": null},
                {"id": 8, "name": "Rust", "parent_id": 7}]"#,
        )
        .unwrap();
        sync_graph(&pool, &grown).await.unwrap();

        let reloaded = crate::store::profiles::find(&pool, profile.id)
            .await
            .unwrap()
            .unwrap();
        let rust = &reloaded.goal.targets[0];
        assert_eq!((rust.id.get(), rust.source), (8, SkillSource::Graph));
        assert_eq!(rust.parent, Some(SkillId::new(7)));
        assert_eq!(reloaded.skills[0].skill, *rust);
    }
}
