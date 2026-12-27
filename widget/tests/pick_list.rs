//! Tests for the [`pick_list`] widget.
use iced_test::Simulator;
use iced_widget::core::event;
use iced_widget::core::keyboard::key::Named;
use iced_widget::pick_list;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Message {
    Opened,
    Closed,
    Selected(&'static str),
}

#[test]
fn escape_closes_open_list() {
    let mut simulator: Simulator<'_, Message> = Simulator::new(
        pick_list(None::<&str>, ["One", "Two", "Three"], ToString::to_string)
            .on_select(Message::Selected)
            .on_open(Message::Opened)
            .on_close(Message::Closed)
            .placeholder("Pick"),
    );

    let _ = simulator.click("Pick").expect("Find the pick list");
    assert_eq!(simulator.drain().collect::<Vec<_>>(), [Message::Opened]);

    assert_eq!(simulator.tap_key(Named::Escape), event::Status::Captured);
    assert_eq!(simulator.drain().collect::<Vec<_>>(), [Message::Closed]);

    // Closed: the key falls through
    assert_eq!(simulator.tap_key(Named::Escape), event::Status::Ignored);
    assert_eq!(simulator.drain().count(), 0);
}
