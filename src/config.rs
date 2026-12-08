use std::{env, net::SocketAddr, path::PathBuf};

use thiserror::Error;

const DEFAULT_BIND_ADDR: &str = "127.0.0.1:3000";
const DEFAULT_DATABASE_URL: &str = "sqlite://skillpath.db?mode=rwc";
const DEFAULT_SKILLS_PATH: &str = "skills.json";

/// Runtime configuration, read once from the environment at startup.
///
/// Secrets (the LLM API key) are deliberately *not* stored here, so the
/// config can be logged or debug-printed safely.
#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub skills_path: PathBuf,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("BIND_ADDR {value:?} is not a valid socket address")]
    InvalidBindAddr {
        value: String,
        #[source]
        source: std::net::AddrParseError,
    },
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| env::var(key).ok())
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

        Ok(Self {
            bind_addr,
            database_url: lookup("DATABASE_URL").unwrap_or_else(|| DEFAULT_DATABASE_URL.to_owned()),
            skills_path: lookup("SKILLS_PATH")
                .map_or_else(|| PathBuf::from(DEFAULT_SKILLS_PATH), PathBuf::from),
        })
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
    fn rejects_bad_bind_addr() {
        let err = Config::from_lookup(|key| (key == "BIND_ADDR").then(|| "nope".into()));
        assert!(matches!(err, Err(ConfigError::InvalidBindAddr { .. })));
    }
}
