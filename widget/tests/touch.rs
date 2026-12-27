//! Touch interaction of the built-in widgets, driven through the `Simulator`
//! with simulated fingers.
use iced_test::{Simulator, selector};
use iced_widget::core::widget::Id;
use iced_widget::core::{Event, Length, Point, Rectangle, Theme, Vector, Widget, window};

use iced_widget::text_editor::{self, Content};
use iced_widget::{
    Renderer, button, checkbox, column, radio, scrollable, space, text_input, toggler,
};
use std::time::{Duration, Instant};

fn simulate<'a, M: 'a>(
    element: impl Widget<M, Theme, Renderer> + 'a,
) -> Simulator<'a, M, Theme, Renderer> {
    Simulator::new(element)
}

fn bounds<'a, M: 'a>(
    simulator: &mut Simulator<'a, M, Theme, Renderer>,
    id: &'static str,
) -> Rectangle {
    simulator
        .find(selector::id(Id::new(id)))
        .expect("Find widget")
        .bounds()
}

fn visible_bounds<'a, M: 'a>(
    simulator: &mut Simulator<'a, M, Theme, Renderer>,
    id: &'static str,
) -> Option<Rectangle> {
    simulator
        .find(selector::id(Id::new(id)))
        .expect("Find widget")
        .visible_bounds()
}

fn is_focused<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>) -> bool {
    simulator.find(selector::is_focused()).is_ok()
}

const INPUT: &str = "input";

fn input(value: &str) -> text_input::TextInput<'_, String> {
    text_input("placeholder", value)
        .id(INPUT)
        .on_input(|value| value)
}

/// The left edge of the text of a field, before its first character.
fn start(bounds: Rectangle) -> Point {
    Point::new(bounds.x + 6.0, bounds.center_y())
}

/// The right end of a field, past its last character.
fn end(bounds: Rectangle) -> Point {
    Point::new(bounds.x + bounds.width - 2.0, bounds.center_y())
}

#[test]
fn tap_focuses_empty_text_input() {
    let mut simulator = simulate(input(""));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.press_finger(bounds.center());
    assert!(!is_focused(&mut simulator), "focus waits for the lift");

    let _ = simulator.lift_finger();
    assert!(is_focused(&mut simulator));

    let _ = simulator.typewrite("a");
    assert_eq!(simulator.into_messages().last().as_deref(), Some("a"));
}

/// Taps the end of the field, then its start, and types.
fn tap_caret_and_type(field: text_input::TextInput<'_, String>) -> Option<String> {
    let mut simulator = simulate(field);
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(end(bounds));
    let _ = simulator.tap(start(bounds));
    let _ = simulator.typewrite("X");

    simulator.into_messages().last()
}

#[test]
fn tap_places_caret_in_text_input() {
    assert_eq!(
        tap_caret_and_type(input("hello")).as_deref(),
        Some("Xhello")
    );
}

#[test]
fn tap_places_caret_in_secure_text_input() {
    assert_eq!(
        tap_caret_and_type(input("hello").secure(true)).as_deref(),
        Some("Xhello")
    );
}

#[test]
fn tap_outside_unfocuses_text_input() {
    let mut simulator = simulate(column![input(""), space().height(200)]);
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(bounds.center());
    assert!(is_focused(&mut simulator));

    let _ = simulator.tap(Point::new(bounds.center_x(), bounds.y + 100.0));
    assert!(!is_focused(&mut simulator));

    let _ = simulator.typewrite("a");
    assert_eq!(simulator.into_messages().count(), 0);
}

#[test]
fn drag_selects_in_focused_text_input() {
    let mut simulator = simulate(input("hello"));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(start(bounds));
    let _ = simulator.press_finger(start(bounds));
    let _ = simulator.move_finger(end(bounds));
    let _ = simulator.lift_finger();
    let _ = simulator.typewrite("Z");

    assert_eq!(simulator.into_messages().last().as_deref(), Some("Z"));
}

#[test]
fn drag_over_unfocused_text_input_scrolls() {
    let mut simulator = simulate(
        scrollable(column![input("hello"), space().height(2000)])
            .id("scrollable")
            .height(300),
    );
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.press_finger(bounds.center());
    let _ = simulator.move_finger(bounds.center() - Vector::new(0.0, 50.0));
    let _ = simulator.lift_finger();

    assert!(!is_focused(&mut simulator));

    simulator.draw(&Theme::Light);
    assert_eq!(visible_bounds(&mut simulator, INPUT), None, "scrolled out");
}

