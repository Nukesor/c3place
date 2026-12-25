mod app;
mod components;
mod logic;
mod pages;
mod state;
mod web_error;

fn main() {
    dioxus::launch(app::App);
}
