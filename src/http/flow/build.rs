//! Building and saving a path: asking the advisor with no transaction open, then saving
//! in a short write transaction that checks nothing changed meanwhile (decision D9), plus
//! moves and the replan after a gap change. A failure the path's badge doesn't show is
//! reported with the result, so it is never silent.

use anyhow::anyhow;

use super::{find_profile, gap_in, no_path, profile_with_gap, report_of};
use crate::{
    AppState,
    advisor::AdviceRequest,
    domain::{
        gap::Gap,
        path::{Advisor, LearningPath, StepMove},
        profile::{Profile, ProfileId},
        progress::PathReport,
    },
    error::AppError,
    store::{self, WriteTx},
};

/// The outcome of [`build_path`] or [`move_step`].
pub(crate) enum Built {
    /// The plan differed (or there was no path), so a new version was saved.
    Created(PathReport),
    /// The plan equals the latest version; nothing was saved. `fallback` is the reason
    /// when Claude failed, the rules' plan matched, and the path's badge doesn't say so.
    Unchanged {
        report: PathReport,
        fallback: Option<String>,
    },
}

/// Plans profile `id`'s path from its current gap (asking the advisor) and saves it as a
/// new version if it differs from the latest. An LLM failure is not an error: the rule
/// plan is saved, tagged with the reason.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database
/// failure; [`AppError::Internal`] if the path can't be read back after saving.
pub(crate) async fn build_path(state: &AppState, id: ProfileId) -> Result<Built, AppError> {
    let (profile, gap) = profile_with_gap(state, id).await?;
    let previous = store::paths::latest(state.pool(), id).await?;
    let planned = plan_and_save(state, &profile, &gap, previous.as_ref()).await?;
    built(
        state,
        id,
        planned.saved.is_some(),
        Some(planned.produced_by),
    )
    .await
}

/// Moves one step of profile `id`'s path (an accepted proposal, or the developer's own
/// choice) and saves the result as a new version. The version keeps the advisor of the
/// one it reorders: the steps, estimates and rationales are still that advisor's. The
/// move is checked against the latest version, whichever version was reviewed.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile, no path, or no step for a skill in
/// the move; [`AppError::BadMove`] if the step isn't to do or the move breaks the order;
/// [`AppError::Store`] on a database failure.
pub(crate) async fn move_step(
    state: &AppState,
    id: ProfileId,
    step_move: StepMove,
) -> Result<Built, AppError> {
    find_profile(state, id).await?;
    let mut tx = WriteTx::begin(state.pool()).await?;
    let path = store::paths::latest_in(&mut tx, id)
        .await?
        .ok_or_else(|| no_path(id))?;
    let plan = step_move.apply(state.graph(), &path)?;
    let saved = store::paths::save_plan(&mut tx, id, plan, path.produced_by).await?;
    tx.commit().await?;
    built(state, id, saved.is_some(), None).await
}

/// The report after a save that `created` a version, or found the plan unchanged. For an
/// unchanged plan, the fallback reason of the advisor that `attempted` it is kept when the
/// path's own badge doesn't already show it (Claude failed on a path Claude made).
async fn built(
    state: &AppState,
    id: ProfileId,
    created: bool,
    attempted: Option<Advisor>,
) -> Result<Built, AppError> {
    let report = report_of(state, id)
        .await?
        .ok_or_else(|| anyhow!("profile {id} has no path right after saving one"))?;
    if created {
        return Ok(Built::Created(report));
    }
    let fallback = attempted
        .filter(|advisor| *advisor != report.path.produced_by)
        .and_then(|advisor| advisor.reason().map(str::to_owned));
    Ok(Built::Unchanged { report, fallback })
}

/// Commits a gap change, then replans if the profile has a path and the gap changed.
/// Once the change is committed it has happened, so a failed replan is logged rather
/// than returned: the path is derived from the gap, and the next build catches it up.
pub(super) async fn finish_gap_change(
    state: &AppState,
    mut tx: WriteTx,
    profile: &Profile,
    before: &Gap,
) -> Result<Gap, AppError> {
    let after = gap_in(state, &mut tx, profile).await?;
    let previous = store::paths::latest_in(&mut tx, profile.id).await?;
    tx.commit().await?;
    if let Some(previous) = &previous
        && after != *before
        && let Err(error) = plan_and_save(state, profile, &after, Some(previous)).await
    {
        // Debug output keeps the source chain that the client-facing message hides.
        tracing::error!(profile = %profile.id, error = ?error, "replan after a gap change failed");
    }
    Ok(after)
}

/// What [`plan_and_save`] did: the version it saved, if the plan changed anything, and
/// the advisor whose plan it was.
struct Planned {
    saved: Option<LearningPath>,
    produced_by: Advisor,
}

/// Asks the advisor to plan `gap` (with no transaction open, showing it `previous`, the
/// latest path, so an LLM plan can keep what still fits), then saves the plan in one write
/// transaction. If the gap changed in the meantime, or another version (a move, another
/// build) was saved, the rule plan for the gap as it is now, from the latest version, is
/// saved instead (see [`Advice::redo_with_rules`](crate::advisor::Advice::redo_with_rules)),
/// so nothing saved meanwhile is undone.
async fn plan_and_save(
    state: &AppState,
    profile: &Profile,
    gap: &Gap,
    previous: Option<&LearningPath>,
) -> Result<Planned, AppError> {
    let advice = state
        .advisor()
        .advise(&request(state, profile, gap, previous))
        .await;
    let mut tx = WriteTx::begin(state.pool()).await?;
    let current = gap_in(state, &mut tx, profile).await?;
    let latest = store::paths::latest_in(&mut tx, profile.id).await?;
    let version = |path: Option<&LearningPath>| path.map(|path| path.version);
    let advice = if current == *gap && version(latest.as_ref()) == version(previous) {
        advice
    } else {
        advice.redo_with_rules(&request(state, profile, &current, latest.as_ref()))
    };
    let produced_by = advice.produced_by.clone();
    let saved =
        store::paths::save_plan(&mut tx, profile.id, advice.steps, advice.produced_by).await?;
    tx.commit().await?;
    Ok(Planned { saved, produced_by })
}

fn request<'a>(
    state: &'a AppState,
    profile: &'a Profile,
    gap: &'a Gap,
    previous: Option<&'a LearningPath>,
) -> AdviceRequest<'a> {
    AdviceRequest {
        graph: state.graph(),
        profile,
        gap,
        previous,
    }
}
