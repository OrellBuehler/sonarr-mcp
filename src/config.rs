use crate::js::trim;
use crate::sonarr::client::normalize_base_url;

pub const MISSING: &str = "SONARR_URL (or SONARR_SERVER) and SONARR_API_KEY environment variables are required. The API key is in Sonarr under Settings > General > Security.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub base_url: String,
    pub api_key: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let non_empty = |k: &str| lookup(k).filter(|v| !v.is_empty());
        let raw_url = trim(
            &non_empty("SONARR_URL")
                .or_else(|| non_empty("SONARR_SERVER"))
                .unwrap_or_default(),
        )
        .to_string();
        let api_key = trim(&lookup("SONARR_API_KEY").unwrap_or_default()).to_string();
        if raw_url.is_empty() || api_key.is_empty() {
            return Err(MISSING.to_string());
        }
        Ok(Self {
            base_url: normalize_base_url(&raw_url),
            api_key,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(vars: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k| {
            vars.iter()
                .find(|(name, _)| *name == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn fails_when_the_url_or_the_api_key_is_missing() {
        assert_eq!(
            Config::from_lookup(lookup(&[("SONARR_URL", ""), ("SONARR_SERVER", "")])),
            Err(MISSING.to_string())
        );
        assert!(Config::from_lookup(lookup(&[("SONARR_URL", "http://sonarr")])).is_err());
        assert!(Config::from_lookup(lookup(&[("SONARR_API_KEY", "abc")])).is_err());
    }

    #[test]
    fn accepts_sonarr_server_and_adds_a_missing_scheme() {
        let config = Config::from_lookup(lookup(&[
            ("SONARR_URL", ""),
            ("SONARR_SERVER", "sonarr.local:8989/"),
            ("SONARR_API_KEY", "abc"),
        ]))
        .unwrap();
        assert_eq!(config.base_url, "http://sonarr.local:8989");
        assert_eq!(config.api_key, "abc");
    }

    #[test]
    fn keeps_an_explicit_https_scheme_and_strips_trailing_slashes() {
        let config = Config::from_lookup(lookup(&[
            ("SONARR_URL", "https://sonarr.example.com///"),
            ("SONARR_API_KEY", "abc"),
        ]))
        .unwrap();
        assert_eq!(config.base_url, "https://sonarr.example.com");
    }

    #[test]
    fn a_blank_sonarr_url_does_not_fall_back_to_sonarr_server() {
        assert!(Config::from_lookup(lookup(&[
            ("SONARR_URL", "  "),
            ("SONARR_SERVER", "http://sonarr"),
            ("SONARR_API_KEY", "abc"),
        ]))
        .is_err());
    }

    #[test]
    fn trims_whitespace_around_both_values() {
        let config = Config::from_lookup(lookup(&[
            ("SONARR_URL", "  http://sonarr:8989 \n"),
            ("SONARR_API_KEY", " key "),
        ]))
        .unwrap();
        assert_eq!(config.base_url, "http://sonarr:8989");
        assert_eq!(config.api_key, "key");
    }
}
