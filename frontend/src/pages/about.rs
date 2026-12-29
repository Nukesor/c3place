use dioxus::prelude::*;

use crate::state::{auth_state::AuthState, pointer_state::PointerState};

/// Screen showing info about the app
#[component]
pub fn About(onclose: EventHandler) -> Element {
    let repo_url = "https://github.com/Nukesor/c3place";
    let api_docs_url = "https://c3place.de/swagger-ui/#/";

    let mut pointer_state = use_context::<PointerState>();

    rsx! {
        div { class: "panel max-w-lg overflow-auto",
            div { class: "flex gap-2 items-center justify-between",

                h2 { class: "m-0", "Welcome to c3place!" }

                button {
                    onclick: move |_| {
                        pointer_state.enable_kiosk_mode();
                    },
                    "Kiosk mode"
                }
                button { onclick: move |_| onclose(()), "Close" }
            }

            p {
                "This is a collaborative canvas for everyone at 40c3. Every few seconds, you can place a pixel wherever you like. Collaborate with others to create something great!"
            }

            if let Some(url) = AuthState::get_register_url() {
                h3 { "Save your login link" }

                p {
                    "On other devices, you can click this link or scan your QR code to log in. Back it up, if you lose it, there's no way to restore it!"
                }

                a { href: "{url}", "{url}" }
            }

            h3 { "Rules" }

            p {
                "Please follow these rules:"
                ul {
                    li { "No harassment or hate speech of any kind." }

                    li { "No gore." }
                }

                "Breaking the rules will get you banned without warning."
            }

            h3 { "Repository and API docs" }

            p {
                "The repository can be found over here:"
                br {}
                a { href: "{repo_url}", "{repo_url}" }
                br {}
                br {}

                "The api docs can be found over here:"
                br {}
                a { href: "{api_docs_url}", "{api_docs_url}" }
            }

            h3 { "Have fun!" }

            p {
                "Most importantly, go nuts! Paint whatever comes from your heart, no matter if its polished or a doodle. It's fine to paint over other's paintings."
            }

            button { class: "block mx-auto", onclick: move |_| onclose(()), "Let's go!" }
        }
    }
}
