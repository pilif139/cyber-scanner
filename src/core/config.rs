use clap::Parser;

#[derive(Parser, Debug)]
#[command(
    name = "cyber-scanner",
    about = "Cyber scanner that scans website for vulnerabilities"
)]
pub struct Args {
    pub url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub url: String,
}

impl TryFrom<Args> for Config {
    type Error = Args;

    fn try_from(args: Args) -> Result<Self, Self::Error> {
        match args.url {
            Some(url) => Ok(Self { url }),
            None => Err(args),
        }
    }
}
