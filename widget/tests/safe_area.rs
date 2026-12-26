//! The default mobile layout: root content inside the safe area and above
//! the on-screen keyboard, with synthetic insets.
use iced_runtime::window::SafeArea;
use iced_test::{Simulator, selector};
use iced_widget::core::widget::Id;
use iced_widget::core::window::Insets;
use iced_widget::core::{Length, Padding, Rectangle, Settings, Size, Theme, Widget};
use iced_widget::{Renderer, column, space, text_input};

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
