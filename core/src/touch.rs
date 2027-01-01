//! Build touch events.
use crate::Point;
use crate::time::{Duration, Instant};

/// The distance a finger may move, in logical pixels, before a press stops
/// being a tap and becomes a drag.
pub const TAP_SLOP: f32 = 8.0;

/// How long a finger must be held still for a press to become a long press.
pub const LONG_PRESS: Duration = Duration::from_millis(500);

/// A touch interaction.
///
/// `time` is when the system sampled the touch, if it reports it. Systems
/// may batch samples and deliver them late, so it can be well before the
/// event is handled.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub enum Event {
    /// A touch interaction was started.
    FingerPressed {
        id: Finger,
        position: Point,
        time: Option<Instant>,
    },

    /// An on-going touch interaction was moved.
    FingerMoved {
        id: Finger,
        position: Point,
        time: Option<Instant>,
    },

    /// A touch interaction was ended.
    FingerLifted {
        id: Finger,
        position: Point,
        time: Option<Instant>,
    },

    /// A touch interaction was canceled.
    FingerLost {
        id: Finger,
        position: Point,
        time: Option<Instant>,
    },
}

impl Event {
    /// Returns when the system sampled the touch, if it reports it.
    pub fn time(&self) -> Option<Instant> {
        match *self {
            Event::FingerPressed { time, .. }
            | Event::FingerMoved { time, .. }
            | Event::FingerLifted { time, .. }
            | Event::FingerLost { time, .. } => time,
        }
    }
}

/// A unique identifier representing a finger on a touch interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Finger(pub u64);
