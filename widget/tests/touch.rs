//! Touch interaction of the built-in widgets, driven through the `Simulator`
//! with simulated fingers.
use iced_test::{Simulator, selector};
use iced_widget::core::widget::Id;
use iced_widget::core::{Event, Length, Point, Rectangle, Theme, Vector, Widget, window};
use iced_widget::text_editor::{self, Content};
use iced_widget::{
    Renderer, button, checkbox, column, mouse_area, scrollable, space, text_input, toggler, tooltip,
};

use std::cell::Cell;
use std::rc::Rc;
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

/// Holds the finger still past the long press delay.
fn long_press<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>, position: Point) {
    let _ = simulator.press_finger(position);
    redraw_after(simulator, Duration::from_secs(1));
    let _ = simulator.lift_finger();
}

/// Processes a redraw `after` the current time.
fn redraw_after<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>, after: Duration) {
    let _ = simulator.simulate([Event::Window(window::Event::RedrawRequested(
        Instant::now() + after,
    ))]);
}

/// Taps the center of the edit menu item with the given label.
fn tap_menu<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>, label: &str) {
    let item = simulator.find(label).expect("Find menu item");
    let _ = simulator.tap(item.bounds().center());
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

/// The simulator clears the cursor after a lift, like the winit shell; the
/// shell's rule itself is tested in `iced_winit`.
#[test]
fn button_is_not_hovered_after_tap() {
    let status = Rc::new(Cell::new(None));

    let mut simulator = simulate(
        iced_widget::container(button("Tap").on_press(()).style({
            let status = status.clone();

            move |theme, current| {
                status.set(Some(current));
                button::primary(theme, current)
            }
        }))
        .id("button"),
    );

    let bounds = bounds(&mut simulator, "button");
    let _ = simulator.tap(bounds.center());
    simulator.draw(&Theme::Light);

    assert_eq!(simulator.into_messages().count(), 1);
    assert_eq!(status.get(), Some(button::Status::Active));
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

#[test]
fn tap_places_caret_in_text_input() {
    let mut simulator = simulate(input("hello"));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(end(bounds));
    let _ = simulator.tap(start(bounds));
    let _ = simulator.typewrite("X");

    assert_eq!(simulator.into_messages().last().as_deref(), Some("Xhello"));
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
        (
            "mouse_area",
            drag(
                mouse_area(space().width(100).height(40)).on_press(()),
                distance,
            ),
        ),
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

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fling {
    Scrolled(f32),
    Pressed,
}

/// Redraws `after` the current time and returns the offset the scrollable
/// reported last, if any.
fn offset_after(
    simulator: &mut Simulator<'_, Fling, Theme, Renderer>,
    after: Duration,
) -> Option<f32> {
    redraw_after(simulator, after);

    simulator
        .drain()
        .filter_map(|message| match message {
            Fling::Scrolled(offset) => Some(offset),
            Fling::Pressed => None,
        })
        .last()
}

#[test]
fn swipe_flings_and_a_tap_stops_it() {
    let mut simulator = simulate(
        scrollable(column![
            button("Press").on_press(Fling::Pressed).height(200),
            space().height(5000)
        ])
        .on_scroll(|scroll| Fling::Scrolled(scroll.viewport.absolute_offset().y))
        .width(Length::Fill)
        .height(300),
    );
    let from = Point::new(50.0, 100.0);

    // A swipe of 100 pixels in 20 ms; the finger lifts while moving
    let _ = simulator.press_finger(from);

    for step in 1..=5 {
        std::thread::sleep(Duration::from_millis(4));
        let _ = simulator.move_finger(from - Vector::new(0.0, 20.0 * step as f32));
    }

    let _ = simulator.lift_finger();
    let dragged = simulator.drain().count();

    let flung = offset_after(&mut simulator, Duration::from_millis(200)).expect("It flings");

    assert!(dragged > 0);
    assert!(flung > 150.0, "it flings past the drag: {flung}");

    // A tap stops the fling without pressing the button
    let _ = simulator.tap(from);

    assert_eq!(
        offset_after(&mut simulator, Duration::from_millis(400)),
        None
    );
    assert_eq!(simulator.into_messages().count(), 0, "no press");
}

fn with_tooltip() -> Simulator<'static, (), Theme, Renderer> {
    simulate(column![
        space().height(100),
        iced_widget::container(tooltip(button("Press").on_press(()), "Tip")).id("button"),
    ])
}

#[test]
fn long_press_shows_tooltip_until_lift_without_pressing() {
    let mut simulator = with_tooltip();
    let center = bounds(&mut simulator, "button").center();

    let _ = simulator.press_finger(center);
    simulator.draw(&Theme::Light);

    assert!(
        simulator.find("Tip").is_err(),
        "no tooltip before the long press"
    );

    redraw_after(&mut simulator, Duration::from_secs(1));

    assert!(
        simulator.find("Tip").is_ok(),
        "long press shows the tooltip"
    );

    let _ = simulator.lift_finger();
    simulator.draw(&Theme::Light);

    assert!(simulator.find("Tip").is_err(), "lift hides the tooltip");
    assert_eq!(simulator.into_messages().count(), 0, "no press");
}

#[test]
fn tap_presses_without_tooltip() {
    let mut simulator = with_tooltip();
    let center = bounds(&mut simulator, "button").center();

    let _ = simulator.press_finger(center);
    simulator.draw(&Theme::Light);
    let _ = simulator.lift_finger();
    simulator.draw(&Theme::Light);

    assert!(simulator.find("Tip").is_err());
    assert_eq!(simulator.into_messages().count(), 1);
}

#[test]
fn drag_cancels_tooltip_long_press() {
    let mut simulator = with_tooltip();
    let center = bounds(&mut simulator, "button").center();

    // Past the slop, still over the button
    let _ = simulator.press_finger(center);
    let _ = simulator.move_finger(center + Vector::new(10.0, 0.0));
    simulator.draw(&Theme::Light);
    redraw_after(&mut simulator, Duration::from_secs(1));

    assert!(simulator.find("Tip").is_err());
}

fn tooltip_in_scrollable() -> Simulator<'static, (), Theme, Renderer> {
    simulate(
        scrollable(column![
            space().height(100),
            iced_widget::container(tooltip("Content", "Tip")).id("content"),
            space().height(2000),
        ])
        .width(Length::Fill)
        .height(300),
    )
}

#[test]
fn long_press_with_jitter_in_scrollable_shows_tooltip() {
    let mut simulator = tooltip_in_scrollable();
    let center = bounds(&mut simulator, "content").center();

    let _ = simulator.press_finger(center);

    for y in [2.0, -1.0, 3.0] {
        let _ = simulator.move_finger(center + Vector::new(0.0, y));
        redraw_after(&mut simulator, Duration::ZERO);
    }

    redraw_after(&mut simulator, Duration::from_secs(1));

    assert!(simulator.find("Tip").is_ok());
}

#[test]
fn swipe_over_tooltip_in_scrollable_does_not_show_it() {
    let mut simulator = tooltip_in_scrollable();
    let center = bounds(&mut simulator, "content").center();

    // Small steps: the content moves with the finger, within the slop
    let _ = simulator.press_finger(center);

    for step in 1..=10u8 {
        let _ = simulator.move_finger(center - Vector::new(0.0, 4.0 * f32::from(step)));
        redraw_after(&mut simulator, Duration::ZERO);
    }

    redraw_after(&mut simulator, Duration::from_secs(1));

    assert!(simulator.find("Tip").is_err());
}
