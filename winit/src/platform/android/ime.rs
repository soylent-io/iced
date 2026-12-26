//! Text input between iced and the Android input method.
//!
//! This part has no JNI, so that it is tested on the host.
use crate::core::input_method::{self, InputMethod, Purpose};
use crate::core::keyboard::{self, key};
use crate::core::{Event, SmolStr};

use std::ops::Range;

/// An edit from the input method, as sent by `IcedHelper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Delete `before` and `after` bytes around the selection, then replace
    /// the selection with `text`, unless it is `None`.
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
}

/// The key of an Android key code (`KeyEvent.KEYCODE_*`) that an input
/// method sends.
pub fn key(code: i32) -> Option<key::Named> {
    Some(match code {
        66 | 160 => key::Named::Enter,
        67 => key::Named::Backspace,
        112 => key::Named::Delete,
        21 => key::Named::ArrowLeft,
        22 => key::Named::ArrowRight,
        19 => key::Named::ArrowUp,
        20 => key::Named::ArrowDown,
        122 => key::Named::Home,
        123 => key::Named::End,
        _ => return None,
    })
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

                let key = keyboard::Key::Named(named);
                let physical_key = key::Physical::Unidentified(key::NativeCode::Unidentified);

                events.push(Event::Keyboard(keyboard::Event::KeyPressed {
                    key: key.clone(),
                    modified_key: key.clone(),
                    physical_key,
                    location: keyboard::Location::Standard,
                    modifiers: keyboard::Modifiers::default(),
                    text: None::<SmolStr>,
                    repeat: false,
                }));

                events.push(Event::Keyboard(keyboard::Event::KeyReleased {
                    key: key.clone(),
                    modified_key: key,
                    physical_key,
                    location: keyboard::Location::Standard,
                    modifiers: keyboard::Modifiers::default(),
                }));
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

/// The state of `IcedHelper.update`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Request {
    /// Whether a field has focus.
    pub enabled: bool,
    /// `EditorInfo.inputType`.
    pub input_type: i32,
    /// `EditorInfo.imeOptions`.
    pub ime_options: i32,
    /// The text around the caret, if the field shares it.
    pub text: Option<String>,
    /// The selection in `text`, in UTF-16 code units.
    pub selection: Range<i32>,
}

impl Request {
    /// The request for an [`InputMethod`].
    pub fn new<T>(input_method: &InputMethod<T>) -> Self {
        let InputMethod::Enabled {
            purpose,
            surrounding,
            ..
        } = input_method
        else {
            return Self::default();
        };

        let (input_type, ime_options) = editor_info(*purpose);

        let (text, selection) = match surrounding {
            Some(surrounding) => (
                Some(surrounding.text.clone()),
                utf16_offset(&surrounding.text, surrounding.selection.start)
                    ..utf16_offset(&surrounding.text, surrounding.selection.end),
            ),
            None => (None, 0..0),
        };

        Self {
            enabled: true,
            input_type,
            ime_options,
            text,
            selection,
        }
    }
}

// android.text.InputType
const TYPE_CLASS_TEXT: i32 = 0x1;
const TYPE_CLASS_NUMBER: i32 = 0x2;
const TYPE_CLASS_PHONE: i32 = 0x3;
const TYPE_TEXT_VARIATION_URI: i32 = 0x10;
const TYPE_TEXT_VARIATION_EMAIL_ADDRESS: i32 = 0x20;
const TYPE_TEXT_VARIATION_PASSWORD: i32 = 0x80;
const TYPE_TEXT_FLAG_CAP_SENTENCES: i32 = 0x4000;
const TYPE_TEXT_FLAG_AUTO_CORRECT: i32 = 0x8000;
const TYPE_TEXT_FLAG_NO_SUGGESTIONS: i32 = 0x80000;
const TYPE_NUMBER_FLAG_SIGNED: i32 = 0x1000;
const TYPE_NUMBER_FLAG_DECIMAL: i32 = 0x2000;

// android.view.inputmethod.EditorInfo
const IME_ACTION_DONE: i32 = 0x6;
const IME_FLAG_NO_PERSONALIZED_LEARNING: i32 = 0x100_0000;
const IME_FLAG_NO_FULLSCREEN: i32 = 0x200_0000;

/// The `inputType` and `imeOptions` of a [`Purpose`].
///
/// The action key reads "Done" and sends Enter, which submits a
/// `text_input` and breaks the line in a `text_editor`.
pub fn editor_info(purpose: Purpose) -> (i32, i32) {
    let options = IME_ACTION_DONE | IME_FLAG_NO_FULLSCREEN;

    match purpose {
        Purpose::Normal => (
            TYPE_CLASS_TEXT | TYPE_TEXT_FLAG_CAP_SENTENCES | TYPE_TEXT_FLAG_AUTO_CORRECT,
            options,
        ),
        Purpose::Secure => (
            TYPE_CLASS_TEXT | TYPE_TEXT_VARIATION_PASSWORD | TYPE_TEXT_FLAG_NO_SUGGESTIONS,
            options | IME_FLAG_NO_PERSONALIZED_LEARNING,
        ),
        Purpose::Terminal => (TYPE_CLASS_TEXT | TYPE_TEXT_FLAG_NO_SUGGESTIONS, options),
        Purpose::Email => (TYPE_CLASS_TEXT | TYPE_TEXT_VARIATION_EMAIL_ADDRESS, options),
        Purpose::Number => (
            TYPE_CLASS_NUMBER | TYPE_NUMBER_FLAG_SIGNED | TYPE_NUMBER_FLAG_DECIMAL,
            options,
        ),
        Purpose::Phone => (TYPE_CLASS_PHONE, options),
        Purpose::Url => (TYPE_CLASS_TEXT | TYPE_TEXT_VARIATION_URI, options),
    }
}

/// Converts a byte offset of `text` into UTF-16 code units, rounding down to
/// a character boundary.
fn utf16_offset(text: &str, offset: usize) -> i32 {
    let mut offset = offset.min(text.len());

    while !text.is_char_boundary(offset) {
        offset -= 1;
    }

    text[..offset].encode_utf16().count() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::core::{Point, Rectangle};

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
        let events = events([Edit::Key(key(66).expect("Enter"))]);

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

    #[test]
    fn request_converts_selection_to_utf16() {
        let request = Request::new(&InputMethod::<String>::Enabled {
            cursor: Rectangle::new(Point::ORIGIN, crate::core::Size::ZERO),
            purpose: Purpose::Normal,
            preedit: None,
            surrounding: Some(input_method::Surrounding {
                text: "a😀日b".to_owned(),
                selection: 5..8,
            }),
        });

        assert!(request.enabled);
        assert_eq!(request.selection, 3..4);
    }

    #[test]
    fn secure_disables_suggestions_and_learning() {
        let (input_type, options) = editor_info(Purpose::Secure);

        assert_ne!(input_type & TYPE_TEXT_VARIATION_PASSWORD, 0);
        assert_ne!(input_type & TYPE_TEXT_FLAG_NO_SUGGESTIONS, 0);
        assert_ne!(options & IME_FLAG_NO_PERSONALIZED_LEARNING, 0);
    }

    #[test]
    fn number_uses_number_class() {
        assert_eq!(editor_info(Purpose::Number).0 & 0xf, TYPE_CLASS_NUMBER);
        assert_eq!(editor_info(Purpose::Phone).0 & 0xf, TYPE_CLASS_PHONE);
    }
}
