//! Text and option handling of `combo_box`.
use iced_test::{Simulator, selector};
use iced_widget::Renderer;
use iced_widget::combo_box::{self, ComboBox};
use iced_widget::core::widget::Id;
use iced_widget::core::{Theme, keyboard};

const ID: &str = "combo";

type Sim<'a> = Simulator<'a, String, Theme, Renderer>;

fn fruits() -> combo_box::State<String> {
    combo_box::State::new(
        ["apple", "apricot", "banana"]
            .iter()
            .map(ToString::to_string)
            .collect(),
    )
}

/// Simulates the combo box, clicked open.
fn opened(combo: ComboBox<'_, String, String, Theme>) -> Sim<'_> {
    let mut simulator = Simulator::new(combo);
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");

    simulator
}

fn combo<'a>(state: &'a combo_box::State<String>) -> ComboBox<'a, String, String, Theme> {
    ComboBox::new(state, "placeholder", None, |option| option).id(ID)
}

#[test]
fn new_options_follow_the_hovered_option() {
    let first = fruits();
    let second = combo_box::State::new(vec![
        "cherry".to_owned(),
        "apple".to_owned(),
        "apricot".to_owned(),
    ]);

    let mut simulator = opened(combo(&first));
    let _ = simulator.tap_key(keyboard::key::Named::ArrowDown);

    let mut simulator = simulator.rebuild(combo(&second));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("apricot"));
}

#[test]
fn new_options_without_the_hovered_option_hover_the_first() {
    let first = fruits();
    let second = combo_box::State::new(vec!["apple".to_owned(), "cherry".to_owned()]);

    let mut simulator = opened(combo(&first));
    let _ = simulator.tap_key(keyboard::key::Named::ArrowUp);

    // "banana" is gone; its index would clamp to "cherry"
    let mut simulator = simulator.rebuild(combo(&second));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("apple"));
}
