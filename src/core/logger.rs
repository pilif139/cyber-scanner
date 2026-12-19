#[cfg(debug_assertions)]
pub fn init() -> color_eyre::Result<()> {
    let timestamp = time::utc_timestamp();
    let _ = std::fs::create_dir("logs");
    let filename = format!("logs/debug-{}.log", timestamp);
    let log_file = std::fs::File::create(filename)?;

    use tracing_subscriber::{filter::filter_fn, prelude::*};

    use crate::core::time;

    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_writer(log_file)
        .with_ansi(false)
        .with_filter(filter_fn(|meta| {
            meta.target().starts_with("cyber_scanner") && *meta.level() <= tracing::Level::DEBUG
        }));

    tracing_subscriber::registry().with(fmt_layer).init();
    Ok(())
}

#[cfg(not(debug_assertions))]
pub fn init() -> color_eyre::Result<()> {
    Ok(())
}
