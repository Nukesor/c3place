pub mod config;
pub mod identity;
pub mod tracing;

pub use tracing::{install_test_tracing, install_tracing};

pub mod log_prelude {
    #[allow(unused_imports)]
    pub use tracing::{debug, error, info, trace, warn};
}

pub mod eyre_prelude {
    pub use color_eyre::Result;
    #[allow(unused_imports)]
    pub use color_eyre::eyre::{Context, ContextCompat, WrapErr, bail, eyre};
}

pub use config::Config;
