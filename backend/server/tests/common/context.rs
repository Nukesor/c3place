use std::env;

use axum_test::TestServer;
use c3place::{
    routes,
    state::{AppState, PixelSenders},
};
use c3place_db::connect_and_migrate;
use color_eyre::{Result, eyre::Context};
use rstest::*;
use sea_orm::DatabaseConnection;
use shared::{config::ServerConfig, identity::SigningKey, install_test_tracing};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::common::database::{clone_db_from_template, teardown_test_db};

/// Test context that provides everything needed for integration tests
pub struct TestContext {
    pub server: TestServer,
    pub db_name: String,
    pub db: DatabaseConnection,
    pub signer: SigningKey,
}

impl TestContext {
    /// Clean up the test database.
    pub async fn cleanup(&self) -> Result<()> {
        let database_url = env::var("TEST_DATABASE_URL")
            .wrap_err("TEST_DATABASE_URL environment variable not set")?;

        teardown_test_db(&database_url, &self.db_name).await
    }
}

/// Fixture that provides a complete test environment
///
/// This creates:
/// - A unique test database cloned from the template
/// - An Axum test server with a client that's connected to that database
#[fixture]
pub async fn test_context() -> TestContext {
    if let Err(err) = install_test_tracing("TEST_RUST_LOG")
        && !err
            .to_string()
            .contains("trace dispatcher has already been set")
    {
        println!("Tracing couln't init: {err}");
    }

    let database_url =
        env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL environment variable not set");
    let (base_url, template_db) = database_url.rsplit_once('/').unwrap();

    // Create a unique test database
    let test_db_name = format!("{template_db}_{}", Uuid::new_v4().simple());
    let test_db_url = clone_db_from_template(base_url, template_db, &test_db_name)
        .await
        .expect("Failed to clone test database");

    let db = connect_and_migrate(test_db_url)
        .await
        .expect("Failed to execute connect_and_migrate");

    // Handle signing/verification
    let signer = SigningKey::from_bytes(&rand::random());

    // Create app state with test database client
    let server_config = ServerConfig {
        base_url: "http://example.test".into(),
        host: None,
        port: None,
    };

    // Initialize all canvas logic
    let mut render_senders = Vec::new();
    let mut render_receivers = Vec::new();
    for _ in 0..2 {
        // Create a new channel per canvas for the renderer
        let (sx, rx) = mpsc::channel(10000);

        render_receivers.push(rx);
        render_senders.push(sx);
    }

    // Create a new mpsc channel for the pixel bulker, which bulks updates of pixels for sending
    // them to clients.
    let (bulker_sender, _bulker_receiver) = mpsc::channel(10000);

    let pixel_sender = PixelSenders {
        render_senders,
        bulker_sender,
    };

    let app_state = AppState::new(
        db.clone(),
        server_config,
        signer.verifying_key(),
        pixel_sender,
    );

    // Create the Axum router with test state
    let app = routes::create_router(app_state);

    // Create test server
    let server = TestServer::new(app);

    TestContext {
        server,
        db,
        db_name: test_db_name,
        signer,
    }
}

/// Simplified fixture that just provides a test server
#[fixture]
pub async fn test_server(#[future] test_context: TestContext) -> TestServer {
    test_context.await.server
}
