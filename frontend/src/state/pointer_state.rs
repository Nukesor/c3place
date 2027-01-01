use api_client::types::Palette;
use dioxus::{
    html::geometry::{ClientPoint, ClientSpace, euclid::Vector2D},
    prelude::*,
};

use crate::state::pixel_queue::PixelQueue;

/// How far a pointer may travel before the gesture counts as a drag instead of a tap.
const TAP_MOVE_THRESHOLD: f64 = 8.0;

/// Pinches with fingers closer together than this don't zoom.
const MIN_PINCH_SPREAD: f64 = 1.0;

impl PointerState {
    pub fn new() -> Self {
        PointerState {
            painting: Signal::new(PaintState::NotPainting {
                selected_coordinates: None,
            }),
            gesture: Signal::new(Gesture::default()),
        }
    }

    pub fn is_painting(&self) -> bool {
        matches!(&*self.painting.read(), PaintState::Painting { .. },)
    }

    pub fn is_kiosk_mode(&self) -> bool {
        matches!(&*self.painting.read(), PaintState::KioskMode)
    }

    pub fn start_painting(&mut self, pixel_queue: &PixelQueue, color: Palette) {
        if !pixel_queue.can_paint() {
            return;
        }

        self.painting.set(PaintState::Painting {
            hover_position: None,
            color,
        })
    }

    pub fn enable_kiosk_mode(&mut self) {
        self.painting.set(PaintState::KioskMode)
    }

    pub fn is_painting_color(&self, val: Palette) -> bool {
        matches!(
            &*self.painting.read(),
            PaintState::Painting { color, .. } if color == &val,
        )
    }

    pub fn stop_painting(&mut self) {
        self.painting.set(PaintState::NotPainting {
            selected_coordinates: None,
        });
    }

    pub fn is_dragging(&self) -> bool {
        !self.gesture.read().pointers.is_empty()
    }
}

#[derive(Clone, Copy)]
pub struct PointerState {
    pub painting: Signal<PaintState>,
    pub gesture: Signal<Gesture>,
}

#[derive(Clone, Copy)]
pub enum PaintState {
    NotPainting {
        /// When users click the canvas, show them the coordinates at that point.
        selected_coordinates: Option<ClientPoint>,
    },
    Painting {
        hover_position: Option<ClientPoint>,
        color: Palette,
    },
    KioskMode,
}

/// The pointers that are currently pressed on the canvas.
///
/// One pointer pans the canvas. Two pointers pan and zoom it by pinching.
#[derive(Default)]
pub struct Gesture {
    /// The pressed pointers by pointer id, along with their last known position.
    pointers: Vec<(i32, ClientPoint)>,
    /// Where the gesture started.
    /// This is expected to be set, while a gesture is categorized as a tap.
    tap_start: Option<ClientPoint>,
}

/// The representation of a gesture update.
///
/// It's possible to pan and zoom in the same movement, when panning around while pinching.
/// As such, this struct represents both, zooming and panning.
pub struct GestureMove {
    pub pan: Vector2D<f64, ClientSpace>,
    /// The factor to scale the canvas by, applied after panning.
    pub zoom: f64,
    /// The point that stays in place while zooming.
    pub zoom_anchor: ClientPoint,
}

impl Gesture {
    pub fn is_tracking(&self, pointer_id: i32) -> bool {
        self.pointers.iter().any(|(id, _)| *id == pointer_id)
    }

    /// Start tracking a pressed pointer.
    pub fn press(&mut self, pointer_id: i32, position: ClientPoint) {
        self.pointers.retain(|(id, _)| *id != pointer_id);
        // Only a single pointer can tap. Any further pointer turns the gesture into a pinch.
        self.tap_start = self.pointers.is_empty().then_some(position);
        self.pointers.push((pointer_id, position));
    }

    /// Stop tracking a pointer. Returns whether this ended the gesture as a tap.
    pub fn release(&mut self, pointer_id: i32) -> bool {
        self.pointers.retain(|(id, _)| *id != pointer_id);
        self.pointers.is_empty() && self.tap_start.take().is_some()
    }

    /// Determine the new position of a tracked pointer.
    ///
    /// Returns `None` if the pointer didn't move at all or below the [`TAP_MOVE_THRESHOLD`] or
    /// [`MIN_PINCH_SPREAD`] thresholds.
    pub fn move_pointer(&mut self, pointer_id: i32, position: ClientPoint) -> Option<GestureMove> {
        let index = self.pointers.iter().position(|(id, _)| *id == pointer_id)?;

        if let Some(tap_start) = self.tap_start {
            if (position - tap_start).length() < TAP_MOVE_THRESHOLD {
                self.pointers[index].1 = position;
                return None;
            }
            self.tap_start = None;
        }

        let (old_center, old_spread) = self.center_and_spread();
        self.pointers[index].1 = position;
        let (new_center, new_spread) = self.center_and_spread();

        let zoom = if old_spread > MIN_PINCH_SPREAD && new_spread > MIN_PINCH_SPREAD {
            new_spread / old_spread
        } else {
            1.0
        };

        Some(GestureMove {
            pan: new_center - old_center,
            zoom,
            zoom_anchor: new_center,
        })
    }

    /// Returns the point the gesture is centered on and the distance between the pinching pointers.
    fn center_and_spread(&self) -> (ClientPoint, f64) {
        match self.pointers.as_slice() {
            [] => (ClientPoint::zero(), 0.0),
            [(_, only)] => (*only, 0.0),
            [(_, first), (_, second), ..] => {
                (first.lerp(*second, 0.5), (*second - *first).length())
            }
        }
    }
}
