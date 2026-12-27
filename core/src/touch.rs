//! Build touch events.
use crate::Point;
use crate::time::Duration;

/// The distance a finger may move, in logical pixels, before a press stops
/// being a tap and becomes a drag.
pub const TAP_SLOP: f32 = 8.0;

/// How long a finger must be held still for a press to become a long press.
pub const LONG_PRESS: Duration = Duration::from_millis(500);

/// A touch interaction.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub enum Event {
    /// A touch interaction was started.
    FingerPressed { id: Finger, position: Point },

    /// An on-going touch interaction was moved.
    FingerMoved { id: Finger, position: Point },

    /// A touch interaction was ended.
    FingerLifted { id: Finger, position: Point },

    /// A touch interaction was canceled.
    FingerLost { id: Finger, position: Point },
}

/// A unique identifier representing a finger on a touch interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Finger(pub u64);
