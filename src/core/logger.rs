#[cfg(debug_assertions)]
pub fn init() -> color_eyre::Result<()> {
    let log_file = std::fs::File::create("debug.log")?;
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(log_file)
        .with_ansi(false)
        .init();
    Ok(())
}

#[cfg(not(debug_assertions))]
pub fn init() -> color_eyre::Result<()> {
    Ok(())
}
