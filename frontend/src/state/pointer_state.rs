use api_client::types::Palette;
use dioxus::{html::geometry::ClientPoint, prelude::*};

impl PointerState {
    pub fn new() -> Self {
        PointerState {
            painting: Signal::new(PaintState::NotPainting),
            drag: Signal::new(DragState::NotDragging),
        }
    }

    pub fn is_painting(&self) -> bool {
        matches!(&*self.painting.read(), PaintState::Painting { .. },)
    }

    pub fn is_dragging(&self) -> bool {
        matches!(&*self.drag.read(), DragState::Dragging { .. },)
    }

    pub fn is_dragging_and_has_moved(&self) -> bool {
        matches!(&*self.drag.read(), DragState::Dragging { moved: true, .. },)
    }
}

#[derive(Clone, Copy)]
pub struct PointerState {
    pub painting: Signal<PaintState>,
    pub drag: Signal<DragState>,
}

#[derive(Clone, Copy)]
pub enum PaintState {
    NotPainting,
    Painting {
        hover_position: Option<ClientPoint>,
        color: Palette,
    },
}

#[derive(Clone, Copy)]
pub enum DragState {
    NotDragging,
    Dragging {
        /// Where the user started dragging
        start: ClientPoint,
        /// Whether the user moved their mouse while dragging.
        /// Used to decide if we should place a pixel in painting mode.
        moved: bool,
    },
}
