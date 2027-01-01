//! Touch flings, with a simulated clock.
use super::*;
use crate::core::shell;
use crate::core::window::RedrawRequest;
use crate::core::{Element, mouse::ScrollDelta};
use crate::{button, column, space, text_input};
use iced_runtime::user_interface::{self, UserInterface};

use std::cell::Cell;

thread_local! {
    /// The time returned by [`now`].
    pub(super) static CLOCK: Cell<Option<Instant>> = const { Cell::new(None) };
}

const FRAME: u64 = 16;

#[derive(Debug, Clone)]
enum Message {
    Scrolled(&'static str, Scroll),
    Pressed,
    Input,
}

type View = Element<'static, Message, Theme, ()>;

fn boxed(widget: impl Widget<Message, Theme, ()> + 'static) -> View {
    widget._boxed()
}

/// A 300x300 window.
struct Ui {
    raw: UserInterface<'static, Message, Theme, ()>,
    cursor: mouse::Cursor,
    now: Instant,
    messages: Vec<Message>,
    redraw_request: RedrawRequest,
}

impl Ui {
    const SIZE: Size = Size::new(300.0, 300.0);

    fn new(view: impl Widget<Message, Theme, ()> + 'static) -> Self {
        let mut ui = Self {
            raw: UserInterface::build(
                boxed(view),
                Self::SIZE,
                user_interface::Cache::default(),
                &mut (),
            ),
            cursor: mouse::Cursor::Unavailable,
            now: Instant::now(),
            messages: Vec::new(),
            redraw_request: RedrawRequest::Wait,
        };

        // Let it settle
        for _ in 0..2 {
            let _ = ui.frame(FRAME);
        }

        ui.messages.clear();
        ui
    }

    fn rebuild(self, view: impl Widget<Message, Theme, ()> + 'static) -> Self {
        Self {
            raw: UserInterface::build(boxed(view), Self::SIZE, self.raw.into_cache(), &mut ()),
            ..self
        }
    }

    fn send(&mut self, event: Event) {
        CLOCK.set(Some(self.now));

        let mut bus = shell::Bus::new();

        let (state, _) = self.raw.update(
            &window::Headless,
            &shell::Waker::noop(),
            &[event],
            self.cursor,
            &mut (),
            &mut bus,
        );

        self.messages
            .extend(bus.drain().map(|(message, _)| message));

        self.redraw_request = match state {
            user_interface::State::Updated { redraw_request, .. } => redraw_request,
            user_interface::State::Outdated => RedrawRequest::NextFrame,
        };
    }

    fn operate(&mut self, mut operation: impl Operation) {
        CLOCK.set(Some(self.now));
        self.raw.operate(&(), &mut operation);
    }

    fn wait(&mut self, milliseconds: u64) {
        self.now += Duration::from_millis(milliseconds);
    }

    /// Draws a frame after the given time, returning whether it requests
    /// another one.
    fn frame(&mut self, milliseconds: u64) -> bool {
        self.wait(milliseconds);
        self.send(Event::Window(window::Event::RedrawRequested(self.now)));

        self.redraw_request == RedrawRequest::NextFrame
    }

    /// Draws frames until none is requested, returning how long it took.
    fn settle(&mut self, frame: u64) -> u64 {
        let mut elapsed = 0;

        while self.frame(frame) {
            elapsed += frame;
            assert!(elapsed < 10_000, "must settle");
        }

        elapsed
    }

    fn touch(&mut self, event: impl Fn(touch::Finger, Point) -> touch::Event, position: Point) {
        self.finger(1, event, position);
    }

    fn finger(
        &mut self,
        id: u64,
        event: impl Fn(touch::Finger, Point) -> touch::Event,
        position: Point,
    ) {
        self.cursor = mouse::Cursor::Available(position);
        self.send(Event::Touch(event(touch::Finger(id), position)));
    }

    /// Drags a finger by `delta` in each of the given number of frames, without
    /// lifting it. Returns its position.
    fn drag(&mut self, from: Point, delta: Vector, frames: usize) -> Point {
        let mut position = from;
        self.touch(press, position);

        for _ in 0..frames {
            self.wait(FRAME);
            position += delta;
            self.touch(moved, position);
            let _ = self.frame(0);
        }

        position
    }

    fn lift(&mut self, position: Point) {
        self.touch(lifted, position);
        self.cursor = mouse::Cursor::Unavailable;
    }

    /// The velocity of a fling just after the lift, in pixels per second.
    fn fling_velocity(&mut self) -> f32 {
        // The first frame also covers the time before the lift
        let _ = self.frame(FRAME);
        let before = self.offset();
        let _ = self.frame(FRAME);

        (self.offset() - before) / (FRAME as f32 / 1000.0)
    }

    fn flick(&mut self, from: Point, delta: Vector) {
        let position = self.drag(from, delta, 4);
        self.wait(8);
        self.lift(position);
    }

    /// Turns the wheel by the given lines with the cursor over the list.
    fn wheel(&mut self, lines: f32) {
        self.wheel_both(0.0, lines);
    }
    /// Turns the wheel by the given lines on both axes.
    fn wheel_both(&mut self, x: f32, y: f32) {
        self.cursor = mouse::Cursor::Available(START);
        self.send(Event::Mouse(mouse::Event::WheelScrolled {
            delta: ScrollDelta::Lines { x, y },
        }));
    }

    /// The translation of the list, from the last frame.
    fn translation(&mut self) -> Vector {
        struct Read(Vector);

        impl Operation for Read {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn scrollable(
                &mut self,
                _id: Option<&widget::Id>,
                _bounds: Rectangle,
                _content: Size,
                translation: Vector,
                _state: &mut dyn operation::Scrollable,
            ) {
                self.0 = translation;
            }
        }

        let mut read = Read(Vector::ZERO);
        self.raw.operate(&(), &mut read);
        read.0
    }

    fn scrolls(&self, id: &str) -> Vec<Scroll> {
        self.messages
            .iter()
            .filter_map(|message| match message {
                Message::Scrolled(source, scroll) if *source == id => Some(*scroll),
                _ => None,
            })
            .collect()
    }

    fn offset_of(&self, id: &str) -> Vector {
        let AbsoluteOffset { x, y } = self
            .scrolls(id)
            .last()
            .map(|scroll| scroll.viewport.absolute_offset())
            .unwrap_or_default();

        Vector::new(x, y)
    }

    fn offset(&self) -> f32 {
        self.offset_of("list").y
    }

    fn presses(&self) -> usize {
        self.messages
            .iter()
            .filter(|message| matches!(message, Message::Pressed))
            .count()
    }
}

fn press(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerPressed {
        id,
        position,
        time: None,
    }
}

fn moved(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerMoved {
        id,
        position,
        time: None,
    }
}

fn lifted(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerLifted {
        id,
        position,
        time: None,
    }
}

fn lost(id: touch::Finger, position: Point) -> touch::Event {
    touch::Event::FingerLost {
        id,
        position,
        time: None,
    }
}

/// `event`, sampled by the system at `time`.
fn at(
    time: Instant,
    event: fn(touch::Finger, Point) -> touch::Event,
) -> impl Fn(touch::Finger, Point) -> touch::Event {
    move |id, position| {
        let mut event = event(id, position);

        let (touch::Event::FingerPressed { time: at, .. }
        | touch::Event::FingerMoved { time: at, .. }
        | touch::Event::FingerLifted { time: at, .. }
        | touch::Event::FingerLost { time: at, .. }) = &mut event;

        *at = Some(time);
        event
    }
}

fn scroll(
    id: &'static str,
    content: impl Widget<Message, Theme, ()> + 'static,
) -> Scrollable<'static, Message, View, Theme> {
    Scrollable::new(boxed(content))
        .id(id)
        .width(300)
        .height(300)
        .on_scroll(move |scroll| Message::Scrolled(id, scroll))
}

fn list(height: u32) -> View {
    boxed(scroll("list", space().width(300).height(height)))
}

/// A list covered by a button.
fn buttons() -> View {
    boxed(scroll(
        "list",
        button(space().width(300).height(20_000)).on_press(Message::Pressed),
    ))
}

const START: Point = Point::new(150.0, 200.0);

/// 1250 pixels per second upwards
const FLICK: Vector = Vector::new(0.0, -20.0);

/// The distance a fling at `velocity` goes until it stops.
fn flung(velocity: f32) -> f32 {
    FLING_TIME_CONSTANT * (velocity - FLING_STOP_VELOCITY)
}

