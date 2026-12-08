//! HTML pages: the profile list and form, and one page per profile.

use axum::{
    Router,
    extract::{FromRequest, FromRequestParts, State, rejection::PathRejection},
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use axum_extra::extract::FormRejection;
use maud::Markup;

use super::{add_to_gap, form::ProfileForm, profile_with_gap, remove_from_gap, views};
use crate::{
    AppState,
    domain::{
        gap::NewGapSkill,
        profile::{NewProfile, ProfileId},
        skill::SkillId,
    },
    error::AppError,
    store::{self, StoreError},
};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(index))
        .route("/profiles", post(create))
        .route("/profiles/{id}", get(show))
        .route("/profiles/{id}/gap/skills", post(add_gap_skill))
        .route(
            "/profiles/{id}/gap/skills/{skill_id}/remove",
            post(remove_gap_skill),
        )
}

async fn index(State(state): State<AppState>) -> Result<Markup, PageError> {
    render_index(&state, &ProfileForm::default(), None)
        .await
        .map_err(PageError::from)
}

/// Saves the profile and redirects to it (303), or re-renders the form with the error (400).
async fn create(
    State(state): State<AppState>,
    PageForm(form): PageForm<ProfileForm>,
) -> Result<Response, PageError> {
    match NewProfile::try_from(&form) {
        Ok(new) => {
            let profile = store::profiles::create(state.pool(), &new).await?;
            Ok(Redirect::to(&format!("/profiles/{}", profile.id)).into_response())
        }
        Err(err) => {
            let page = render_index(&state, &form, Some(&err.to_string())).await?;
            Ok((StatusCode::BAD_REQUEST, page).into_response())
        }
    }
}

async fn show(
    State(state): State<AppState>,
    PagePath(id): PagePath<ProfileId>,
) -> Result<Markup, PageError> {
    let (profile, gap) = profile_with_gap(&state, id).await?;
    let skills = store::skills::list(state.pool()).await?;
    Ok(views::profile(&profile, &gap, &skills))
}

/// Adds a skill to the gap (or restores a removed one), then shows the profile again (303).
async fn add_gap_skill(
    State(state): State<AppState>,
    PagePath(id): PagePath<ProfileId>,
    PageForm(new): PageForm<NewGapSkill>,
) -> Result<Redirect, PageError> {
    add_to_gap(&state, id, &new.name).await?;
    Ok(back_to_gap(id))
}

/// Takes a skill out of the gap, then shows the profile again (303); 404 for an unknown skill.
async fn remove_gap_skill(
    State(state): State<AppState>,
    PagePath((id, skill)): PagePath<(ProfileId, SkillId)>,
) -> Result<Redirect, PageError> {
    remove_from_gap(&state, id, skill).await?;
    Ok(back_to_gap(id))
}

fn back_to_gap(id: ProfileId) -> Redirect {
    Redirect::to(&format!("/profiles/{id}#gap"))
}

async fn render_index(
    state: &AppState,
    form: &ProfileForm,
    error: Option<&str>,
) -> Result<Markup, StoreError> {
    let profiles = store::profiles::list(state.pool()).await?;
    let skills = store::skills::list(state.pool()).await?;
    Ok(views::index(&profiles, &skills, form, error))
}

/// `Path` for pages: rejections render as an HTML error page.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(PageError))]
struct PagePath<T>(T);

/// `axum_extra`'s `Form` (repeated keys become `Vec`s) for pages: rejections, such as a
/// wrong content type, render as an HTML error page.
#[derive(FromRequest)]
#[from_request(via(axum_extra::extract::Form), rejection(PageError))]
struct PageForm<T>(T);

/// An [`AppError`] rendered as an HTML page instead of JSON.
#[derive(Debug)]
pub(crate) struct PageError(AppError);

impl From<AppError> for PageError {
    fn from(err: AppError) -> Self {
        Self(err)
    }
}

impl From<StoreError> for PageError {
    fn from(err: StoreError) -> Self {
        Self(err.into())
    }
}

impl From<PathRejection> for PageError {
    fn from(rejection: PathRejection) -> Self {
        Self(rejection.into())
    }
}

impl From<FormRejection> for PageError {
    fn from(rejection: FormRejection) -> Self {
        Self(rejection.into())
    }
}

impl IntoResponse for PageError {
    fn into_response(self) -> Response {
        self.0.log_if_internal();
        let status = self.0.status();
        let title = status.canonical_reason().unwrap_or("Error");
        (status, views::error(title, &self.0.to_string())).into_response()
    }
}
