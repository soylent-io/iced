//! Tests for [`pick_list`]: closing from the keyboard and sizing.
use iced_test::{Simulator, selector};
use iced_widget::core::keyboard::key::Named;
use iced_widget::core::widget::Id;
use iced_widget::core::{Length, event};
use iced_widget::{Widget, container, pick_list};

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

fn width_with(length: Length) -> f32 {
    let mut simulator: Simulator<'_, Message> = Simulator::new(
        container(
            pick_list(Some("Three"), OPTIONS, ToString::to_string)
                .on_select(Message::Selected)
                .width(length),
        )
        .id("container"),
    );

    simulator
        .find(selector::id(Id::new("container")))
        .expect("Find the container")
        .bounds()
        .width
}

#[test]
fn bounded_fit_width_measures_the_labels() {
    let shrink = width_with(Length::Shrink);

    assert_eq!(width_with(Length::Fit), shrink);
    assert_eq!(width_with(Length::Fit.max(300)), shrink);
}
