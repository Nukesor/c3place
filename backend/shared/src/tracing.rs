//! Logging configuration and initialization using tracing and tracing-subscriber.

use color_eyre::{Result, eyre::Context};
use tracing_subscriber::{
    EnvFilter,
    Layer,
    Registry,
    field::MakeExt,
    fmt::time::ChronoLocal,
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

/// Initialize tracing subscriber for logging.
///
/// Sets up console logging with environment-based filtering via the given
/// env var (i.e. `RUST_LOG`).
pub fn install_tracing(env_var: &str) -> Result<()> {
    let env_filter = EnvFilter::from_env(env_var);

    // tries to find local offset internally
    let timer = ChronoLocal::new("%H:%M:%S".into());

    let fmt_layer = tracing_subscriber::fmt::layer()
        .map_fmt_fields(|f| f.debug_alt())
        .with_timer(timer)
        .with_writer(std::io::stderr);

    Registry::default()
        .with(fmt_layer.with_filter(env_filter))
        .with(tracing_error::ErrorLayer::default())
        .try_init()
        .wrap_err("Failed to initialize registry")?;

    Ok(())
}

/// Initialize tracing subscriber for use in `cargo test`.
///
/// Uses [`tracing_subscriber::fmt::TestWriter`] so output is captured by
/// the test harness and only shown on failure or with `--nocapture`.
pub fn install_test_tracing(env_var: &str) -> Result<()> {
    let env_filter = EnvFilter::from_env(env_var);

    let fmt_layer = tracing_subscriber::fmt::layer()
        .map_fmt_fields(|f| f.debug_alt())
        .with_test_writer();

    Registry::default()
        .with(fmt_layer.with_filter(env_filter))
        .with(tracing_error::ErrorLayer::default())
        .try_init()
        .wrap_err("Failed to initialize registry")?;

    Ok(())
}
