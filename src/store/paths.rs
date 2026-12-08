//! The `paths`, `path_steps` and `progress_events` tables.
//!
//! Saving a version runs inside the caller's [`WriteTx`], so the caller can check the gap
//! it planned for in the same transaction. Setting a status runs in its own write
//! transaction, and reads that span several statements run in one read transaction.

use std::collections::HashMap;

use sqlx::{FromRow, SqliteConnection, SqlitePool};

use super::{StoreError, WriteTx, skills::SkillRow};
use crate::domain::{
    path::{Advisor, LearningPath, Minutes, PathStep, PlannedStep, StepStatus, Version},
    profile::ProfileId,
    progress::{ProgressEvent, ProgressKind, Timestamp},
    skill::SkillId,
};

#[derive(FromRow)]
struct PathRow {
    id: i64,
    version: i64,
    advisor: String,
    fallback_reason: Option<String>,
}

#[derive(FromRow)]
struct StepRow {
    #[sqlx(flatten)]
    skill: SkillRow,
    est_minutes: i64,
    status: String,
    rationale: String,
    skip_reason: Option<String>,
}

/// An event; the skill columns are all `NULL` for `path_changed` (a `LEFT JOIN`).
#[derive(FromRow)]
struct EventRow {
    kind: String,
    version: i64,
    at: String,
    id: Option<i64>,
    name: Option<String>,
    parent_id: Option<i64>,
    source: Option<String>,
}

impl TryFrom<StepRow> for PathStep {
    type Error = StoreError;

    fn try_from(row: StepRow) -> Result<Self, Self::Error> {
        let minutes = u32::try_from(row.est_minutes).map_err(StoreError::corrupt)?;
        Ok(Self {
            skill: row.skill.try_into()?,
            est_minutes: Minutes::try_from(minutes).map_err(StoreError::corrupt)?,
            status: row.status.parse().map_err(StoreError::corrupt)?,
            rationale: row.rationale,
            skip_reason: row.skip_reason,
        })
    }
}

impl TryFrom<EventRow> for ProgressEvent {
    type Error = StoreError;

    fn try_from(row: EventRow) -> Result<Self, Self::Error> {
        let skill = match (row.id, row.name, row.source) {
            (Some(id), Some(name), Some(source)) => Some(
                SkillRow {
                    id,
                    name,
                    parent_id: row.parent_id,
                    source,
                }
                .try_into()?,
            ),
            _ => None,
        };
        Ok(Self {
            kind: row.kind.parse().map_err(StoreError::corrupt)?,
            version: Version::try_from(row.version).map_err(StoreError::corrupt)?,
            skill,
            at: Timestamp::try_from(row.at).map_err(StoreError::corrupt)?,
        })
    }
}

/// The result of [`set_status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusChange {
    /// The profile has no path yet.
    NoPath,
    /// The latest path has no step for that skill.
    NoStep,
    /// The step already had that status; nothing was written.
    Unchanged,
    /// The status changed and an event was recorded.
    Changed,
}

/// The latest version of `profile`'s path and the one before it, read in one transaction
/// so a concurrent save can't slip between them.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn latest_two(
    pool: &SqlitePool,
    profile: ProfileId,
) -> Result<(Option<LearningPath>, Option<LearningPath>), StoreError> {
    let mut tx = pool.begin().await?;
    let rows: Vec<PathRow> = sqlx::query_as(
        "SELECT id, version, advisor, fallback_reason FROM paths
         WHERE profile_id = ? ORDER BY version DESC LIMIT 2",
    )
    .bind(profile.get())
    .fetch_all(&mut *tx)
    .await?;
    let mut paths = Vec::with_capacity(rows.len());
    for row in rows {
        paths.push(load(&mut tx, row).await?);
    }
    tx.commit().await?;
    let mut paths = paths.into_iter();
    Ok((paths.next(), paths.next()))
}

/// The latest version of `profile`'s path, if it has one.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn latest(
    pool: &SqlitePool,
    profile: ProfileId,
) -> Result<Option<LearningPath>, StoreError> {
    let mut conn = pool.acquire().await?;
    match latest_row(&mut conn, profile).await? {
        Some(row) => Ok(Some(load(&mut conn, row).await?)),
        None => Ok(None),
    }
}

