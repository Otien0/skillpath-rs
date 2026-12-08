//! The JSON API under `/api`.

use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};

use super::extract::{ApiJson, ApiPath};
use crate::{
    AppState,
    domain::{
        profile::{NewProfile, Profile, ProfileId, ProfileSummary},
        skill::Skill,
    },
    error::AppError,
    store,
};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/skills", get(list_skills))
        .route("/api/profiles", get(list_profiles).post(create_profile))
        .route("/api/profiles/{id}", get(get_profile))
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
    store::profiles::find(state.pool(), id)
        .await?
        .map(Json)
        .ok_or(AppError::NotFound {
            entity: "profile",
            id: id.get(),
        })
}