/// Whether the offset stays the same for a while.
fn is_still(ui: &mut Ui) -> bool {
    let offset = ui.offset();

    for _ in 0..5 {
        let _ = ui.frame(FRAME);
    }

    ui.offset() == offset
}

#[test]
fn fling_goes_on_and_decelerates() {
    let mut ui = Ui::new(list(20_000));
    ui.flick(START, FLICK);

    assert_eq!(ui.offset(), 80.0);
    assert_eq!(ui.redraw_request, RedrawRequest::NextFrame);

    let mut offsets = vec![ui.offset()];
    for _ in 0..20 {
        assert!(ui.frame(FRAME));
        offsets.push(ui.offset());
    }

    let steps: Vec<_> = offsets.windows(2).map(|pair| pair[1] - pair[0]).collect();

    // The first frame also covers the 8 ms before the lift
    assert!((steps[0] - 1250.0 * 0.024).abs() < 1.0, "{steps:?}");

    for pair in steps[1..].windows(2) {
        let decay = pair[1] / pair[0];
        assert!((decay - 0.998_f32.powi(16)).abs() < 0.002, "{steps:?}");
    }

    // The distance of an exponential decay from 1250 to 20 pixels per second
    let elapsed = 20 * FRAME + ui.settle(FRAME);
    let expected = 80.0 + flung(1250.0);
    assert!((ui.offset() - expected).abs() < 1.0, "{}", ui.offset());
    assert!((2000..2100).contains(&elapsed), "{elapsed}");
}

#[test]
fn fling_is_independent_of_the_frame_rate() {
    let ends: Vec<_> = [4, 8, 16, 33, 250]
        .into_iter()
        .map(|frame| {
            let mut ui = Ui::new(list(20_000));
            ui.flick(START, FLICK);
            let _ = ui.settle(frame);
            ui.offset()
        })
        .collect();

    assert!(
        ends.iter().all(|end| (end - ends[0]).abs() < 0.1),
        "{ends:?}"
    );
}

#[test]
fn fling_requests_no_redraws_after_it_stops() {
    let mut ui = Ui::new(list(20_000));
    ui.flick(START, FLICK);
    let _ = ui.settle(FRAME);

    ui.messages.clear();

    for _ in 0..5 {
        assert!(!ui.frame(FRAME));
        assert_eq!(ui.redraw_request, RedrawRequest::Wait);
    }

    assert!(ui.messages.is_empty());
}

#[test]
fn fling_notifies_each_frame_as_touch() {
    let mut ui = Ui::new(list(20_000));
    ui.flick(START, FLICK);
    ui.messages.clear();

    for _ in 0..10 {
        let _ = ui.frame(FRAME);
    }

    let scrolls = ui.scrolls("list");
    assert_eq!(scrolls.len(), 10);
    assert!(scrolls.iter().all(|scroll| scroll.source == Source::Touch));
}

#[test]
fn rested_finger_does_not_fling() {
    let mut ui = Ui::new(list(20_000));

    let position = ui.drag(START, FLICK, 4);

    // Android repeats the position
    for _ in 0..7 {
        ui.wait(10);
        ui.touch(moved, position);
    }

    ui.lift(position);
    assert!(is_still(&mut ui));
    assert_eq!(ui.offset(), 80.0);
}

#[test]
fn velocity_is_the_recent_one() {
    let mut ui = Ui::new(list(20_000));

    // Fast at first, then too slow to fling
    let mut position = ui.drag(START, FLICK, 4);
    for _ in 0..6 {
        ui.wait(FRAME);
        position.y -= 0.5;
        ui.touch(moved, position);
    }

    ui.lift(position);
    assert!(is_still(&mut ui));
}

#[test]
fn slow_frames_still_fling() {
    let mut ui = Ui::new(list(20_000));
    let mut position = START;
    ui.touch(press, position);

    for _ in 0..3 {
        ui.wait(55);
        position.y -= 50.0;
        ui.touch(moved, position);
    }

    ui.wait(55);
    ui.lift(position);
    assert!(!is_still(&mut ui));
}

#[test]
fn single_slow_frame_flings_unless_the_finger_rested() {
    for (distance, flings) in [(100.0, true), (8.0, false)] {
        let mut ui = Ui::new(list(20_000));
        let near = START - Vector::new(0.0, 20.0);
        ui.touch(press, START);
        ui.touch(moved, near);
        ui.wait(100);
        let end = near - Vector::new(0.0, distance);
        ui.touch(moved, end);
        ui.lift(end);
        assert_eq!(is_still(&mut ui), !flings, "{distance} px");
    }
}

#[test]
fn velocity_is_clamped() {
    let mut ui = Ui::new(list(100_000));
    ui.flick(START, Vector::new(0.0, -1000.0));
    let start = ui.offset();
    let _ = ui.settle(FRAME);

    assert!((ui.offset() - start - flung(8000.0)).abs() < 2.0);
}

#[test]
fn events_handled_at_once_do_not_fling() {
    let mut ui = Ui::new(list(20_000));
    ui.touch(press, START);
    ui.touch(moved, START + FLICK);
    ui.lift(START + FLICK);

    assert!(is_still(&mut ui));
}

/// A flick like [`Ui::flick`], whose moves and lift the system sampled a
/// frame apart but delivers at once, `handled` milliseconds after the press,
/// with the cursor of the last one, like a shell does.
/// The lift is sampled `lifted` milliseconds after the last move.
fn batched_flick(lifted: u64, handled: u64) -> Ui {
    let mut ui = Ui::new(list(20_000));
    let pressed = ui.now;
    let time = |milliseconds| pressed + Duration::from_millis(milliseconds);
    let finger = touch::Finger(1);

    ui.touch(at(pressed, press), START);
    ui.wait(handled);

    let end = START + FLICK * 4.0;
    ui.cursor = mouse::Cursor::Available(end);

    let mut position = START;

    for i in 1..=4 {
        position += FLICK;
        ui.send(Event::Touch(at(time(i * FRAME), moved)(finger, position)));
    }

    ui.send(Event::Touch(at(time(4 * FRAME + lifted), self::lifted)(
        finger, end,
    )));
    ui.cursor = mouse::Cursor::Unavailable;
    ui
}

#[test]
fn batched_moves_fling_at_the_velocity_of_their_times() {
    let mut flicked = Ui::new(list(20_000));
    flicked.flick(START, FLICK);
    let expected = flicked.fling_velocity();

    let velocity = batched_flick(8, 4 * FRAME + 8).fling_velocity();

    assert!(expected > 1000.0, "{expected}");
    assert!(
        (velocity / expected - 1.0).abs() < 0.05,
        "{velocity} {expected}"
    );
}

#[test]
fn fling_follows_a_scaled_float() {
    let mut flicked = Ui::new(list(20_000));
    flicked.flick(START, FLICK);
    let expected = flicked.fling_velocity();

    let mut ui = Ui::new(boxed(crate::float(list(20_000)).scale(2.0)));
    ui.flick(START, FLICK);
    let velocity = ui.fling_velocity();

    assert!(
        (velocity * 2.0 / expected - 1.0).abs() < 0.05,
        "{velocity} {expected}"
    );
}

#[test]
fn batched_moves_with_a_rest_before_the_lift_do_not_fling() {
    let rest = FLING_REST.as_millis() as u64 + 20;
    let mut ui = batched_flick(rest, 4 * FRAME + rest);

    assert!(is_still(&mut ui));
}

#[test]
fn a_lift_handled_late_flings_by_its_time() {
    let mut ui = batched_flick(8, 200);

    assert!(!is_still(&mut ui));
}

#[test]
fn lost_finger_does_not_fling() {
    let mut ui = Ui::new(list(20_000));
    let position = ui.drag(START, FLICK, 4);
    ui.touch(lost, position);

    assert!(is_still(&mut ui));
    assert_eq!(ui.offset(), 80.0);
}

#[test]
fn other_finger_on_a_button_does_not_fling_nor_scroll() {
    let mut ui = Ui::new(buttons());
    let position = ui.drag(START, FLICK, 4);

    ui.wait(8);
    ui.finger(2, press, Point::new(10.0, 10.0));
    ui.finger(2, moved, Point::new(10.0, 60.0));
    let _ = ui.frame(FRAME);
    assert_eq!(ui.offset(), 80.0);

    ui.finger(2, lifted, Point::new(10.0, 60.0));
    assert!(is_still(&mut ui));

    // The first finger still scrolls
    ui.touch(moved, position + FLICK);
    let _ = ui.frame(0);
    assert_eq!(ui.offset(), 100.0);
}

