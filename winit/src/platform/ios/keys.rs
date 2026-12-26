//! Hardware keys: the presses that UIKit's text input ignores, as iced keys.
//!
//! This part has no platform code, so that it is tested on the host.
use crate::core::keyboard::key::{Code, Named, NativeCode, Physical};
use crate::core::keyboard::{Key, Modifiers};
use crate::platform::ime::Press;

// `UIKeyModifierFlags`.
const SHIFT: isize = 1 << 17;
const CONTROL: isize = 1 << 18;
const ALTERNATE: isize = 1 << 19;
const COMMAND: isize = 1 << 20;

/// Reads a press of a hardware key: its HID `usage`, its
/// `UIKeyModifierFlags` and its characters without modifiers, read only for
/// shortcuts. Returns `None` for keys that UIKit types: text, Return,
/// Backspace and Space.
pub fn press(usage: isize, flags: isize, characters: impl FnOnce() -> String) -> Option<Press> {
    let mut modifiers = modifiers(flags);
    let (code, named) = code(usage).unzip();

    let key = match named.flatten() {
        Some(Named::Enter | Named::Space) | None if !modifiers.command() => return None,
        Some(Named::Backspace) if !modifiers.command() && !modifiers.alt() => return None,
        // Keys that UIKit ignores, and shortcuts such as Cmd+Return.
        Some(named) => {
            let (named, apple) = navigation(named, flags);
            modifiers = apple.unwrap_or(modifiers);

            Key::Named(named)
        }
        // Shortcuts such as Cmd+V.
        None => {
            let characters = characters();

            if characters.is_empty() {
                return None;
            }

            Key::Character(characters.chars().flat_map(char::to_lowercase).collect())
        }
    };

    Some(Press {
        key,
        physical_key: code.map_or(
            Physical::Unidentified(NativeCode::Unidentified),
            Physical::Code,
        ),
        modifiers,
    })
}

/// Rewrites Apple's text navigation to the keys that iced binds off macOS:
/// Cmd moves to line and document ends and deletes lines, Opt moves by and
/// deletes words. Returns the new modifiers, if any.
fn navigation(named: Named, flags: isize) -> (Named, Option<Modifiers>) {
    let shift = if flags & SHIFT != 0 {
        Modifiers::SHIFT
    } else {
        Modifiers::empty()
    };

    if flags & COMMAND != 0 {
        match named {
            Named::ArrowLeft => (Named::Home, Some(shift)),
            Named::ArrowRight => (Named::End, Some(shift)),
            Named::ArrowUp => (Named::Home, Some(shift | Modifiers::CTRL)),
            Named::ArrowDown => (Named::End, Some(shift | Modifiers::CTRL)),
            Named::Backspace | Named::Delete => (named, Some(Modifiers::CTRL | Modifiers::SHIFT)),
            _ => (named, None),
        }
    } else if flags & ALTERNATE != 0
        && matches!(
            named,
            Named::ArrowLeft | Named::ArrowRight | Named::Backspace | Named::Delete
        )
    {
        (named, Some(shift | Modifiers::CTRL))
    } else {
        (named, None)
    }
}

/// Maps Cmd to iced's command modifier, so that iced's shortcuts work. On
/// iOS, that is CTRL.
fn modifiers(flags: isize) -> Modifiers {
    let mut modifiers = Modifiers::empty();

    for (flag, modifier) in [
        (SHIFT, Modifiers::SHIFT),
        (CONTROL, Modifiers::CTRL),
        (ALTERNATE, Modifiers::ALT),
        (COMMAND, Modifiers::COMMAND),
    ] {
        if flags & flag != 0 {
            modifiers |= modifier;
        }
    }

    modifiers
}

