//! Text and option handling of `combo_box`.
use iced_test::{Simulator, selector, simulator};
use iced_widget::Renderer;
use iced_widget::combo_box::{self, ComboBox};
use iced_widget::core::widget::Id;
use iced_widget::core::{Point, Theme};

const ID: &str = "combo";

type Sim<'a> = Simulator<'a, String, Theme, Renderer>;

fn selected<'a>(
    state: &'a combo_box::State<String>,
    selection: &str,
) -> ComboBox<'a, String, String, Theme> {
    ComboBox::new(
        state,
        "placeholder",
        Some(&selection.to_owned()),
        |option| option,
    )
    .id(ID)
}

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

#[test]
fn blur_without_on_close_shows_the_selection() {
    let state = fruits();

    let mut simulator = opened(selected(&state, "banana"));
    let _ = simulator.typewrite("ap");

    // Away from the input and its menu
    simulator.point_at(Point::new(10.0, 700.0));
    let _ = simulator.simulate(simulator::click());

    assert!(simulator.find("banana").is_ok());
}