#[test]
fn other_finger_on_plain_content_does_not_scroll() {
    let mut ui = Ui::new(list(20_000));
    let position = ui.drag(START, FLICK, 4);
    let other = Point::new(10.0, 200.0);

    ui.finger(2, press, other);
    ui.finger(2, moved, other + FLICK);
    let _ = ui.frame(FRAME);
    assert_eq!(ui.offset(), 80.0);

    ui.finger(2, lifted, other + FLICK);
    ui.touch(moved, position + FLICK);
    let _ = ui.frame(0);
    assert_eq!(ui.offset(), 100.0);
}

#[test]
fn tap_stops_a_fling_and_does_nothing_else() {
    let mut ui = Ui::new(buttons());
    ui.flick(START, FLICK);
    assert!(ui.frame(FRAME) && ui.frame(FRAME));
    let offset = ui.offset();

    // A tap within the slop
    ui.touch(press, START);
    ui.wait(FRAME);
    ui.touch(moved, START + Vector::new(0.0, -5.0));
    let _ = ui.frame(FRAME);
    ui.lift(START + Vector::new(0.0, -5.0));

    assert!(is_still(&mut ui));
    assert_eq!(ui.offset(), offset);
    assert_eq!(ui.presses(), 0);

    // The next one presses
    ui.touch(press, START);
    ui.lift(START);
    assert_eq!(ui.presses(), 1);
}

#[test]
fn drag_after_stopping_a_fling_scrolls_and_flings() {
    let mut ui = Ui::new(buttons());
    ui.flick(START, FLICK);
    assert!(ui.frame(FRAME));
    let offset = ui.offset();

    let position = ui.drag(START, FLICK, 4);
    assert_eq!(ui.offset(), offset + 80.0);

    ui.lift(position);
    assert!(!is_still(&mut ui));
    assert_eq!(ui.presses(), 0);
}

#[test]
fn drag_started_on_a_button_flings() {
    let mut ui = Ui::new(buttons());
    ui.flick(START, FLICK);

    assert!(!is_still(&mut ui));
    assert_eq!(ui.presses(), 0);
}

#[test]
fn fling_stops_at_the_edges() {
    let mut ui = Ui::new(list(500));
    ui.flick(START, FLICK);
    let elapsed = ui.settle(FRAME);

    assert_eq!(ui.offset(), 200.0);
    assert!(elapsed < 300, "{elapsed}");

    // Nowhere to go: no fling, so a tap is not lost to it
    ui.flick(START, FLICK);
    assert_ne!(ui.redraw_request, RedrawRequest::NextFrame);

    ui.flick(Point::new(150.0, 50.0), -FLICK);
    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset(), 0.0);
}

#[test]
fn fling_follows_the_anchor() {
    let mut ui = Ui::new(scroll("list", space().width(300).height(20_000)).anchor_bottom());
    ui.flick(Point::new(150.0, 50.0), -FLICK);
    let start = ui.offset();
    let _ = ui.settle(FRAME);

    assert_eq!(start, 80.0);
    assert!((ui.offset() - 80.0 - flung(1250.0)).abs() < 1.0);
}

#[test]
fn fling_moves_each_axis() {
    let mut ui = Ui::new(scroll("list", space().width(400).height(20_000)).direction(
        Direction::Both {
            vertical: Scrollbar::default(),
            horizontal: Scrollbar::default(),
        },
    ));

    ui.flick(START, Vector::new(-10.0, -20.0));
    let _ = ui.settle(FRAME);

    // The horizontal axis reaches its edge, the vertical one goes on
    let offset = ui.offset_of("list");
    assert_eq!(offset.x, 100.0);
    assert!((offset.y - 80.0 - flung(1250.0)).abs() < 1.0);
}

#[test]
fn other_scrolling_cancels_a_fling() {
    fn flinging() -> Ui {
        let mut ui = Ui::new(list(20_000));
        ui.flick(START, FLICK);
        assert!(ui.frame(FRAME));
        ui
    }

    let to = |y| AbsoluteOffset {
        x: None,
        y: Some(y),
    };

    for animation in [Animation::Instant, Animation::Smooth] {
        let mut ui = flinging();
        ui.operate(operation::scrollable::scroll_to(
            "list".into(),
            to(5000.0),
            animation,
        ));
        let _ = ui.settle(FRAME);
        assert_eq!(ui.offset(), 5000.0, "scroll_to {animation:?}");

        let mut ui = flinging();
        ui.operate(operation::scrollable::snap_to(
            "list".into(),
            RelativeOffset {
                x: None,
                y: Some(1.0),
            },
            animation,
        ));
        let _ = ui.settle(FRAME);
        assert_eq!(ui.offset(), 19_700.0, "snap_to {animation:?}");

        let mut ui = flinging();
        let offset = ui.offset();
        ui.operate(operation::scrollable::scroll_by(
            "list".into(),
            AbsoluteOffset { x: 0.0, y: 100.0 },
            animation,
        ));
        let _ = ui.settle(FRAME);
        assert!(
            (ui.offset() - offset - 100.0).abs() < 0.01,
            "scroll_by {animation:?}"
        );
    }

    for (delta, distance) in [
        (ScrollDelta::Pixels { x: 0.0, y: -30.0 }, 30.0),
        (ScrollDelta::Lines { x: 0.0, y: -1.0 }, 120.0),
    ] {
        let mut ui = flinging();
        let offset = ui.offset();
        ui.cursor = mouse::Cursor::Available(START);
        ui.send(Event::Mouse(mouse::Event::WheelScrolled { delta }));
        let _ = ui.settle(FRAME);
        assert!((ui.offset() - offset - distance).abs() < 0.01, "{delta:?}");
    }

    // The scroller
    let mut ui = flinging();
    let grab = Point::new(295.0, 2.0);
    ui.cursor = mouse::Cursor::Available(grab);
    ui.send(Event::Mouse(mouse::Event::ButtonPressed(
        mouse::Button::Left,
    )));
    assert!(is_still(&mut ui), "scrollbar");
}

#[test]
fn revealing_the_focused_field_cancels_a_fling() {
    let mut ui = Ui::new(scroll(
        "list",
        column![
            space().height(1000),
            text_input("", "").id("field").on_input(|_| Message::Input),
            space().height(20_000),
        ],
    ));

    ui.operate(operation::focusable::focus("field".into()));
    ui.flick(START, FLICK);
    assert!(ui.frame(FRAME));

    CLOCK.set(Some(ui.now));
    let mut next: Option<Box<dyn Operation>> = Some(Box::new(
        operation::focusable::ensure_visible(Rectangle::with_size(Ui::SIZE)),
    ));

    while let Some(mut operation) = next.take() {
        ui.raw.operate(&(), operation.as_mut());

        if let operation::Outcome::Chain(chained) = operation.finish() {
            next = Some(chained);
        }
    }

    let _ = ui.settle(FRAME);
    let offset = ui.offset();
    assert!((700.0..=1000.0).contains(&offset), "{offset}");
    assert!(is_still(&mut ui));
}

#[test]
fn fling_stays_within_new_content() {
    let mut ui = Ui::new(list(20_000));
    ui.flick(START, FLICK);
    assert!(ui.frame(FRAME));

    let mut ui = ui.rebuild(list(350));
    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset(), 50.0);

    // It does not come back when the content grows again
    let mut ui = ui.rebuild(list(20_000));
    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset(), 50.0);
}

#[test]
fn fling_does_not_reach_another_scrollable() {
    let mut ui = Ui::new(list(20_000));
    ui.flick(START, FLICK);
    assert!(ui.frame(FRAME));
    ui.messages.clear();

    let mut ui = ui.rebuild(scroll("other", space().width(300).height(20_000)));
    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset_of("other"), Vector::ZERO);
}

/// A horizontal list of buttons, 100 pixels tall, on top of a vertical list.
fn nested() -> View {
    let carousel = Scrollable::new(
        button(space().width(20_000).height(100))
            .on_press(Message::Pressed)
            .padding(0),
    )
    .id("carousel")
    .horizontal()
    .width(300)
    .height(100)
    .on_scroll(|scroll| Message::Scrolled("carousel", scroll));

    boxed(scroll(
        "list",
        column![carousel, space().width(300).height(20_000)],
    ))
}