/// [`latest`], read inside `tx`, so a gap change and the replan it triggers see one state.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn latest_in(
    tx: &mut WriteTx,
    profile: ProfileId,
) -> Result<Option<LearningPath>, StoreError> {
    let conn = tx.conn();
    match latest_row(conn, profile).await? {
        Some(row) => Ok(Some(load(conn, row).await?)),
        None => Ok(None),
    }
}

/// Writes `plan` as the next version of `profile`'s path, unless it equals the latest
/// version (see [`LearningPath::next_version`]), together with a `path_changed` event.
/// Statuses are remembered across every earlier version. Returns the new version, if any.
///
/// # Errors
/// Returns [`StoreError`] on any database failure; roll back by dropping `tx`.
pub async fn save_plan(
    tx: &mut WriteTx,
    profile: ProfileId,
    plan: Vec<PlannedStep>,
    advisor: Advisor,
) -> Result<Option<LearningPath>, StoreError> {
    let conn = tx.conn();
    let latest = match latest_row(conn, profile).await? {
        Some(row) => Some(load(conn, row).await?),
        None => None,
    };
    let remembered = remembered_statuses(conn, profile).await?;
    let Some(path) = LearningPath::next_version(latest.as_ref(), plan, advisor, &remembered) else {
        return Ok(None);
    };

    let path_id: i64 = sqlx::query_scalar(
        "INSERT INTO paths (profile_id, version, advisor, fallback_reason)
         VALUES (?, ?, ?, ?) RETURNING id",
    )
    .bind(profile.get())
    .bind(path.version.get())
    .bind(path.produced_by.as_str())
    .bind(path.produced_by.reason())
    .fetch_one(&mut *conn)
    .await?;
    for (position, step) in (0_i64..).zip(&path.steps) {
        sqlx::query(
            "INSERT INTO path_steps
                 (path_id, position, skill_id, est_minutes, status, rationale, skip_reason)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(path_id)
        .bind(position)
        .bind(step.skill.id.get())
        .bind(step.est_minutes.get())
        .bind(step.status.as_str())
        .bind(step.rationale.as_str())
        .bind(step.skip_reason.as_deref())
        .execute(&mut *conn)
        .await?;
    }
    record(conn, profile, path_id, None, ProgressKind::PathChanged).await?;
    Ok(Some(path))
}

/// Sets the status of `skill`'s step in the latest version of `profile`'s path, and
/// records the matching event, in one write transaction.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored status.
pub async fn set_status(
    pool: &SqlitePool,
    profile: ProfileId,
    skill: SkillId,
    status: StepStatus,
) -> Result<StatusChange, StoreError> {
    let mut tx = WriteTx::begin(pool).await?;
    let conn = tx.conn();
    let Some(path) = latest_row(conn, profile).await? else {
        return Ok(StatusChange::NoPath);
    };
    let current: Option<String> =
        sqlx::query_scalar("SELECT status FROM path_steps WHERE path_id = ? AND skill_id = ?")
            .bind(path.id)
            .bind(skill.get())
            .fetch_optional(&mut *conn)
            .await?;
    let Some(current) = current else {
        return Ok(StatusChange::NoStep);
    };
    if current.parse::<StepStatus>().map_err(StoreError::corrupt)? == status {
        return Ok(StatusChange::Unchanged);
    }

    sqlx::query("UPDATE path_steps SET status = ? WHERE path_id = ? AND skill_id = ?")
        .bind(status.as_str())
        .bind(path.id)
        .bind(skill.get())
        .execute(&mut *conn)
        .await?;
    record(conn, profile, path.id, Some(skill), status.into()).await?;
    tx.commit().await?;
    Ok(StatusChange::Changed)
}

/// The `limit` most recent events of `profile`, newest first.
///
/// # Errors
/// Returns [`StoreError`] on any database failure or an invalid stored row.
pub async fn history(
    pool: &SqlitePool,
    profile: ProfileId,
    limit: u32,
) -> Result<Vec<ProgressEvent>, StoreError> {
    let rows: Vec<EventRow> = sqlx::query_as(
        "SELECT e.kind, p.version, e.at, s.id, s.name, s.parent_id, s.source
         FROM progress_events e
         JOIN paths p ON p.id = e.path_id
         LEFT JOIN skills s ON s.id = e.skill_id
         WHERE e.profile_id = ? ORDER BY e.id DESC LIMIT ?",
    )
    .bind(profile.get())
    .bind(limit)
    .fetch_all(pool)
    .await?;
    rows.into_iter().map(ProgressEvent::try_from).collect()
}

async fn latest_row(
    conn: &mut SqliteConnection,
    profile: ProfileId,
) -> Result<Option<PathRow>, StoreError> {
    Ok(sqlx::query_as(
        "SELECT id, version, advisor, fallback_reason FROM paths
         WHERE profile_id = ? ORDER BY version DESC LIMIT 1",
    )
    .bind(profile.get())
    .fetch_optional(&mut *conn)
    .await?)
}

/// The last status of every skill in any version of `profile`'s path (later versions win).
async fn remembered_statuses(
    conn: &mut SqliteConnection,
    profile: ProfileId,
) -> Result<HashMap<SkillId, StepStatus>, StoreError> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT ps.skill_id, ps.status FROM path_steps ps JOIN paths p ON p.id = ps.path_id
         WHERE p.profile_id = ? ORDER BY p.version",
    )
    .bind(profile.get())
    .fetch_all(&mut *conn)
    .await?;
    rows.into_iter()
        .map(|(skill, status)| {
            let status = status.parse().map_err(StoreError::corrupt)?;
            Ok((SkillId::new(skill), status))
        })
        .collect()
}

