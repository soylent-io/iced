//! Text and option handling of `combo_box`.
use iced_test::{Simulator, selector};
use iced_widget::Renderer;
use iced_widget::combo_box::{self, ComboBox};
use iced_widget::core::time::Instant;
use iced_widget::core::widget::Id;
use iced_widget::core::{Event, Theme, window};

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

fn redraw(simulator: &mut Sim<'_>) {
    let _ = simulator.simulate([Event::Window(
        window::Event::RedrawRequested(Instant::now()),
    )]);
}

#[test]
fn new_selection_keeps_typed_text() {
    let state = fruits();

    let mut simulator = opened(selected(&state, "banana"));
    let _ = simulator.typewrite("ap");

    let mut simulator = simulator.rebuild(selected(&state, "apricot"));
    redraw(&mut simulator);

    assert!(simulator.find("ap").is_ok());
}
