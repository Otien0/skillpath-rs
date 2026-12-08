//! The request flows the JSON API and the HTML pages share: load from `store`, compute
//! with `domain`, write back. Each returns [`AppError`], so both front ends map errors the
//! same way.
//!
//! Writes go through a [`WriteTx`], and inside one a flow uses only that transaction. The
//! path advisor (an LLM call that can take seconds) never runs inside one, so it never
//! holds SQLite's write lock (decision D9): a flow reads the gap, asks the advisor, then
//! saves in a short transaction that checks the gap is still the one advised on. A gap
//! change commits first and the replan follows; the path is derived from the gap, so if
//! the replan fails (or the client goes away mid-call), the next build catches it up.

use anyhow::anyhow;

use crate::{
    AppState,
    advisor::AdviceRequest,
    domain::{
        gap::{self, Gap},
        path::{LearningPath, StepStatus},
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

/// Adds the skill called `name` to profile `id`'s gap (or restores it), replans if the
/// profile has a path and the gap changed, and returns the new gap.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database
/// failure before the gap change commits.
pub(super) async fn add_to_gap(
    state: &AppState,
    id: ProfileId,
    name: &SkillName,
) -> Result<Gap, AppError> {
    let profile = find_profile(state, id).await?;
    let mut tx = WriteTx::begin(state.pool()).await?;
    let before = gap_in(state, &mut tx, &profile).await?;
    store::gaps::add(&mut tx, id, name).await?;
    finish_gap_change(state, tx, &profile, &before).await
}

/// Takes `skill` out of profile `id`'s gap, replans if the profile has a path, and returns
/// the new gap. A skill that is only there because the user added it loses that add; any
/// other skill gets a remove.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile or skill; [`AppError::Store`] on a
/// database failure before the gap change commits.
pub(super) async fn remove_from_gap(
    state: &AppState,
    id: ProfileId,
    skill: SkillId,
) -> Result<Gap, AppError> {
    let profile = find_profile(state, id).await?;
    let mut tx = WriteTx::begin(state.pool()).await?;
    let before = gap_in(state, &mut tx, &profile).await?;
    let found = if before.is_added(skill) {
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
    finish_gap_change(state, tx, &profile, &before).await
}

/// Plans profile `id`'s path from its current gap (asking the advisor) and saves it as a
/// new version if it differs from the latest. An LLM failure is not an error: the rule
/// plan is saved, tagged with the reason.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database
/// failure; [`AppError::Internal`] if the path can't be read back after saving.
pub(super) async fn build_path(state: &AppState, id: ProfileId) -> Result<Built, AppError> {
    let (profile, gap) = profile_with_gap(state, id).await?;
    let created = plan_and_save(state, &profile, &gap).await?.is_some();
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

/// Commits a gap change, then replans if the profile has a path and the gap changed.
/// Once the change is committed it has happened, so a failed replan is logged rather
/// than returned: the path is derived from the gap, and the next build catches it up.
async fn finish_gap_change(
    state: &AppState,
    mut tx: WriteTx,
    profile: &Profile,
    before: &Gap,
) -> Result<Gap, AppError> {
    let after = gap_in(state, &mut tx, profile).await?;
    let has_path = store::paths::exists(&mut tx, profile.id).await?;
    tx.commit().await?;
    if has_path
        && after != *before
        && let Err(error) = plan_and_save(state, profile, &after).await
    {
        tracing::error!(profile = %profile.id, %error, "replan after a gap change failed");
    }
    Ok(after)
}

/// Asks the advisor to plan `gap` (with no transaction open), then saves the plan in one
/// write transaction. If the gap changed in the meantime, the rule plan for the gap as it
/// is now is saved instead (see [`Advice::redo_with_rules`](crate::advisor::Advice::redo_with_rules)).
async fn plan_and_save(
    state: &AppState,
    profile: &Profile,
    gap: &Gap,
) -> Result<Option<LearningPath>, AppError> {
    let advice = state.advisor().advise(&request(state, profile, gap)).await;
    let mut tx = WriteTx::begin(state.pool()).await?;
    let current = gap_in(state, &mut tx, profile).await?;
    let advice = if current == *gap {
        advice
    } else {
        advice.redo_with_rules(&request(state, profile, &current))
    };
    let saved =
        store::paths::save_plan(&mut tx, profile.id, advice.steps, advice.produced_by).await?;
    tx.commit().await?;
    Ok(saved)
}

fn request<'a>(state: &'a AppState, profile: &'a Profile, gap: &'a Gap) -> AdviceRequest<'a> {
    AdviceRequest {
        graph: state.graph(),
        profile,
        gap,
    }
}
