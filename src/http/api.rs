//! The JSON API under `/api`.

use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::{delete, get, post},
};

use super::{
    add_to_gap,
    extract::{ApiJson, ApiPath},
    find_profile, gap_of, profile_with_gap, remove_from_gap,
};
use crate::{
    AppState,
    domain::{
        gap::{Gap, NewGapSkill},
        profile::{NewProfile, Profile, ProfileId, ProfileSummary},
        skill::{Skill, SkillId},
    },
    error::AppError,
    store,
};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/skills", get(list_skills))
        .route("/api/profiles", get(list_profiles).post(create_profile))
        .route("/api/profiles/{id}", get(get_profile))
        .route("/api/profiles/{id}/gap", get(get_gap))
        .route("/api/profiles/{id}/gap/skills", post(add_gap_skill))
        .route(
            "/api/profiles/{id}/gap/skills/{skill_id}",
            delete(remove_gap_skill),
        )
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
async fn get_profile(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
) -> Result<Json<Profile>, AppError> {
    find_profile(&state, id).await.map(Json)
}

/// `GET /api/profiles/{id}/gap`: the skills missing for the profile's goal.
async fn get_gap(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
) -> Result<Json<Gap>, AppError> {
    let (_, gap) = profile_with_gap(&state, id).await?;
    Ok(Json(gap))
}

/// `POST /api/profiles/{id}/gap/skills`: adds a skill by name (a graph name, an alias or a
/// new custom skill), or puts back one the user removed. Returns the updated gap.
async fn add_gap_skill(
    State(state): State<AppState>,
    ApiPath(id): ApiPath<ProfileId>,
    ApiJson(new): ApiJson<NewGapSkill>,
) -> Result<Json<Gap>, AppError> {
    let profile = add_to_gap(&state, id, &new.name).await?;
    gap_of(&state, &profile).await.map(Json)
}

/// `DELETE /api/profiles/{id}/gap/skills/{skill_id}`: takes a skill out of the gap.
/// Returns the updated gap, or 404 for an unknown profile or skill.
async fn remove_gap_skill(
    State(state): State<AppState>,
    ApiPath((id, skill)): ApiPath<(ProfileId, SkillId)>,
) -> Result<Json<Gap>, AppError> {
    let profile = remove_from_gap(&state, id, skill).await?;
    gap_of(&state, &profile).await.map(Json)
}
