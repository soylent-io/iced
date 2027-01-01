//! Text and option handling of `combo_box`.
use iced_test::{Simulator, selector, simulator};
use iced_widget::Renderer;
use iced_widget::combo_box::{self, ComboBox};
use iced_widget::core::widget::Id;
use iced_widget::core::{Event, Theme, keyboard, mouse};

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

#[test]
fn enter_closes() {
    let state = fruits();

    let mut simulator = opened(reporting(&state, "banana"));
    let _ = simulator.simulate([simulator::press_key(keyboard::key::Named::Enter, None)]);

    assert_eq!(
        simulator.into_messages().collect::<Vec<_>>(),
        ["opened", "apple", "closed"]
    );
}

#[test]
fn menu_pick_closes() {
    let state = fruits();

    let mut simulator = opened(reporting(&state, "banana"));

    let option = simulator.find("apricot").expect("Find option");
    simulator.point_at(option.visible_bounds().expect("Visible").center());
    let _ = simulator.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);

    assert_eq!(
        simulator.into_messages().collect::<Vec<_>>(),
        ["opened", "apricot", "closed"]
    );
}
