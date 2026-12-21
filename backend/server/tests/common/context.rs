use std::{
    env,
    fs::{self, create_dir},
    net::SocketAddr,
};

use api_client::ApiClient;
use axum_test::TestServer;
use c3place::{Channels, init_app_state, init_channels, init_workers, routes};
use color_eyre::{Result, eyre::Context};
use rstest::*;
use sea_orm::DatabaseConnection;
use shared::{
    Config,
    identity::{EncodePublicKey, LineEnding, SigningKey},
    install_test_tracing,
};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

use crate::common::database::{clone_db_from_template, teardown_test_db};

/// Test context that provides everything needed for integration tests
pub struct TestContext {
    pub server: TestServer,
    /// An unauthenticated client for the server of this test.
    pub client: ApiClient,
    pub temp_dir: TempDir,
    pub db_name: String,
    pub db: DatabaseConnection,
    pub signer: SigningKey,
    /// The config the server of this test was started with.
    pub config: Config,
}

impl TestContext {
    /// Clean up the test database.
    pub async fn cleanup(&self) -> Result<()> {
        let database_url = env::var("TEST_DATABASE_URL")
            .wrap_err("TEST_DATABASE_URL environment variable not set")?;

        teardown_test_db(&database_url, &self.db_name).await
    }

    /// Create a client for the server of this test that authenticates with the given token.
    pub fn client_with_token(&self, token: &str) -> ApiClient {
        ApiClient::new(self.client.base_url().to_string(), Some(token.to_string()))
    }
}

/// Fixture that provides a complete test environment
///
/// This creates:
/// - A unique test database cloned from the template
/// - An Axum test server that's connected to that database
/// - An API client that talks to that server
/// - All workers and test state
#[fixture]
pub async fn test_context() -> TestContext {
    if let Err(err) = install_test_tracing("TEST_RUST_LOG")
        && !err
            .to_string()
            .contains("trace dispatcher has already been set")
    {
        println!("Tracing couln't init: {err}");
    }
    // Create the temporary directory which we'll be using for this test.
    let tmpdir = tempdir().expect("Failed to create test tempdir");

    // Initialize the database
    let (database_url, db_name) = init_test_database().await.unwrap();

    let mut config = test_config(database_url).unwrap();

    let signer = init_keys(&mut config, &tmpdir)
        .await
        .expect("Failed to initialize secret keys");

    let Channels {
        render_receivers,
        render_senders,
        update_receivers: _update_receivers,
        update_senders,
    } = init_channels(config.canvas.floor_count);

    let app_state = init_app_state(&config, render_senders, update_senders)
        .await
        .wrap_err("Failed to initialize app state")
        .unwrap();

    // Start the workers
    init_workers(&config, &app_state, render_receivers)
        .await
        .expect("Failed to start workers");

    // Create the Axum router with test state
    let app = routes::create_router(app_state.clone());

    // Create the test server.
    // The connect info is needed by the websocket routes and makes the server listen on a random
    // local port instead of using a mocked transport.
    let server = TestServer::new(app.into_make_service_with_connect_info::<SocketAddr>());

    let address = server
        .server_address()
        .expect("Test server should listen on a real socket");
    let client = ApiClient::new(address.as_str().trim_end_matches('/').to_string(), None);

    TestContext {
        db: app_state.db,
        server,
        client,
        db_name,
        signer,
        config,
        temp_dir: tmpdir,
    }
}

// Creates a full server config for this test.
pub fn test_config(db_url: String) -> Result<Config> {
    let mut config = Config::default_config().wrap_err("Failed to create default config")?;
    config.server.base_url = "http://example.test".into();
    config.database_url = db_url;

    let limit = &mut config.rate_limit;

    // Fast pixel placement
    limit.seconds_per_pixel = 4;
    // Use a small contingent so we can easily test reaching it
    limit.contingent = 3;
    // Low timeout threshold for easy testing
    limit.requests_per_interval = 2;

    // A relatively low timeout
    limit.timeout_seconds = 5;

    Ok(config)
}

/// Create a test database and return the URL to that database.
pub async fn init_test_database() -> Result<(String, String)> {
    let database_url =
        env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL environment variable not set");
    let (base_url, template_db) = database_url.rsplit_once('/').unwrap();

    // Create a unique test database
    let test_db_name = format!("{template_db}_{}", Uuid::new_v4().simple());
    let database_url = clone_db_from_template(base_url, template_db, &test_db_name)
        .await
        .wrap_err("Failed to clone test database")
        .unwrap();

    Ok((database_url, test_db_name))
}

// Create signing/verification keys for this test.
//
// The public key is also written to a tempdir
pub async fn init_keys(config: &mut Config, tmpdir: &TempDir) -> Result<SigningKey> {
    // Create a secret directory for the public key.
    let secret_dir = &tmpdir.path().join("secret");
    create_dir(secret_dir).expect("Create secret key tempdir");
    let verifying_key_location = secret_dir.join("c3place.pub");

    // Create a random SigningKey
    let signer = SigningKey::from_bytes(&rand::random());

    // Write the public keyfile to the secret dir
    fs::write(
        verifying_key_location,
        signer
            .verifying_key()
            .to_public_key_pem(LineEnding::LF)
            .expect("Failed to create PEM representation from public key"),
    )
    .expect("Failed to write verifying key");
    config.verifying_key = secret_dir.join("c3place.pub");

    Ok(signer)
}

/// Simplified fixture that just provides a test server
#[fixture]
pub async fn test_server(#[future] test_context: TestContext) -> TestServer {
    test_context.await.server
}