#[test]
fn nested_scrollables_fling_on_their_own() {
    let inside = Point::new(150.0, 80.0);

    let mut ui = Ui::new(nested());
    ui.flick(inside, Vector::new(-20.0, 0.0));
    let _ = ui.settle(FRAME);
    assert!((ui.offset_of("carousel").x - 80.0 - flung(1250.0)).abs() < 1.0);
    assert_eq!(ui.offset(), 0.0);

    let mut ui = Ui::new(nested());
    ui.flick(inside, FLICK);
    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset_of("carousel").x, 0.0);
    assert!((ui.offset() - 80.0 - flung(1250.0)).abs() < 1.0);
}

#[test]
fn touch_stops_the_fling_of_an_inner_scrollable() {
    let inside = Point::new(150.0, 80.0);

    let mut ui = Ui::new(nested());
    ui.flick(inside, Vector::new(-20.0, 0.0));
    assert!(ui.frame(FRAME));
    let x = ui.offset_of("carousel").x;

    ui.touch(press, inside);
    ui.lift(inside);
    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset_of("carousel").x, x);
    assert_eq!(ui.presses(), 0);

    // The outer one follows a drag that stops the inner one
    ui.flick(inside, Vector::new(-20.0, 0.0));
    assert!(ui.frame(FRAME));
    let _ = ui.drag(inside, FLICK, 4);
    assert_eq!(ui.offset(), 80.0);
}

#[test]
fn inner_scrollable_follows_a_finger_that_leaves_the_outer_one() {
    let mut ui = Ui::new(column![
        scroll(
            "list",
            scroll("inner", space().width(300).height(20_000)).height(150)
        )
        .height(150),
        space().height(150),
    ]);

    let from = Point::new(150.0, 100.0);
    ui.touch(press, from);
    ui.wait(FRAME);
    ui.touch(moved, from + Vector::new(0.0, 100.0));
    ui.wait(FRAME);
    ui.touch(moved, from + Vector::new(0.0, 60.0));
    let _ = ui.frame(FRAME);

    assert_eq!(ui.offset_of("inner").y, 40.0);
}

#[test]
fn mouse_does_not_fling() {
    let mut ui = Ui::new(list(20_000));
    let button = mouse::Button::Left;

    ui.cursor = mouse::Cursor::Available(START);
    ui.send(Event::Mouse(mouse::Event::ButtonPressed(button)));

    for step in 1..5 {
        ui.wait(FRAME);
        let position = START + FLICK * step as f32;
        ui.cursor = mouse::Cursor::Available(position);
        ui.send(Event::Mouse(mouse::Event::CursorMoved { position }));
    }

    ui.send(Event::Mouse(mouse::Event::ButtonReleased(button)));
    assert!(is_still(&mut ui));
    assert_eq!(ui.offset(), 0.0);
}

/// The distance of a wheel notch.
const NOTCH: f32 = WHEEL_PX_PER_LINE;

/// The end of a 20 000 px list.
const END: f32 = 20_000.0 - Ui::SIZE.height;

#[test]
fn jumping_keeps_the_rest_of_a_smooth_scroll() {
    let jumps: [(&dyn Fn(&mut Ui), f32); 2] = [
        (
            &|ui| {
                ui.operate(operation::scrollable::scroll_to(
                    "list".into(),
                    AbsoluteOffset {
                        x: None,
                        y: Some(5000.0),
                    },
                    Animation::Instant,
                ));
            },
            5000.0,
        ),
        (
            &|ui| {
                ui.operate(operation::scrollable::snap_to(
                    "list".into(),
                    RelativeOffset {
                        x: None,
                        y: Some(0.5),
                    },
                    Animation::Instant,
                ));
            },
            (20_000.0 - Ui::SIZE.height) / 2.0,
        ),
    ];

    for (jump, to) in jumps {
        let mut ui = Ui::new(list(20_000));
        ui.wheel(-1.0);
        assert!(ui.frame(FRAME));

        let scrolled = ui.offset();
        jump(&mut ui);
        let _ = ui.settle(FRAME);

        assert!((ui.offset() - (to + NOTCH - scrolled)).abs() < 0.01, "{to}");
    }

    let mut ui = Ui::new(list(20_000));
    ui.wheel(-1.0);
    assert!(ui.frame(FRAME));
    ui.operate(operation::scrollable::scroll_by(
        "list".into(),
        AbsoluteOffset { x: 0.0, y: 1000.0 },
        Animation::Instant,
    ));
    let _ = ui.settle(FRAME);

    assert!((ui.offset() - (1000.0 + NOTCH)).abs() < 0.01, "scroll_by");
}

/// A list after a downward wheel notch has started to scroll.
fn notched() -> Ui {
    let mut ui = Ui::new(list(20_000));
    ui.wheel(-1.0);
    assert!(ui.frame(FRAME));
    ui
}

#[test]
fn a_snap_during_a_smooth_scroll_stays_snapped() {
    let mut ui = notched();
    ui.operate(operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        },
        Animation::Instant,
    ));
    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset(), END);

    // The content grows; the list follows its end
    let mut ui = ui.rebuild(list(30_000));
    let _ = ui.settle(FRAME);
    ui.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Pixels { x: 0.0, y: 0.0 },
    }));
    assert_eq!(ui.offset(), 29_700.0);
}

#[test]
fn a_jump_to_the_end_during_a_smooth_scroll_stays_there() {
    let mut ui = notched();
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: None,
            y: Some(END),
        },
        Animation::Instant,
    ));

    ui.messages.clear();
    let _ = ui.settle(FRAME);

    for scroll in ui.scrolls("list") {
        assert!(scroll.viewport.absolute_offset().y >= END - 0.01);
    }
}

#[test]
fn a_smooth_scroll_moved_by_a_jump_is_still_the_wheel() {
    let mut ui = notched();
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: None,
            y: Some(5000.0),
        },
        Animation::Instant,
    ));

    ui.messages.clear();
    let _ = ui.settle(FRAME);

    let scrolls = ui.scrolls("list");
    assert!(!scrolls.is_empty());
    assert!(scrolls.iter().all(|scroll| scroll.source == Source::Wheel));
}

#[test]
fn a_jump_stops_a_programmatic_smooth_scroll() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: None,
            y: Some(5000.0),
        },
        Animation::Smooth,
    ));
    assert!(ui.frame(FRAME));
    assert!(ui.frame(FRAME));

    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: None,
            y: Some(0.0),
        },
        Animation::Instant,
    ));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset(), 0.0);
}

#[test]
fn a_jump_to_the_start_stops_a_smooth_scroll_up() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: None,
            y: Some(1000.0),
        },
        Animation::Instant,
    ));
    ui.wheel(1.0);
    assert!(ui.frame(FRAME));

    ui.operate(operation::scrollable::scroll_by(
        "list".into(),
        AbsoluteOffset { x: 0.0, y: -5000.0 },
        Animation::Instant,
    ));
    ui.messages.clear();
    let _ = ui.settle(FRAME);

    for scroll in ui.scrolls("list") {
        assert!(scroll.viewport.absolute_offset().y >= 0.0);
    }
    assert!(ui.offset() <= 0.01);
}

#[test]
fn following_the_end_keeps_a_notch_up() {
    let mut ui = notched_up_at_the_end();
    assert!(ui.frame(FRAME));
    let scrolled = END - ui.offset();

    // A chunk arrives before the app sees the user scroll
    ui.operate(to_end());
    let _ = ui.settle(FRAME);

    assert!((ui.offset() - (END - NOTCH + scrolled)).abs() < 0.01);
}

fn to_end() -> impl Operation {
    operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        },
        Animation::Instant,
    )
}

/// A list at its end, after a notch up.
fn notched_up_at_the_end() -> Ui {
    let mut ui = Ui::new(list(20_000));
    ui.operate(to_end());
    let _ = ui.settle(FRAME);

    ui.messages.clear();
    ui.wheel(1.0);
    ui
}

#[test]
fn a_notch_is_reported_before_it_moves() {
    let ui = notched_up_at_the_end();

    let scrolls = ui.scrolls("list");
    let [scroll] = scrolls.as_slice() else {
        panic!("one notification: {scrolls:?}");
    };

    assert_eq!(scroll.source, Source::Wheel);
    assert_eq!(scroll.viewport.absolute_offset().y, END);
    assert_eq!(
        scroll.target.map(|target| target.destination.y),
        Some(19_580.0)
    );
}

#[test]
fn an_app_following_the_end_keeps_a_notch_up() {
    let mut ui = notched_up_at_the_end();

    // The app snaps to the end on every chunk until it sees the user scroll
    let mut is_following = true;

    for _ in 0..30 {
        is_following &= ui
            .scrolls("list")
            .iter()
            .all(|scroll| scroll.source != Source::Wheel);

        if is_following {
            ui.operate(to_end());
        }

        let _ = ui.frame(FRAME);
    }

    assert_eq!(ui.offset(), 19_580.0);
}

