//! Text and option handling of `combo_box`.
use iced_test::{Simulator, selector};
use iced_widget::Renderer;
use iced_widget::combo_box::{self, ComboBox};
use iced_widget::core::time::Instant;
use iced_widget::core::widget::Id;
use iced_widget::core::{Event, Theme, keyboard, window};

const ID: &str = "combo";

type Sim<'a> = Simulator<'a, String, Theme, Renderer>;

fn numbered<'a>(state: &'a combo_box::State<String>) -> ComboBox<'a, String, String, Theme> {
    ComboBox::new(state, "placeholder", None, |option| option)
        .id(ID)
        .menu_height(100)
}

fn numbers() -> combo_box::State<String> {
    combo_box::State::new((0..20).map(|i| format!("option {i}")).collect())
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
fn keys_keep_the_hovered_option_in_view() {
    use keyboard::key::Named;

    fn press(simulator: &mut Sim<'_>, key: Named, shown: &str, hidden: &str) {
        let _ = simulator.tap_key(key);
        redraw(simulator);

        assert!(simulator.find(shown).is_ok(), "{shown} is shown");
        assert!(simulator.find(hidden).is_err(), "{hidden} is hidden");
    }

    let state = numbers();
    let mut simulator = opened(numbered(&state));

    // Up wraps to the last option, down back to the first
    press(&mut simulator, Named::ArrowUp, "option 19", "option 0");
    press(&mut simulator, Named::ArrowDown, "option 0", "option 19");

    for _ in 0..9 {
        let _ = simulator.tap_key(Named::Tab);
    }

    press(&mut simulator, Named::Tab, "option 10", "option 0");
}

#[test]
fn moves_before_a_redraw_keep_the_hovered_option_in_view() {
    let state = numbers();
    let mut simulator = opened(numbered(&state));

    // Wraps to the last option, then back to the first, with no redraw
    let _ = simulator.tap_key(keyboard::key::Named::ArrowUp);
    let _ = simulator.tap_key(keyboard::key::Named::ArrowDown);
    redraw(&mut simulator);

    assert!(simulator.find("option 0").is_ok());
}
