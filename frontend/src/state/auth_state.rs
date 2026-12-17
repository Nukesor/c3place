use dioxus::signals::{ReadableExt, Signal, WritableExt};
use gloo_storage::{LocalStorage, Storage};
use uuid::Uuid;

/// Reactive auth state shared across all components.
///
/// This state is supposed to be provided at the root via [`use_context_provider`] and consumed with
/// [`use_context`], which ensures that other subscribed components re-render when the group logs in
/// or out.
#[derive(Clone, Copy)]
pub struct AuthState {
    pub logged_in: Signal<bool>,
    /// The authenticated group's ID. Set during session validation at startup
    /// and on login.
    pub group_id: Signal<Option<Uuid>>,
    /// If this is true, we'll show the user a little welcome message.
    pub just_registered: Signal<bool>,
}

impl AuthState {
    const TOKEN_KEY: &str = "c3place_identity";

    /// Retrieve the bearer token from localStorage.
    pub fn get_token() -> Option<String> {
        LocalStorage::raw().get_item(Self::TOKEN_KEY).ok().flatten()
    }

    /// Set the auth state to logged-in and persist the token.
    pub fn login(&mut self, token: &str) {
        // Store the bearer token in localStorage.
        //
        // Uses [`LocalStorage::raw()`] to write the token as a plain string.
        // [`LocalStorage::set()`] would JSON-serialize it, wrapping the UUID in
        // extra quotes.
        let _ = LocalStorage::raw().set_item(Self::TOKEN_KEY, token);
        self.logged_in.set(true);
        self.just_registered.set(true);
    }

    /// Clear the auth state and remove the persisted token.
    pub fn logout(&mut self) {
        // Remove the bearer token from localStorage.
        LocalStorage::delete(Self::TOKEN_KEY);
        self.group_id.set(None);
        self.logged_in.set(false);
    }

    /// Read the current auth state.
    pub fn is_logged_in(&self) -> bool {
        *self.logged_in.read()
    }
}