#[test]
fn tap_places_caret_in_text_editor() {
    let content = Content::with_text("hello");

    let actions: Vec<text_editor::Action> = {
        let mut simulator = simulate(
            iced_widget::text_editor(&content)
                .id("editor")
                .on_action(|action| action),
        );
        let bounds = bounds(&mut simulator, "editor");

        let _ = simulator.tap(Point::new(bounds.x + bounds.width - 2.0, bounds.y + 10.0));
        assert!(is_focused(&mut simulator));

        let _ = simulator.tap(Point::new(bounds.x + 6.0, bounds.y + 10.0));
        let _ = simulator.typewrite("X");

        simulator.into_messages().collect()
    };

    let mut content = content;

    for action in actions {
        content.perform(action);
    }

    assert_eq!(content.text(), "Xhello");
}

#[test]
fn tap_outside_unfocuses_text_editor() {
    let content = Content::with_text("hello");

    let mut simulator = simulate(column![
        iced_widget::text_editor(&content)
            .id("editor")
            .on_action(|action| action),
        space().height(200),
    ]);
    let bounds = bounds(&mut simulator, "editor");

    let _ = simulator.tap(bounds.center());
    assert!(is_focused(&mut simulator));

    let _ = simulator.tap(Point::new(
        bounds.center_x(),
        bounds.y + bounds.height + 100.0,
    ));
    assert!(!is_focused(&mut simulator));
}

/// Drags from the center of the given widget, inside a tall scrollable list,
/// by `distance` pixels upwards. Returns the messages and whether the list
/// scrolled.
fn drag(element: impl Widget<(), Theme, Renderer> + 'static, distance: f32) -> (usize, bool) {
    let mut simulator = simulate(
        scrollable(column![
            iced_widget::container(element).id("target"),
            space().height(2000)
        ])
        .width(Length::Fill)
        .height(300),
    );
    let before = visible_bounds(&mut simulator, "target");
    let center = before.expect("Target is visible").center();

    let _ = simulator.press_finger(center);
    let _ = simulator.move_finger(center - Vector::new(0.0, distance));
    let _ = simulator.lift_finger();

    // A scrollable applies its new offset on the next redraw
    simulator.draw(&Theme::Light);

    let after = visible_bounds(&mut simulator, "target");

    (simulator.into_messages().count(), after != before)
}

/// Drags each widget that acts on a press by `distance` pixels, checking the
/// produced messages and whether the list scrolled.
fn drag_pressables(distance: f32, expected_messages: usize, expected_scroll: bool) {
    let results = [
        ("button", drag(button("Press").on_press(()), distance)),
        (
            "checkbox",
            drag(checkbox(false).on_toggle(|_| ()), distance),
        ),
        ("toggler", drag(toggler(false).on_toggle(|_| ()), distance)),
        ("radio", drag(radio("Radio", 1, None, |_| ()), distance)),
        (
            "pick_list",
            drag(
                iced_widget::pick_list(Some("a"), ["a", "b"], |option: &&str| (*option).to_owned())
                    .on_select(|_| ())
                    .on_open(()),
                distance,
            ),
        ),
    ];

    for (id, (messages, scrolled)) in results {
        assert_eq!(messages, expected_messages, "messages of {id}");
        assert_eq!(scrolled, expected_scroll, "scroll of {id}");
    }
}

#[test]
fn drag_past_slop_scrolls_and_does_not_press() {
    drag_pressables(50.0, 0, true);
}

#[test]
fn drag_within_slop_presses() {
    drag_pressables(3.0, 1, false);
}

#[test]
fn drag_across_inner_scrollable_scrolls_outer() {
    // A vertical drag on a button in a horizontal carousel
    let carousel = scrollable(button("Press").on_press(()).width(3000))
        .horizontal()
        .width(Length::Fill);

    let (messages, scrolled) = drag(carousel, 50.0);

    assert_eq!(messages, 0);
    assert!(scrolled);
}

#[test]
fn tap_selects_pick_list_option() {
    let mut simulator = simulate(column![
        iced_widget::container(
            iced_widget::pick_list(None::<&str>, ["a", "b"], |option: &&str| {
                (*option).to_owned()
            })
            .on_select(|option| option.to_owned())
        )
        .id("list"),
        space().height(200),
    ]);

    let list = visible_bounds(&mut simulator, "list").expect("List is visible");
    let _ = simulator.tap(list.center());

    let option = simulator.find("b").expect("Find option");
    let _ = simulator.press_finger(option.bounds().center());
    assert_eq!(simulator.drain().count(), 0, "selection waits for the lift");

    let _ = simulator.lift_finger();
    assert_eq!(simulator.into_messages().last().as_deref(), Some("b"));
}

