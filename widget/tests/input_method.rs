//! The text input method API of `text_input` and `text_editor`: surrounding
//! text, purposes and `DeleteSurrounding`.
use iced_test::{Simulator, selector};
use iced_widget::core::input_method::{self, InputMethod, Purpose};
use iced_widget::core::widget::{Id, operation};
use iced_widget::core::{Event, Point, Rectangle, Theme, keyboard};
use iced_widget::text_editor::{self, Content};
use iced_widget::{Renderer, text_input};

fn bounds<'a, M: 'a>(
    simulator: &mut Simulator<'a, M, Theme, Renderer>,
    id: &'static str,
) -> Rectangle {
    simulator
        .find(selector::id(Id::new(id)))
        .expect("Find widget")
        .bounds()
}

/// The purpose and surrounding text of the enabled input method.
fn enabled<'a, M>(
    simulator: &'a Simulator<'_, M, Theme, Renderer>,
) -> (&'a Purpose, &'a Option<input_method::Surrounding>) {
    let InputMethod::Enabled {
        purpose,
        surrounding,
        ..
    } = simulator.input_method()
    else {
        panic!("input method is disabled");
    };

    (purpose, surrounding)
}

const INPUT: &str = "input";

fn input(value: &str) -> text_input::TextInput<'_, String> {
    text_input("placeholder", value)
        .id(INPUT)
        .on_input(|value| value)
}

/// The right end of a field, past its last character.
fn end(bounds: Rectangle) -> Point {
    Point::new(bounds.x + bounds.width - 2.0, bounds.center_y())
}

#[test]
fn delete_surrounding_edits_text_input() {
    let mut simulator = Simulator::new(input("hello"));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(end(bounds));
    let _ = simulator.simulate([Event::InputMethod(input_method::Event::DeleteSurrounding {
        before: 2,
        after: 0,
    })]);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("hel"));
}

#[test]
fn delete_surrounding_counts_bytes_of_secure_value() {
    let mut simulator = Simulator::new(input("hello").secure(true));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(end(bounds));
    let _ = simulator.simulate([Event::InputMethod(input_method::Event::DeleteSurrounding {
        before: 2,
        after: 0,
    })]);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("hel"));
}

#[test]
fn delete_surrounding_deletes_whole_characters() {
    let mut simulator = Simulator::new(input("日本"));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(end(bounds));
    let _ = simulator.simulate([Event::InputMethod(input_method::Event::DeleteSurrounding {
        before: 3,
        after: 0,
    })]);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("日"));
}

#[test]
fn delete_surrounding_keeps_selection() {
    let mut content = Content::<Renderer>::with_text("ab日本cd");

    // Select "日本"
    content.perform(text_editor::Action::Move(text_editor::Motion::Right));
    content.perform(text_editor::Action::Move(text_editor::Motion::Right));
    content.perform(text_editor::Action::Select(text_editor::Motion::Right));
    content.perform(text_editor::Action::Select(text_editor::Motion::Right));

    let actions: Vec<text_editor::Action> = {
        let mut simulator: Simulator<'_, _, Theme, Renderer> = Simulator::new(
            iced_widget::text_editor(&content)
                .id("editor")
                .on_action(|action| action),
        );

        simulator.operate(&mut operation::focusable::focus(Id::new("editor")));

        let _ = simulator.simulate([Event::InputMethod(input_method::Event::DeleteSurrounding {
            before: 1,
            after: 1,
        })]);

        simulator.into_messages().collect()
    };

    for action in actions {
        content.perform(action);
    }

    assert_eq!(content.text(), "a日本d");
}

#[test]
fn input_method_reports_surrounding_and_purpose() {
    let mut simulator = Simulator::new(input("hello").purpose(Purpose::Number));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(end(bounds));
    simulator.draw(&Theme::Light);

    let (purpose, surrounding) = enabled(&simulator);

    assert_eq!(*purpose, Purpose::Number);
    assert_eq!(
        surrounding.as_ref(),
        Some(&input_method::Surrounding {
            text: "hello".to_owned(),
            selection: 5..5,
        })
    );
}

#[test]
fn secure_input_method_hides_surrounding() {
    let mut simulator = Simulator::new(input("secret").secure(true).purpose(Purpose::Email));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(end(bounds));
    simulator.draw(&Theme::Light);

    let (purpose, surrounding) = enabled(&simulator);

    assert_eq!(*purpose, Purpose::Secure);
    assert_eq!(surrounding, &None);
}

#[test]
fn long_selection_has_no_surrounding() {
    let long = "a".repeat(input_method::Surrounding::MAX_LEN + 1);
    let mut simulator = Simulator::new(input(&long));
    let bounds = bounds(&mut simulator, INPUT);

    let _ = simulator.tap(end(bounds));
    simulator.operate(&mut operation::text_input::select_all(Id::new(INPUT)));
    simulator.draw(&Theme::Light);

    assert_eq!(enabled(&simulator).1, &None);
}

/// Double-clicks the center of a field, selecting the word under it.
fn double_click<'a, M: 'a>(simulator: &mut Simulator<'a, M, Theme, Renderer>, bounds: Rectangle) {
    simulator.point_at(bounds.center());
    let _ = simulator.simulate(iced_test::simulator::click().chain(iced_test::simulator::click()));
}

#[test]
fn secure_word_selection_deletes_real_value() {
    let mut simulator = Simulator::new(input("hello").secure(true));
    let bounds = bounds(&mut simulator, INPUT);

    double_click(&mut simulator, bounds);
    let _ = simulator.tap_key(keyboard::key::Named::Backspace);

    assert_eq!(simulator.into_messages().last().as_deref(), Some(""));
}

#[test]
fn secure_word_selection_is_replaced_by_commit() {
    let mut simulator = Simulator::new(input("hello").secure(true));
    let bounds = bounds(&mut simulator, INPUT);

    double_click(&mut simulator, bounds);
    let _ = simulator.simulate([Event::InputMethod(input_method::Event::Commit(
        "new".to_owned(),
    ))]);

    assert_eq!(simulator.into_messages().last().as_deref(), Some("new"));
}

#[test]
fn word_selection_is_surrounding_selection() {
    let mut simulator = Simulator::new(input("hello"));
    let bounds = bounds(&mut simulator, INPUT);

    double_click(&mut simulator, bounds);
    simulator.draw(&Theme::Light);

    let surrounding = enabled(&simulator).1.as_ref().expect("surrounding text");

    assert_eq!(surrounding.selection, 0..5);
}
