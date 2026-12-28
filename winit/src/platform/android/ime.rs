//! Text input between iced and the Android input method.
//!
//! This part has no JNI, so that it is tested on the host.
use crate::core::event::{self, Event};
use crate::core::input_method::{InputMethod, Purpose};
use crate::core::keyboard::{self, key};
use crate::platform::ime::utf16_range;

use std::ops::Range;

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

/// Whether a user interface typed into a field among its `events`: a widget
/// captured a key press of text, Backspace or Delete. Other keys, like Enter,
/// Tab or arrows, may submit, move focus or replace the text.
pub fn is_typed(events: &[Event], statuses: &[event::Status]) -> bool {
    events.iter().zip(statuses).any(|(event, status)| {
        let Event::Keyboard(keyboard::Event::KeyPressed { key, text, .. }) = event else {
            return false;
        };

        let is_edit = matches!(
            key,
            keyboard::Key::Named(key::Named::Backspace | key::Named::Delete)
        ) || text
            .as_ref()
            .is_some_and(|text| !text.chars().any(char::is_control));

        is_edit && *status == event::Status::Captured
    })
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
            Some(surrounding) => {
                let selection = utf16_range(&surrounding.text, surrounding.selection.clone());

                (
                    Some(surrounding.text.clone()),
                    selection.start as i32..selection.end as i32,
                )
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    use crate::core::input_method;
    use crate::core::{Point, Rectangle};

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

    fn press(key: keyboard::Key, text: Option<&str>) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: text.map(Into::into),
            repeat: false,
        })
    }

    #[test]
    fn captured_edit_keys_type() {
        use event::Status::{Captured, Ignored};

        let a = press(keyboard::Key::Character("a".into()), Some("a"));
        let backspace = press(keyboard::Key::Named(key::Named::Backspace), None);
        let enter = press(keyboard::Key::Named(key::Named::Enter), Some("\r"));
        let tab = press(keyboard::Key::Named(key::Named::Tab), Some("\t"));
        let down = press(keyboard::Key::Named(key::Named::ArrowDown), None);

        assert!(is_typed(std::slice::from_ref(&a), &[Captured]));
        assert!(is_typed(&[enter.clone(), backspace], &[Captured, Captured]));
        assert!(!is_typed(&[a], &[Ignored]));
        assert!(!is_typed(
            &[enter, tab, down],
            &[Captured, Captured, Captured]
        ));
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
