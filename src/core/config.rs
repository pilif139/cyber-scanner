use clap::Parser;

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
    pub fn new(url: String, max_concurency: Option<usize>) -> Self {
        Self {
            url,
            max_concurency: max_concurency.unwrap_or(Self::default().max_concurency),
        }
    }
}

impl TryFrom<Args> for Config {
    type Error = Args;

    fn try_from(mut args: Args) -> Result<Self, Self::Error> {
        let Some(url) = args.url.take() else {
            return Err(args);
        };
        Ok(Self {
            url,
            max_concurency: args
                .max_concurency
                .unwrap_or(Self::default().max_concurency),
        })
    }
}
