use std::{env, path::PathBuf, process::Command};

/// Test database management utility
use clap::{Parser, Subcommand};
use shared::{eyre_prelude::*, install_tracing, log_prelude::*};
use tracing::instrument;

#[derive(Parser)]
#[command(name = "test-db")]
#[command(about = "Manage test databases")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the test database container
    Start,
    /// Stop the test database container
    Stop,
    /// Setup the template database
    SetupTemplate,
    /// Reset any existing template database
    ResetTemplate,
    /// Clean up any leftover test databases
    Cleanup,
}

const POSTGRES_IMAGE: &str = "postgres:18";
const CONTAINER_NAME: &str = "c3place_testing_postgres";

fn main() -> Result<()> {
    let cli = Cli::parse();

    color_eyre::install()?;
    install_tracing("RUST_LOG").wrap_err("Failed to initialize logging")?;

    match &cli.command {
        Commands::Start => start_test_database(),
        Commands::Stop => stop_test_database(),
        Commands::SetupTemplate => setup_test_template(),
        Commands::ResetTemplate => reset_test_template(),
        Commands::Cleanup => cleanup_test_databases(),
    }
}

/// Get required environment variable
fn get_env_var(name: &str) -> Result<String> {
    env::var(name).with_context(|| format!("Environment variable {name} not set"))
}

/// Check if running in CI environment
fn is_ci() -> bool {
    env::var("CI").is_ok()
}

/// Run a command and return success status
#[instrument(skip(cmd))]
fn run_command(cmd: &mut Command) -> Result<()> {
    let status = cmd.status().wrap_err("Failed to execute command")?;
    if !status.success() {
        return Err(eyre!("Command failed with exit code: {:?}", status.code()));
    }
    Ok(())
}

/// Start test database container
#[instrument]
fn start_test_database() -> Result<()> {
    if is_ci() {
        info!("Running in CI; test database already running");
        return Ok(());
    }

    let podman_db_port = get_env_var("TEST_DB_PORT")?;

    info!("Starting PostgreSQL test database container...");

    // Check if the container is already up
    let mut cmd = Command::new("podman");
    cmd.args(["container", "exists", CONTAINER_NAME]);

    // If it isn't, start it pu
    if run_command(&mut cmd).is_ok() {
        println!("Test database is already up.");
    } else {
        // We run Postgres with pretty optimized parameters for testing. It's effectively a tmpfs
        // setup, that only operates in RAM with zero durability guarantees. All state is lost once
        // the container is shut down, but due to this it's ultra fast.
        let mut cmd = Command::new("podman");
        cmd.args([
            "run",
            "--rm",
            "--name",
            CONTAINER_NAME,
            "--detach",
            "--image-volume",
            "tmpfs",
            "--health-cmd",
            "pg_isready -U postgres",
            "--health-interval",
            "5s",
        ]);

        // Postgres config via environment variables
        cmd.args([
            "-e",
            &format!("POSTGRES_USER={}", whoami::username().unwrap()),
            "-e",
            "POSTGRES_HOST_AUTH_METHOD=trust",
            "-e",
            "POSTGRES_DB=postgres",
            "-p",
            &format!("{podman_db_port}:5432"),
        ]);

        // The container image to use
        cmd.arg(format!("docker.io/library/{POSTGRES_IMAGE}"));

        // Postgres CLI configuration
        cmd.args([
            "-c",
            "fsync=off",
            "-c",
            "synchronous_commit=off",
            "-c",
            "full_page_writes=off",
            "-c",
            "max_connections=1000",
            "-c",
            "autovacuum=off",
            "-c",
            "work_mem=10MB",
            "-c",
            "shared_buffers=512MB",
            "-c",
            "effective_cache_size=1GB",
        ]);

        run_command(&mut cmd)?;
    }

    // Wait until container is ready
    info!("Waiting for database to be ready...");
    for i in 1..=20 {
        let mut check_cmd = Command::new("pg_isready");
        check_cmd.args(["-h", "localhost", "-p", &podman_db_port]);

        if check_cmd.status().map(|s| s.success()).unwrap_or(false) {
            info!("Database is ready!");
            return Ok(());
        }

        if i == 20 {
            return Err(eyre!("Database failed to become ready after 20 attempts"));
        }

        std::thread::sleep(std::time::Duration::from_secs(1));
    }

    Ok(())
}

/// Stop the test database container
#[instrument]
fn stop_test_database() -> Result<()> {
    if is_ci() {
        info!("Running in CI; database cleanup unnecessary");
        return Ok(());
    }

    info!("Stopping test database container...");

    let mut cmd = Command::new("podman");
    cmd.args(["stop", CONTAINER_NAME]);

    cmd.status()?;

    Ok(())
}

/// Setup a template database
///
/// This involves creating the database and running all migrations on it.
#[instrument]
fn setup_test_template() -> Result<()> {
    let database_url = get_env_var("TEST_DATABASE_URL")?;
    let (base_url, template_db) = database_url.rsplit_once('/').unwrap();
    let maintenance_url = format!("{base_url}/postgres");

    info!("Checking if template database exists...");

    // Check if database exists
    let mut check_cmd = Command::new("psql");
    check_cmd.args([database_url.as_ref(), "-lqt"]);

    let output = check_cmd.output().wrap_err("Failed to list databases")?;
    let db_list = String::from_utf8_lossy(&output.stdout);

    if !db_list.contains(template_db) {
        info!("Creating template database: {}", template_db);
        let mut create_cmd = Command::new("psql");
        create_cmd.args([
            &maintenance_url,
            "-c",
            &format!("CREATE DATABASE {template_db};"),
        ]);
        run_command(&mut create_cmd)?;
    }

    info!("Template database setup complete");
    Ok(())
}

/// Reset template database
///
/// Drop any existing template database and recreates it via [setup_test_template]
#[instrument]
fn reset_test_template() -> Result<()> {
    let database_url = get_env_var("TEST_DATABASE_URL")?;
    let (base_url, template_db) = database_url.rsplit_once('/').unwrap();
    let maintenance_url = format!("{base_url}/postgres");

    info!("Resetting template database...");

    // Drop database if it exists
    let mut drop_cmd = Command::new("psql");
    drop_cmd.args([
        &maintenance_url,
        "-c",
        &format!("DROP DATABASE IF EXISTS {template_db};"),
    ]);
    let _ = drop_cmd.status(); // Ignore errors

    // Recreate template database
    setup_test_template()
}

/// Clean up any leftover test databases
#[instrument]
fn cleanup_test_databases() -> Result<()> {
    let database_url = get_env_var("TEST_DATABASE_URL")?;
    let (base_url, template_db) = database_url.rsplit_once('/').unwrap();
    let maintenance_url = format!("{base_url}/postgres");

    info!("Cleaning up leftover test databases...");

    // Find and drop all test databases
    let mut list_cmd = Command::new("psql");
    list_cmd.args([maintenance_url.as_ref(), "-lqt"]);

    let output = list_cmd.output().wrap_err("Failed to list databases")?;
    let db_list = String::from_utf8_lossy(&output.stdout);

    for line in db_list.lines() {
        let test_db_name = line.split('|').next().unwrap_or("").trim();

        if test_db_name.starts_with(template_db) {
            info!("Dropping test database: {}", test_db_name);
            let mut drop_cmd = Command::new("psql");
            drop_cmd.args([
                database_url.as_ref(),
                "-c",
                &format!("DROP DATABASE IF EXISTS \"{test_db_name}\";"),
            ]);
            let _ = drop_cmd.status(); // Ignore errors
        }
    }

    info!("Cleanup complete");
    Ok(())
}