async fn load(conn: &mut SqliteConnection, row: PathRow) -> Result<LearningPath, StoreError> {
    let produced_by =
        Advisor::from_stored(&row.advisor, row.fallback_reason).map_err(StoreError::corrupt)?;
    let steps: Vec<StepRow> = sqlx::query_as(
        "SELECT s.id, s.name, s.parent_id, s.source, ps.est_minutes, ps.status, ps.rationale,
                ps.skip_reason
         FROM path_steps ps JOIN skills s ON s.id = ps.skill_id
         WHERE ps.path_id = ? ORDER BY ps.position",
    )
    .bind(row.id)
    .fetch_all(&mut *conn)
    .await?;
    Ok(LearningPath {
        version: Version::try_from(row.version).map_err(StoreError::corrupt)?,
        produced_by,
        steps: steps
            .into_iter()
            .map(PathStep::try_from)
            .collect::<Result<_, _>>()?,
    })
}

async fn record(
    conn: &mut SqliteConnection,
    profile: ProfileId,
    path_id: i64,
    skill: Option<SkillId>,
    kind: ProgressKind,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO progress_events (profile_id, path_id, skill_id, kind) VALUES (?, ?, ?, ?)",
    )
    .bind(profile.get())
    .bind(path_id)
    .bind(skill.map(SkillId::get))
    .bind(kind.as_str())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        domain::{
            gap,
            path::rule_plan,
            profile::{GoalKind, NewGoal, NewProfile, Profile, SkillName, Years},
            skill::SkillGraph,
        },
        store::{profiles, test_support::pool_with_graph},
    };

    async fn profile(pool: &SqlitePool) -> Profile {
        let name = |raw: &str| SkillName::try_from(raw.to_owned()).unwrap();
        let goal = NewGoal {
            kind: GoalKind::Stack,
            title: "Data".to_owned(),
            targets: vec![name("PostgreSQL"), name("Rust")],
        };
        let new = NewProfile::new("Ada", Years::default(), goal, vec![]).unwrap();
        profiles::create(pool, &new).await.unwrap()
    }

    fn plan(graph: &SkillGraph, profile: &Profile) -> Vec<PlannedStep> {
        rule_plan(
            graph,
            &profile.goal,
            &gap::analyze(graph, profile, &[]),
            None,
        )
    }

    /// Saves `plan` in its own committed transaction.
    async fn save(
        pool: &SqlitePool,
        id: ProfileId,
        plan: Vec<PlannedStep>,
    ) -> Option<LearningPath> {
        let mut tx = WriteTx::begin(pool).await.unwrap();
        let saved = save_plan(&mut tx, id, plan, Advisor::RULES).await.unwrap();
        tx.commit().await.unwrap();
        saved
    }

    /// Whether `id` has a path, read both ways (pool and transaction), which must agree.
    async fn has_path(pool: &SqlitePool, id: ProfileId) -> bool {
        let outside = latest(pool, id).await.unwrap();
        let mut tx = WriteTx::begin(pool).await.unwrap();
        let inside = latest_in(&mut tx, id).await.unwrap();
        assert_eq!(outside, inside);
        inside.is_some()
    }

    #[tokio::test]
    async fn saves_versions_only_when_the_plan_changes() {
        let (pool, graph) = pool_with_graph().await;
        let ada = profile(&pool).await;
        assert!(!has_path(&pool, ada.id).await);

        let steps = plan(&graph, &ada);
        let v1 = save(&pool, ada.id, steps.clone()).await.unwrap();
        assert_eq!(v1.version, Version::FIRST);
        assert!(has_path(&pool, ada.id).await);
        assert_eq!(save(&pool, ada.id, steps.clone()).await, None);

        let v2 = save(&pool, ada.id, steps[1..].to_vec()).await.unwrap();
        assert_eq!(v2.version.get(), 2);
        let (latest, previous) = latest_two(&pool, ada.id).await.unwrap();
        assert_eq!(latest, Some(v2));
        assert_eq!(previous.unwrap().steps.len(), steps.len());
    }

    #[tokio::test]
    async fn statuses_change_once_and_carry_into_the_next_version() {
        let (pool, graph) = pool_with_graph().await;
        let ada = profile(&pool).await;
        let sql = graph.find_by_name("SQL").unwrap().id;
        let early = set_status(&pool, ada.id, sql, StepStatus::Done)
            .await
            .unwrap();
        assert_eq!(early, StatusChange::NoPath);

        let steps = plan(&graph, &ada);
        save(&pool, ada.id, steps.clone()).await;
        let done = set_status(&pool, ada.id, sql, StepStatus::Done)
            .await
            .unwrap();
        assert_eq!(done, StatusChange::Changed);
        let again = set_status(&pool, ada.id, sql, StepStatus::Done)
            .await
            .unwrap();
        assert_eq!(again, StatusChange::Unchanged);
        let docker = graph.find_by_name("Docker").unwrap().id;
        let missing = set_status(&pool, ada.id, docker, StepStatus::Done)
            .await
            .unwrap();
        assert_eq!(missing, StatusChange::NoStep);

        let mut reordered = steps;
        reordered.reverse();
        let v2 = save(&pool, ada.id, reordered).await.unwrap();
        let carried = v2.steps.iter().find(|s| s.skill.id == sql).unwrap();
        assert_eq!(carried.status, StepStatus::Done);

        let kinds: Vec<ProgressKind> = history(&pool, ada.id, 10)
            .await
            .unwrap()
            .into_iter()
            .map(|e| e.kind)
            .collect();
        let expected = [
            ProgressKind::PathChanged,
            ProgressKind::Done,
            ProgressKind::PathChanged,
        ];
        assert_eq!(kinds, expected);
    }

    #[tokio::test]
    async fn a_step_that_leaves_and_returns_keeps_its_status() {
        let (pool, graph) = pool_with_graph().await;
        let ada = profile(&pool).await;
        let steps = plan(&graph, &ada);
        let sql = graph.find_by_name("SQL").unwrap().id;
        save(&pool, ada.id, steps.clone()).await;
        set_status(&pool, ada.id, sql, StepStatus::Done)
            .await
            .unwrap();

        let without_sql: Vec<_> = steps
            .iter()
            .filter(|s| s.skill.id != sql)
            .cloned()
            .collect();
        save(&pool, ada.id, without_sql).await.unwrap();
        let v3 = save(&pool, ada.id, steps).await.unwrap();
        assert_eq!(v3.version.get(), 3);
        let back = v3.steps.iter().find(|s| s.skill.id == sql).unwrap();
        assert_eq!(back.status, StepStatus::Done);
    }

    #[tokio::test]
    async fn history_names_the_skill_and_version() {
        let (pool, graph) = pool_with_graph().await;
        let ada = profile(&pool).await;
        save(&pool, ada.id, plan(&graph, &ada)).await;
        let sql = graph.find_by_name("SQL").unwrap();
        set_status(&pool, ada.id, sql.id, StepStatus::Skipped)
            .await
            .unwrap();
        let events = history(&pool, ada.id, 2).await.unwrap();
        assert_eq!(events[0].kind, ProgressKind::Skipped);
        assert_eq!(events[0].skill.as_ref(), Some(sql));
        assert_eq!(events[0].version, Version::FIRST);
        assert_eq!(events[1].kind, ProgressKind::PathChanged);
        assert_eq!(events[1].skill, None);
    }
}
