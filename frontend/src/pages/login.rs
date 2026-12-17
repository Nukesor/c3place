use dioxus::prelude::*;

use crate::state::auth_state::AuthState;

/// Allow groups to log in
#[component]
pub fn Login() -> Element {
    let mut auth_state = use_context::<AuthState>();

    let mut identifier = use_signal(String::new);
    let mut password = use_signal(String::new);
    let mut error_message = use_signal(|| None::<String>);
    let submitting = use_signal(|| false);

    let on_submit = move |evt: Event<FormData>| {
        evt.prevent_default();

        let id = identifier.read().clone();
        let pw = password.read().clone();

        if id.is_empty() || pw.is_empty() {
            error_message.set(Some("Please fill in all fields.".to_string()));
            return;
        }

        error_message.set(None);
    };

    rsx! {
        div { class: "panel",
            if auth_state.is_logged_in() {
                p { "You are logged in." }
                button { onclick: move |_| auth_state.logout(), "Logout" }
            } else {
                form { class: "flex flex-col gap-2", onsubmit: on_submit,
                    label { r#for: "identifier", "Group name" }
                    input {
                        r#type: "text",
                        id: "identifier",
                        value: "{identifier}",
                        oninput: move |evt| identifier.set(evt.value()),
                        disabled: *submitting.read(),
                    }
                    label { r#for: "password", "Password" }
                    input {
                        r#type: "password",
                        id: "password",
                        value: "{password}",
                        oninput: move |evt| password.set(evt.value()),
                        disabled: *submitting.read(),
                    }
                    button { r#type: "submit", disabled: *submitting.read(), "Login" }
                }
                if let Some(err) = error_message.read().as_ref() {
                    p { "{err}" }
                }
            }
        }
    }
}
