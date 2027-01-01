//! Word selections made by a double-click.
use iced_test::simulator::click;
use iced_test::{Simulator, selector};
use iced_widget::core::text::Position;
use iced_widget::core::widget::Id;
use iced_widget::core::{Point, Rectangle, Theme, Vector, keyboard};
use iced_widget::text_editor::Content;
use iced_widget::{Renderer, text_editor, text_input};

fn bounds<'a, M: 'a>(
    simulator: &mut Simulator<'a, M, Theme, Renderer>,
    id: &'static str,
) -> Rectangle {
    simulator
        .find(selector::id(Id::new(id)))
        .expect("Find widget")
        .bounds()
}

/// Double-clicks the given point, selecting the word under it.
fn double_click<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>, position: Point) {
    simulator.point_at(position);
    let _ = simulator.simulate(click().chain(click()));
}

#[test]
fn editor_cursor_reports_word_selection() {
    let mut content = Content::with_text("hello world");

    let actions: Vec<_> = {
        let mut simulator = Simulator::new(
            text_editor(&content)
                .id("editor")
                .on_action(|action| action),
        );
        let bounds = bounds(&mut simulator, "editor");

        double_click(
            &mut simulator,
            bounds.position() + Vector::new(12.0, bounds.height / 2.0),
        );

        simulator.into_messages().collect()
    };

    for action in actions {
        content.perform(action);
    }

    let cursor = content.cursor();

    assert_eq!(content.selection().as_deref(), Some("hello"));
    assert_eq!(cursor.position, Position { line: 0, index: 5 });
    assert_eq!(cursor.selection, Some(Position { line: 0, index: 0 }));
}

#[test]
fn secure_word_selection_deletes_real_value() {
    let mut simulator = Simulator::new(
        text_input("placeholder", "hello")
            .id("input")
            .secure(true)
            .on_input(|value| value),
    );
    let bounds = bounds(&mut simulator, "input");

    double_click(&mut simulator, bounds.center());
    let _ = simulator.tap_key(keyboard::key::Named::Backspace);

    assert_eq!(simulator.into_messages().last().as_deref(), Some(""));
}
