//! Keyboard interaction of the text fields.
use iced_test::{Simulator, selector};
use iced_widget::core::widget::{Id, operation};
use iced_widget::core::{Theme, event, keyboard};
use iced_widget::text_editor::{self, Content};
use iced_widget::{Renderer, text_input};

fn is_focused<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>) -> bool {
    simulator.find(selector::is_focused()).is_ok()
}

#[test]
fn escape_unfocuses_text_input_and_passes_through() {
    let mut simulator: Simulator<'_, String, Theme, Renderer> =
        Simulator::new(text_input("", "hello").id("input").on_input(|value| value));

    simulator.operate(&mut operation::focusable::focus(Id::new("input")));
    assert!(is_focused(&mut simulator));

    assert_eq!(
        simulator.tap_key(keyboard::key::Named::Escape),
        event::Status::Ignored
    );
    assert!(!is_focused(&mut simulator));
}

#[test]
fn escape_unfocuses_text_editor_and_passes_through() {
    let content = Content::with_text("hello");

    let mut simulator: Simulator<'_, text_editor::Action, Theme, Renderer> = Simulator::new(
        iced_widget::text_editor(&content)
            .id("editor")
            .on_action(|action| action),
    );

    simulator.operate(&mut operation::focusable::focus(Id::new("editor")));
    assert!(is_focused(&mut simulator));

    assert_eq!(
        simulator.tap_key(keyboard::key::Named::Escape),
        event::Status::Ignored
    );
    assert!(!is_focused(&mut simulator));
}
