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
    advisor::{AdviceRequest, Review, ReviewRequest},
    domain::{
        gap::{self, Gap},
        path::{LearningPath, StepMove, StepStatus},
        practice::{Day, StudyMinutes, StudySession, Today},
        profile::{Profile, ProfileId, SkillName},
        progress::PathReport,
        skill::{Skill, SkillId},
    },
    error::AppError,
    store::{self, WriteTx, paths::StatusChange},
};

/// How many recent events a path report includes.
const HISTORY: u32 = 8;

/// Everything the profile page shows.
pub(super) struct ProfilePage {
    pub profile: Profile,
    pub gap: Gap,
    pub report: Option<PathReport>,
    /// Today's practice plan; `None` before the first path.
    pub today: Option<Today>,
    /// Every skill, for the name suggestions.
    pub skills: Vec<Skill>,
}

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
    let previous = store::paths::latest(state.pool(), id).await?;
    let created = plan_and_save(state, &profile, &gap, previous.as_ref())
        .await?
        .is_some();
    built(state, id, created).await
}

/// Asks the advisor to argue about the order of profile `id`'s path ("Challenge the
/// order", decision D11). An LLM failure is not an error: the rules defend the order,
/// tagged with the reason.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile or it has no path yet;
/// [`AppError::Store`] on a database failure.
pub(super) async fn review_path(state: &AppState, id: ProfileId) -> Result<Review, AppError> {
    let profile = find_profile(state, id).await?;
    let path = store::paths::latest(state.pool(), id)
        .await?
        .ok_or_else(|| no_path(id))?;
    let request = ReviewRequest {
        graph: state.graph(),
        profile: &profile,
        path: &path,
    };
    Ok(state.advisor().review(&request).await)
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
pub(super) async fn move_step(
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
    built(state, id, saved.is_some()).await
}

/// The report after a save that `created` a version, or found the plan unchanged.
async fn built(state: &AppState, id: ProfileId, created: bool) -> Result<Built, AppError> {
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

/// Profile `id`'s plan for today: the step to study, the daily rhythm and the forecast.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile or it has no path yet;
/// [`AppError::Store`] on a database failure.
pub(super) async fn today_of(state: &AppState, id: ProfileId) -> Result<Today, AppError> {
    let path = latest_path(state, id).await?;
    today_for(state, id, &path, state.today()).await
}

/// Profile `id`'s page: the profile, its gap, its path report, today's plan and the skills.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
pub(super) async fn page_of(state: &AppState, id: ProfileId) -> Result<ProfilePage, AppError> {
    let (profile, gap) = profile_with_gap(state, id).await?;
    let report = report_of(state, id).await?;
    let today = match &report {
        Some(report) => Some(today_for(state, id, &report.path, state.today()).await?),
        None => None,
    };
    let skills = store::skills::list(state.pool()).await?;
    Ok(ProfilePage {
        profile,
        gap,
        report,
        today,
        skills,
    })
}

/// Today's plan for profile `id`, whose latest path is `path`, on `day`.
async fn today_for(
    state: &AppState,
    id: ProfileId,
    path: &LearningPath,
    day: Day,
) -> Result<Today, AppError> {
    let sessions = store::sessions::list(state.pool(), id).await?;
    Ok(Today::new(path, &sessions, day, StudyMinutes::DAILY))
}

/// Logs `minutes` of study today against the step that is next on profile `id`'s path,
/// and returns the updated plan for today. The read and the insert are not one
/// transaction: a step marked done in between still gets the session, which only adds
/// to that skill's logged time.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile or it has no path yet;
/// [`AppError::Conflict`] if every step is done or skipped; [`AppError::Store`] on a
/// database failure.
pub(super) async fn log_session(
    state: &AppState,
    id: ProfileId,
    minutes: StudyMinutes,
) -> Result<Today, AppError> {
    let path = latest_path(state, id).await?;
    let day = state.today();
    let session = StudySession::on_next_step(&path, day, minutes)?;
    store::sessions::record(state.pool(), id, &session).await?;
    today_for(state, id, &path, day).await
}

/// Profile `id`'s latest path.
async fn latest_path(state: &AppState, id: ProfileId) -> Result<LearningPath, AppError> {
    find_profile(state, id).await?;
    store::paths::latest(state.pool(), id)
        .await?
        .ok_or_else(|| no_path(id))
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

/// Asks the advisor to plan `gap` (with no transaction open, showing it `previous`, the
/// latest path, so an LLM plan can keep what still fits), then saves the plan in one write
/// transaction. If the gap changed in the meantime, the rule plan for the gap as it is now
/// is saved instead (see [`Advice::redo_with_rules`](crate::advisor::Advice::redo_with_rules)).
async fn plan_and_save(
    state: &AppState,
    profile: &Profile,
    gap: &Gap,
    previous: Option<&LearningPath>,
) -> Result<Option<LearningPath>, AppError> {
    let advice = state
        .advisor()
        .advise(&request(state, profile, gap, previous))
        .await;
    let mut tx = WriteTx::begin(state.pool()).await?;
    let current = gap_in(state, &mut tx, profile).await?;
    let advice = if current == *gap {
        advice
    } else {
        // Another replan may have saved a newer version meanwhile: the rules start from it.
        let latest = store::paths::latest_in(&mut tx, profile.id).await?;
        advice.redo_with_rules(&request(state, profile, &current, latest.as_ref()))
    };
    let saved =
        store::paths::save_plan(&mut tx, profile.id, advice.steps, advice.produced_by).await?;
    tx.commit().await?;
    Ok(saved)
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
