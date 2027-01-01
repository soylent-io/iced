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

/// A [`combo`] with a selection that reports opening and closing.
fn combo_on<'a>(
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
    .on_input(|value| value)
    .on_open("opened".to_owned())
    .on_close("closed".to_owned())
}

fn fruits() -> combo_box::State<String> {
    combo_box::State::new(
        ["apple", "apricot", "banana"]
            .iter()
            .map(ToString::to_string)
            .collect(),
    )
}

fn redraw(simulator: &mut Simulator<'_, String, Theme, Renderer>) {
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

    let mut simulator: Simulator<'_, String, Theme, Renderer> =
        Simulator::new(combo_on(&state, "banana"));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
    let _ = simulator.typewrite("ap");

    simulator.operate(&mut focusable::unfocus());
    redraw(&mut simulator);

    assert!(simulator.find("banana").is_ok());
    assert!(simulator.into_messages().any(|message| message == "closed"));
}

#[test]
fn focus_operation_resets_and_opens() {
    let state = fruits();

    let mut simulator: Simulator<'_, String, Theme, Renderer> =
        Simulator::new(combo_on(&state, "banana"));

    // The selection filters the options down to "banana" until focused
    simulator.operate(&mut focusable::focus(Id::new(ID)));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    let messages: Vec<_> = simulator.into_messages().collect();

    assert!(messages.iter().any(|message| message == "opened"));
    assert!(messages.iter().any(|message| message == "apple"));
}

#[test]
fn enter_closes() {
    let state = fruits();

    let mut simulator: Simulator<'_, String, Theme, Renderer> =
        Simulator::new(combo_on(&state, "banana"));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
    let _ = simulator.simulate([simulator::press_key(keyboard::key::Named::Enter, None)]);

    let messages: Vec<_> = simulator.into_messages().collect();

    assert_eq!(messages, ["opened", "apple", "closed"]);
}

#[test]
fn menu_pick_closes() {
    let state = fruits();

    let mut simulator: Simulator<'_, String, Theme, Renderer> =
        Simulator::new(combo_on(&state, "banana"));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");

    let option = simulator.find("apricot").expect("Find option");
    simulator.point_at(option.visible_bounds().expect("Visible").center());
    let _ = simulator.simulate([Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    ))]);

    let messages: Vec<_> = simulator.into_messages().collect();

    assert_eq!(messages, ["opened", "apricot", "closed"]);
}

#[test]
fn new_selection_keeps_typed_text() {
    let state = fruits();

    let mut simulator: Simulator<'_, String, Theme, Renderer> =
        Simulator::new(combo_on(&state, "banana"));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
    let _ = simulator.typewrite("ap");

    let mut simulator = simulator.rebuild(combo_on(&state, "apricot"));
    redraw(&mut simulator);

    assert!(simulator.find("ap").is_ok());
}

#[test]
fn blur_shows_the_selection() {
    let state = fruits();
    let combo = |state| {
        ComboBox::new(state, "placeholder", Some(&"banana".to_owned()), |option| {
            option
        })
        .id(ID)
    };

    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(combo(&state));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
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

    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(combo(&first));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
    let _ = simulator.tap_key(keyboard::key::Named::ArrowDown);

    let mut simulator = simulator.rebuild(combo(&second));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("apricot"));
}

#[test]
fn new_options_without_the_hovered_option_hover_the_first() {
    let first = fruits();
    let second = combo_box::State::new(vec!["apple".to_owned(), "cherry".to_owned()]);

    let mut simulator: Simulator<'_, String, Theme, Renderer> = Simulator::new(combo(&first));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");
    let _ = simulator.tap_key(keyboard::key::Named::ArrowUp);

    // "banana" is gone; its index would clamp to "cherry"
    let mut simulator = simulator.rebuild(combo(&second));
    let _ = simulator.tap_key(keyboard::key::Named::Enter);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("apple"));
}

#[test]
fn keys_keep_the_hovered_option_in_view() {
    let state = combo_box::State::new((0..20).map(|i| format!("option {i}")).collect());

    let mut simulator: Simulator<'_, String, Theme, Renderer> =
        Simulator::new(combo(&state).menu_height(100));
    let _ = simulator.click(selector::id(Id::new(ID))).expect("Click");

    fn press(
        simulator: &mut Simulator<'_, String, Theme, Renderer>,
        key: keyboard::key::Named,
        shown: &str,
        hidden: &str,
    ) {
        let _ = simulator.tap_key(key);
        redraw(simulator);

        assert!(simulator.find(shown).is_ok(), "{shown} is shown");
        assert!(simulator.find(hidden).is_err(), "{hidden} is hidden");
    }

    // Up wraps to the last option, down back to the first
    press(
        &mut simulator,
        keyboard::key::Named::ArrowUp,
        "option 19",
        "option 0",
    );
    press(
        &mut simulator,
        keyboard::key::Named::ArrowDown,
        "option 0",
        "option 19",
    );

    for _ in 0..9 {
        let _ = simulator.tap_key(keyboard::key::Named::Tab);
    }

    press(
        &mut simulator,
        keyboard::key::Named::Tab,
        "option 10",
        "option 0",
    );
}
