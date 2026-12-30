use std::path::PathBuf;

use chrono::{DateTime, Utc};
use clap::{ArgAction, Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(name = "c3place")]
#[command(about = "The c3place server")]
#[command(version = "1.0.0")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Path to configuration file
    ///
    /// Defaults to $XDG_CONFIG_HOME/.config/c3place.yaml
    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,

    /// Verbose mode
    #[arg(short, long, action = ArgAction::Count)]
    pub verbose: u8,
}

#[derive(Clone, Debug, ValueEnum)]
pub enum OutputFormat {
    /// JSON format
    Json,
    /// YAML format
    Yaml,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Start the web server
    Serve {
        /// Address to bind the server to
        #[arg(long)]
        host: Option<String>,

        /// Port to bind the server to
        #[arg(long)]
        port: Option<u16>,
    },
    /// Generate OpenAPI schema and print to stdout
    Openapi {
        /// Output format for the schema
        #[arg(long, default_value = "json")]
        format: OutputFormat,

        /// Write output to file instead of stdout
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Create a new group via CLI
    CreateGroup { name: String },
    /// Ban identities by their number ids
    Ban {
        #[arg(required = true)]
        number_ids: Vec<i32>,
    },
    /// Print the number ids of all identities that own a visible pixel in a rectangle
    ///
    /// Only the pixel that was last placed at each position is taken into account.
    /// The ids are printed to stdout, one per line.
    IdentitiesInRect {
        /// X-coordinate of the rectangle's top left corner
        x: i16,
        /// Y-coordinate of the rectangle's top left corner
        y: i16,
        /// Width of the rectangle in pixels
        width: u16,
        /// Height of the rectangle in pixels
        height: u16,

        /// The floor the rectangle is on
        #[arg(short, long, default_value_t = 0)]
        floor: i16,
    },
    /// Run the database migration
    Migrate {},
    /// Drop the database and create the database.
    ResetDb {},

    /// Render images of the pixel history for a given timeframes.
    ///
    /// Example command:
    /// c3place render-history -s 2026-12-27T13:00:00Z -e 2026-12-30T17:00:00Z -o ./output
    RenderHistory {
        /// The floor to render
        #[arg(short, long, default_value = "0")]
        floor: i16,
        /// The start date from when to begin the history.
        #[arg(short, long)]
        start: DateTime<Utc>,
        /// The end date from when to stop.
        #[arg(short, long)]
        end: DateTime<Utc>,
        /// The directory to write the images to.
        #[arg(short, long)]
        output: PathBuf,
        /// How many seconds a frame should encompass
        #[arg(long, default_value = "2")]
        secs_per_frame: usize,
    },
}
