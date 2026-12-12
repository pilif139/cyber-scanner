use clap::Parser;
use cyber_scanner::{core::config::Args, tui::app::TuiApp};

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    let args = Args::parse();

    let terminal = ratatui::init();
    let result = TuiApp::new(args).run(terminal).await;
    ratatui::restore();
    result
}
