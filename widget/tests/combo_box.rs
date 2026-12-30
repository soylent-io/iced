//! A `combo_box` keeps typed text across new options.
use iced_test::{Simulator, selector};
use iced_widget::Renderer;
use iced_widget::combo_box::{self, ComboBox};
use iced_widget::core::widget::Id;
use iced_widget::core::{Theme, keyboard};

const ID: &str = "combo";

fn combo<'a>(state: &'a combo_box::State<String>) -> ComboBox<'a, String, String, Theme> {
    ComboBox::new(state, "placeholder", None, |option| option)
        .id(ID)
        .on_input(|value| value)
}

#[test]
fn new_options_keep_typed_text() {
    let first = combo_box::State::new(vec!["apple".to_owned()]);
    let second = combo_box::State::new(vec!["banana".to_owned(), "apricot".to_owned()]);

    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(combo(&first));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
    let _ = simulator.typewrite("ap");

    // The new options are filtered by "ap", not by the empty selection
    let mut simulator = simulator.rebuild(combo(&second));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("apricot"));
}
