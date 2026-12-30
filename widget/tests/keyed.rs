//! State of the children of a keyed `Column`.
use iced_test::{Simulator, selector};
use iced_widget::core::Theme;
use iced_widget::core::widget::{Id, operation};
use iced_widget::text_input::TextInput;
use iced_widget::{Renderer, keyed, keyed_column, text_input};

fn column(key: u32) -> keyed::Column<u32, TextInput<'static, String>> {
    keyed_column([(key, text_input("", "").id("input").on_input(|value| value))])
}

#[test]
fn replacing_an_only_child_resets_its_state() {
    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(column(1));

    simulator.operate(&mut operation::focusable::focus(Id::new("input")));
    assert!(simulator.find(selector::is_focused()).is_ok());

    let mut simulator = simulator.rebuild(column(2));

    assert!(simulator.find(selector::is_focused()).is_err());
}
