//! Tests for the `back_handler` widget.
use iced_test::Simulator;
use iced_test::simulator;
use iced_widget::core::keyboard::key::Named;
use iced_widget::core::{Event, event, keyboard};
use iced_widget::{Widget, back_handler, pick_list};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    Back,
    Closed,
    Selected(&'static str),
}

fn view(on_back: Option<Message>) -> impl Widget<Message> {
    back_handler(
        pick_list(None::<&str>, ["One", "Two"], ToString::to_string)
            .on_select(Message::Selected)
            .on_close(Message::Closed)
            .placeholder("Pick"),
    )
    .on_back_maybe(on_back)
}

fn back(simulator: &mut Simulator<'_, Message>) -> event::Status {
    simulator.tap_key(Named::BrowserBack)
}

#[test]
fn back_passes_without_on_back() {
    let mut simulator = Simulator::new(view(None));

    assert_eq!(back(&mut simulator), event::Status::Ignored);
    assert_eq!(simulator.into_messages().count(), 0);
}

#[test]
fn on_back_captures_back() {
    let mut simulator = Simulator::new(view(Some(Message::Back)));

    assert_eq!(back(&mut simulator), event::Status::Captured);
    assert_eq!(simulator.drain().collect::<Vec<_>>(), [Message::Back]);

    // Escape is not Back
    assert_eq!(simulator.tap_key(Named::Escape), event::Status::Ignored);
    assert_eq!(simulator.drain().count(), 0);
}

#[test]
fn repeated_back_goes_back_once() {
    let mut simulator = Simulator::new(view(Some(Message::Back)));

    let mut repeat = simulator::press_key(Named::BrowserBack, None);

    if let Event::Keyboard(keyboard::Event::KeyPressed { repeat, .. }) = &mut repeat {
        *repeat = true;
    }

    let statuses = simulator.simulate([
        simulator::press_key(Named::BrowserBack, None),
        repeat.clone(),
        repeat,
    ]);

    assert_eq!(statuses, [event::Status::Captured; 3]);
    assert_eq!(simulator.drain().collect::<Vec<_>>(), [Message::Back]);
}

#[test]
fn open_pick_list_takes_back_first() {
    let mut simulator = Simulator::new(view(Some(Message::Back)));

    let _ = simulator.click("Pick").expect("Find the pick list");

    assert_eq!(back(&mut simulator), event::Status::Captured);
    assert_eq!(simulator.drain().collect::<Vec<_>>(), [Message::Closed]);

    assert_eq!(back(&mut simulator), event::Status::Captured);
    assert_eq!(simulator.drain().collect::<Vec<_>>(), [Message::Back]);
}
