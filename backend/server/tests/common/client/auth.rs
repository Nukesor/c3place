use api_types::CreateLoginSession;
use axum_test::TestResponse;
use c3place::password::hash_password;
use c3place_db::{DbClient, models};
use sea_orm::ActiveValue;
use shared::identity::create_identity;

use crate::common::{client::user::TestUser, context::TestContext};

impl TestContext {
    /// Login with credentials
    pub async fn login(&self, request: &CreateLoginSession) -> TestResponse {
        self.server.post("/api/login").json(request).await
    }

    /// Create a user, login and return both the user and the auth token.
    pub async fn create_authenticated_user(&self) -> TestUser {
        self.create_user_db(false).await
    }

    /// Create an admin user, login and return both the user and the auth token.
    pub async fn create_authenticated_admin(&self) -> TestUser {
        self.create_user_db(true).await
    }

    /// Create a user, login and return both the user and the auth token.
    ///
    /// The created user always has a identity pre-attached.
    ///
    /// `is_admin` controls whether the user has admin privileges.
    async fn create_user_db(&self, is_admin: bool) -> TestUser {
        let username = super::random_username();
        let db_client = DbClient::from_db(&self.db).await.unwrap();
        let user = db_client
            .create_user(models::user::ActiveModel {
                username: ActiveValue::Set(username.to_string()),
                password_hash: ActiveValue::Set(hash_password("hunter2").unwrap()),
                is_admin: ActiveValue::Set(is_admin),
                ..Default::default()
            })
            .await
            .unwrap();

        // Create the identity
        let (identity, signature) =
            create_identity(&self.signer).expect("Failed to create signature");
        let identity = models::identity::ActiveModel {
            id: ActiveValue::Set(identity),
            user_id: ActiveValue::Set(user.id),
        };
        let identity = db_client
            .create_identity(identity)
            .await
            .expect("Failed to create identity for db user");
        db_client
            .commit()
            .await
            .expect("Failed to commit test user");

        // Create a valid login session
        let login_request = CreateLoginSession {
            identifier: user.username.clone(),
            password: "hunter2".into(),
        };
        let response = self.login(&login_request).await;
        assert_eq!(response.status_code(), 201);

        let auth_header = response
            .headers()
            .get("Authorization")
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();

        TestUser {
            user: user.into(),
            token: auth_header,
            identity: identity.id.to_string(),
            signature,
        }
    }
}
