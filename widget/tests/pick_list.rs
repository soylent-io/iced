//! Tests for closing an open [`pick_list`] from the keyboard.
use iced_test::Simulator;
use iced_widget::core::event;
use iced_widget::core::keyboard::key::Named;
use iced_widget::{Widget, pick_list};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    Opened,
    Closed,
    Selected(&'static str),
}

const OPTIONS: [&str; 3] = ["One", "Two", "Three"];

fn view() -> impl Widget<Message> {
    pick_list(None::<&str>, OPTIONS, ToString::to_string)
        .on_select(Message::Selected)
        .on_open(Message::Opened)
        .on_close(Message::Closed)
        .placeholder("Pick")
}

fn open() -> Simulator<'static, Message> {
    let mut simulator = Simulator::new(view());

    let _ = simulator.click("Pick").expect("Find the pick list");

    assert_eq!(simulator.drain().collect::<Vec<_>>(), [Message::Opened]);

    simulator
}

fn closes_on(key: Named) {
    let mut simulator = open();

    assert_eq!(simulator.tap_key(key), event::Status::Captured);
    assert_eq!(simulator.drain().collect::<Vec<_>>(), [Message::Closed]);

    // Closed: the key falls through
    assert_eq!(simulator.tap_key(key), event::Status::Ignored);
    assert_eq!(simulator.drain().count(), 0);
}

#[test]
fn escape_closes_open_list() {
    closes_on(Named::Escape);
}

#[test]
fn back_closes_open_list() {
    closes_on(Named::BrowserBack);
}
