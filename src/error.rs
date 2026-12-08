//! [`AppError`]: every way a request can fail, mapped to one status code and a
//! `{"error": "..."}` body in one place. An LLM failure is never one of them.

use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use std::fmt;

use axum_extra::extract::FormRejection;
use serde_json::json;
use thiserror::Error;

use crate::{
    domain::{path::MoveError, practice::NothingToStudy, profile::ProfileError},
    store::StoreError,
};

/// What a [`AppError::NotFound`] could not find. The id that follows it in the message is
/// the profile's for [`Entity::Profile`] and [`Entity::Path`], and the skill's otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entity {
    Profile,
    Skill,
    /// A step of the current path, by its skill.
    Step,
    /// The current path of a profile, by the profile.
    Path,
}

impl fmt::Display for Entity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Profile => "profile",
            Self::Skill => "skill",
            Self::Step => "step for skill",
            Self::Path => "path for profile",
        })
    }
}

/// Errors a request handler can return. Each variant maps to one HTTP status, so handlers
/// just use `?` and the conversion happens here.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{entity} {id} not found")]
    NotFound { entity: Entity, id: i64 },
    /// Input that can't be parsed: malformed JSON, wrong types, unknown fields, a bad path.
    #[error("{message}")]
    Rejected { status: StatusCode, message: String },
    /// Input that parsed but breaks a domain rule.
    #[error(transparent)]
    Invalid(#[from] ProfileError),
    /// A move of a path step that breaks a rule (a step that isn't to do, or out of order).
    #[error(transparent)]
    BadMove(MoveError),
    /// A valid request that the resource's current state can't take.
    #[error(transparent)]
    Conflict(#[from] NothingToStudy),
    #[error("internal error")]
    Store(#[from] StoreError),
    #[error("internal error")]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    /// The HTTP status this error maps to.
    pub fn status(&self) -> StatusCode {
        match self {
            Self::NotFound { .. } => StatusCode::NOT_FOUND,
            Self::Rejected { status, .. } => *status,
            Self::Invalid(_) | Self::BadMove(_) => StatusCode::BAD_REQUEST,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Store(_) | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Keeps an extractor's status, except that a body that parsed but didn't fit the
    /// target type (axum's 422) is reported as 400 like every other bad input (decision D6).
    fn rejected(status: StatusCode, message: String) -> Self {
        let status = if status == StatusCode::UNPROCESSABLE_ENTITY {
            StatusCode::BAD_REQUEST
        } else {
            status
        };
        Self::Rejected { status, message }
    }

    /// Logs server-side failures with their full source chain. Clients only ever see
    /// "internal error" for these.
    pub(crate) fn log_if_internal(&self) {
        match self {
            Self::Store(err) => tracing::error!(error = ?err, "store failure"),
            Self::Internal(err) => tracing::error!(error = ?err, "internal failure"),
            _ => {}
        }
    }
}

impl From<MoveError> for AppError {
    /// A step that isn't on the path is a 404 like any missing step; other moves are 400.
    fn from(error: MoveError) -> Self {
        match error {
            MoveError::NoStep(skill) => Self::NotFound {
                entity: Entity::Step,
                id: skill.get(),
            },
            other => Self::BadMove(other),
        }
    }
}

impl From<JsonRejection> for AppError {
    fn from(rejection: JsonRejection) -> Self {
        Self::rejected(rejection.status(), rejection.body_text())
    }
}

impl From<FormRejection> for AppError {
    fn from(rejection: FormRejection) -> Self {
        Self::rejected(rejection.status(), rejection.body_text())
    }
}

impl From<PathRejection> for AppError {
    fn from(rejection: PathRejection) -> Self {
        Self::rejected(rejection.status(), rejection.body_text())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        self.log_if_internal();
        (self.status(), Json(json!({ "error": self.to_string() }))).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unprocessable_becomes_bad_request() {
        let err = AppError::rejected(StatusCode::UNPROCESSABLE_ENTITY, "bad".into());
        assert_eq!(err.status(), StatusCode::BAD_REQUEST);
        let err = AppError::rejected(StatusCode::UNSUPPORTED_MEDIA_TYPE, "json only".into());
        assert_eq!(err.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    #[test]
    fn internal_errors_hide_their_details() {
        let err = AppError::Store(StoreError::Corrupt("secret detail".into()));
        assert_eq!(err.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(err.to_string(), "internal error");
    }
}
