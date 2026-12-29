use dioxus::signals::Signal;

/// State for the "Overlay", including paint controls, about screen etc, so stuff that sits above
/// the canvas
#[derive(Clone, Copy)]
pub struct ControlState {
    /// Whether the floor plan should be drawn on top of the canvas
    pub show_floor_plan: Signal<bool>,
}
