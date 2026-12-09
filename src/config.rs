//! Startup configuration from the environment: the listen address, the database, the
//! skill graph and the LLM settings. The API key is read here and nowhere else.

use std::{
    env::{self, VarError},
    net::SocketAddr,
    path::PathBuf,
};

use thiserror::Error;

use crate::{
    advisor::{ApiKeySetting, LlmSettings},
    domain::skill::UnknownVariant,
};

const DEFAULT_BIND_ADDR: &str = "127.0.0.1:3000";
const DEFAULT_DATABASE_URL: &str = "sqlite://skillpath.db?mode=rwc";
const DEFAULT_SKILLS_PATH: &str = "skills.json";
/// The dev-only switch that makes every LLM call fail, to show the fallback.
pub const FORCE_LLM_FAILURE: &str = "SKILLPATH_FORCE_LLM_FAILURE";

/// Runtime configuration, read once from the environment at startup.
///
/// The LLM API key is held in an [`ApiKey`], whose `Debug` output is redacted, so the
/// config can still be logged or debug-printed safely.
#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub skills_path: PathBuf,
    pub llm: LlmSettings,
}

/// Why the configuration in the environment can't be used. Startup stops with it.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("BIND_ADDR {value:?} is not a valid socket address")]
    InvalidBindAddr {
        value: String,
        #[source]
        source: std::net::AddrParseError,
    },
    #[error("{FORCE_LLM_FAILURE} is not valid")]
    InvalidForcedFailure(#[source] UnknownVariant),
    #[error("{FORCE_LLM_FAILURE} is a dev-only switch; it is refused in release builds")]
    ForcedFailureInRelease,
}

impl Config {
    /// Reads the configuration from the process environment (see the README's table).
    ///
    /// # Errors
    /// Returns [`ConfigError`] if `BIND_ADDR` or `SKILLPATH_FORCE_LLM_FAILURE` is invalid, or
    /// the failure switch is set in a release build. An invalid `ANTHROPIC_API_KEY` is not an
    /// error: it becomes [`ApiKeySetting::Invalid`], and the rules plan every path.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(read_var)
    }

    /// Builds the config from any key lookup, which keeps tests free of
    /// process-global environment mutation.
    fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let bind = lookup("BIND_ADDR").unwrap_or_else(|| DEFAULT_BIND_ADDR.to_owned());
        let bind_addr = bind
            .parse()
            .map_err(|source| ConfigError::InvalidBindAddr {
                value: bind,
                source,
            })?;

        let present = |key| lookup(key).filter(|value: &String| !value.trim().is_empty());
        let api_key = ApiKeySetting::from_raw(lookup("ANTHROPIC_API_KEY").as_deref());
        let force_failure = present(FORCE_LLM_FAILURE)
            .map(|raw| raw.parse())
            .transpose()
            .map_err(ConfigError::InvalidForcedFailure)?;
        if force_failure.is_some() && !cfg!(debug_assertions) {
            return Err(ConfigError::ForcedFailureInRelease);
        }

        Ok(Self {
            bind_addr,
            database_url: lookup("DATABASE_URL").unwrap_or_else(|| DEFAULT_DATABASE_URL.to_owned()),
            skills_path: lookup("SKILLS_PATH")
                .map_or_else(|| PathBuf::from(DEFAULT_SKILLS_PATH), PathBuf::from),
            llm: LlmSettings {
                force_failure,
                ..LlmSettings::new(api_key)
            },
        })
    }
}

/// An environment variable, if set. A value that isn't valid Unicode is read lossily, so
/// it still counts as set (and fails validation) rather than looking unset: a malformed
/// `ANTHROPIC_API_KEY` then gets its own badge, and a bad `BIND_ADDR` its own error.
fn read_var(key: &str) -> Option<String> {
    match env::var(key) {
        Ok(value) => Some(value),
        Err(VarError::NotPresent) => None,
        Err(VarError::NotUnicode(raw)) => Some(raw.to_string_lossy().into_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_apply_when_env_is_empty() {
        let config = Config::from_lookup(|_| None).unwrap();
        assert_eq!(config.bind_addr.to_string(), DEFAULT_BIND_ADDR);
        assert_eq!(config.skills_path, PathBuf::from(DEFAULT_SKILLS_PATH));
    }

    #[test]
    fn the_llm_is_off_without_a_key_and_a_blank_key_counts_as_none() {
        let config = Config::from_lookup(|key| (key == "ANTHROPIC_API_KEY").then(|| " ".into()));
        let llm = config.unwrap().llm;
        assert!(matches!(llm.api_key, ApiKeySetting::Unset));
        assert_eq!(llm.model, LlmSettings::MODEL);
        assert_eq!(llm.force_failure, None);
    }

    #[test]
    fn the_key_is_read_and_never_printed() {
        let config =
            Config::from_lookup(|key| (key == "ANTHROPIC_API_KEY").then(|| "sk-ant-hidden".into()))
                .unwrap();
        assert!(matches!(config.llm.api_key, ApiKeySetting::Set(_)));
        assert!(!format!("{config:?}").contains("hidden"));
    }

    #[test]
    fn a_malformed_key_does_not_stop_startup() {
        let config =
            Config::from_lookup(|key| (key == "ANTHROPIC_API_KEY").then(|| "sk-ant-\u{0}x".into()))
                .unwrap();
        assert!(matches!(config.llm.api_key, ApiKeySetting::Invalid));
        assert!(
            !format!("{config:?}").contains("sk-ant"),
            "the value is not kept"
        );
    }

    #[test]
    fn a_forced_failure_must_be_known() {
        let lookup = |value: &'static str| {
            move |key: &str| (key == FORCE_LLM_FAILURE).then(|| value.to_owned())
        };
        let forced = Config::from_lookup(lookup("bad_json")).unwrap();
        assert_eq!(
            forced.llm.force_failure,
            Some(crate::advisor::ForcedFailure::BadJson)
        );
        assert!(matches!(
            Config::from_lookup(lookup("slow")),
            Err(ConfigError::InvalidForcedFailure(_))
        ));
    }

    #[test]
    fn rejects_bad_bind_addr() {
        let err = Config::from_lookup(|key| (key == "BIND_ADDR").then(|| "nope".into()));
        assert!(matches!(err, Err(ConfigError::InvalidBindAddr { .. })));
    }
}
