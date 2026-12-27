//! Touch gestures and the edit menu of an [`Editor`].
use super::{Action, Binding, Editor, Focus, Selection, State, Update, apply_binding};
use crate::mouse;
use crate::time::Instant;
use crate::touch;
use crate::widget::operation::Focusable;
use crate::{Padding, Point, Rectangle, Size, Vector};

/// The finger the editor follows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Touch {
    id: touch::Finger,
    /// Where the finger was pressed, in the coordinates of the cursor.
    origin: Point,
    /// When a finger held still becomes a long press, until it moves.
    long_press_at: Option<Instant>,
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
    /// Held still long enough to select a word and open the edit menu.
    LongPressed,
}

/// An item of the edit menu opened by a long press on an [`Editor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    /// Cut the selection.
    Cut,
    /// Copy the selection.
    Copy,
    /// Paste the clipboard contents.
    Paste,
    /// Select all the text.
    SelectAll,
}

impl State {
    /// Returns whether the edit menu of the [`Editor`] is open.
    ///
    /// A long press on the [`Editor`] opens it.
    pub fn is_menu_open(&self) -> bool {
        self.is_menu_open
    }

    /// Returns the bounds of the selection, or of the caret, of the [`Editor`],
    /// relative to the given text `position`.
    ///
    /// The edit menu is placed next to them.
    pub fn selection_bounds(&self, editor: &impl Editor, position: Point) -> Option<Rectangle> {
        let line_height = f32::from(editor.line_height().to_absolute(editor.text_size()));

        let bounds = match editor.selection()? {
            Selection::Caret(caret) => Rectangle::new(caret, Size::new(1.0, line_height)),
            Selection::Range(ranges) => ranges
                .iter()
                .copied()
                .reduce(|a, b| a.union(&b))
                .unwrap_or_default(),
        };

        Some(bounds + (position - Point::ORIGIN))
    }

    /// Returns the items of the edit menu for the given [`Editor`].
    ///
    /// Cut and copy need a selection.
    pub fn menu_items(&self, editor: &impl Editor) -> Vec<MenuItem> {
        let mut items = Vec::new();

        if matches!(
            editor.selection(),
            Some(Selection::Range(ranges)) if ranges.iter().any(|range| range.width > 0.0)
        ) {
            items.extend([MenuItem::Cut, MenuItem::Copy]);
        }

        items.push(MenuItem::Paste);

        if !editor.is_empty() {
            items.push(MenuItem::SelectAll);
        }

        items
    }

    /// Performs the given [`MenuItem`] and closes the edit menu.
    ///
    /// Select all keeps the menu open, so the selection can be copied.
    pub fn menu_item<Message>(
        &mut self,
        editor: &impl Editor,
        item: MenuItem,
    ) -> Option<Update<Message>> {
        self.is_menu_open = item == MenuItem::SelectAll;

        let binding = match item {
            MenuItem::Cut => Binding::Cut,
            MenuItem::Copy => Binding::Copy,
            MenuItem::Paste => Binding::Paste,
            MenuItem::SelectAll => Binding::SelectAll,
        };

        apply_binding(binding, editor, self)
    }

    /// Forgets the finger the [`State`] follows and closes the edit menu.
    ///
    /// Call it when the widget stops processing events (e.g. it is disabled),
    /// so a lift it misses does not block later touches.
    pub fn cancel_touch(&mut self) {
        self.touch = None;
        self.is_menu_open = false;
    }

    pub(super) fn touch<Message>(
        &mut self,
        event: &touch::Event,
        bounds: Rectangle,
        padding: Padding,
        cursor: mouse::Cursor,
    ) -> Option<Update<Message>> {
        let offset = text_offset(bounds, padding);

        match *event {
            touch::Event::FingerPressed { id, .. } => {
                if self.touch.is_some() {
                    return None;
                }

                self.is_menu_open = false;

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

                // A finger held on the editor becomes a long press
                let long_press_at = update.is_some().then(|| Instant::now() + touch::LONG_PRESS);

                self.touch = Some(Touch {
                    id,
                    origin,
                    long_press_at,
                    phase,
                });

                update.zip(long_press_at).map(|(update, long_press_at)| {
                    Update::Sequence(vec![update, Update::RedrawAt(long_press_at)])
                })
            }
            touch::Event::FingerMoved { id, .. } => {
                let touch = self.touch.as_mut().filter(|touch| touch.id == id)?;
                let position = cursor.position();
                let is_past_slop = position
                    .is_none_or(|position| position.distance(touch.origin) > touch::TAP_SLOP);

                if is_past_slop {
                    touch.long_press_at = None;
                }

                match touch.phase {
                    Phase::Select => Some(Update::Action(Action::Drag(position? - offset))),
                    Phase::Tap | Phase::Outside if is_past_slop => {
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
                        self.unfocus();

                        Some(Update::Unfocus)
                    }
                    Phase::Select | Phase::LongPressed => Some(Update::Release),
                    Phase::Outside | Phase::Ignored => None,
                }
            }
            touch::Event::FingerLost { id, .. } => {
                let _ = self.touch.take_if(|touch| touch.id == id)?;

                Some(Update::Release)
            }
        }
    }

    /// Turns a finger held still on the [`Editor`] into a long press, which
    /// selects the word under it and opens the edit menu.
    pub(super) fn long_press<Message>(
        &mut self,
        now: Instant,
        bounds: Rectangle,
        padding: Padding,
    ) -> Option<Update<Message>> {
        let touch = self.touch.as_mut()?;
        let long_press_at = touch.long_press_at?;

        if now < long_press_at {
            return Some(Update::RedrawAt(long_press_at));
        }

        touch.long_press_at = None;
        touch.phase = Phase::LongPressed;

        let position = touch.origin - text_offset(bounds, padding);

        if self.focus.is_none() {
            self.focus = Some(Focus::now());
        }

        self.is_menu_open = true;
        self.last_click = None;

        Some(Update::Action(Action::Click(
            position,
            mouse::click::Kind::Double,
        )))
    }
}

/// The offset from the coordinates of the cursor to those of the text.
fn text_offset(bounds: Rectangle, padding: Padding) -> Vector {
    (bounds.position() - Point::ORIGIN) + Vector::new(padding.left, padding.top)
}
