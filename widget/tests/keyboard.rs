//! Keyboard interaction of the text fields.
use iced_test::{Simulator, selector};
use iced_widget::core::widget::{Id, operation};
use iced_widget::core::{Event, Theme, event, keyboard};
use iced_widget::text_editor::{self, Content};
use iced_widget::{Renderer, text_input};

fn is_focused<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>) -> bool {
    simulator.find(selector::is_focused()).is_ok()
}

#[test]
fn escape_unfocuses_text_input_and_passes_through() {
    let mut simulator: Simulator<'_, String, Theme, Renderer> =
        Simulator::new(text_input("", "hello").id("input").on_input(|value| value));

    simulator.operate(&mut operation::focusable::focus(Id::new("input")));
    assert!(is_focused(&mut simulator));

    assert_eq!(
        simulator.tap_key(keyboard::key::Named::Escape),
        event::Status::Ignored
    );
    assert!(!is_focused(&mut simulator));
}

#[test]
fn escape_unfocuses_text_editor_and_passes_through() {
    let content = Content::with_text("hello");

    let mut simulator: Simulator<'_, text_editor::Action, Theme, Renderer> = Simulator::new(
        iced_widget::text_editor(&content)
            .id("editor")
            .on_action(|action| action),
    );

    simulator.operate(&mut operation::focusable::focus(Id::new("editor")));
    assert!(is_focused(&mut simulator));

    assert_eq!(
        simulator.tap_key(keyboard::key::Named::Escape),
        event::Status::Ignored
    );
    assert!(!is_focused(&mut simulator));
}

fn field(value: &str) -> text_input::TextInput<'_, String> {
    text_input("", value).id("input").on_input(|value| value)
}

/// A key press with the given modifiers.
fn press(key: impl Into<keyboard::Key>, modifiers: keyboard::Modifiers) -> Event {
    let key = key.into();

    Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        repeat: false,
        text: None,
    })
}

#[test]
fn undo_after_the_app_clears_the_value_does_not_panic() {
    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(field(""));

    simulator.operate(&mut operation::focusable::focus(Id::new("input")));
    let _ = simulator.typewrite("abc");

    // The app processes the edits, then clears the value
    let _ = simulator.drain().count();
    let mut simulator = simulator.rebuild(field(""));
    let _ = simulator.simulate([press(
        keyboard::Key::Character("z".into()),
        keyboard::Modifiers::COMMAND,
    )]);

    // The history of the replaced text is gone
    let messages: Vec<String> = simulator.into_messages().collect();
    assert!(messages.iter().all(String::is_empty), "{messages:?}");
}

#[test]
fn typing_after_the_app_clears_a_backward_selection_does_not_panic() {
    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(field("hello"));

    simulator.operate(&mut operation::focusable::focus(Id::new("input")));
    let _ = simulator.simulate([
        press(keyboard::key::Named::End, keyboard::Modifiers::empty()),
        press(keyboard::key::Named::Home, keyboard::Modifiers::SHIFT),
    ]);

    let _ = simulator.drain().count();
    let mut simulator = simulator.rebuild(field(""));
    let _ = simulator.typewrite("x");

    assert_eq!(simulator.into_messages().last().as_deref(), Some("x"));
}

#[test]
fn command_shift_z_redoes() {
    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(field(""));

    simulator.operate(&mut operation::focusable::focus(Id::new("input")));
    let _ = simulator.typewrite("ab");
    let _ = simulator.simulate([
        press(
            keyboard::Key::Character("z".into()),
            keyboard::Modifiers::COMMAND,
        ),
        press(
            keyboard::Key::Character("z".into()),
            keyboard::Modifiers::COMMAND | keyboard::Modifiers::SHIFT,
        ),
    ]);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("ab"));
}
