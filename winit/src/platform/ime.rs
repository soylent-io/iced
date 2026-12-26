//! Text input shared by the mobile input method bridges.
//!
//! This part has no platform code, so that it is tested on the host.
use crate::core::Event;
use crate::core::input_method;
use crate::core::keyboard::{self, key};
use crate::core::window;

use std::ops::Range;

/// An edit from the input method, as sent by the platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Delete `before` and `after` bytes around the selection, then insert
    /// `text`, unless it is `None`. The deletion keeps the selected text and
    /// collapses the selection to its end; with nothing to delete, `text`
    /// replaces the selection.
    Replace {
        before: usize,
        after: usize,
        text: Option<String>,
    },
    /// Show a preedit, or hide it if `text` is empty.
    Preedit {
        text: String,
        selection: Range<usize>,
    },
    /// Press and release a key.
    Key(key::Named),
    /// A key event of a hardware keyboard. Only iOS sends it.
    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    Keyboard(keyboard::Event),
}

impl Edit {
    /// Inserts `text`, replacing the selection.
    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    pub fn commit(text: String) -> Self {
        Self::Replace {
            before: 0,
            after: 0,
            text: Some(text),
        }
    }
}

/// The input method of a shell: the events of the platform's edits, waiting
/// for the event loop.
#[derive(Debug)]
pub struct Session {
    // The window of the input method.
    window: Option<window::Id>,
    events: Vec<Event>,
    composer: Composer,
    is_dismissed: bool,
}

impl Session {
    /// Creates an empty [`Session`].
    pub const fn new() -> Self {
        Self {
            window: None,
            events: Vec::new(),
            composer: Composer::new(),
            is_dismissed: false,
        }
    }

    /// Queues the events of an [`Edit`].
    pub fn edit(&mut self, edit: Edit) {
        self.composer.edit(edit, &mut self.events);
    }

    /// Notes that the user dismissed the keyboard.
    pub fn dismiss(&mut self) {
        self.is_dismissed = true;
    }

    /// Whether reports wait for [`Session::drain`].
    pub fn is_pending(&self) -> bool {
        !self.events.is_empty() || self.is_dismissed
    }

    /// Sets the window of the input method.
    pub fn set_window(&mut self, window: window::Id) {
        self.window = Some(window);
    }

    /// Opens or closes the input method when `is_enabled` changes. Returns
    /// whether it queued an event.
    pub fn request(&mut self, was_enabled: bool, is_enabled: bool) -> bool {
        if is_enabled == was_enabled {
            return false;
        }

        self.composer.reset();

        self.events.push(Event::InputMethod(if was_enabled {
            input_method::Event::Closed
        } else {
            input_method::Event::Opened
        }));

        true
    }

    /// Takes the queued events, and returns their window and whether the
    /// user dismissed the keyboard.
    ///
    /// Reports wait until the input method has a window.
    pub fn drain(&mut self, events: &mut Vec<(window::Id, Event)>) -> Option<(window::Id, bool)> {
        let window = self.window?;

        events.extend(self.events.drain(..).map(|event| (window, event)));

        Some((window, std::mem::take(&mut self.is_dismissed)))
    }
}

/// Turns [`Edit`]s into iced events.
#[derive(Debug)]
pub struct Composer {
    has_preedit: bool,
}

impl Composer {
    /// Creates a [`Composer`] without preedit.
    pub const fn new() -> Self {
        Self { has_preedit: false }
    }

    /// Appends the events of an [`Edit`].
    pub fn edit(&mut self, edit: Edit, events: &mut Vec<Event>) {
        match edit {
            Edit::Replace {
                before,
                after,
                text,
            } => {
                self.hide_preedit(events);

                if before > 0 || after > 0 {
                    events.push(Event::InputMethod(input_method::Event::DeleteSurrounding {
                        before,
                        after,
                    }));
                }

                if let Some(text) = text {
                    events.push(Event::InputMethod(input_method::Event::Commit(text)));
                }
            }
            Edit::Preedit { text, selection } => {
                if text.is_empty() {
                    self.hide_preedit(events);
                } else {
                    self.has_preedit = true;
                    events.push(Event::InputMethod(input_method::Event::Preedit(
                        text,
                        Some(selection),
                    )));
                }
            }
            Edit::Key(named) => {
                self.hide_preedit(events);

                let press = Press {
                    key: keyboard::Key::Named(named),
                    physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                    modifiers: keyboard::Modifiers::default(),
                };

                events.push(Event::Keyboard(press.pressed()));
                events.push(Event::Keyboard(press.released()));
            }
            Edit::Keyboard(event) => {
                self.hide_preedit(events);

                events.push(Event::Keyboard(event));
            }
        }
    }

