//! The default mobile layout: root content inside the safe area and above
//! the on-screen keyboard, and a focused field kept visible, with synthetic
//! insets.
use iced_runtime::window::SafeArea;
use iced_test::{Simulator, selector};
use iced_widget::core::widget::Id;
use iced_widget::core::widget::operation::{self, Operation, focusable};
use iced_widget::core::window::{self, Insets};
use iced_widget::core::{Event, Length, Padding, Rectangle, Settings, Size, Theme, Widget};
use iced_widget::{Renderer, column, scrollable, space, text_input};

use std::time::Instant;

const WINDOW: Size = Size::new(400.0, 800.0);

const NOTCH: Insets = Insets {
    safe_area: Padding {
        top: 47.0,
        right: 10.0,
        bottom: 34.0,
        left: 10.0,
    },
    keyboard: 0.0,
};

fn simulate<'a>(
    element: impl Widget<String, Theme, Renderer> + 'a,
) -> Simulator<'a, String, Theme, Renderer> {
    Simulator::with_size(Settings::default(), WINDOW, element)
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

fn screen<'a>() -> impl Widget<String, Theme, Renderer> + 'a {
    column![
        text_input("top", "").id("top").on_input(|value| value),
        space().height(Length::Fill),
        text_input("bottom", "")
            .id("bottom")
            .on_input(|value| value),
    ]
}

#[test]
fn content_stays_inside_the_safe_area() {
    let mut simulator = simulate(SafeArea::new(screen(), NOTCH.padding()));

    let top = bounds(&mut simulator, "top");
    let bottom = bounds(&mut simulator, "bottom");

    assert_eq!(top.y, 47.0);
    assert_eq!(top.x, 10.0);
    assert_eq!(top.width, 380.0);
    assert_eq!(bottom.y + bottom.height, WINDOW.height - 34.0);
}

#[test]
fn content_stays_above_the_keyboard() {
    let insets = Insets {
        keyboard: 300.0,
        ..NOTCH
    };

    let mut simulator = simulate(SafeArea::new(screen(), insets.padding()));

    let top = bounds(&mut simulator, "top");
    let bottom = bounds(&mut simulator, "bottom");

    assert_eq!(top.y, 47.0);
    assert_eq!(bottom.y + bottom.height, WINDOW.height - 300.0);
}

#[test]
fn zero_insets_keep_the_layout() {
    let mut plain = simulate(screen());
    let mut wrapped = simulate(SafeArea::new(screen(), Insets::ZERO.padding()));

    for id in ["top", "bottom"] {
        assert_eq!(bounds(&mut plain, id), bounds(&mut wrapped, id));
    }
}

const KEYBOARD: Insets = Insets {
    keyboard: 300.0,
    ..NOTCH
};

/// The window area clear of the insets, as the shell passes it.
fn viewport(insets: Insets) -> Rectangle {
    Rectangle::with_size(WINDOW).shrink(insets.padding())
}

/// Runs an operation to its end, as the shell does.
fn run<'a, M: 'a>(
    simulator: &mut Simulator<'a, M, Theme, Renderer>,
    operation: impl Operation + 'static,
) {
    let mut operation: Box<dyn Operation> = Box::new(operation);

    loop {
        simulator.operate(operation.as_mut());

        match operation.finish() {
            operation::Outcome::Chain(next) => operation = next,
            operation::Outcome::None | operation::Outcome::Some(()) => break,
        }
    }

    // Scrollables apply the new offset on the next frame.
    let _ = simulator.simulate([Event::Window(
        window::Event::RedrawRequested(Instant::now()),
    )]);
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

fn form<'a>(inner: bool) -> impl Widget<String, Theme, Renderer> + 'a {
    let field = text_input("field", "").id("field").on_input(|value| value);

    let content = if inner {
        column![
            space().height(300),
            scrollable(column![space().height(600), field, space().height(600)])
                .height(200)
                .smooth_scroll(false),
            space().height(800),
        ]
    } else {
        column![space().height(1000), field, space().height(600)]
    };

    scrollable(content)
        .id("form")
        .height(Length::Fill)
        .smooth_scroll(false)
}

/// Vertically: edge to edge, the field spans the full width.
fn assert_inside(bounds: Rectangle, viewport: Rectangle) {
    assert!(
        bounds.y >= viewport.y && bounds.y + bounds.height <= viewport.y + viewport.height,
        "{bounds:?} is not inside {viewport:?}"
    );
}

#[test]
fn focused_field_scrolls_above_the_keyboard() {
    let mut simulator = simulate(SafeArea::new(form(false), KEYBOARD.padding()));

    run(&mut simulator, focusable::focus(Id::new("field")));
    assert_eq!(visible_bounds(&mut simulator, "field"), None);

    run(
        &mut simulator,
        focusable::ensure_visible(viewport(KEYBOARD)),
    );

    let field = visible_bounds(&mut simulator, "field").expect("Field is visible");
    assert_inside(field, viewport(KEYBOARD));
}

#[test]
fn nested_scrollables_reveal_the_field() {
    let mut simulator = simulate(SafeArea::new(form(true), KEYBOARD.padding()));

    run(&mut simulator, focusable::focus(Id::new("field")));
    run(
        &mut simulator,
        focusable::ensure_visible(viewport(KEYBOARD)),
    );

    let field = visible_bounds(&mut simulator, "field").expect("Field is visible");
    assert_inside(field, viewport(KEYBOARD));
}

#[test]
fn edge_to_edge_reveals_the_field_above_the_keyboard() {
    let mut simulator = simulate(form(false));

    run(&mut simulator, focusable::focus(Id::new("field")));
    run(
        &mut simulator,
        focusable::ensure_visible(viewport(KEYBOARD)),
    );

    let field = visible_bounds(&mut simulator, "field").expect("Field is visible");
    assert_inside(field, viewport(KEYBOARD));
}

#[test]
fn nothing_scrolls_without_focus() {
    let mut simulator = simulate(SafeArea::new(form(false), KEYBOARD.padding()));

    run(
        &mut simulator,
        focusable::ensure_visible(viewport(KEYBOARD)),
    );

    assert_eq!(visible_bounds(&mut simulator, "field"), None);
}

#[test]
fn bottom_anchored_scrollables_reveal_the_field() {
    let field = text_input("field", "")
        .id("field")
        .on_input(|value: String| value);

    let form = scrollable(column![space().height(1000), field, space().height(600)])
        .anchor_bottom()
        .height(Length::Fill)
        .smooth_scroll(false);

    let mut simulator = simulate(SafeArea::new(form, KEYBOARD.padding()));

    run(&mut simulator, focusable::focus(Id::new("field")));
    assert_eq!(visible_bounds(&mut simulator, "field"), None);

    run(
        &mut simulator,
        focusable::ensure_visible(viewport(KEYBOARD)),
    );

    let field = visible_bounds(&mut simulator, "field").expect("Field is visible");
    assert_inside(field, viewport(KEYBOARD));
}
