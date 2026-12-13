use std::{fs::File, io::prelude::*, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{eyre_prelude::*, log_prelude::*};

/// Full application configuration loaded from YAML.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Config {
    pub database_url: String,

    #[serde(default)]
    pub server: ServerConfig,

    /// Path to the public key file used for signature verification
    #[serde(default)]
    pub verifying_key: PathBuf,
}

/// Configuration for the HTTP server.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ServerConfig {
    /// Base url that should be used for building URLs
    /// E.g. `https://my.website.de`
    pub base_url: String,

    /// The host ip the server should listen on
    pub host: Option<String>,

    /// The port the server should listen on
    pub port: Option<u16>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            base_url: "localhost:8080".to_string(),
            host: None,
            port: None,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            database_url: "postgres://localhost:5432/c3place".into(),

            server: ServerConfig::default(),
            verifying_key: PathBuf::from("./id_ed25519"),
        }
    }
}

impl Config {
    /// Either get the config from an existing configuration file or
    /// create a new one from scratch
    pub fn new(path: &Option<PathBuf>) -> Result<Self> {
        let path = if let Some(path) = path {
            path.clone()
        } else {
            Config::get_config_path()?
        };

        // The config file exists. Try to parse it
        if !path.exists() {
            std::fs::write(&path, serde_yaml::to_string(&Config::default())?)?;
            warn!("No config file found at path {path:?}. Default config has been created!");
        }

        info!("Found config file at {path:?}.");

        let mut file = File::open(path)?;
        let mut config = String::new();
        file.read_to_string(&mut config)?;

        let config: Config = serde_yaml::from_str(&config)?;
        info!("Config file was read.");
        Ok(config)
    }

    /// Return the default config file path.
    pub fn get_config_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir().wrap_err("Couldn't find config dir")?;
        Ok(config_dir.join("c3place.yaml"))
    }
}
