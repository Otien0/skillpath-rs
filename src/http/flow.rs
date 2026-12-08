//! The request flows the JSON API and the HTML pages share: load from `store`, compute
//! with `domain`, write back. Each returns [`AppError`], so both front ends map errors the
//! same way.
//!
//! A change and everything it implies (a gap change and the replanned path version) go
//! through one [`WriteTx`]: they commit together or not at all, and the replan sees the
//! gap as the change left it. Inside a transaction a flow uses only that transaction.

use anyhow::anyhow;

use crate::{
    AppState,
    domain::{
        gap::{self, Gap},
        path::{self, Advisor, LearningPath, StepStatus},
        profile::{Profile, ProfileId, SkillName},
        progress::PathReport,
        skill::SkillId,
    },
    error::AppError,
    store::{self, WriteTx, paths::StatusChange},
};

/// How many recent events a path report includes.
const HISTORY: u32 = 8;

/// The outcome of [`build_path`].
pub(super) enum Built {
    /// The plan differed (or there was no path), so a new version was saved.
    Created(PathReport),
    /// The plan equals the latest version; nothing was saved.
    Unchanged(PathReport),
}

/// Loads a profile.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
pub(super) async fn find_profile(state: &AppState, id: ProfileId) -> Result<Profile, AppError> {
    store::profiles::find(state.pool(), id)
        .await?
        .ok_or(AppError::NotFound {
            entity: "profile",
            id: id.get(),
        })
}

/// Loads a profile and computes its gap.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
pub(super) async fn profile_with_gap(
    state: &AppState,
    id: ProfileId,
) -> Result<(Profile, Gap), AppError> {
    let profile = find_profile(state, id).await?;
    let overrides = store::gaps::overrides(state.pool(), id).await?;
    let gap = gap::analyze(state.graph(), &profile, &overrides);
    Ok((profile, gap))
}

/// Adds the skill called `name` to profile `id`'s gap (or restores it), saves a new path
/// version if the profile has a path and the plan changed, and returns the new gap.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database
/// failure, in which case nothing is written.
pub(super) async fn add_to_gap(
    state: &AppState,
    id: ProfileId,
    name: &SkillName,
) -> Result<Gap, AppError> {
    let profile = find_profile(state, id).await?;
    let mut tx = WriteTx::begin(state.pool()).await?;
    store::gaps::add(&mut tx, id, name).await?;
    let gap = replan_if_built(state, &mut tx, &profile).await?;
    tx.commit().await?;
    Ok(gap)
}

/// Takes `skill` out of profile `id`'s gap, saves a new path version if the profile has a
/// path and the plan changed, and returns the new gap. A skill that is only there because
/// the user added it loses that add; any other skill gets a remove.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile or skill; [`AppError::Store`] on a
/// database failure, in which case nothing is written.
pub(super) async fn remove_from_gap(
    state: &AppState,
    id: ProfileId,
    skill: SkillId,
) -> Result<Gap, AppError> {
    let profile = find_profile(state, id).await?;
    let mut tx = WriteTx::begin(state.pool()).await?;
    let gap = gap_in(state, &mut tx, &profile).await?;
    let found = if gap.is_added(skill) {
        store::gaps::clear(&mut tx, id, skill).await?
    } else {
        store::gaps::remove(&mut tx, id, skill).await?
    };
    if !found {
        return Err(AppError::NotFound {
            entity: "skill",
            id: skill.get(),
        });
    }
    let gap = replan_if_built(state, &mut tx, &profile).await?;
    tx.commit().await?;
    Ok(gap)
}

/// Plans profile `id`'s path from its current gap and saves it as a new version if it
/// differs from the latest.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database
/// failure; [`AppError::Internal`] if the path can't be read back after saving.
pub(super) async fn build_path(state: &AppState, id: ProfileId) -> Result<Built, AppError> {
    let profile = find_profile(state, id).await?;
    let mut tx = WriteTx::begin(state.pool()).await?;
    let gap = gap_in(state, &mut tx, &profile).await?;
    let created = save_plan(state, &mut tx, &profile, &gap).await?.is_some();
    tx.commit().await?;
    let report = report_of(state, id)
        .await?
        .ok_or_else(|| anyhow!("profile {id} has no path right after saving one"))?;
    Ok(if created {
        Built::Created(report)
    } else {
        Built::Unchanged(report)
    })
}

/// Sets the status of `skill`'s step in profile `id`'s current path and returns the report.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile, the profile has no path, or the path
/// has no step for `skill`; [`AppError::Store`] on a database failure.
pub(super) async fn set_step(
    state: &AppState,
    id: ProfileId,
    skill: SkillId,
    status: StepStatus,
) -> Result<PathReport, AppError> {
    find_profile(state, id).await?;
    match store::paths::set_status(state.pool(), id, skill, status).await? {
        StatusChange::NoPath => Err(no_path(id)),
        StatusChange::NoStep => Err(AppError::NotFound {
            entity: "step for skill",
            id: skill.get(),
        }),
        StatusChange::Unchanged | StatusChange::Changed => {
            report_of(state, id).await?.ok_or_else(|| no_path(id))
        }
    }
}

/// Profile `id`'s current path with progress, changes and history; `None` if it has none.
/// Callers check that the profile exists.
///
/// # Errors
/// [`AppError::Store`] on a database failure.
pub(super) async fn report_of(
    state: &AppState,
    id: ProfileId,
) -> Result<Option<PathReport>, AppError> {
    let (latest, previous) = store::paths::latest_two(state.pool(), id).await?;
    let Some(latest) = latest else {
        return Ok(None);
    };
    let history = store::paths::history(state.pool(), id, HISTORY).await?;
    Ok(Some(PathReport::new(latest, previous.as_ref(), history)))
}

/// The error for a profile that has no path yet.
pub(super) fn no_path(id: ProfileId) -> AppError {
    AppError::NotFound {
        entity: "path for profile",
        id: id.get(),
    }
}

/// `profile`'s gap as `tx` sees it.
async fn gap_in(state: &AppState, tx: &mut WriteTx, profile: &Profile) -> Result<Gap, AppError> {
    let overrides = store::gaps::overrides_in(tx, profile.id).await?;
    Ok(gap::analyze(state.graph(), profile, &overrides))
}

/// After a gap change: recomputes the gap, and a profile that has a path gets a new version
/// of it if the plan changed (the "what happens when the path changes" flow).
async fn replan_if_built(
    state: &AppState,
    tx: &mut WriteTx,
    profile: &Profile,
) -> Result<Gap, AppError> {
    let gap = gap_in(state, tx, profile).await?;
    if store::paths::exists(tx, profile.id).await? {
        save_plan(state, tx, profile, &gap).await?;
    }
    Ok(gap)
}

async fn save_plan(
    state: &AppState,
    tx: &mut WriteTx,
    profile: &Profile,
    gap: &Gap,
) -> Result<Option<LearningPath>, AppError> {
    let plan = path::rule_plan(state.graph(), &profile.goal, gap);
    Ok(store::paths::save_plan(tx, profile.id, plan, Advisor::RULES).await?)
}
