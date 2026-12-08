//! The HTTP layer: thin axum handlers for the JSON API and the HTML pages.
//!
//! Handlers parse input, call `store` and `domain` (and later `advisor`), and render.
//! They hold no business rules.

mod api;
mod extract;
mod form;
mod pages;
mod views;

use std::time::Duration;

use axum::{Json, Router, http::StatusCode, routing::get};
use serde::Serialize;
use tower_http::{timeout::TimeoutLayer, trace::TraceLayer};

use crate::{
    AppState,
    domain::{
        gap::{self, Gap},
        profile::{Profile, ProfileId, SkillName},
        skill::SkillId,
    },
    error::AppError,
    store,
};

/// Requests taking longer than this get a 408.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .merge(api::router())
        .merge(pages::router())
        .layer((
            TraceLayer::new_for_http(),
            TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, REQUEST_TIMEOUT),
        ))
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    version: &'static str,
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}

/// Loads a profile and computes its gap from the graph and the user's adds and removes.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
async fn profile_with_gap(state: &AppState, id: ProfileId) -> Result<(Profile, Gap), AppError> {
    let profile = find_profile(state, id).await?;
    let gap = gap_of(state, &profile).await?;
    Ok((profile, gap))
}

/// Computes `profile`'s gap from the graph and the user's current adds and removes.
async fn gap_of(state: &AppState, profile: &Profile) -> Result<Gap, AppError> {
    let overrides = store::gaps::overrides(state.pool(), profile.id).await?;
    Ok(gap::analyze(state.graph(), profile, &overrides))
}

/// Adds the skill called `name` to profile `id`'s gap (or restores it) and returns the profile.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile; [`AppError::Store`] on a database failure.
async fn add_to_gap(
    state: &AppState,
    id: ProfileId,
    name: &SkillName,
) -> Result<Profile, AppError> {
    let profile = find_profile(state, id).await?;
    store::gaps::add(state.pool(), id, name).await?;
    Ok(profile)
}

/// Takes `skill` out of profile `id`'s gap and returns the profile. A skill that is only
/// there because the user added it loses that add; any other skill gets a remove.
///
/// # Errors
/// [`AppError::NotFound`] if there is no such profile or skill; [`AppError::Store`] on a
/// database failure.
async fn remove_from_gap(
    state: &AppState,
    id: ProfileId,
    skill: SkillId,
) -> Result<Profile, AppError> {
    let (profile, gap) = profile_with_gap(state, id).await?;
    let found = if gap.is_added(skill) {
        store::gaps::clear(state.pool(), id, skill).await?
    } else {
        store::gaps::remove(state.pool(), id, skill).await?
    };
    if !found {
        return Err(AppError::NotFound {
            entity: "skill",
            id: skill.get(),
        });
    }
    Ok(profile)
}

/// Loads a profile, or fails with [`AppError::NotFound`].
async fn find_profile(state: &AppState, id: ProfileId) -> Result<Profile, AppError> {
    store::profiles::find(state.pool(), id)
        .await?
        .ok_or(AppError::NotFound {
            entity: "profile",
            id: id.get(),
        })
}