/// The code and the named key of a HID usage of the keyboard page.
fn code(usage: isize) -> Option<(Code, Option<Named>)> {
    const LETTERS: [Code; 26] = [
        Code::KeyA,
        Code::KeyB,
        Code::KeyC,
        Code::KeyD,
        Code::KeyE,
        Code::KeyF,
        Code::KeyG,
        Code::KeyH,
        Code::KeyI,
        Code::KeyJ,
        Code::KeyK,
        Code::KeyL,
        Code::KeyM,
        Code::KeyN,
        Code::KeyO,
        Code::KeyP,
        Code::KeyQ,
        Code::KeyR,
        Code::KeyS,
        Code::KeyT,
        Code::KeyU,
        Code::KeyV,
        Code::KeyW,
        Code::KeyX,
        Code::KeyY,
        Code::KeyZ,
    ];
    const DIGITS: [Code; 10] = [
        Code::Digit1,
        Code::Digit2,
        Code::Digit3,
        Code::Digit4,
        Code::Digit5,
        Code::Digit6,
        Code::Digit7,
        Code::Digit8,
        Code::Digit9,
        Code::Digit0,
    ];
    const FUNCTIONS: [(Code, Named); 12] = [
        (Code::F1, Named::F1),
        (Code::F2, Named::F2),
        (Code::F3, Named::F3),
        (Code::F4, Named::F4),
        (Code::F5, Named::F5),
        (Code::F6, Named::F6),
        (Code::F7, Named::F7),
        (Code::F8, Named::F8),
        (Code::F9, Named::F9),
        (Code::F10, Named::F10),
        (Code::F11, Named::F11),
        (Code::F12, Named::F12),
    ];

    let (code, named) = match usage {
        0x04..=0x1D => return Some((LETTERS[(usage - 0x04) as usize], None)),
        0x1E..=0x27 => return Some((DIGITS[(usage - 0x1E) as usize], None)),
        0x3A..=0x45 => FUNCTIONS[(usage - 0x3A) as usize],
        0x28 => (Code::Enter, Named::Enter),
        0x29 => (Code::Escape, Named::Escape),
        0x2A => (Code::Backspace, Named::Backspace),
        0x2B => (Code::Tab, Named::Tab),
        0x2C => (Code::Space, Named::Space),
        0x4A => (Code::Home, Named::Home),
        0x4B => (Code::PageUp, Named::PageUp),
        0x4C => (Code::Delete, Named::Delete),
        0x4D => (Code::End, Named::End),
        0x4E => (Code::PageDown, Named::PageDown),
        0x4F => (Code::ArrowRight, Named::ArrowRight),
        0x50 => (Code::ArrowLeft, Named::ArrowLeft),
        0x51 => (Code::ArrowDown, Named::ArrowDown),
        0x52 => (Code::ArrowUp, Named::ArrowUp),
        0x58 => (Code::NumpadEnter, Named::Enter),
        _ => return None,
    };

    Some((code, Some(named)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_are_keys() {
        let arrow = press(0x50, SHIFT, || "".to_owned()).unwrap();

        assert_eq!(arrow.key, Key::Named(Named::ArrowLeft));
        assert_eq!(arrow.physical_key, Physical::Code(Code::ArrowLeft));
        assert_eq!(arrow.modifiers, Modifiers::SHIFT);
    }

    #[test]
    fn text_is_typed() {
        assert_eq!(press(0x04, 0, || "a".to_owned()), None);
        assert_eq!(press(0x04, SHIFT | ALTERNATE, || "a".to_owned()), None);
        assert_eq!(press(0x28, 0, || "\r".to_owned()), None);
        assert_eq!(press(0x2A, SHIFT, || "\u{8}".to_owned()), None);
        assert_eq!(press(0x2C, 0, || " ".to_owned()), None);
    }

    #[test]
    fn command_is_a_shortcut() {
        let paste = press(0x19, COMMAND | SHIFT, || "V".to_owned()).unwrap();

        assert_eq!(paste.key, Key::Character("v".into()));
        assert_eq!(paste.modifiers, Modifiers::COMMAND | Modifiers::SHIFT);
        assert_eq!(paste.key.to_latin(paste.physical_key), Some('v'));

        let enter = press(0x28, COMMAND, || "\r".to_owned()).unwrap();

        assert_eq!(enter.key, Key::Named(Named::Enter));
    }

    #[test]
    fn apple_navigation_is_rewritten() {
        let key = |usage, flags| {
            let press = press(usage, flags, String::new).unwrap();

            (press.key, press.modifiers)
        };

        assert_eq!(
            key(0x50, COMMAND | SHIFT),
            (Key::Named(Named::Home), Modifiers::SHIFT)
        );
        assert_eq!(
            key(0x51, COMMAND),
            (Key::Named(Named::End), Modifiers::CTRL)
        );
        assert_eq!(
            key(0x4F, ALTERNATE),
            (Key::Named(Named::ArrowRight), Modifiers::CTRL)
        );
        assert_eq!(
            key(0x2A, ALTERNATE),
            (Key::Named(Named::Backspace), Modifiers::CTRL)
        );
        assert_eq!(
            key(0x2A, COMMAND),
            (
                Key::Named(Named::Backspace),
                Modifiers::CTRL | Modifiers::SHIFT
            )
        );
        assert_eq!(
            key(0x50, CONTROL),
            (Key::Named(Named::ArrowLeft), Modifiers::CTRL)
        );
    }

    #[test]
    fn modifiers_alone_are_ignored() {
        assert_eq!(press(0xE3, COMMAND, || "".to_owned()), None);
    }
}