#[test]
fn tap_after_disabling_mid_press_works() {
    fn view(enabled: bool) -> impl Widget<(), Theme, Renderer> {
        iced_widget::container(checkbox(false).on_toggle_maybe(enabled.then_some(|_| ())))
            .id("checkbox")
    }

    let mut simulator = simulate(view(true));
    let center = visible_bounds(&mut simulator, "checkbox")
        .expect("Checkbox is visible")
        .center();

    let _ = simulator.press_finger(center);

    let mut simulator = simulator.rebuild(view(false));
    let _ = simulator.lift_finger();

    let mut simulator = simulator.rebuild(view(true));
    let _ = simulator.tap(center);

    assert_eq!(simulator.into_messages().count(), 1);
}

#[test]
fn mouse_area_is_released_when_drag_scrolls() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Message {
        Press,
        Release,
    }

    let mut simulator = simulate(
        scrollable(column![
            iced_widget::container(
                iced_widget::mouse_area(space().width(100).height(40))
                    .on_press(Message::Press)
                    .on_release(Message::Release)
            )
            .id("area"),
            space().height(2000)
        ])
        .height(300),
    );
    let center = visible_bounds(&mut simulator, "area")
        .expect("Area is visible")
        .center();

    let _ = simulator.press_finger(center);
    let _ = simulator.move_finger(center - Vector::new(0.0, 50.0));
    let _ = simulator.lift_finger();

    assert_eq!(
        simulator.into_messages().collect::<Vec<_>>(),
        [Message::Press, Message::Release]
    );
}

#[test]
fn tap_focuses_text_input_disabled_mid_touch() {
    fn view(enabled: bool) -> impl Widget<String, Theme, Renderer> {
        text_input("placeholder", "")
            .id(INPUT)
            .on_input_maybe(enabled.then_some(|value| value))
    }

    let mut simulator = simulate(view(true));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.press_finger(bounds.center());

    let mut simulator = simulator.rebuild(view(false));
    let _ = simulator.lift_finger();

    let mut simulator = simulator.rebuild(view(true));
    let _ = simulator.tap(bounds.center());

    assert!(is_focused(&mut simulator));
}

/// Holds the finger still past the long press delay.
fn long_press<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>, position: Point) {
    let _ = simulator.press_finger(position);
    let _ = simulator.simulate([Event::Window(window::Event::RedrawRequested(
        Instant::now() + Duration::from_secs(1),
    ))]);
    let _ = simulator.lift_finger();
}

/// Taps the center of the edit menu item with the given label.
fn tap_menu<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>, label: &str) {
    let item = simulator.find(label).expect("Find menu item");
    let _ = simulator.tap(item.bounds().center());
}

#[test]
fn long_press_copies_word() {
    let mut simulator = simulate(column![space().height(100), input("hello world")]);
    let bounds = bounds(&mut simulator, INPUT);

    long_press(&mut simulator, start(bounds) + Vector::new(8.0, 0.0));
    tap_menu(&mut simulator, "Copy");

    assert_eq!(simulator.clipboard(), Some("hello"));
    assert!(simulator.find("Copy").is_err(), "the menu closes");
}

#[test]
fn long_press_pastes_into_empty_field() {
    let mut simulator = simulate(column![space().height(100), input("")]);
    let bounds = bounds(&mut simulator, INPUT);

    simulator.set_clipboard("pasted");
    long_press(&mut simulator, bounds.center());
    assert!(simulator.find("Copy").is_err(), "nothing to copy");
    tap_menu(&mut simulator, "Paste");

    assert_eq!(simulator.into_messages().last().as_deref(), Some("pasted"));
}

#[test]
fn long_press_in_text_editor_selects_word_and_pastes() {
    let content = Content::with_text("hello world");

    let mut simulator = simulate(column![
        space().height(100),
        iced_widget::text_editor(&content)
            .id("editor")
            .on_action(|action| action),
    ]);
    let bounds = bounds(&mut simulator, "editor");

    simulator.set_clipboard("pasted");
    long_press(&mut simulator, Point::new(bounds.x + 14.0, bounds.y + 10.0));

    // The application performs the actions, so the selection is not
    // visible to the menu here: only paste and select all are offered.
    assert!(
        simulator.drain().any(|action| matches!(
            action,
            text_editor::Action::Click(_, iced_widget::core::mouse::click::Kind::Double)
        )),
        "long press selects a word"
    );

    tap_menu(&mut simulator, "Paste");

    let pasted = text_editor::Action::Edit(text_editor::Edit::Paste(std::sync::Arc::new(
        "pasted".to_owned(),
    )));

    assert_eq!(simulator.into_messages().last(), Some(pasted));
}

#[test]
fn long_press_in_secure_field_offers_no_copy() {
    let mut simulator = simulate(column![
        space().height(100),
        input("hello world").secure(true)
    ]);
    let bounds = bounds(&mut simulator, INPUT);

    long_press(&mut simulator, start(bounds) + Vector::new(8.0, 0.0));

    assert!(simulator.find("Copy").is_err());
    assert!(simulator.find("Cut").is_err());
    assert!(simulator.find("Paste").is_ok());
}
