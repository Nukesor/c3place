use dioxus::signals::Signal;

#[derive(Clone, Copy)]
/// Whether the floor plan should be drawn on top of the canvas
pub struct ShowFloorPlan(pub Signal<bool>);
