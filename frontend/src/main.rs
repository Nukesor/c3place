mod app;
mod logic;
mod pages;
mod state;

fn main() {
    dioxus::launch(app::App);
}
