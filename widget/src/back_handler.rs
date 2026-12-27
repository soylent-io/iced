//! Turn a press of the Back key into a message.
//!
//! On Android, a Back press that no widget captures does what Back does in
//! any other app: it leaves the app, or goes back to the previous activity.
//! Wrap a view in a [`BackHandler`] to use Back in the app instead, for
//! example to go up a level of navigation.
//!
//! An open [`PickList`] and the widgets inside the [`BackHandler`] take Back
//! first.
//!
//! [`PickList`]: crate::PickList
//!
//! # Example
//! ```no_run
//! # mod iced { pub mod widget { pub use iced_widget::*; } pub use iced_widget::Renderer; pub use iced_widget::core::*; }
//! # use iced::widget::Widget;
//! use iced::widget::{back_handler, text};
//!
//! struct State {
//!     screens: Vec<String>,
//! }
//!
//! #[derive(Clone)]
//! enum Message {
//!     Up,
//! }
//!
//! fn view(state: &State) -> impl Widget<Message> + '_ {
//!     // On the first screen, Back leaves the app.
//!     back_handler(text(state.screens.last().unwrap()))
//!         .on_back_maybe((state.screens.len() > 1).then_some(Message::Up))
//! }
//! ```
use crate::core::keyboard;
use crate::core::layout;
use crate::core::mouse;
use crate::core::overlay;
use crate::core::renderer;
use crate::core::widget::tree::{self, Tree};
use crate::core::widget::{self, Operation, Widget};
use crate::core::{Element, Event, Layout, Length, Rectangle, Shell, Size, Vector};

/// A widget that turns a press of the Back key into a message.
///
/// See the [module docs](self).
pub struct BackHandler<W, Message> {
    content: W,
    on_back: Option<Message>,
}

impl<W, Message> BackHandler<W, Message> {
    /// Creates a new [`BackHandler`] that lets Back pass.
    pub fn new(content: W) -> Self {
        Self {
            content,
            on_back: None,
        }
    }

    /// Sets the message to produce on a press of Back, and captures it.
    pub fn on_back(self, on_back: Message) -> Self {
        self.on_back_maybe(Some(on_back))
    }

    /// Sets the message to produce on a press of Back, if `Some`.
    ///
    /// With `None`, Back passes.
    pub fn on_back_maybe(mut self, on_back: Option<Message>) -> Self {
        self.on_back = on_back;
        self
    }
}

impl<W, Message> widget::Meta for BackHandler<W, Message> {}

impl<W, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for BackHandler<W, Message>
where
    W: Widget<Message, Theme, Renderer>,
    Message: Clone,
{
    fn tag(&self) -> tree::Tag {
        self.content.tag()
    }

    fn state(&self) -> tree::State {
        self.content.state()
    }

    fn diff(&mut self, tree: &mut Tree) {
        self.content.diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        self.content.layout(tree, renderer, limits);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .operate(tree, layout, viewport, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content
            .update(tree, event, layout, cursor, renderer, shell, viewport);

        if shell.is_event_captured() {
            return;
        }

        if let Some(on_back) = &self.on_back
            && let Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::BrowserBack),
                repeat,
                ..
            }) = event
        {
            // Holding Back repeats it: go back once
            if !repeat {
                shell.publish(on_back.clone());
            }

            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .overlay(tree, layout, renderer, viewport, translation, window)
    }
}

impl<'a, W, Message, Theme, Renderer> From<BackHandler<W, Message>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: Clone + 'a,
    Theme: 'a,
    Renderer: 'a,
    W: Widget<Message, Theme, Renderer> + 'a,
{
    fn from(back_handler: BackHandler<W, Message>) -> Element<'a, Message, Theme, Renderer> {
        back_handler._boxed()
    }
}
