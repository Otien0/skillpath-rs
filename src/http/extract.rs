//! Extractors whose rejections become [`AppError`], so every bad request gets the same JSON
//! error shape and a 400 instead of axum's 422 (decision D6).

use axum::extract::{FromRequest, FromRequestParts};

use crate::error::AppError;

/// `axum::Json`, with rejections reported as [`AppError`].
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(AppError))]
pub(crate) struct ApiJson<T>(pub T);

/// `axum::extract::Path`, with rejections reported as [`AppError`].
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(AppError))]
pub(crate) struct ApiPath<T>(pub T);