#[test]
fn a_snap_after_the_content_grew_keeps_the_notch() {
    let ui = notched_up_at_the_end();

    // A chunk grows the list before the next frame, and the app snaps
    let mut ui = ui.rebuild(list(21_000));
    ui.operate(to_end());
    let _ = ui.settle(FRAME);

    assert!((ui.offset() - (20_700.0 - NOTCH)).abs() < 0.01);
}

#[test]
fn a_jump_drops_what_is_left_of_a_programmatic_scroll() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: None,
            y: Some(5000.0),
        },
        Animation::Smooth,
    ));
    assert!(ui.frame(FRAME));

    // The user nudges the wheel, then the app jumps to the top
    ui.wheel(-1.0);
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: None,
            y: Some(0.0),
        },
        Animation::Instant,
    ));
    let _ = ui.settle(FRAME);

    assert!(ui.offset() <= NOTCH, "{}", ui.offset());
}

fn stop() -> impl Operation {
    operation::scrollable::stop("list".into())
}

fn scroll_to(y: f32, animation: Animation) -> impl Operation {
    operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: None,
            y: Some(y),
        },
        animation,
    )
}

#[test]
fn a_notch_after_a_cancelled_one_is_reported() {
    let mut ui = notched_up_at_the_end();

    // A pixel delta that does not move cancels the notch
    ui.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Pixels { x: 0.0, y: 0.0 },
    }));
    assert_eq!(ui.offset(), END);

    ui.messages.clear();
    ui.wheel(1.0);

    assert!(reports_the_wheel(&ui), "{:?}", ui.scrolls("list"));
}

#[test]
fn a_jump_in_place_after_a_second_notch_keeps_its_destination() {
    let mut ui = notched();
    ui.wheel(-1.0);

    let offset = ui.offset();
    ui.operate(scroll_to(offset, Animation::Instant));
    let _ = ui.settle(FRAME);

    assert!((ui.offset() - 2.0 * NOTCH).abs() < 0.01, "{}", ui.offset());
}

#[test]
fn a_smooth_scroll_to_the_same_destination_keeps_the_wheel() {
    let mut ui = notched();
    ui.operate(scroll_to(NOTCH, Animation::Smooth));
    let scrolled = ui.offset();

    ui.operate(scroll_to(5000.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    assert!(
        (ui.offset() - (5000.0 + NOTCH - scrolled)).abs() < 0.01,
        "{}",
        ui.offset()
    );
}

#[test]
fn two_jumps_in_a_frame_keep_one_notch() {
    let mut ui = notched();
    let scrolled = ui.offset();

    ui.operate(scroll_to(5000.0, Animation::Instant));
    ui.operate(scroll_to(6000.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    assert!(
        (ui.offset() - (6000.0 + NOTCH - scrolled)).abs() < 0.01,
        "{}",
        ui.offset()
    );
}

/// Whether the last notifications report the wheel.
fn reports_the_wheel(ui: &Ui) -> bool {
    ui.scrolls("list")
        .iter()
        .any(|scroll| scroll.source == Source::Wheel && scroll.target.is_some())
}

#[test]
fn a_notch_after_a_run_undone_in_place_is_reported() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(5000.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    // A notch down and back up before any frame: nothing to animate
    ui.wheel(-1.0);
    ui.wheel(1.0);

    ui.messages.clear();
    ui.wheel(1.0);

    assert!(reports_the_wheel(&ui), "{:?}", ui.scrolls("list"));
}

#[test]
fn a_notch_taking_over_a_smooth_scroll_is_reported() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(5000.0, Animation::Smooth));
    assert!(ui.frame(FRAME));

    ui.messages.clear();
    ui.wheel(1.0);

    assert!(reports_the_wheel(&ui), "{:?}", ui.scrolls("list"));
}

#[test]
fn a_notch_at_the_end_keeps_a_smooth_snap_following() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        },
        Animation::Smooth,
    ));
    assert!(ui.frame(FRAME));

    // A notch down from the end changes nothing; the list grows
    ui.wheel(-1.0);
    let mut ui = ui.rebuild(list(21_000));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset(), 20_700.0);
}

#[test]
fn growing_after_a_run_undone_in_place_is_not_the_wheel() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(5000.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    ui.wheel(-1.0);
    ui.wheel(1.0);

    ui.messages.clear();
    let mut ui = ui.rebuild(list(21_000));
    let _ = ui.settle(FRAME);

    assert!(
        ui.scrolls("list")
            .iter()
            .all(|scroll| scroll.source != Source::Wheel),
        "{:?}",
        ui.scrolls("list")
    );
}

#[test]
fn a_notch_that_changes_nothing_is_not_reported() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        },
        Animation::Smooth,
    ));
    assert!(ui.frame(FRAME));

    ui.messages.clear();
    ui.wheel(-1.0);
    let _ = ui.settle(FRAME);

    assert!(
        ui.scrolls("list")
            .iter()
            .all(|scroll| scroll.source != Source::Wheel),
        "{:?}",
        ui.scrolls("list")
    );
}

#[test]
fn a_smooth_snap_onto_a_notch_takes_it_over() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(END - 200.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    // A notch clamped at the end, then the app snaps there
    ui.wheel(-2.0);
    ui.operate(operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        },
        Animation::Smooth,
    ));

    ui.messages.clear();
    assert!(ui.frame(FRAME));

    assert!(
        ui.scrolls("list")
            .iter()
            .all(|scroll| scroll.source == Source::Operation),
        "{:?}",
        ui.scrolls("list")
    );
}

#[test]
fn an_app_echoing_the_offset_keeps_one_notch() {
    let mut ui = notched();

    // The app scrolls to every offset it is told about
    for _ in 0..60 {
        let offset = ui.offset();
        ui.operate(scroll_to(offset, Animation::Instant));
        let _ = ui.frame(FRAME);
    }

    assert!((ui.offset() - NOTCH).abs() < 0.01, "{}", ui.offset());
}

#[test]
fn a_notch_up_follows_the_end_as_the_list_grows() {
    let ui = notched_up_at_the_end();

    let mut ui = ui.rebuild(list(21_000));
    ui.messages.clear();
    assert!(ui.frame(FRAME));

    let destination = ui
        .scrolls("list")
        .last()
        .and_then(|scroll| scroll.target)
        .map(|target| target.destination.y);
    assert_eq!(destination, Some(END + 1000.0 - NOTCH));

    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset(), END + 1000.0 - NOTCH);
}

#[test]
fn a_snap_after_a_drawn_frame_and_growth_keeps_the_notch() {
    let mut ui = notched_up_at_the_end();
    assert!(ui.frame(FRAME));
    let scrolled = END - ui.offset();

    let mut ui = ui.rebuild(list(21_000));
    ui.operate(to_end());
    let _ = ui.settle(FRAME);

    let expected = END + 1000.0 - NOTCH + scrolled;
    assert!(
        (ui.offset() - expected).abs() < 0.01,
        "{} != {expected}",
        ui.offset()
    );
}

#[test]
fn a_smooth_snap_over_a_notch_past_the_end_does_not_go_back() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(END - 200.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    // A notch down, then the app jumps close to the end
    ui.wheel(-1.0);
    assert!(ui.frame(FRAME));
    ui.operate(scroll_to(END - 50.0, Animation::Instant));

    for _ in 0..4 {
        let _ = ui.frame(FRAME);
    }

    let before = ui.offset();
    ui.operate(operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        },
        Animation::Smooth,
    ));
    let _ = ui.frame(FRAME);

    assert!(ui.offset() >= before - 0.01, "{} < {before}", ui.offset());
}

#[test]
fn a_jump_leaving_a_notch_past_the_end_stops_it() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(END - 200.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    ui.wheel(-1.0);
    assert!(ui.frame(FRAME));
    ui.operate(to_end());

    assert!(!ui.frame(FRAME));
    assert_eq!(ui.offset(), END);
}

#[test]
fn a_snap_near_the_end_of_a_notch_keeps_following() {
    let mut ui = notched_up_at_the_end();

    // Deep in the notch's ease-out, the app snaps to the end
    loop {
        assert!(ui.frame(FRAME), "no frame with less than half a pixel left");

        if NOTCH - (END - ui.offset()) < 0.5 {
            break;
        }
    }
    ui.operate(to_end());
    let _ = ui.settle(FRAME);

    let mut ui = ui.rebuild(list(21_000));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset(), END + 1000.0);
}

