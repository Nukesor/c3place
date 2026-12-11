use axum_test::TestResponse;
use c3place::{
    api::{CreateLoginSession, User},
    password::hash_password,
};
use c3place_db::{DbClient, models};
use sea_orm::ActiveValue;

use crate::common::context::TestContext;

impl TestContext {
    /// Login with credentials
    pub async fn login(&self, request: &CreateLoginSession) -> TestResponse {
        self.server.post("/api/v1/login").json(request).await
    }

    /// Create a user, login and return both the user and the auth token.
    pub async fn create_authenticated_user(&self) -> (User, String) {
        self.create_user_db(false).await
    }

    /// Create an admin user, login and return both the user and the auth token.
    pub async fn create_authenticated_admin(&self) -> (User, String) {
        self.create_user_db(true).await
    }

    /// Create a user, login and return both the user and the auth token.
    ///
    /// `is_admin` controls whether the user has admin privileges.
    async fn create_user_db(&self, is_admin: bool) -> (User, String) {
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
        db_client
            .commit()
            .await
            .expect("Failed to create test db user");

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

        (user.into(), auth_header)
    }
}
