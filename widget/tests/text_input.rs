//! Undo of a text input whose app normalizes its value.
use iced_test::{Simulator, simulator};
use iced_widget::core::widget::{Id, operation};
use iced_widget::core::{Event, Theme, keyboard};
use iced_widget::{Renderer, text_input};

type Input<'a> = Simulator<'a, String, Theme, Renderer>;

fn field(value: &str) -> text_input::TextInput<'_, String> {
    text_input("", value).id("input").on_input(|value| value)
}

fn focused(value: &str) -> Input<'_> {
    let mut simulator = Simulator::new(field(value));
    simulator.operate(&mut operation::focusable::focus(Id::new("input")));
    simulator
}

/// Command-Z.
fn undo() -> Event {
    match simulator::press_key(keyboard::Key::Character("z".into()), None) {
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
            modifiers: keyboard::Modifiers::COMMAND,
            repeat,
            text,
        }),
        _ => unreachable!(),
    }
}

#[test]
fn undo_keeps_history_when_the_app_normalizes() {
    let mut simulator = focused("");

    for (typed, normalized) in [("a", "A"), ("b", "AB")] {
        let _ = simulator.typewrite(typed);

        let _ = simulator.drain().count();
        simulator = simulator.rebuild(field(normalized));
    }

    let _ = simulator.simulate([undo()]);
    assert_eq!(simulator.drain().last().as_deref(), Some("A"));

    let _ = simulator.drain().count();
    simulator = simulator.rebuild(field("A"));

    let _ = simulator.simulate([undo()]);
    assert_eq!(simulator.drain().last().as_deref(), Some(""));
}

#[test]
fn undo_reverts_a_normalized_burst_at_once() {
    let mut simulator = focused("");

    // Both keys arrive before the app answers
    let _ = simulator.typewrite("ab");
    let _ = simulator.drain().count();
    simulator = simulator.rebuild(field("AB"));

    let _ = simulator.simulate([undo()]);
    assert_eq!(simulator.drain().last().as_deref(), Some(""));
}