#[test]
fn a_second_notch_keeps_the_velocity() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(1234.5, Animation::Instant));
    let _ = ui.settle(FRAME);

    ui.wheel(-1.0);

    for _ in 0..3 {
        assert!(ui.frame(FRAME));
    }

    let before = ui.offset();
    assert!(ui.frame(FRAME));
    let moved = ui.offset() - before;

    ui.wheel(-1.0);
    let before = ui.offset();
    assert!(ui.frame(FRAME));

    assert!(
        ui.offset() - before > moved * 0.5,
        "{} vs {moved}",
        ui.offset() - before
    );
}

#[test]
fn a_tilt_notch_does_not_stop_a_vertical_fling() {
    let mut ui = Ui::new(list(20_000));
    ui.flick(START, Vector::new(0.0, -200.0));
    assert!(ui.frame(FRAME));

    ui.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Lines { x: 1.0, y: 0.0 },
    }));
    let before = ui.offset();
    let _ = ui.frame(FRAME);

    assert!(ui.offset() > before, "{} <= {before}", ui.offset());
}

#[test]
fn a_jump_after_a_stop_drops_the_notch() {
    let mut ui = notched();
    ui.operate(stop());
    ui.operate(scroll_to(500.0, Animation::Instant));

    assert_eq!(ui.settle(FRAME), 0);
    assert_eq!(ui.offset(), 500.0);
}

#[test]
fn a_stop_ends_a_notch_where_it_was_drawn() {
    let mut ui = notched();
    let drawn = ui.translation();
    ui.operate(stop());

    assert_eq!(ui.settle(FRAME), 0);
    assert_eq!(ui.translation(), drawn);
}

#[test]
fn a_stop_less_than_half_a_pixel_short_of_a_snap_keeps_it() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(END - 0.4, Animation::Instant));
    let _ = ui.settle(FRAME);

    // The app snaps smoothly, then stops short of the end; the list grows
    ui.operate(operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        },
        Animation::Smooth,
    ));
    assert!(ui.frame(FRAME));
    assert!(ui.offset() < END);
    ui.operate(stop());
    let mut ui = ui.rebuild(list(21_000));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset(), 20_700.0);
}

/// The velocity of the fling after a second flick that lands once the first
/// fling went for the given frames.
fn second_flick(frames: usize, second: Vector) -> f32 {
    let mut ui = Ui::new(list(200_000));
    // Far from the edges, which would stop a fling
    ui.operate(scroll_to(100_000.0, Animation::Instant));
    ui.flick(START, FLICK);

    for _ in 0..frames {
        let _ = ui.frame(FRAME);
    }

    ui.flick(START, second);
    ui.fling_velocity()
}

#[test]
fn flicks_the_same_way_add_up() {
    let first = second_flick(1_000, FLICK);
    let second = second_flick(2, FLICK);

    assert!(second > first * 1.6, "{second} vs {first}");
}

#[test]
fn a_flick_the_other_way_carries_nothing() {
    let back = Vector::new(0.0, -FLICK.y);
    let alone = second_flick(1_000, back);
    let after = second_flick(2, back);

    assert!((after - alone).abs() < 1.0, "{after} vs {alone}");
}

#[test]
fn flicks_add_up_to_a_limit() {
    let mut ui = Ui::new(list(2_000_000));

    for _ in 0..20 {
        ui.flick(START, Vector::new(0.0, -200.0));
    }

    let velocity = ui.fling_velocity();

    // Measured a frame or two after the start
    assert!(velocity <= FLING_MAX_CARRIED_VELOCITY, "{velocity}");
    assert!(velocity > 0.9 * FLING_MAX_CARRIED_VELOCITY, "{velocity}");
}

/// The velocity of the fling after a finger stops a fling, then, after
/// `before` runs and `hold` passes, flicks by `delta` each frame.
fn caught_and_flicked(hold: u64, delta: Vector, before: impl FnOnce(&mut Ui)) -> f32 {
    let mut ui = caught_and_flicked_in(list(200_000), hold, delta, before);
    ui.fling_velocity()
}

/// The [`Ui`] of [`caught_and_flicked`] with the given view, right after the
/// lift.
fn caught_and_flicked_in(view: View, hold: u64, delta: Vector, before: impl FnOnce(&mut Ui)) -> Ui {
    let mut ui = Ui::new(view);
    // Far from the edges, which would stop a fling
    ui.operate(scroll_to(100_000.0, Animation::Instant));
    ui.flick(START, FLICK);
    let _ = ui.frame(FRAME);

    ui.touch(press, START);
    before(&mut ui);
    ui.wait(hold);

    let mut position = START;

    for _ in 0..4 {
        ui.wait(FRAME);
        position += delta;
        ui.touch(moved, position);
        let _ = ui.frame(0);
    }

    ui.wait(8);
    ui.lift(position);
    ui
}

/// The velocity of a fling from a flick by `delta` each frame, alone.
fn flicked(delta: Vector) -> f32 {
    let mut ui = Ui::new(list(200_000));
    ui.operate(scroll_to(100_000.0, Animation::Instant));
    ui.flick(START, delta);
    ui.fling_velocity()
}

#[test]
fn a_caught_flick_adds_up() {
    let caught = caught_and_flicked(0, FLICK, |_| {});

    assert!(caught > flicked(FLICK) * 1.5, "{caught}");
}

#[test]
fn a_held_or_slow_flick_carries_nothing() {
    let held = caught_and_flicked(400, FLICK, |_| {});
    assert!((held - flicked(FLICK)).abs() < 1.0, "{held}");

    let slow = Vector::new(0.0, -3.0);
    let nudged = caught_and_flicked(0, slow, |_| {});
    assert!((nudged - flicked(slow)).abs() < 1.0, "{nudged}");
}

#[test]
fn a_jump_before_the_flick_carries_nothing() {
    let after = caught_and_flicked(0, FLICK, |ui| {
        ui.operate(scroll_to(50_000.0, Animation::Instant));
    });

    assert!((after - flicked(FLICK)).abs() < 1.0, "{after}");
}

#[test]
fn a_flick_after_a_tap_stop_carries_nothing() {
    let mut ui = Ui::new(list(200_000));
    ui.operate(scroll_to(100_000.0, Animation::Instant));
    ui.flick(START, FLICK);
    let _ = ui.frame(FRAME);

    ui.touch(press, START);
    ui.lift(START);
    ui.flick(START, FLICK);
    let after = ui.fling_velocity();

    assert!((after - flicked(FLICK)).abs() < 1.0, "{after}");
}

#[test]
fn a_second_finger_keeps_the_carry() {
    let with_second = caught_and_flicked(0, FLICK, |ui| {
        ui.finger(2, press, Point::new(50.0, 50.0));
        ui.finger(2, lifted, Point::new(50.0, 50.0));
    });

    assert!(with_second > flicked(FLICK) * 1.5, "{with_second}");
}

#[test]
fn a_jump_that_moves_nothing_keeps_a_fling() {
    let mut ui = Ui::new(list(200_000));
    ui.operate(scroll_to(100_000.0, Animation::Instant));
    ui.flick(START, FLICK);
    let _ = ui.frame(FRAME);

    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset { x: None, y: None },
        Animation::Instant,
    ));

    assert!(!is_still(&mut ui));
}

#[test]
fn a_stop_stops_a_fling() {
    let mut ui = Ui::new(list(200_000));
    ui.operate(scroll_to(100_000.0, Animation::Instant));
    ui.flick(START, FLICK);
    let _ = ui.frame(FRAME);

    ui.operate(stop());

    assert!(is_still(&mut ui));
}

#[test]
fn a_jump_that_moves_nothing_stops_a_smooth_scroll() {
    let mut ui = Ui::new(list(200_000));
    ui.operate(scroll_to(100_000.0, Animation::Smooth));
    let _ = ui.frame(FRAME);
    let stopped = ui.offset();

    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset { x: None, y: None },
        Animation::Instant,
    ));

    assert!(is_still(&mut ui));
    assert_eq!(ui.offset(), stopped);
    assert!(stopped < 100_000.0);
}

#[test]
fn a_jump_that_moves_nothing_keeps_a_notch() {
    let mut ui = notched();
    let before = ui.offset();

    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset { x: None, y: None },
        Animation::Instant,
    ));

    assert!(!is_still(&mut ui));
    assert!(ui.offset() > before);
}

fn scroll_by(y: f32, animation: Animation) -> impl Operation {
    operation::scrollable::scroll_by("list".into(), AbsoluteOffset { x: 0.0, y }, animation)
}