    /// Forgets the preedit, which iced drops when the input method closes.
    pub fn reset(&mut self) {
        self.has_preedit = false;
    }

    fn hide_preedit(&mut self, events: &mut Vec<Event>) {
        if self.has_preedit {
            self.has_preedit = false;
            events.push(Event::InputMethod(input_method::Event::Preedit(
                String::new(),
                None,
            )));
        }
    }
}

/// A key, as the platform presses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    pub key: keyboard::Key,
    pub physical_key: key::Physical,
    pub modifiers: keyboard::Modifiers,
}

impl Press {
    /// The event of pressing the key.
    pub fn pressed(&self) -> keyboard::Event {
        keyboard::Event::KeyPressed {
            key: self.key.clone(),
            modified_key: self.key.clone(),
            physical_key: self.physical_key,
            location: keyboard::Location::Standard,
            modifiers: self.modifiers,
            text: None,
            repeat: false,
        }
    }

    /// The event of releasing the key.
    pub fn released(&self) -> keyboard::Event {
        keyboard::Event::KeyReleased {
            key: self.key.clone(),
            modified_key: self.key.clone(),
            physical_key: self.physical_key,
            location: keyboard::Location::Standard,
            modifiers: self.modifiers,
        }
    }
}

/// Converts a byte range of `text` into UTF-16 code units, rounding down to
/// character boundaries.
pub fn utf16_range(text: &str, range: Range<usize>) -> Range<usize> {
    let start = text.floor_char_boundary(range.start);
    let end = text.floor_char_boundary(range.end).max(start);
    let offset = text[..start].encode_utf16().count();

    offset..offset + text[start..end].encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(edits: impl IntoIterator<Item = Edit>) -> Vec<Event> {
        let mut composer = Composer::new();
        let mut events = Vec::new();

        for edit in edits {
            composer.edit(edit, &mut events);
        }

        events
    }

    fn ime(event: input_method::Event) -> Event {
        Event::InputMethod(event)
    }

    #[test]
    fn session_opens_and_closes() {
        let mut session = Session::new();
        let mut events = Vec::new();

        session.edit(Edit::commit("a".to_owned()));
        session.dismiss();
        assert!(session.is_pending());
        assert_eq!(session.drain(&mut events), None, "waits for a window");

        let window = window::Id::unique();
        session.set_window(window);

        assert!(session.request(false, true));
        assert!(!session.request(true, true));
        assert!(session.request(true, false));

        assert_eq!(session.drain(&mut events), Some((window, true)));
        assert!(!session.is_pending());
        assert_eq!(
            events,
            [
                (window, ime(input_method::Event::Commit("a".to_owned()))),
                (window, ime(input_method::Event::Opened)),
                (window, ime(input_method::Event::Closed)),
            ]
        );
    }

    #[test]
    fn commit_follows_preedit() {
        assert_eq!(
            events([
                Edit::Preedit {
                    text: "にほん".to_owned(),
                    selection: 9..9,
                },
                Edit::Replace {
                    before: 0,
                    after: 0,
                    text: Some("日本".to_owned()),
                },
            ]),
            [
                ime(input_method::Event::Preedit(
                    "にほん".to_owned(),
                    Some(9..9)
                )),
                ime(input_method::Event::Preedit(String::new(), None)),
                ime(input_method::Event::Commit("日本".to_owned())),
            ]
        );
    }

    #[test]
    fn replace_deletes_around_selection() {
        assert_eq!(
            events([Edit::Replace {
                before: 3,
                after: 0,
                text: Some("the".to_owned()),
            }]),
            [
                ime(input_method::Event::DeleteSurrounding {
                    before: 3,
                    after: 0
                }),
                ime(input_method::Event::Commit("the".to_owned())),
            ]
        );

        assert_eq!(
            events([Edit::Replace {
                before: 1,
                after: 2,
                text: None,
            }]),
            [ime(input_method::Event::DeleteSurrounding {
                before: 1,
                after: 2
            })]
        );
    }

    #[test]
    fn key_presses_and_releases() {
        let events = events([Edit::Key(key::Named::Enter)]);

        assert!(matches!(
            &events[..],
            [
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key::Named::Enter),
                    ..
                }),
                Event::Keyboard(keyboard::Event::KeyReleased {
                    key: keyboard::Key::Named(key::Named::Enter),
                    ..
                }),
            ]
        ));
    }
}
