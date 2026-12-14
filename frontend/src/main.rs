mod app;
mod components;
mod logic;
mod pages;
mod state;

fn main() {
    dioxus::launch(app::App);
}
