use std::{
    fs::{File, create_dir_all},
    io::prelude::*,
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::{eyre_prelude::*, log_prelude::*};

/// Full application configuration loaded from YAML.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Config {
    pub database_url: String,

    #[serde(default)]
    pub server: ServerConfig,

    #[serde(default)]
    pub canvas: CanvasConfig,

    #[serde(default)]
    pub printer: PrinterConfig,

    #[serde(default)]
    pub rate_limit: RateLimitConfig,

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

/// Configuration for setting up the floor canvases and canvas encoding.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CanvasConfig {
    /// The side of a single square tile of a canvas.
    pub tile_size: usize,
    /// The amounts of tiles on the x-axis (width) of the canvas.
    pub tiles_amount_x: usize,
    /// The amounts of tiles on the y-axis (height) of the canvas.
    pub tiles_amount_y: usize,

    /// The location where full rendered images are placed.
    #[serde(default)]
    pub image_location: Option<PathBuf>,

    /// The amount of canvases that should exist.
    /// E.g. 1 canvas per story.
    pub floor_count: usize,
    pub redraw_interval: u64,
    /// The webp encoding quality
    pub quality: f32,
    /// The webp encoding method.
    ///
    /// Valid values are 1-6, with 6 being the slowest, but smallest.
    pub method: i32,
}

impl CanvasConfig {
    /// Return the total dimensions of the canvas.
    ///
    /// (width, height)
    pub fn dimensions(&self) -> (usize, usize) {
        (
            self.tiles_amount_x * self.tile_size,
            self.tiles_amount_y * self.tile_size,
        )
    }
}

impl Default for CanvasConfig {
    fn default() -> Self {
        // For posterity on my beefy 9700X3D:
        // - Q: 90, M: 4 = <1ms per draw
        // - Q: 95, M: 5 = ~6ms per draw
        // - Q: 100, M: 6 = >110ms per draw
        Self {
            tile_size: 128,
            tiles_amount_x: 32,
            tiles_amount_y: 15,
            image_location: None,
            floor_count: 2,
            redraw_interval: 5,
            quality: 90.0,
            method: 4,
        }
    }
}

impl CanvasConfig {
    /// Get the location for a specific rendered image on a specific floor.
    ///
    /// Statically sets `self.image_location` on first query if it's not defined yet.
    pub fn image_location(&mut self, floor: usize, id: i32) -> Result<PathBuf> {
        let path = if let Some(path) = &self.image_location {
            path.to_path_buf()
        } else {
            let path = dirs::cache_dir()
                .wrap_err("Couldn't determine cache directory")?
                .join("c3place")
                .join("floors");
            self.image_location = Some(path.clone());
            path
        };

        Ok(path.join(floor.to_string()).join(format!("{id}.webp")))
    }
}

/// Configuration for the endcoding options.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RateLimitConfig {
    /// How long clients have to wait to set another pixel in seconds.
    pub seconds_per_pixel: u64,
    /// The max amount of accumulated pixels a user may set at once.
    pub contingent: u64,
    /// How many requests a client may send in the context of a single pixel before getting a
    /// timeout. This is to discourage clients from spamming us with requests.
    pub requests_per_interval: usize,
    /// How many seconds a client gets timeouted for every request above the
    /// `self.requests_per_interval` threshold.
    pub timeout_seconds: u64,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            seconds_per_pixel: 20,
            contingent: 10,
            requests_per_interval: 5,
            timeout_seconds: 40,
        }
    }
}

/// Print speed of the raster mode
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum PrintSpeed {
    High,
    Mid,
    Slow,
}

/// Print speed of the raster mode
///
/// Darker color means faster print head wear.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum PrintColor {
    Black,
    Cyan,
    Magenta,
    Yellow,
}

/// Which printer model is being used.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum Printer {
    /// The Star TSP100II
    TSP100II,
    /// Epson TM-T20III
    TMT20III,
}

/// Which printout design to use.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub enum Design {
    #[default]
    Simple,
    Promotional,
}

/// Which font to use for the print when using the star printer.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub enum Font {
    #[default]
    PressStart2P,
    Departure,
    Jersey,
}

/// Configuration for the endcoding options.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PrinterConfig {
    /// The printer protocol to use
    pub printer: Printer,

    /// The printer speed
    pub printer_location: PathBuf,

    /// The printer speed
    pub speed: PrintSpeed,

    /// The printer color
    pub color: PrintColor,

    /// The timeout in seconds to wait between prints
    pub timeout: u64,

    /// Which printout design to use
    #[serde(default)]
    pub design: Design,

    /// Which font to use
    #[serde(default)]
    pub font: Font,
}

impl Default for PrinterConfig {
    fn default() -> Self {
        Self {
            printer: Printer::TMT20III,
            printer_location: PathBuf::from("/dev/usb/lp0"),
            speed: PrintSpeed::Slow,
            color: PrintColor::Cyan,
            timeout: 5,
            design: Design::Simple,
            font: Font::Jersey,
        }
    }
}

impl Config {
    /// Either get the config from an existing configuration file or
    /// create a new one from scratch
    pub fn new(path: Option<&PathBuf>) -> Result<Self> {
        let path = if let Some(path) = path {
            path.clone()
        } else {
            Config::get_config_path()?
        };

        // The config file doesn't exists. Create a default configuration.
        if !path.exists() {
            create_dir_all(Config::get_config_dir()?)?;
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

    pub fn default_config() -> Result<Self> {
        Ok(Self {
            database_url: "postgres://localhost:5432/c3place".into(),

            server: ServerConfig::default(),
            canvas: CanvasConfig::default(),
            rate_limit: RateLimitConfig::default(),
            printer: PrinterConfig::default(),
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
