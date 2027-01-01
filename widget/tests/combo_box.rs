//! Text and option handling of `combo_box`.
use iced_test::{Simulator, selector};
use iced_widget::Renderer;
use iced_widget::combo_box::{self, ComboBox};
use iced_widget::core::time::Instant;
use iced_widget::core::widget::Id;
use iced_widget::core::widget::operation::focusable;
use iced_widget::core::{Event, Theme, keyboard, window};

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

/// A combo box with a selection that reports opening and closing.
fn reporting<'a>(
    state: &'a combo_box::State<String>,
    selection: &str,
) -> ComboBox<'a, String, String, Theme> {
    selected(state, selection)
        .on_open("opened".to_owned())
        .on_close("closed".to_owned())
}

fn redraw(simulator: &mut Sim<'_>) {
    let _ = simulator.simulate([Event::Window(
        window::Event::RedrawRequested(Instant::now()),
    )]);
}

#[test]
fn unfocus_operation_resets_and_closes() {
    let state = fruits();

    let mut simulator = opened(reporting(&state, "banana"));
    let _ = simulator.typewrite("ap");

    simulator.operate(&mut focusable::unfocus());
    redraw(&mut simulator);

    assert!(simulator.find("banana").is_ok());
    assert_eq!(
        simulator.into_messages().collect::<Vec<_>>(),
        ["opened", "closed"]
    );
}

#[test]
fn focus_operation_resets_and_opens() {
    let state = fruits();

    let mut simulator: Sim<'_> = Simulator::new(reporting(&state, "banana"));

    // Enter picks the first option only after the focus-gain reset
    simulator.operate(&mut focusable::focus(Id::new(ID)));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(
        simulator.into_messages().collect::<Vec<_>>(),
        ["opened", "apple", "closed"]
    );
}

#[test]
fn typing_after_a_focus_operation_keeps_the_key() {
    let state = fruits();

    let mut simulator: Sim<'_> = Simulator::new(selected(&state, "banana").on_input(|value| value));
    simulator.operate(&mut focusable::focus(Id::new(ID)));
    let _ = simulator.typewrite("b");

    assert!(simulator.find("b").is_ok());
    assert_eq!(simulator.into_messages().collect::<Vec<_>>(), ["b"]);
}
