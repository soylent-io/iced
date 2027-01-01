//! Keyboard interaction of the text fields.
use iced_test::{Simulator, selector, simulator};
use iced_widget::core::text::editor::{Action, Edit, Motion};
use iced_widget::core::widget::{Id, operation};
use iced_widget::core::{Event, Point, Theme, event, keyboard, mouse};
use iced_widget::text_editor::{self, Content};
use iced_widget::{Renderer, text_input};

fn is_focused<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>) -> bool {
    simulator.find(selector::is_focused()).is_ok()
}

#[test]
fn escape_unfocuses_text_input_and_passes_through() {
    let mut simulator = focused("hello");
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

type Input<'a> = Simulator<'a, String, Theme, Renderer>;

fn field(value: &str) -> text_input::TextInput<'_, String> {
    text_input("", value).id("input").on_input(|value| value)
}

/// A focused text input with the given value.
fn focused(value: &str) -> Input<'_> {
    let mut simulator = Simulator::new(field(value));
    simulator.operate(&mut operation::focusable::focus(Id::new("input")));
    simulator
}

/// A key press with the given modifiers.
fn press(key: impl Into<keyboard::Key>, modifiers: keyboard::Modifiers) -> Event {
    match simulator::press_key(key, None) {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            repeat,
            text,
            ..
        }) => Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            modifiers,
            repeat,
            text,
        }),
        _ => unreachable!(),
    }
}

/// Command-Z, or with Shift, Command-Shift-Z.
fn command_z(modifiers: keyboard::Modifiers) -> Event {
    press(
        keyboard::Key::Character("z".into()),
        keyboard::Modifiers::COMMAND | modifiers,
    )
}

#[test]
fn undo_after_the_app_clears_the_value_does_not_panic() {
    let mut simulator = focused("");
    let _ = simulator.typewrite("abc");

    // The app processes the edits, then clears the value
    let _ = simulator.drain().count();
    let mut simulator = simulator.rebuild(field(""));
    let _ = simulator.simulate([command_z(keyboard::Modifiers::empty())]);

    // The clear answered the edits, so undo reverts them with it, to the
    // last settled value
    assert_eq!(simulator.into_messages().last().as_deref(), Some(""));
}

#[test]
fn undo_keeps_history_when_the_app_normalizes() {
    let mut simulator = focused("");

    for (typed, normalized) in [("a", "A"), ("b", "AB")] {
        let _ = simulator.typewrite(typed);

        let _ = simulator.drain().count();
        simulator = simulator.rebuild(field(normalized));
    }

    let _ = simulator.simulate([command_z(keyboard::Modifiers::empty())]);
    assert_eq!(simulator.drain().last().as_deref(), Some("A"));

    let _ = simulator.drain().count();
    simulator = simulator.rebuild(field("A"));

    let _ = simulator.simulate([command_z(keyboard::Modifiers::empty())]);
    assert_eq!(simulator.drain().last().as_deref(), Some(""));
}

#[test]
fn undo_reverts_a_normalized_burst_at_once() {
    let mut simulator = focused("");

    // Both keys arrive before the app answers
    let _ = simulator.typewrite("ab");
    let _ = simulator.drain().count();
    simulator = simulator.rebuild(field("AB"));

    let _ = simulator.simulate([command_z(keyboard::Modifiers::empty())]);
    assert_eq!(simulator.drain().last().as_deref(), Some(""));
}

#[test]
fn undo_after_the_app_sets_the_value_keeps_it() {
    let mut simulator = focused("");
    let _ = simulator.typewrite("ab");

    // The app accepts the edits, then sets the value on its own
    let _ = simulator.drain().count();
    simulator = simulator.rebuild(field("ab"));
    simulator = simulator.rebuild(field("xyz"));

    let _ = simulator.simulate([command_z(keyboard::Modifiers::empty())]);

    let messages: Vec<String> = simulator.into_messages().collect();
    assert!(messages.iter().all(|m| m == "xyz"), "{messages:?}");
}

#[test]
fn typing_after_the_app_clears_a_backward_selection_does_not_panic() {
    let mut simulator = focused("hello");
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
    let mut simulator = focused("");
    let _ = simulator.typewrite("ab");
    let _ = simulator.simulate([
        command_z(keyboard::Modifiers::empty()),
        command_z(keyboard::Modifiers::SHIFT),
    ]);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("ab"));
}

#[test]
fn single_line_input_ignores_the_mouse_wheel() {
    let mut simulator = focused("hello");
    simulator.point_at(Point::new(5.0, 5.0));

    assert_eq!(
        simulator.scroll(mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 }),
        event::Status::Ignored
    );
}

#[test]
fn typing_after_undoing_a_selected_insert_does_not_panic() {
    let mut content = Content::<Renderer>::new();

    for action in [
        Action::Edit(Edit::Insert('a')),
        Action::Edit(Edit::Insert('b')),
        Action::Select(Motion::Home),
        Action::Edit(Edit::Undo),
        Action::Edit(Edit::Insert('c')),
    ] {
        content.perform(action);
    }

    assert!(content.text().contains('c'));
}

#[test]
fn deleting_at_the_edges_publishes_nothing() {
    let mut simulator = focused("hello");
    let _ = simulator.simulate([
        press(keyboard::key::Named::Home, keyboard::Modifiers::empty()),
        press(
            keyboard::key::Named::Backspace,
            keyboard::Modifiers::empty(),
        ),
        press(keyboard::key::Named::End, keyboard::Modifiers::empty()),
        press(keyboard::key::Named::Delete, keyboard::Modifiers::empty()),
    ]);
    assert_eq!(simulator.drain().count(), 0);

    let _ = simulator.simulate([press(
        keyboard::key::Named::Backspace,
        keyboard::Modifiers::empty(),
    )]);
    assert_eq!(simulator.into_messages().last().as_deref(), Some("hell"));
}

#[test]
fn undo_with_nothing_to_undo_publishes_nothing() {
    let mut simulator = focused("hello");
    let _ = simulator.simulate([
        command_z(keyboard::Modifiers::empty()),
        command_z(keyboard::Modifiers::SHIFT),
    ]);

    assert_eq!(simulator.into_messages().count(), 0);
}
