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

    /// Path to the private key file used for signature creation
    ///
    /// This is optional and should only be necessary for seeding the database in development.
    #[serde(default)]
    pub signing_key: Option<PathBuf>,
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

impl Config {
    /// Either get the config from an existing configuration file or
    /// create a new one from scratch
    pub fn new(path: &Option<PathBuf>) -> Result<Self> {
        let path = if let Some(path) = path {
            path.clone()
        } else {
            Config::get_config_path()?
        };

        // The config file doesn't exists. Create a default configuration.
        if !path.exists() {
            let default_config = Config::default_config()?;
            std::fs::write(&path, serde_yaml::to_string(&default_config)?)?;
            warn!("No config file found at path {path:?}. Default config has been created!");
            warn!("Please adjust the configuration and restart the server.");

            std::process::exit(0);
        }

        info!("Found config file at {path:?}.");

        let mut file = File::open(path)?;
        let mut config = String::new();
        file.read_to_string(&mut config)?;

        let config: Config = serde_yaml::from_str(&config)?;
        info!("Config file was read.");
        Ok(config)
    }

    fn default_config() -> Result<Self> {
        Ok(Self {
            database_url: "postgres://localhost:5432/c3place".into(),

            server: ServerConfig::default(),
            verifying_key: Self::get_config_dir()?.join("signing_key.pub"),
            signing_key: None,
        })
    }

    /// Return the default config directory path.
    pub fn get_config_dir() -> Result<PathBuf> {
        let config_dir = dirs::config_dir().wrap_err("Couldn't find config dir")?;
        Ok(config_dir.join("c3place"))
    }

    /// Return the default config file path.
    pub fn get_config_path() -> Result<PathBuf> {
        Ok(Self::get_config_dir()?.join("config.yaml"))
    }
}