#[test]
fn a_jump_keeps_the_rest_of_a_smooth_scroll_by() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_by(NOTCH, Animation::Smooth));
    assert!(ui.frame(FRAME));
    let scrolled = ui.offset();

    ui.operate(scroll_to(5000.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    assert!(
        (ui.offset() - (5000.0 + NOTCH - scrolled)).abs() < 0.01,
        "{}",
        ui.offset()
    );
}

#[test]
fn a_jump_that_moves_nothing_keeps_a_smooth_scroll_by() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_by(NOTCH, Animation::Smooth));
    assert!(ui.frame(FRAME));

    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset { x: None, y: None },
        Animation::Instant,
    ));
    let _ = ui.settle(FRAME);

    assert!((ui.offset() - NOTCH).abs() < 0.01, "{}", ui.offset());
}

#[test]
fn a_jump_in_place_keeps_a_fling() {
    let mut ui = Ui::new(list(200_000));
    ui.operate(scroll_to(100_000.0, Animation::Instant));
    ui.flick(START, FLICK);
    let _ = ui.frame(FRAME);

    let offset = ui.offset();
    ui.operate(scroll_to(offset, Animation::Instant));

    assert!(!is_still(&mut ui));
}

#[test]
fn an_app_echoing_a_drag_keeps_the_carry() {
    // The app scrolls to every offset it is told about, moving nothing
    let echoing = boxed(
        Scrollable::new(boxed(space().width(300).height(200_000)))
            .id("list")
            .width(300)
            .height(300)
            .on_scroll(|scroll: Scroll| {
                Action::<Message>::ScrollTo(
                    AbsoluteOffset {
                        x: None,
                        y: Some(scroll.viewport.absolute_offset().y),
                    },
                    Animation::Instant,
                )
            }),
    );

    let mut ui = caught_and_flicked_in(echoing, 0, FLICK, |_| {});
    let _ = ui.frame(FRAME);
    let before = ui.translation().y;
    let _ = ui.frame(FRAME);
    let velocity = (ui.translation().y - before) / (FRAME as f32 / 1000.0);

    assert!(velocity > flicked(FLICK) * 1.5, "{velocity}");
}

/// A list that scrolls both ways.
fn grid(width: u32, height: u32) -> View {
    boxed(
        scroll("list", space().width(width).height(height)).direction(Direction::Both {
            vertical: Scrollbar::default(),
            horizontal: Scrollbar::default(),
        }),
    )
}

#[test]
fn a_jump_across_a_drag_keeps_the_carry() {
    let mut ui = caught_and_flicked_in(grid(2_000, 200_000), 0, FLICK, |ui| {
        ui.operate(operation::scrollable::scroll_to(
            "list".into(),
            AbsoluteOffset {
                x: Some(500.0),
                y: None,
            },
            Animation::Instant,
        ));
    });

    assert!(ui.fling_velocity() > flicked(FLICK) * 1.5);
}

/// Snaps the list to the end of its horizontal axis.
fn to_right_end() -> impl Operation {
    operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: Some(1.0),
            y: None,
        },
        Animation::Instant,
    )
}

#[test]
fn a_vertical_scroll_keeps_a_horizontal_snap() {
    let mut ui = Ui::new(grid(1_000, 20_000));
    ui.operate(to_right_end());
    let _ = ui.settle(FRAME);

    ui.cursor = mouse::Cursor::Available(START);
    ui.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Pixels { x: 0.0, y: -50.0 },
    }));

    let mut ui = ui.rebuild(grid(2_000, 20_000));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset_of("list"), Vector::new(1_700.0, 50.0));
}

#[test]
fn a_run_undone_in_place_is_reported_as_ended() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(5000.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    ui.wheel(-1.0);
    ui.wheel(1.0);
    let _ = ui.settle(FRAME);

    let scrolls = ui.scrolls("list");
    let last = scrolls.last().expect("notified");
    assert_eq!(last.target, None, "{scrolls:?}");
    assert_eq!(last.viewport.absolute_offset().y, 5000.0);
}

#[test]
fn a_smooth_snap_on_one_axis_keeps_the_other_gliding() {
    let mut ui = Ui::new(grid(20_000, 20_000));
    ui.wheel_both(-1.0, -1.0);
    assert!(ui.frame(FRAME));

    ui.operate(operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: None,
            y: Some(0.5),
        },
        Animation::Smooth,
    ));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset_of("list"), Vector::new(NOTCH, END / 2.0));
}

#[test]
fn a_notch_that_changes_nothing_during_a_smooth_snap_reaches_the_outer_list() {
    let mut ui = Ui::new(scroll(
        "list",
        column![
            scroll("inner", space().width(300).height(20_000)).height(150),
            space().width(300).height(20_000),
        ],
    ));
    ui.operate(operation::scrollable::snap_to(
        "inner".into(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        },
        Animation::Smooth,
    ));
    assert!(ui.frame(FRAME));
    assert!(ui.frame(FRAME));

    // Down, where the inner list is heading already
    ui.cursor = mouse::Cursor::Available(Point::new(150.0, 50.0));
    ui.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Lines { x: 0.0, y: -1.0 },
    }));

    assert!(reports_the_wheel(&ui), "{:?}", ui.scrolls("list"));
}

#[test]
fn a_jump_at_the_end_of_a_notch_keeps_a_carried_snap() {
    let mut ui = Ui::new(grid(1_000, 20_000));
    ui.wheel(-1.0);
    assert!(ui.frame(FRAME));

    // Carried by the notch
    ui.operate(to_right_end());

    loop {
        assert!(ui.frame(FRAME), "no frame with less than half a pixel left");

        if NOTCH - ui.offset() < 0.5 {
            break;
        }
    }

    ui.operate(scroll_to(5000.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    let mut ui = ui.rebuild(grid(2_000, 20_000));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset_of("list").x, 1_700.0);
}

#[test]
fn a_jump_across_a_nearly_done_notch_keeps_a_carried_snap() {
    let ui = notched_up_at_the_end();
    let mut ui = ui.rebuild(grid(1_000, 20_000));

    // Deep in the notch's ease-out, the app snaps to the end
    loop {
        assert!(ui.frame(FRAME), "no frame with less than half a pixel left");

        if NOTCH - (END - ui.offset()) < 0.5 {
            break;
        }
    }
    ui.operate(to_end());

    // Then it jumps across
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: Some(100.0),
            y: None,
        },
        Animation::Instant,
    ));
    let _ = ui.settle(FRAME);

    let mut ui = ui.rebuild(grid(1_000, 21_000));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset_of("list"), Vector::new(100.0, END + 1000.0));
}

#[test]
fn a_notch_past_a_shrunk_end_moves_on_at_once() {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(1000.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    ui.wheel(1.0);
    assert!(ui.frame(FRAME));

    // The end moves above the notch, which still heads below it
    let mut ui = ui.rebuild(list(1_250));
    assert!(ui.frame(FRAME));
    let first = ui.offset();
    assert!(ui.frame(FRAME));

    assert!(ui.offset() < first, "{} >= {first}", ui.offset());

    let _ = ui.settle(FRAME);
    assert_eq!(ui.offset(), 1000.0 - NOTCH);
}

/// How far the list moves along each axis in one frame.
fn frame_step(ui: &mut Ui) -> Vector {
    let before = ui.offset_of("list");
    assert!(ui.frame(FRAME));

    ui.offset_of("list") - before
}

#[test]
fn a_notch_across_keeps_the_velocity_of_the_other_axis() {
    let mut ui = Ui::new(grid(20_000, 20_000));
    ui.wheel_both(0.0, -1.0);

    for _ in 0..3 {
        assert!(ui.frame(FRAME));
    }

    let before = frame_step(&mut ui).y;

    ui.wheel_both(-1.0, 0.0);
    let after = frame_step(&mut ui).y;

    assert!(after > before * 0.5, "{after} vs {before}");
}

#[test]
fn a_notch_across_starts_from_rest() {
    let mut ui = Ui::new(grid(20_000, 20_000));
    ui.wheel_both(-1.0, 0.0);
    let alone = frame_step(&mut ui).x;

    let mut ui = Ui::new(grid(20_000, 20_000));
    ui.wheel_both(0.0, -3.0);

    for _ in 0..3 {
        assert!(ui.frame(FRAME));
    }

    ui.wheel_both(-1.0, 0.0);
    let across = frame_step(&mut ui).x;

    // From rest, if a little quicker in the shorter segment of the run
    assert!(across < alone * 2.0, "{across} vs {alone}");
}

/// A list scrolled quickly up to its top, a few frames before it gets there.
fn rushing_to_the_top() -> Ui {
    let mut ui = Ui::new(list(20_000));
    ui.operate(scroll_to(500.0, Animation::Instant));
    let _ = ui.settle(FRAME);

    ui.wheel(5.0);

    while ui.offset() > 40.0 {
        assert!(ui.frame(FRAME));
    }

    ui
}

#[test]
fn a_notch_right_after_a_frame_goes_on_from_it() {
    let mut ui = rushing_to_the_top();
    let drawn = ui.offset();

    ui.wheel(-1.0);
    assert!(ui.frame(FRAME));

    assert!(
        (ui.offset() - drawn).abs() < 40.0,
        "{} vs {drawn}",
        ui.offset()
    );
}

#[test]
fn a_notch_back_near_the_top_does_not_stall_there() {
    let mut ui = rushing_to_the_top();

    ui.wheel(-1.0);
    ui.messages.clear();
    let _ = ui.settle(FRAME);

    let offsets: Vec<f32> = ui
        .scrolls("list")
        .iter()
        .map(|scroll| scroll.viewport.absolute_offset().y)
        .collect();

    // It turns back short of the top, instead of waiting there
    assert!(offsets.iter().all(|&offset| offset > 0.0), "{offsets:?}");
    assert_eq!(offsets.last(), Some(&NOTCH));
}

/// Content of a fixed size, whatever the limits.
struct Oversized(Size);

impl widget::Meta for Oversized {}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Oversized {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.0.width), Length::Fixed(self.0.height))
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, _limits: &layout::Limits) {
        tree.size = self.0;
    }

    fn draw(
        &self,
        _tree: &Tree,
        _renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        _layout: Layout,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
    }
}

