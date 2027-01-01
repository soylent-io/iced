//! Text and option handling of `combo_box`.
use iced_test::{Simulator, selector, simulator};
use iced_widget::Renderer;
use iced_widget::combo_box::{self, ComboBox};
use iced_widget::core::time::Instant;
use iced_widget::core::widget::Id;
use iced_widget::core::widget::operation::focusable;
use iced_widget::core::{Event, Theme, keyboard, mouse, window};

const ID: &str = "combo";

fn combo<'a>(state: &'a combo_box::State<String>) -> ComboBox<'a, String, String, Theme> {
    ComboBox::new(state, "placeholder", None, |option| option)
        .id(ID)
        .on_input(|value| value)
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

type Sim<'a> = Simulator<'a, String, Theme, Renderer>;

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

#[test]
fn typing_hovers_the_first_match() {
    let state = combo_box::State::new(vec![
        "apple".to_owned(),
        "apricot".to_owned(),
        "banana".to_owned(),
        "blueberry".to_owned(),
    ]);

    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(combo(&state));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
    let _ = simulator.tap_key(keyboard::key::Named::ArrowDown);
    let _ = simulator.typewrite("b");
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("banana"));
}

#[test]
fn new_options_keep_the_hovered_option() {
    let options = |extra: &[&str]| {
        combo_box::State::new(
            ["apple", "apricot", "banana"]
                .iter()
                .chain(extra)
                .map(ToString::to_string)
                .collect(),
        )
    };

    let first = options(&[]);
    let second = options(&["cherry"]);

    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(combo(&first));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
    let _ = simulator.tap_key(keyboard::key::Named::ArrowDown);

    let mut simulator = simulator.rebuild(combo(&second));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("apricot"));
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

#[test]
fn new_selection_keeps_typed_text() {
    let state = fruits();

    let mut simulator = opened(selected(&state, "banana"));
    let _ = simulator.typewrite("ap");

    let mut simulator = simulator.rebuild(selected(&state, "apricot"));
    redraw(&mut simulator);

    assert!(simulator.find("ap").is_ok());
}

#[test]
fn blur_without_on_close_shows_the_selection() {
    let state = fruits();

    let mut simulator = opened(selected(&state, "banana"));
    let _ = simulator.typewrite("ap");

    simulator.operate(&mut focusable::unfocus());
    redraw(&mut simulator);

    assert!(simulator.find("banana").is_ok());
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
fn new_options_hover_their_first_unless_one_was_chosen() {
    let first = combo_box::State::new(vec![
        "a-1".to_owned(),
        "other-lite".to_owned(),
        "other".to_owned(),
    ]);
    let second = combo_box::State::new(vec![
        "other".to_owned(),
        "other-lite".to_owned(),
        "a-1".to_owned(),
    ]);

    let mut simulator = opened(combo(&first));
    let _ = simulator.typewrite("other");

    // The app puts its best match first on input
    let mut simulator = simulator.rebuild(combo(&second));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("other"));
}

#[test]
fn new_options_report_a_moved_hover() {
    let hovering =
        |state| combo(state).on_option_hovered(|option: String| format!("hover:{option}"));

    let first = combo_box::State::new(vec!["other-lite".to_owned(), "other".to_owned()]);
    let second = combo_box::State::new(vec!["other".to_owned(), "other-lite".to_owned()]);

    let mut simulator = opened(hovering(&first));
    let _ = simulator.typewrite("other");

    let mut simulator = simulator.rebuild(hovering(&second));
    redraw(&mut simulator);

    let hovers: Vec<String> = simulator
        .into_messages()
        .filter(|message| message.starts_with("hover:"))
        .collect();

    assert_eq!(hovers.last().map(String::as_str), Some("hover:other"));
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

#[test]
fn keys_keep_the_hovered_option_in_view() {
    use keyboard::key::Named;

    fn press(simulator: &mut Sim<'_>, key: Named, shown: &str, hidden: &str) {
        let _ = simulator.tap_key(key);
        redraw(simulator);

        assert!(simulator.find(shown).is_ok(), "{shown} is shown");
        assert!(simulator.find(hidden).is_err(), "{hidden} is hidden");
    }

    let state = combo_box::State::new((0..20).map(|i| format!("option {i}")).collect());
    let mut simulator = opened(combo(&state).menu_height(100));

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
    let state = combo_box::State::new((0..20).map(|i| format!("option {i}")).collect());
    let mut simulator = opened(combo(&state).menu_height(100));

    // Wraps to the last option, then back to the first, with no redraw
    let _ = simulator.tap_key(keyboard::key::Named::ArrowUp);
    let _ = simulator.tap_key(keyboard::key::Named::ArrowDown);
    redraw(&mut simulator);

    assert!(simulator.find("option 0").is_ok());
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
