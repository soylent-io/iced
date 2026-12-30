//! Touch gestures and the edit menu of an [`Editor`].
use super::{Action, Edit, Editor, Focus, Selection, State, Update};
use crate::mouse;
use crate::time::Instant;
use crate::touch;
use crate::widget::operation::Focusable as _;
use crate::{Padding, Point, Rectangle, Size, Vector};

/// A finger pressed on the [`Editor`].
#[derive(Debug, Clone, Copy)]
pub(super) struct Touch {
    id: touch::Finger,
    /// Where the finger was pressed, in the coordinates of the cursor.
    origin: Point,
    /// Where the finger was pressed, relative to the text.
    position: Point,
    pressed_at: Instant,
    phase: TouchPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TouchPhase {
    /// Pressed on an unfocused [`Editor`]; a tap focuses it on lift.
    Tap,
    /// Pressed on a focused [`Editor`]; moving selects text.
    Select { has_moved: bool },
    /// Moved past the slop on an unfocused [`Editor`]; the gesture belongs
    /// to someone else.
    Ignored,
    /// Held long enough to select a word and open the edit menu.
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

    /// Closes the edit menu of the [`Editor`].
    pub fn close_menu(&mut self) {
        self.is_menu_open = false;
    }

    /// Returns the bounds of the selection, or of the caret, of the [`Editor`],
    /// relative to the given text `position`.
    ///
    /// The edit menu is placed next to them.
    pub fn selection_bounds(&self, editor: &impl Editor, position: Point) -> Option<Rectangle> {
        let translation = position - Point::ORIGIN;
        let line_height = f32::from(editor.line_height().to_absolute(editor.text_size()));

        let bounds = match editor.selection()? {
            Selection::Caret(caret) => Rectangle::new(caret, Size::new(1.0, line_height)),
            Selection::Range(ranges) => ranges
                .iter()
                .copied()
                .reduce(|a, b| a.union(&b))
                .unwrap_or_default(),
        };

        Some(bounds + translation)
    }

    /// Returns the items of the edit menu for the given [`Editor`].
    ///
    /// Cut and copy need a selection the [`Editor`] `can_copy`.
    pub fn menu_items(&self, editor: &impl Editor, can_copy: bool) -> Vec<MenuItem> {
        let mut items = Vec::new();

        if can_copy
            && matches!(
                editor.selection(),
                Some(Selection::Range(ranges)) if ranges.iter().any(|range| range.width > 0.0)
            )
        {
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

        match item {
            MenuItem::Cut => Some(Update::Sequence(vec![
                Update::Copy(editor.copy()?),
                Update::Action(Action::Edit(Edit::Backspace)),
            ])),
            MenuItem::Copy => editor.copy().map(Update::Copy),
            MenuItem::Paste => Some(Update::Paste),
            MenuItem::SelectAll => Some(Update::Action(Action::SelectAll)),
        }
    }

    pub(super) fn touch<Message>(
        &mut self,
        event: &touch::Event,
        bounds: Rectangle,
        padding: Padding,
        cursor: mouse::Cursor,
    ) -> Option<Update<Message>> {
        let padding = Vector::new(padding.left, padding.top);

        match *event {
            touch::Event::FingerPressed { id, .. } => {
                if self.touch.is_some() {
                    return None;
                }

                self.is_menu_open = false;

                let Some(origin) = cursor.position_over(bounds) else {
                    if self.focus.is_some() {
                        self.outside_tap = cursor.position().map(|position| (id, position));
                    }

                    return None;
                };

                let position = origin - (bounds.position() - Point::ORIGIN) - padding;
                let pressed_at = Instant::now();
                let long_press = Update::RedrawAt(pressed_at + touch::LONG_PRESS);

                let (phase, update) = if self.focus.is_some() {
                    let click = mouse::Click::new(position, mouse::Button::Left, self.last_click);
                    self.last_click = Some(click);

                    (
                        TouchPhase::Select { has_moved: false },
                        Update::Action(Action::Click(click.position(), click.kind())),
                    )
                } else {
                    (TouchPhase::Tap, Update::Capture)
                };

                self.touch = Some(Touch {
                    id,
                    origin,
                    position,
                    pressed_at,
                    phase,
                });

                Some(Update::Sequence(vec![update, long_press]))
            }
            touch::Event::FingerMoved { id, .. } => {
                if let Some((finger, origin)) = self.outside_tap
                    && finger == id
                    && cursor
                        .position()
                        .is_none_or(|position| position.distance(origin) > touch::TAP_SLOP)
                {
                    self.outside_tap = None;
                }

                let touch = self.touch.as_mut().filter(|touch| touch.id == id)?;
                let position = cursor.position()?;
                let is_past_slop = position.distance(touch.origin) > touch::TAP_SLOP;

                match &mut touch.phase {
                    TouchPhase::Tap if is_past_slop => {
                        touch.phase = TouchPhase::Ignored;

                        None
                    }
                    TouchPhase::Select { has_moved } => {
                        *has_moved |= is_past_slop;

                        let position = position - (bounds.position() - Point::ORIGIN) - padding;

                        Some(Update::Action(Action::Drag(position)))
                    }
                    _ => None,
                }
            }
            touch::Event::FingerLifted { id, .. } => {
                if let Some((finger, _)) = self.outside_tap
                    && finger == id
                {
                    self.outside_tap = None;

                    if self.touch.is_none() && self.focus.is_some() {
                        self.unfocus();

                        return Some(Update::Unfocus);
                    }
                }

                let touch = self.touch.take_if(|touch| touch.id == id)?;

                match touch.phase {
                    TouchPhase::Tap => {
                        let click =
                            mouse::Click::new(touch.position, mouse::Button::Left, self.last_click);

                        self.focus = Some(Focus::now());
                        self.last_click = Some(click);

                        Some(Update::Sequence(vec![
                            Update::Focus,
                            Update::Action(Action::Click(click.position(), click.kind())),
                        ]))
                    }
                    TouchPhase::Select { .. } | TouchPhase::LongPressed => Some(Update::Release),
                    TouchPhase::Ignored => None,
                }
            }
            touch::Event::FingerLost { id, .. } => {
                if self.outside_tap.is_some_and(|(finger, _)| finger == id) {
                    self.outside_tap = None;
                }

                let _ = self.touch.take_if(|touch| touch.id == id)?;

                Some(Update::Release)
            }
        }
    }

    pub(super) fn long_press<Message>(&mut self, now: Instant) -> Option<Update<Message>> {
        let touch = self.touch.as_mut()?;

        if !matches!(
            touch.phase,
            TouchPhase::Tap | TouchPhase::Select { has_moved: false }
        ) {
            return None;
        }

        if now < touch.pressed_at + touch::LONG_PRESS {
            return Some(Update::RedrawAt(touch.pressed_at + touch::LONG_PRESS));
        }

        touch.phase = TouchPhase::LongPressed;

        let position = touch.position;

        if self.focus.is_none() {
            self.focus = Some(Focus::now());
        }

        self.is_menu_open = true;
        self.last_click = None;

        Some(Update::Sequence(vec![
            Update::Focus,
            Update::Action(Action::Click(position, mouse::click::Kind::Double)),
        ]))
    }
}
