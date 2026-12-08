//! The JSON API under `/api`.

use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{delete, get, post, put},
};
use serde::Serialize;

use super::{
    extract::{ApiJson, ApiPath},
    flow,
};
use crate::{
    AppState,
    advisor::Review,
    domain::{
        gap::{Gap, NewGapSkill},
        path::{StepMove, StepUpdate},
        practice::{NewSession, Today},
        profile::{NewProfile, Profile, ProfileId, ProfileSummary},
        progress::PathReport,
        skill::{Skill, SkillId},
    },
    error::AppError,
    store,
};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/skills", get(list_skills))
        .route("/api/profiles", get(list_profiles).post(create_profile))
        .route("/api/profiles/{id}", get(show_profile))
        .route("/api/profiles/{id}/gap", get(show_gap))
        .route("/api/profiles/{id}/gap/skills", post(add_gap_skill))
        .route(
            "/api/profiles/{id}/gap/skills/{skill_id}",
            delete(remove_gap_skill),
        )
        .route("/api/profiles/{id}/path", get(show_path).post(build_path))
        .route(
            "/api/profiles/{id}/path/steps/{skill_id}",
            put(set_step_status),
        )
        .route("/api/profiles/{id}/path/review", post(review_path))
        .route("/api/profiles/{id}/path/moves", post(move_step))
        .route("/api/profiles/{id}/today", get(show_today))
        .route("/api/profiles/{id}/sessions", post(log_session))
}

/// `GET /api/skills`: every graph and custom skill, by name.
async fn list_skills(State(state): State<AppState>) -> Result<Json<Vec<Skill>>, AppError> {
    Ok(Json(store::skills::list(state.pool()).await?))
}

/// `GET /api/profiles`: every profile in short form.
async fn list_profiles(
    State(state): State<AppState>,
) -> Result<Json<Vec<ProfileSummary>>, AppError> {
    Ok(Json(store::profiles::list(state.pool()).await?))
}

/// `POST /api/profiles`: creates a profile; `201 Created` with a `Location` header.
async fn create_profile(
    State(state): State<AppState>,
    ApiJson(new): ApiJson<NewProfile>,
) -> Result<impl IntoResponse, AppError> {
    let profile = store::profiles::create(state.pool(), &new).await?;
    let location = format!("/api/profiles/{}", profile.id);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(profile),
    ))
}

/// `GET /api/profiles/{id}`: one profile with its skills and goal.
async fn show_profile(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
) -> Result<Json<Profile>, AppError> {
    flow::find_profile(&state, id).await.map(Json)
}

/// `GET /api/profiles/{id}/gap`: the skills missing for the profile's goal.
async fn show_gap(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
) -> Result<Json<Gap>, AppError> {
    let (_, gap) = flow::profile_with_gap(&state, id).await?;
    Ok(Json(gap))
}

/// `POST /api/profiles/{id}/gap/skills`: adds a skill by name (a graph name, an alias or a
/// new custom skill), or puts back one the user removed. Returns the updated gap; a path,
/// if there is one, gets a new version.
async fn add_gap_skill(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
    ApiJson(new): ApiJson<NewGapSkill>,
) -> Result<Json<Gap>, AppError> {
    flow::add_to_gap(&state, id, &new.name).await.map(Json)
}

/// `DELETE /api/profiles/{id}/gap/skills/{skill_id}`: takes a skill out of the gap.
/// Returns the updated gap, or 404 for an unknown profile or skill.
async fn remove_gap_skill(
    State(state): State<AppState>,
    ApiPath((id, skill)): ApiPath<(ProfileId, SkillId)>,
) -> Result<Json<Gap>, AppError> {
    flow::remove_from_gap(&state, id, skill).await.map(Json)
}

/// `GET /api/profiles/{id}/path`: the current path with progress, the next step, the
/// changes from the previous version and recent history. 404 before the first build.
async fn show_path(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
) -> Result<Json<PathReport>, AppError> {
    flow::find_profile(&state, id).await?;
    flow::report_of(&state, id)
        .await?
        .map(Json)
        .ok_or_else(|| flow::no_path(id))
}

/// The reply to a build: the report, plus the reason when Claude failed and nothing
/// changed (so a failure is never silent).
#[derive(Serialize)]
struct BuildReply {
    #[serde(flatten)]
    report: PathReport,
    #[serde(skip_serializing_if = "Option::is_none")]
    fallback_reason: Option<String>,
}

/// `POST /api/profiles/{id}/path`: plans the path from the current gap. `201 Created` when
/// that makes a new version, `200 OK` when the plan is unchanged (with `fallback_reason`
/// if Claude failed and the rules' plan matched the path).
async fn build_path(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
) -> Result<impl IntoResponse, AppError> {
    let (status, report, fallback_reason) = match flow::build_path(&state, id).await? {
        flow::Built::Created(report) => (StatusCode::CREATED, report, None),
        flow::Built::Unchanged { report, fallback } => (StatusCode::OK, report, fallback),
    };
    let location = format!("/api/profiles/{id}/path");
    let reply = BuildReply {
        report,
        fallback_reason,
    };
    Ok((status, [(header::LOCATION, location)], Json(reply)))
}

/// `POST /api/profiles/{id}/path/review`: Claude argues about the order of the current
/// path, defending it or proposing one checked move (the rules defend it if Claude
/// fails). Changes nothing. 404 before the first build.
async fn review_path(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
) -> Result<Json<Review>, AppError> {
    flow::review_path(&state, id).await.map(Json)
}

/// `POST /api/profiles/{id}/path/moves` with `{"skill_id": 19, "before": 92}` (`before`
/// null or absent: last): moves one step still to do. `201 Created` with the new version's
/// report, `200 OK` if it was already there; 400 for a step that isn't to do or a move
/// before a step that groups it; 404 for a step not on the path.
async fn move_step(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
    ApiJson(step_move): ApiJson<StepMove>,
) -> Result<impl IntoResponse, AppError> {
    Ok(match flow::move_step(&state, id, step_move).await? {
        flow::Built::Created(report) => (StatusCode::CREATED, Json(report)),
        flow::Built::Unchanged { report, .. } => (StatusCode::OK, Json(report)),
    })
}

/// `PUT /api/profiles/{id}/path/steps/{skill_id}` with `{"status": "done"}` (or `todo`,
/// `skipped`): sets one step's status in the current path. Returns the updated report.
async fn set_step_status(
    State(state): State<AppState>,
    ApiPath((id, skill)): ApiPath<(ProfileId, SkillId)>,
    ApiJson(update): ApiJson<StepUpdate>,
) -> Result<Json<PathReport>, AppError> {
    flow::set_step(&state, id, skill, update.status)
        .await
        .map(Json)
}

/// `GET /api/profiles/{id}/today`: the step to study today, the minutes logged and left,
/// the daily rhythm (streak, a missed day, a return) and the days the rest needs.
/// 404 before the first build.
async fn show_today(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
) -> Result<Json<Today>, AppError> {
    flow::today_of(&state, id).await.map(Json)
}

/// `POST /api/profiles/{id}/sessions` with `{"minutes": 20}` (5 to 240): logs study time
/// today against the next step. `201 Created` with today's updated plan; 409 when every
/// step is done or skipped.
async fn log_session(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
    ApiJson(new): ApiJson<NewSession>,
) -> Result<impl IntoResponse, AppError> {
    let today = flow::log_session(&state, id, new.minutes).await?;
    Ok((StatusCode::CREATED, Json(today)))
}
