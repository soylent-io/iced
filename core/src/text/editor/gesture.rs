//! Touch gestures of an [`Editor`](super::Editor).
use super::{Action, Focus, State, Update};
use crate::mouse;
use crate::touch;
use crate::{Padding, Point, Rectangle, Vector};

/// The finger the editor follows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Touch {
    id: touch::Finger,
    /// Where the finger was pressed, in the coordinates of the cursor.
    origin: Point,
    phase: Phase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Pressed on an unfocused editor; a tap focuses it on lift.
    Tap,
    /// Pressed outside a focused editor; a tap unfocuses it on lift.
    Outside,
    /// Pressed on a focused editor; moving selects text.
    Select,
    /// Moved past the slop from `Tap` or `Outside`: the gesture belongs to
    /// someone else (e.g. a scrollable). Other fingers stay ignored until it
    /// ends.
    Ignored,
}

impl State {
    /// Forgets the finger the [`State`] follows.
    ///
    /// Call it when the widget stops processing events (e.g. it is disabled),
    /// so a lift it misses does not block later touches.
    pub fn cancel_touch(&mut self) {
        self.touch = None;
    }

    pub(super) fn touch<Message>(
        &mut self,
        event: &touch::Event,
        bounds: Rectangle,
        padding: Padding,
        cursor: mouse::Cursor,
    ) -> Option<Update<Message>> {
        // From the coordinates of the cursor to those of the text
        let offset = (bounds.position() - Point::ORIGIN) + Vector::new(padding.left, padding.top);

        match *event {
            touch::Event::FingerPressed { id, .. } => {
                if self.touch.is_some() {
                    return None;
                }

                let (origin, phase, update) = if let Some(origin) = cursor.position_over(bounds) {
                    if self.focus.is_some() {
                        let click = self.click(origin - offset);

                        (origin, Phase::Select, Some(Update::Action(click)))
                    } else {
                        (origin, Phase::Tap, Some(Update::Capture))
                    }
                } else if self.focus.is_some() {
                    (cursor.position()?, Phase::Outside, None)
                } else {
                    return None;
                };

                self.touch = Some(Touch { id, origin, phase });

                update
            }
            touch::Event::FingerMoved { id, .. } => {
                let touch = self.touch.as_mut().filter(|touch| touch.id == id)?;
                let position = cursor.position();

                match touch.phase {
                    Phase::Select => Some(Update::Action(Action::Drag(position? - offset))),
                    Phase::Tap | Phase::Outside
                        if position.is_none_or(|position| {
                            position.distance(touch.origin) > touch::TAP_SLOP
                        }) =>
                    {
                        touch.phase = Phase::Ignored;

                        None
                    }
                    _ => None,
                }
            }
            touch::Event::FingerLifted { id, .. } => {
                let touch = self.touch.take_if(|touch| touch.id == id)?;

                match touch.phase {
                    Phase::Tap => {
                        self.focus = Some(Focus::now());

                        Some(Update::Action(self.click(touch.origin - offset)))
                    }
                    Phase::Outside if self.focus.is_some() => {
                        self.focus = None;

                        Some(Update::Unfocus)
                    }
                    Phase::Select => Some(Update::Release),
                    Phase::Outside | Phase::Ignored => None,
                }
            }
            touch::Event::FingerLost { id, .. } => {
                let _ = self.touch.take_if(|touch| touch.id == id)?;

                Some(Update::Release)
            }
        }
    }
}