/// A vertical list wider than the window.
fn wide_list(smooth: bool) -> View {
    boxed(scroll("list", Oversized(Size::new(1_000.0, 20_000.0))).smooth_scroll(smooth))
}

#[test]
fn a_scroll_across_a_vertical_list_moves_nothing() {
    let deltas = [
        (ScrollDelta::Pixels { x: -50.0, y: 0.0 }, true),
        (ScrollDelta::Lines { x: -1.0, y: 0.0 }, false),
    ];

    for (delta, smooth) in deltas {
        let mut ui = Ui::new(wide_list(smooth));
        ui.operate(scroll_to(100.0, Animation::Instant));
        let _ = ui.settle(FRAME);

        ui.cursor = mouse::Cursor::Available(START);
        ui.send(Event::Mouse(mouse::Event::WheelScrolled { delta }));
        let _ = ui.settle(FRAME);

        assert_eq!(ui.offset_of("list"), Vector::new(0.0, 100.0), "{delta:?}");
    }
}

#[test]
fn a_pixel_scroll_across_does_not_stop_a_fling() {
    let mut ui = Ui::new(wide_list(true));
    ui.flick(START, Vector::new(0.0, -200.0));
    assert!(ui.frame(FRAME));

    ui.cursor = mouse::Cursor::Available(START);
    ui.send(Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Pixels { x: -50.0, y: 0.0 },
    }));
    let before = ui.offset();
    let _ = ui.frame(FRAME);

    assert!(ui.offset() > before, "{} <= {before}", ui.offset());
}

#[test]
fn a_notch_on_both_axes_settles_on_both() {
    let mut ui = Ui::new(grid(20_000, 20_000));
    ui.wheel_both(-1.0, -1.0);
    assert!(reports_the_wheel(&ui));

    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset_of("list"), Vector::new(NOTCH, NOTCH));
}

#[test]
fn a_jump_on_one_axis_keeps_the_notch_of_the_other() {
    let mut ui = Ui::new(grid(20_000, 20_000));
    ui.wheel_both(-1.0, -1.0);
    assert!(ui.frame(FRAME));
    let scrolled = ui.offset_of("list");

    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: Some(5000.0),
            y: None,
        },
        Animation::Instant,
    ));
    let _ = ui.settle(FRAME);

    let offset = ui.offset_of("list");
    assert!(
        (offset.x - (5000.0 + NOTCH - scrolled.x)).abs() < 0.01,
        "{offset:?}"
    );
    assert_eq!(offset.y, NOTCH);
}

#[test]
fn a_jump_on_one_axis_after_a_stop_keeps_the_other_still() {
    let mut ui = Ui::new(grid(20_000, 20_000));
    ui.wheel_both(-1.0, -1.0);
    assert!(ui.frame(FRAME));
    let scrolled = ui.offset_of("list");

    ui.operate(stop());
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: Some(500.0),
            y: None,
        },
        Animation::Instant,
    ));

    assert_eq!(ui.settle(FRAME), 0);
    assert_eq!(ui.offset_of("list"), Vector::new(500.0, scrolled.y));
}

#[test]
fn a_jump_on_one_axis_stops_the_fling_only_there() {
    let mut ui = Ui::new(grid(200_000, 200_000));
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: Some(100_000.0),
            y: Some(100_000.0),
        },
        Animation::Instant,
    ));
    ui.flick(START, Vector::new(-20.0, -20.0));
    assert!(ui.frame(FRAME));

    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: Some(50_000.0),
            y: None,
        },
        Animation::Instant,
    ));
    assert!(ui.frame(FRAME));

    let moved = frame_step(&mut ui);
    assert_eq!(moved.x, 0.0);
    assert!(moved.y > 0.0, "{moved:?}");
}

#[test]
fn a_smooth_scroll_to_on_both_axes_keeps_one_through_a_notch_on_the_other() {
    let mut ui = Ui::new(grid(20_000, 20_000));
    ui.operate(operation::scrollable::scroll_to(
        "list".into(),
        AbsoluteOffset {
            x: Some(1000.0),
            y: Some(1000.0),
        },
        Animation::Smooth,
    ));
    assert!(ui.frame(FRAME));

    ui.wheel_both(0.0, -1.0);
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset_of("list"), Vector::new(1000.0, 1000.0 + NOTCH));
}

#[test]
fn snaps_on_both_axes_follow_both_ends() {
    let mut ui = Ui::new(grid(1_000, 1_000));
    ui.operate(operation::scrollable::snap_to(
        "list".into(),
        RelativeOffset {
            x: Some(1.0),
            y: Some(1.0),
        },
        Animation::Instant,
    ));
    let _ = ui.settle(FRAME);

    let mut ui = ui.rebuild(grid(2_000, 3_000));
    let _ = ui.settle(FRAME);

    assert_eq!(ui.offset_of("list"), Vector::new(1_700.0, 2_700.0));
}

#[test]
fn other_finger_tapping_a_button_does_not_press_it() {
    let mut ui = Ui::new(buttons());
    let position = ui.drag(START, FLICK, 4);

    ui.finger(2, press, Point::new(10.0, 10.0));
    ui.finger(2, lifted, Point::new(10.0, 10.0));
    assert_eq!(ui.presses(), 0);

    // The first finger still scrolls
    ui.touch(moved, position + FLICK);
    let _ = ui.frame(0);
    assert_eq!(ui.offset(), 100.0);
}

#[test]
fn other_finger_does_not_scroll_an_outer_list() {
    let mut ui = Ui::new(scroll(
        "list",
        column![
            scroll("inner", space().width(300).height(20_000)).height(150),
            space().width(300).height(20_000),
        ],
    ));
    let inside = Point::new(150.0, 100.0);
    let position = ui.drag(inside, Vector::new(0.0, -10.0), 4);

    // Another finger lands on the inner list, then the first one lifts
    let other = Point::new(50.0, 100.0);
    ui.finger(2, press, other);
    ui.lift(position);

    for step in 1..=4 {
        ui.wait(FRAME);
        ui.finger(2, moved, other + Vector::new(0.0, -20.0 * step as f32));
        let _ = ui.frame(0);
    }

    // It takes the inner scroll over
    assert_eq!(ui.offset(), 0.0);
    assert_eq!(ui.offset_of("inner").y, 120.0);
}

#[test]
fn a_finger_that_lifted_unseen_does_not_take_the_scroll_over() {
    let mut ui = Ui::new(buttons());
    let position = ui.drag(START, FLICK, 4);

    // Its lift is never seen
    ui.finger(2, press, Point::new(10.0, 10.0));
    ui.lift(position);
    let _ = ui.settle(FRAME);

    ui.finger(3, press, Point::new(10.0, 10.0));
    ui.finger(3, lifted, Point::new(10.0, 10.0));
    assert_eq!(ui.presses(), 1);
}
