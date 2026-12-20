use clap::Parser;

use crate::core::url::normalize_url;

#[derive(Parser, Debug)]
#[command(
    name = "cyber-scanner",
    about = "Cyber scanner that scans website for vulnerabilities"
)]
pub struct Args {
    pub url: Option<String>,
    pub max_concurency: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub url: String,
    pub max_concurency: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            url: Default::default(),
            max_concurency: 10,
        }
    }
}

impl Config {
    pub fn new(url: &str, max_concurency: Option<usize>) -> Option<Self> {
        Some(Self {
            url: normalize_url(url)?,
            max_concurency: max_concurency.unwrap_or(Self::default().max_concurency),
        })
    }
}

impl TryFrom<Args> for Config {
    type Error = Args;

    fn try_from(args: Args) -> Result<Self, Self::Error> {
        let Some(url) = args.url.as_deref() else {
            return Err(args);
        };
        match Config::new(url, args.max_concurency) {
            Some(config) => Ok(config),
            None => Err(args),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Args, Config};

    #[test]
    fn normalizes_scheme_less_url() {
        let config = Config::new("localhost:3000", None).unwrap();
        assert_eq!(config.url, "http://localhost:3000");
        assert_eq!(config.max_concurency, 10);
    }

    #[test]
    fn keeps_explicit_scheme_and_custom_concurrency() {
        let config = Config::new("https://example.com/path?q=1", Some(3)).unwrap();
        assert_eq!(config.url, "https://example.com/path?q=1");
        assert_eq!(config.max_concurency, 3);
    }

    #[test]
    fn rejects_invalid_url() {
        assert!(Config::new("ftp://example.com", None).is_none());
        assert!(Config::new("not a url", None).is_none());
    }

    #[test]
    fn try_from_args_normalizes_url() {
        let args = Args {
            url: Some("localhost:3000".into()),
            max_concurency: Some(4),
        };
        let config = Config::try_from(args).unwrap();
        assert_eq!(config.url, "http://localhost:3000");
        assert_eq!(config.max_concurency, 4);
    }

    #[test]
    fn try_from_args_rejects_missing_or_invalid_url() {
        assert!(
            Config::try_from(Args {
                url: None,
                max_concurency: None,
            })
            .is_err()
        );
        assert!(
            Config::try_from(Args {
                url: Some("ftp://example.com".into()),
                max_concurency: None,
            })
            .is_err()
        );
    }
}
