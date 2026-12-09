//! How [`LlmAdvisor`](super::LlmAdvisor) reaches Claude: key, endpoint, model and budget.
//! The model id and endpoint live here and nowhere else.

use std::{fmt, str::FromStr, time::Duration};

use reqwest::header::HeaderValue;
use thiserror::Error;

use crate::domain::skill::UnknownVariant;

/// The Claude API key. Its `Debug` output is redacted, it has no `Display` or `Serialize`,
/// and the header value it holds is marked sensitive, so it can't leak into logs.
#[derive(Clone)]
pub struct ApiKey(HeaderValue);

/// The key is blank or holds characters an HTTP header can't carry. The message never
/// contains the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("ANTHROPIC_API_KEY is not valid")]
pub struct InvalidApiKey;

impl ApiKey {
    /// Parses a key, trimming surrounding whitespace.
    ///
    /// # Errors
    /// Returns [`InvalidApiKey`] if `raw` is blank or not a valid header value.
    pub fn new(raw: &str) -> Result<Self, InvalidApiKey> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err(InvalidApiKey);
        }
        let mut value = HeaderValue::from_str(raw).map_err(|_| InvalidApiKey)?;
        value.set_sensitive(true);
        Ok(Self(value))
    }

    /// The `x-api-key` header value.
    pub(super) const fn as_header(&self) -> &HeaderValue {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

/// `ANTHROPIC_API_KEY` as read at startup. A key that is set but can't be used is a
/// state of its own, not a startup error: the rules plan every path and the badge says why.
#[derive(Debug, Clone)]
pub enum ApiKeySetting {
    /// Not set, or blank.
    Unset,
    /// Set, but not a value an HTTP header can carry. The value itself is not kept.
    Invalid,
    /// A usable key: the LLM advisor is on.
    Set(ApiKey),
}

impl ApiKeySetting {
    /// Reads a raw environment value; absent or blank is [`ApiKeySetting::Unset`].
    #[must_use]
    pub fn from_raw(raw: Option<&str>) -> Self {
        match raw.map(str::trim).filter(|raw| !raw.is_empty()) {
            None => Self::Unset,
            Some(raw) => ApiKey::new(raw).map_or(Self::Invalid, Self::Set),
        }
    }
}

/// A failure forced by the dev-only `SKILLPATH_FORCE_LLM_FAILURE` switch, to show the
/// fallback on demand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForcedFailure {
    /// Fail as if every attempt timed out.
    Timeout,
    /// Feed a truncated reply through the real reply parser.
    BadJson,
}

impl FromStr for ForcedFailure {
    type Err = UnknownVariant;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            "timeout" => Ok(Self::Timeout),
            "bad_json" => Ok(Self::BadJson),
            other => Err(UnknownVariant {
                kind: "forced LLM failure",
                value: other.to_owned(),
                expected: "timeout or bad_json",
            }),
        }
    }
}

/// Everything the LLM advisor needs. Safe to debug-print: the key is redacted.
#[derive(Debug, Clone)]
pub struct LlmSettings {
    /// Anything but [`ApiKeySetting::Set`] turns the LLM off: every request falls back
    /// to the rules.
    pub api_key: ApiKeySetting,
    pub endpoint: String,
    pub model: String,
    /// The longest one attempt may take, including reading the reply.
    pub attempt_timeout: Duration,
    /// The longest both attempts and the wait between them may take together.
    pub budget: Duration,
    /// The wait before the retry when the reply has no `retry-after` header.
    pub backoff: Duration,
    pub force_failure: Option<ForcedFailure>,
}

impl LlmSettings {
    pub const ENDPOINT: &str = "https://api.anthropic.com/v1/messages";
    pub const MODEL: &str = "claude-opus-5-5";
    pub const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(20);
    /// Two full attempts plus the backoff, with room to spare, and well under the HTTP
    /// request timeout, so the fallback always answers in time.
    pub const BUDGET: Duration = Duration::from_secs(45);
    pub const BACKOFF: Duration = Duration::from_secs(1);

    /// The production settings with `api_key` and no forced failure.
    pub fn new(api_key: ApiKeySetting) -> Self {
        Self {
            api_key,
            endpoint: Self::ENDPOINT.to_owned(),
            model: Self::MODEL.to_owned(),
            attempt_timeout: Self::ATTEMPT_TIMEOUT,
            budget: Self::BUDGET,
            backoff: Self::BACKOFF,
            force_failure: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_never_shows_the_key() {
        let settings = LlmSettings::new(ApiKeySetting::Set(
            ApiKey::new("sk-ant-secret-123").unwrap(),
        ));
        let printed = format!("{settings:?}");
        assert!(!printed.contains("secret"), "{printed}");
        assert!(printed.contains("<redacted>"));
        assert!(
            ApiKey::new("sk-ant-secret-123")
                .unwrap()
                .as_header()
                .is_sensitive()
        );
    }

    #[test]
    fn blank_or_unprintable_keys_are_rejected() {
        assert_eq!(ApiKey::new("   ").unwrap_err(), InvalidApiKey);
        assert_eq!(ApiKey::new("bad\nkey").unwrap_err(), InvalidApiKey);
        assert!(ApiKey::new("  sk-ant-ok  ").is_ok());
    }

    #[test]
    fn the_setting_tells_unset_invalid_and_set_apart() {
        assert!(matches!(
            ApiKeySetting::from_raw(None),
            ApiKeySetting::Unset
        ));
        assert!(matches!(
            ApiKeySetting::from_raw(Some("  ")),
            ApiKeySetting::Unset
        ));
        let invalid = ApiKeySetting::from_raw(Some("sk-ant-bad\nkey"));
        assert!(matches!(invalid, ApiKeySetting::Invalid));
        assert!(
            !format!("{invalid:?}").contains("bad"),
            "the value is not kept"
        );
        assert!(matches!(
            ApiKeySetting::from_raw(Some("sk-ant-ok")),
            ApiKeySetting::Set(_)
        ));
    }

    #[test]
    fn forced_failures_parse() {
        assert_eq!("timeout".parse(), Ok(ForcedFailure::Timeout));
        assert_eq!("bad_json".parse(), Ok(ForcedFailure::BadJson));
        assert!("slow".parse::<ForcedFailure>().is_err());
    }
}
