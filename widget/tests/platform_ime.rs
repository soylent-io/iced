//! Event sequences of platform input methods (Android), applied in one batch
//! as the shell delivers them.
use iced_test::{Simulator, selector};
use iced_widget::core::input_method;
use iced_widget::core::keyboard::key;
use iced_widget::core::widget::Id;
use iced_widget::core::{Event, Point, Theme};
use iced_widget::{Renderer, text_input};

#[derive(Debug, Clone, PartialEq)]
enum Message {
    Input(String),
    Submit,
}

const INPUT: &str = "input";

fn simulate(value: &str) -> Simulator<'_, Message, Theme, Renderer> {
    let mut simulator = Simulator::new(
        text_input("placeholder", value)
            .id(INPUT)
            .on_input(Message::Input)
            .on_submit(Message::Submit),
    );

    let bounds = simulator
        .find(selector::id(Id::new(INPUT)))
        .expect("Find input")
        .bounds();

    let _ = simulator.tap(Point::new(bounds.x + bounds.width - 2.0, bounds.center_y()));

    simulator
}

fn ime(event: input_method::Event) -> Event {
    Event::InputMethod(event)
}

fn last_input(simulator: Simulator<'_, Message, Theme, Renderer>) -> Option<String> {
    simulator
        .into_messages()
        .filter_map(|message| match message {
            Message::Input(value) => Some(value),
            Message::Submit => None,
        })
        .last()
}

#[test]
fn autocorrect_replaces_word() {
    let mut simulator = simulate("teh");

    let _ = simulator.simulate([
        ime(input_method::Event::DeleteSurrounding {
            before: 3,
            after: 0,
        }),
        ime(input_method::Event::Commit("the".to_owned())),
        ime(input_method::Event::Commit(" ".to_owned())),
    ]);

    assert_eq!(last_input(simulator).as_deref(), Some("the "));
}

#[test]
fn composition_commits() {
    let mut simulator = simulate("");

    let _ = simulator.simulate([
        ime(input_method::Event::Opened),
        ime(input_method::Event::Preedit(
            "にほん".to_owned(),
            Some(9..9),
        )),
        ime(input_method::Event::Preedit(String::new(), None)),
        ime(input_method::Event::Commit("日本".to_owned())),
    ]);

    assert_eq!(last_input(simulator).as_deref(), Some("日本"));
}

#[test]
fn action_key_submits() {
    let mut simulator = simulate("done");

    let _ = simulator.tap_key(key::Named::Enter);

    assert!(
        simulator
            .into_messages()
            .any(|message| message == Message::Submit)
    );
}
