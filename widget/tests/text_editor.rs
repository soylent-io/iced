//! Wheel handling of the `text_editor` widget.
use iced_test::Simulator;
use iced_widget::core::Theme;
use iced_widget::core::event;
use iced_widget::core::mouse::ScrollDelta;
use iced_widget::{Renderer, text_editor};

fn wheel(content: &text_editor::Content) -> event::Status {
    let editor = text_editor::<(), Theme, Renderer>(content)
        .height(100)
        .on_action(|_| ());

    let mut simulator = Simulator::new(editor);
    simulator.point_at((10.0, 10.0));

    simulator.scroll(ScrollDelta::Lines { x: 0.0, y: -1.0 })
}

#[test]
fn wheel_passes_when_content_fits() {
    let content = text_editor::Content::with_text("Hello\nworld");

    assert_eq!(wheel(&content), event::Status::Ignored);
}

#[test]
fn wheel_scrolls_overflowing_content() {
    let text = (0..50).map(|i| format!("Line {i}\n")).collect::<String>();
    let content = text_editor::Content::with_text(&text);

    assert_eq!(wheel(&content), event::Status::Captured);
}
