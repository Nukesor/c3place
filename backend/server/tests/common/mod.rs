#![macro_use]
#![allow(dead_code)]
pub mod client;
pub mod context;
pub mod database;
pub mod response_asserter;

macro_rules! expect_code {
    ($response:expr, $code:expr) => {
        ResponseAsserter::new($response.clone())
            .code($code)
            .assert()
            .await
            .unwrap();
    };
}

macro_rules! success {
    ($func:expr) => {
        ResponseAsserter::new($func)
            .success()
            .assert()
            .await
            .unwrap()
    };
}

macro_rules! failure {
    ($func:expr) => {
        ResponseAsserter::new($func)
            .failure()
            .assert()
            .await
            .unwrap()
    };
}

pub mod fixture;

pub mod prelude {
    #[allow(unused)]
    pub(crate) use expect_code;
    #[allow(unused)]
    pub(crate) use failure;
    #[allow(unused)]
    pub(crate) use success;

    pub use super::{
        client::{identity::TestIdentity, make_create_group_request, random_group_name},
        context::{TestContext, test_context},
        fixture::*,
        response_asserter::ResponseAsserter,
    };
}
