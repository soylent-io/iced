//! Scrollables let users navigate an endless amount of content with a scrollbar.
//!
//! # Example
//! ```no_run
//! # mod iced { pub mod widget { pub use iced_widget::*; } pub use iced_widget::Renderer; pub use iced_widget::core::*; }
//! # use iced::widget::Widget;
//! # pub type State = ();
//! use iced::widget::{column, scrollable, space};
//!
//! enum Message {
//!     // ...
//! }
//!
//! fn view(state: &State) -> impl Widget<Message> {
//!     scrollable(column![
//!         "Scroll me!",
//!         space().height(3000),
//!         "You did it!",
//!     ])
//! }
//! ```
use crate::container;
use crate::core::alignment;
use crate::core::border::{self, Border};
use crate::core::keyboard;
use crate::core::layout;
use crate::core::mouse;
use crate::core::overlay;
use crate::core::renderer;
use crate::core::text;
use crate::core::time::{Duration, Instant};
use crate::core::touch;
use crate::core::widget;
use crate::core::widget::operation::{self, Animation, Operation};
use crate::core::widget::tree::{self, Tree};
use crate::core::window;
use crate::core::{
    self, Background, Color, Event, InputMethod, Layout, Length, Padding, Pixels, Point, Rectangle,
    Shadow, Shell, Size, Theme, Vector, Widget,
};

pub use operation::scrollable::{AbsoluteOffset, RelativeOffset};

use std::collections::VecDeque;

#[cfg(test)]
mod tests;

/// A widget that can vertically display an infinite amount of content with a
/// scrollbar.
///
/// # Example
/// ```no_run
/// # mod iced { pub mod widget { pub use iced_widget::*; } pub use iced_widget::Renderer; pub use iced_widget::core::*; }
/// # use iced::widget::Widget;
/// # pub type State = ();
/// use iced::widget::{column, scrollable, space};
///
/// enum Message {
///     // ...
/// }
///
/// fn view(state: &State) -> impl Widget<Message> {
///     scrollable(column![
///         "Scroll me!",
///         space().height(3000),
///         "You did it!",
///     ])
/// }
/// ```
///
/// # Scrollbars
///
/// A scrollbar has two interactive parts: the *scroller* (the draggable
/// thumb) and the *rail* (the track it slides on).
///
/// * Pressing and dragging the **scroller** moves it 1:1 with the pointer.
/// * Pressing the **rail** scrolls one page (animated like a wheel scroll
///   when [`Self::smooth_scroll`] is enabled). While the button is held, the
///   scroller then slides toward the pointer at a constant speed, stopping
///   when its edge reaches the pointer; moving the pointer moves the target
///   with it. This mirrors the track autoscroll of most toolkits.
/// * `Shift`-clicking the **rail** instead jumps the scroller so that its
///   center is under the pointer, and then drags it from there.
///
/// With [`Self::click_to_scroll`] enabled, the behavior of the rail press
/// and the `Shift`-click is inverted.
pub struct Scrollable<'a, Message, W = crate::Element<'a, Message>, Theme = crate::Theme>
where
    Theme: Catalog,
{
    id: Option<widget::Id>,
    width: Length,
    height: Length,
    direction: Direction,
    auto_scroll: bool,
    smooth_scroll: bool,
    click_to_scroll: bool,
    content: W,
    on_scroll: Option<Box<dyn Fn(Scroll) -> Action<Message> + 'a>>,
    class: Theme::Class<'a>,
}

impl<'a, Message, W, Theme> Scrollable<'a, Message, W, Theme>
where
    Theme: Catalog,
{
    /// Creates a new vertical [`Scrollable`].
    pub fn new(content: W) -> Self {
        Self::with_direction(content, Direction::default())
    }

    /// Creates a new [`Scrollable`] with the given [`Direction`].
    pub fn with_direction(content: W, direction: impl Into<Direction>) -> Self {
        Scrollable {
            id: None,
            width: Length::Fit,
            height: Length::Fit,
            direction: direction.into(),
            auto_scroll: false,
            smooth_scroll: true,
            click_to_scroll: false,
            content,
            on_scroll: None,
            class: Theme::default(),
        }
    }

    /// Makes the [`Scrollable`] scroll horizontally, with default [`Scrollbar`] settings.
    pub fn horizontal(self) -> Self {
        self.direction(Direction::Horizontal(Scrollbar::default()))
    }

    /// Sets the [`Direction`] of the [`Scrollable`].
    pub fn direction(mut self, direction: impl Into<Direction>) -> Self {
        self.direction = direction.into();
        self
    }

    /// Sets the [`widget::Id`] of the [`Scrollable`].
    pub fn id(mut self, id: impl Into<widget::Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Sets the width of the [`Scrollable`].
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the [`Scrollable`].
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets a handler to call when the [`Scrollable`] is scrolled.
    ///
    /// The function takes a [`Scroll`], which contains the [`Viewport`] of
    /// the [`Scrollable`] and the [`Source`] of the scroll that caused the
    /// notification.
    ///
    /// A scroll that starts an animation, like a wheel notch, is reported at
    /// once, before the [`Viewport`] moves.
    pub fn on_scroll<T>(mut self, f: impl Fn(Scroll) -> T + 'a) -> Self
    where
        T: Into<Action<Message>>,
    {
        self.on_scroll = Some(Box::new(move |scroll| f(scroll).into()));
        self
    }

    /// Anchors the vertical [`Scrollable`] direction to the top.
    pub fn anchor_top(self) -> Self {
        self.anchor_y(Anchor::Start)
    }

    /// Anchors the vertical [`Scrollable`] direction to the bottom.
    pub fn anchor_bottom(self) -> Self {
        self.anchor_y(Anchor::End)
    }

    /// Anchors the horizontal [`Scrollable`] direction to the left.
    pub fn anchor_left(self) -> Self {
        self.anchor_x(Anchor::Start)
    }

    /// Anchors the horizontal [`Scrollable`] direction to the right.
    pub fn anchor_right(self) -> Self {
        self.anchor_x(Anchor::End)
    }

    /// Sets the [`Anchor`] of the horizontal direction of the [`Scrollable`], if applicable.
    pub fn anchor_x(mut self, alignment: Anchor) -> Self {
        match &mut self.direction {
            Direction::Horizontal(horizontal) | Direction::Both { horizontal, .. } => {
                horizontal.alignment = alignment;
            }
            Direction::Vertical { .. } => {}
        }

        self
    }

    /// Sets the [`Anchor`] of the vertical direction of the [`Scrollable`], if applicable.
    pub fn anchor_y(mut self, alignment: Anchor) -> Self {
        match &mut self.direction {
            Direction::Vertical(vertical) | Direction::Both { vertical, .. } => {
                vertical.alignment = alignment;
            }
            Direction::Horizontal { .. } => {}
        }

        self
    }

    /// Embeds the [`Scrollbar`] into the [`Scrollable`], instead of floating on top of the
    /// content.
    ///
    /// The `spacing` provided will be used as space between the [`Scrollbar`] and the contents
    /// of the [`Scrollable`].
    pub fn spacing(mut self, new_spacing: impl Into<Pixels>) -> Self {
        match &mut self.direction {
            Direction::Horizontal(scrollbar) | Direction::Vertical(scrollbar) => {
                scrollbar.spacing = Some(new_spacing.into().0);
            }
            Direction::Both { .. } => {}
        }

        self
    }

    /// Adds padding at the ends of the [`Scrollbar`]s of the [`Scrollable`].
    ///
    /// The `padding` provided will be used as space at the top and bottom of a
    /// vertical [`Scrollbar`], and at the left and right ends of a horizontal
    /// [`Scrollbar`], when they are visible.
    ///
    /// Unlike [`Self::spacing`], the padding does not affect the layout of the
    /// [`Scrollable`].
    pub fn padding(mut self, new_padding: impl Into<Pixels>) -> Self {
        let padding = new_padding.into().0;

        match &mut self.direction {
            Direction::Horizontal(scrollbar) | Direction::Vertical(scrollbar) => {
                scrollbar.padding = padding;
            }
            Direction::Both {
                horizontal,
                vertical,
            } => {
                horizontal.padding = padding;
                vertical.padding = padding;
            }
        }

        self
    }

    /// Sets whether the user should be allowed to auto-scroll the [`Scrollable`]
    /// with the middle mouse button.
    ///
    /// By default, it is disabled.
    pub fn auto_scroll(mut self, auto_scroll: bool) -> Self {
        self.auto_scroll = auto_scroll;
        self
    }

    /// Sets whether wheel scrolling should be smoothed out over time, instead of
    /// moving the [`Scrollable`] immediately.
    ///
    /// When enabled, discrete scrolls (e.g. from a mouse wheel) move a target
    /// scroll offset — carrying the momentum of the wheel notches — and the
    /// [`Scrollable`] eases towards it over a few frames. High-precision
    /// scrolls (e.g. from a touchpad), which are already smooth, are always
    /// applied immediately.
    ///
    /// The setting also acts as the default behavior of the scroll operations
    /// (`snap_to`, `scroll_to`, `scroll_by`): operations with
    /// [`Animation::Auto`] scroll smoothly if and only if it is enabled.
    ///
    /// By default, it is enabled.
    pub fn smooth_scroll(mut self, smooth_scroll: bool) -> Self {
        self.smooth_scroll = smooth_scroll;
        self
    }

    /// Sets whether a plain click on the scrollbar rail should jump the
    /// scroller to the click position, instead of scrolling one page.
    ///
    /// By default, a press on the rail scrolls one page (and autoscrolls
    /// while the button is held), while a `Shift`-click jumps the scroller
    /// so that its center is under the pointer and drags it from there.
    ///
    /// When enabled, the behavior is inverted: a plain click jumps the
    /// scroller so that its center is under the pointer (and drags it from
    /// there), while a `Shift`-click scrolls one page (and autoscrolls
    /// while the button is held).
    ///
    /// By default, it is disabled.
    pub fn click_to_scroll(mut self, click_to_scroll: bool) -> Self {
        self.click_to_scroll = click_to_scroll;
        self
    }

    /// Sets the style of this [`Scrollable`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the [`Scrollable`].
    #[cfg(feature = "advanced")]
    #[must_use]
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

/// The direction of [`Scrollable`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Direction {
    /// Vertical scrolling
    Vertical(Scrollbar),
    /// Horizontal scrolling
    Horizontal(Scrollbar),
    /// Both vertical and horizontal scrolling
    Both {
        /// The properties of the vertical scrollbar.
        vertical: Scrollbar,
        /// The properties of the horizontal scrollbar.
        horizontal: Scrollbar,
    },
}

impl Direction {
    /// Returns the horizontal [`Scrollbar`], if any.
    pub fn horizontal(&self) -> Option<&Scrollbar> {
        match self {
            Self::Horizontal(scrollbar) => Some(scrollbar),
            Self::Both { horizontal, .. } => Some(horizontal),
            Self::Vertical(_) => None,
        }
    }

    /// Returns the vertical [`Scrollbar`], if any.
    pub fn vertical(&self) -> Option<&Scrollbar> {
        match self {
            Self::Vertical(scrollbar) => Some(scrollbar),
            Self::Both { vertical, .. } => Some(vertical),
            Self::Horizontal(_) => None,
        }
    }

    /// The given `delta` on the axes with a scrollbar only.
    fn mask(&self, delta: Vector) -> Vector {
        Vector::new(
            if self.horizontal().is_some() {
                delta.x
            } else {
                0.0
            },
            if self.vertical().is_some() {
                delta.y
            } else {
                0.0
            },
        )
    }

    fn align(&self, delta: Vector) -> Vector {
        let horizontal_alignment = self.horizontal().map(|p| p.alignment).unwrap_or_default();

        let vertical_alignment = self.vertical().map(|p| p.alignment).unwrap_or_default();

        let align = |alignment: Anchor, delta: f32| match alignment {
            Anchor::Start => delta,
            Anchor::End => -delta,
        };

        Vector::new(
            align(horizontal_alignment, delta.x),
            align(vertical_alignment, delta.y),
        )
    }
}

impl Default for Direction {
    fn default() -> Self {
        Self::Vertical(Scrollbar::default())
    }
}

/// A scrollbar within a [`Scrollable`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scrollbar {
    width: f32,
    margin: f32,
    scroller_width: f32,
    alignment: Anchor,
    spacing: Option<f32>,
    padding: f32,
}

impl Default for Scrollbar {
    fn default() -> Self {
        Self {
            width: 10.0,
            margin: 0.0,
            scroller_width: 10.0,
            alignment: Anchor::Start,
            spacing: None,
            padding: 0.0,
        }
    }
}

impl Scrollbar {
    /// Creates new [`Scrollbar`] for use in a [`Scrollable`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a [`Scrollbar`] with zero width to allow a [`Scrollable`] to scroll without a visible
    /// scroller.
    pub fn hidden() -> Self {
        Self::default().width(0).scroller_width(0)
    }

    /// Sets the scrollbar width of the [`Scrollbar`] .
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into().0.max(0.0);
        self
    }

    /// Sets the scrollbar margin of the [`Scrollbar`] .
    pub fn margin(mut self, margin: impl Into<Pixels>) -> Self {
        self.margin = margin.into().0;
        self
    }

    /// Sets the scroller width of the [`Scrollbar`] .
    pub fn scroller_width(mut self, scroller_width: impl Into<Pixels>) -> Self {
        self.scroller_width = scroller_width.into().0.max(0.0);
        self
    }

    /// Sets the [`Anchor`] of the [`Scrollbar`] .
    pub fn anchor(mut self, alignment: Anchor) -> Self {
        self.alignment = alignment;
        self
    }

    /// Sets whether the [`Scrollbar`] should be embedded in the [`Scrollable`], using
    /// the given spacing between itself and the contents.
    ///
    /// An embedded [`Scrollbar`] will always be displayed, will take layout space,
    /// and will not float over the contents.
    pub fn spacing(mut self, spacing: impl Into<Pixels>) -> Self {
        self.spacing = Some(spacing.into().0);
        self
    }

    /// Sets the padding of the [`Scrollbar`].
    ///
    /// The padding is added at the top and bottom of the scrollbar (or at the
    /// left and right ends for a horizontal [`Scrollbar`]) when it is visible.
    ///
    /// Unlike [`Self::margin`] and [`Self::spacing`], the padding does not
    /// affect the layout of the [`Scrollable`].
    pub fn padding(mut self, padding: impl Into<Pixels>) -> Self {
        self.padding = padding.into().0;
        self
    }
}

/// The anchor of the scroller of the [`Scrollable`] relative to its [`Viewport`]
/// on a given axis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Anchor {
    /// Scroller is anchored to the start of the [`Viewport`].
    #[default]
    Start,
    /// Content is aligned to the end of the [`Viewport`].
    End,
}

impl<Message, W, Theme> widget::Meta for Scrollable<'_, Message, W, Theme> where Theme: Catalog {}

impl<Message, W, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Scrollable<'_, Message, W, Theme>
where
    Theme: Catalog,
    Renderer: text::Renderer,
    W: Widget<Message, Theme, Renderer>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));

        let state = tree.state.downcast_mut::<State>();

        if state.last_id != self.id {
            *state = State {
                last_id: self.id.clone(),
                ..State::default()
            };
        }

        let size = self.content.size();

        self.width = self.width.stack(size.width);
        self.height = self.height.stack(size.height);
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let mut layout = |tree: &mut Tree, right_padding: f32, bottom_padding: f32| {
            let is_horizontal = self.direction.horizontal().is_some();
            let is_vertical = self.direction.vertical().is_some();

            layout::padded(
                tree,
                limits,
                self.width,
                self.height,
                Padding {
                    right: right_padding,
                    bottom: bottom_padding,
                    ..Padding::ZERO
                },
                |tree, limits| {
                    let child_limits = layout::Limits::with_flags(
                        limits.min,
                        limits.max,
                        limits.compression,
                        Size::new(
                            limits.infinite.width || is_horizontal,
                            limits.infinite.height || is_vertical,
                        ),
                    );

                    self.content.layout(tree, renderer, &child_limits);

                    tree.size
                },
            );
        };

        match self.direction {
            Direction::Vertical(Scrollbar {
                width,
                margin,
                spacing: Some(spacing),
                ..
            })
            | Direction::Horizontal(Scrollbar {
                width,
                margin,
                spacing: Some(spacing),
                ..
            }) => {
                let is_vertical = matches!(self.direction, Direction::Vertical(_));

                let padding = width + margin * 2.0 + spacing;
                let was_scrollbar_visible = tree.state.downcast_mut::<State>().is_scrollbar_visible;

                layout(
                    tree,
                    if is_vertical && was_scrollbar_visible {
                        padding
                    } else {
                        0.0
                    },
                    if !is_vertical && was_scrollbar_visible {
                        padding
                    } else {
                        0.0
                    },
                );

                let is_scrollbar_visible = if is_vertical {
                    tree.children[0].size.height > tree.size.height
                } else {
                    tree.children[0].size.width > tree.size.width
                };

                if was_scrollbar_visible != is_scrollbar_visible {
                    log::trace!("Scrollbar status quo has changed");
                    tree.state.downcast_mut::<State>().is_scrollbar_visible = is_scrollbar_visible;

                    layout(
                        tree,
                        if is_vertical && is_scrollbar_visible {
                            padding
                        } else {
                            0.0
                        },
                        if !is_vertical && is_scrollbar_visible {
                            padding
                        } else {
                            0.0
                        },
                    );
                }
            }
            _ => layout(tree, 0.0, 0.0),
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let bounds = layout.bounds();
        let (content_layout, content_tree) = layout.iter_mut(&mut tree.children).next().unwrap();
        let content_bounds = content_layout.bounds();
        let content = content_layout.size();

        let state = tree.state.downcast_mut::<State>();

        // `Animation::Auto` scroll operations resolve against this
        state.smooth_scroll = self.smooth_scroll;
        state.direction = self.direction;

        let translation = state.last_translation;
        let viewport = viewport.intersection(&bounds).unwrap_or_default() + translation;

        operation.scrollable(self.id.as_ref(), bounds, content, translation, state);
        operation.container(self.id.as_ref(), content_bounds, &viewport);

        operation.traverse(&mut |operation| {
            self.content
                .operate(content_tree, content_layout, &viewport, renderer, operation);
        });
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
        let bounds = layout.bounds();
        let cursor_over_scrollable = cursor.position_over(bounds);

        let (content_layout, content_tree) = layout.iter_mut(&mut tree.children).next().unwrap();
        let content = content_layout.size();

        let state = tree.state.downcast_mut::<State>();
        let scrollbars = Scrollbars::new(state.last_translation, self.direction, bounds, content);
        let mouse_over_scrollbar = scrollbars.is_mouse_over(cursor);
        let last_offsets = (state.offset_x, state.offset_y);

        let interact = state.interact(
            event,
            bounds,
            content,
            cursor,
            cursor_over_scrollable,
            &scrollbars,
            mouse_over_scrollbar,
            self.direction,
            self.smooth_scroll,
            self.click_to_scroll,
        );

        if let Some(scroll) = interact.scroll
            && let Some(on_scroll) = &self.on_scroll
        {
            on_scroll(scroll).perform(state, bounds, content, shell);

            if let Event::Window(window::Event::RedrawRequested(_now)) = event {
                state.last_translation = state.translation(self.direction, bounds.size(), content);
            }
        }

        if interact.capture {
            shell.capture_event();
        }

        if interact.invalidate_layout {
            shell.invalidate_layout();
        }

        if interact.request_redraw {
            shell.request_redraw();
        }

        if !interact.stop {
            if let Some(Content { cursor }) = interact.content {
                let had_input_method = shell.input_method().is_enabled();

                let viewport =
                    bounds.intersection(viewport).unwrap_or_default() + state.last_translation;

                self.content.update(
                    content_tree,
                    event,
                    content_layout,
                    cursor,
                    renderer,
                    shell,
                    &viewport,
                );

                if !had_input_method
                    && let InputMethod::Enabled { cursor, .. } = shell.input_method_mut()
                {
                    *cursor -= state.last_translation;
                }
            }

            let update = state.update(
                event,
                bounds,
                content,
                cursor,
                cursor_over_scrollable,
                mouse_over_scrollbar,
                self.direction,
                self.smooth_scroll,
                self.auto_scroll,
                shell.is_event_captured(),
            );

            if let Some(scroll) = update.scroll
                && let Some(on_scroll) = &self.on_scroll
            {
                on_scroll(scroll).perform(state, bounds, content, shell);
            }

            // Before the capture: widgets ignore captured events
            if let Some((id, position)) = update.cancel_touch {
                let viewport =
                    bounds.intersection(viewport).unwrap_or_default() + state.last_translation;

                self.content.update(
                    content_tree,
                    &Event::Touch(touch::Event::FingerLost {
                        id,
                        position: position + state.last_translation,
                        time: None,
                    }),
                    content_layout,
                    mouse::Cursor::Unavailable,
                    renderer,
                    shell,
                    &viewport,
                );
            }

            if update.capture {
                shell.capture_event();
            }

            if update.invalidate_layout {
                shell.invalidate_layout();
            }

            if update.request_redraw {
                shell.request_redraw();
            }
        }

        let status = if let Some(axis) = state.interaction.axis() {
            Status::Dragged {
                is_horizontal_scrollbar_dragged: axis == Axis::X,
                is_vertical_scrollbar_dragged: axis == Axis::Y,
                is_horizontal_scrollbar_disabled: scrollbars.is_x_disabled(),
                is_vertical_scrollbar_disabled: scrollbars.is_y_disabled(),
            }
        } else if cursor_over_scrollable.is_some() {
            Status::Hovered {
                is_horizontal_scrollbar_hovered: mouse_over_scrollbar == Some(Axis::X),
                is_vertical_scrollbar_hovered: mouse_over_scrollbar == Some(Axis::Y),
                is_horizontal_scrollbar_disabled: scrollbars.is_x_disabled(),
                is_vertical_scrollbar_disabled: scrollbars.is_y_disabled(),
            }
        } else {
            Status::Active {
                is_horizontal_scrollbar_disabled: scrollbars.is_x_disabled(),
                is_vertical_scrollbar_disabled: scrollbars.is_y_disabled(),
            }
        };

        if let Event::Window(window::Event::RedrawRequested(_now)) = event {
            state.last_status = Some(status);
        }

        if last_offsets != (state.offset_x, state.offset_y)
            || state
                .last_status
                .is_some_and(|last_status| last_status != status)
        {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();

        let Some(viewport) = viewport.intersection(&bounds) else {
            return;
        };

        let (content_layout, content_tree) = layout.iter(&tree.children).next().unwrap();
        let content = content_layout.size();

        let translation = state.last_translation;
        let scrollbars = Scrollbars::new(translation, self.direction, bounds, content);
        let cursor_over_scrollable = cursor.position_over(bounds);
        let mouse_over_scrollbar = scrollbars.is_mouse_over(cursor);

        let cursor = match cursor_over_scrollable {
            Some(cursor_position) if mouse_over_scrollbar.is_none() => {
                mouse::Cursor::Available(cursor_position + translation)
            }
            _ => cursor.obstruct() + translation,
        };

        let style = theme.style(
            &self.class,
            state.last_status.unwrap_or(Status::Active {
                is_horizontal_scrollbar_disabled: false,
                is_vertical_scrollbar_disabled: false,
            }),
        );

        container::draw_background(renderer, &style.container, layout.bounds());

        // Draw inner content
        if scrollbars.active() {
            renderer.with_layer(viewport, |renderer| {
                renderer.with_translation(
                    -translation.hint(renderer.hint_factor().unwrap_or(1.0)),
                    |renderer| {
                        self.content.draw(
                            content_tree,
                            renderer,
                            theme,
                            defaults,
                            content_layout,
                            cursor,
                            &(viewport + translation),
                        );
                    },
                );
            });

            let draw_scrollbar =
                |renderer: &mut Renderer, style: Rail, scrollbar: &internals::Scrollbar| {
                    if scrollbar.bounds.width > 0.0
                        && scrollbar.bounds.height > 0.0
                        && (style.background.is_some()
                            || (style.border.color != Color::TRANSPARENT
                                && style.border.width > 0.0))
                    {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: scrollbar.bounds,
                                border: style.border,
                                ..renderer::Quad::default()
                            },
                            style
                                .background
                                .unwrap_or(Background::Color(Color::TRANSPARENT)),
                        );
                    }

                    if let Some(scroller) = scrollbar.scroller
                        && scroller.bounds.width > 0.0
                        && scroller.bounds.height > 0.0
                        && (style.scroller.background != Background::Color(Color::TRANSPARENT)
                            || (style.scroller.border.color != Color::TRANSPARENT
                                && style.scroller.border.width > 0.0))
                    {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: scroller.bounds,
                                border: style.scroller.border,
                                ..renderer::Quad::default()
                            },
                            style.scroller.background,
                        );
                    }
                };

            let has_floating_scrollbar = scrollbars.is_any_floating();

            if has_floating_scrollbar {
                renderer.start_layer(viewport);
            }

            if let Some(scrollbar) = scrollbars.y {
                draw_scrollbar(renderer, style.vertical_rail, &scrollbar);
            }

            if let Some(scrollbar) = scrollbars.x {
                draw_scrollbar(renderer, style.horizontal_rail, &scrollbar);
            }

            if let (Some(x), Some(y)) = (scrollbars.x, scrollbars.y) {
                let background = style.gap.or(style.container.background);

                if let Some(background) = background {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: y.bounds.x,
                                y: x.bounds.y,
                                width: y.bounds.width,
                                height: x.bounds.height,
                            },
                            ..renderer::Quad::default()
                        },
                        background,
                    );
                }
            }

            if has_floating_scrollbar {
                renderer.end_layer();
            }
        } else {
            self.content.draw(
                content_tree,
                renderer,
                theme,
                defaults,
                content_layout,
                cursor,
                &(viewport + translation),
            );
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
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<State>();

        if state.interaction.scrollers_grabbed() {
            return mouse::Interaction::Idle;
        }

        let Some(viewport) = viewport.intersection(&bounds) else {
            return mouse::Interaction::None;
        };

        let cursor_over_scrollable = cursor.position_over(bounds);
        let (content_layout, content_tree) = layout.iter(&tree.children).next().unwrap();
        let content = content_layout.size();

        let translation = state.last_translation;
        let scrollbars = Scrollbars::new(translation, self.direction, bounds, content);
        let mouse_over_scrollbar = scrollbars.is_mouse_over(cursor);

        let cursor = match cursor_over_scrollable {
            Some(cursor_position) if mouse_over_scrollbar.is_none() => {
                mouse::Cursor::Available(cursor_position + translation)
            }
            _ => cursor.obstruct() + translation,
        };

        self.content.mouse_interaction(
            content_tree,
            content_layout,
            cursor,
            &(viewport + translation),
            renderer,
        )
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
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let (content_layout, content_tree) = layout.iter_mut(&mut tree.children).next().unwrap();
        let content = content_layout.size();
        let viewport = viewport.intersection(&bounds).unwrap_or(*viewport);

        let offset = state.last_translation;

        let overlay = self.content.overlay(
            content_tree,
            content_layout,
            renderer,
            &(viewport + offset),
            translation - offset,
            window,
        );

        let icon = if let Interaction::AutoScrolling { origin, .. } = state.interaction {
            let scrollbars = Scrollbars::new(offset, self.direction, bounds, content);

            Some(overlay::Element::new(Box::new(AutoScrollIcon {
                origin,
                vertical: scrollbars.y.is_some(),
                horizontal: scrollbars.x.is_some(),
                class: &self.class,
            })))
        } else {
            None
        };

        overlay.into_iter().chain(icon).collect()
    }
}

struct AutoScrollIcon<'a, Class> {
    origin: Point,
    vertical: bool,
    horizontal: bool,
    class: &'a Class,
}

impl<Class> AutoScrollIcon<'_, Class> {
    const SIZE: f32 = 40.0;
    const DOT: f32 = Self::SIZE / 10.0;
    const PADDING: f32 = Self::SIZE / 10.0;
}

impl<Message, Theme, Renderer> core::Overlay<Message, Theme, Renderer>
    for AutoScrollIcon<'_, Theme::Class<'_>>
where
    Renderer: text::Renderer,
    Theme: Catalog,
{
    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        _cursor: mouse::Cursor,
    ) {
        let bounds = Rectangle::new(
            self.origin - Vector::new(Self::SIZE, Self::SIZE) / 2.0,
            Size::new(Self::SIZE, Self::SIZE),
        );

        let style = theme
            .style(
                self.class,
                Status::Active {
                    is_horizontal_scrollbar_disabled: false,
                    is_vertical_scrollbar_disabled: false,
                },
            )
            .auto_scroll;

        renderer.with_layer(bounds, |renderer| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: style.border,
                    shadow: style.shadow,
                    snap: false,
                },
                style.background,
            );

            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle::new(
                        bounds.center() - Vector::new(Self::DOT, Self::DOT) / 2.0,
                        Size::new(Self::DOT, Self::DOT),
                    ),
                    border: border::rounded(bounds.width),
                    snap: false,
                    ..renderer::Quad::default()
                },
                style.icon,
            );

            let arrow = core::Text {
                content: String::new(),
                bounds: bounds.size(),
                size: Pixels::from(12),
                line_height: text::LineHeight::from(1.0),
                font: Renderer::ICON_FONT,
                align_x: text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                shaping: text::Shaping::Basic,
                wrapping: text::Wrapping::None,
                ellipsis: text::Ellipsis::None,
                hint_factor: None,
            };

            if self.vertical {
                renderer.fill_text(
                    core::Text {
                        content: Renderer::SCROLL_UP_ICON.to_string(),
                        align_y: alignment::Vertical::Top,
                        ..arrow
                    },
                    Point::new(bounds.center_x(), bounds.y + Self::PADDING),
                    style.icon,
                    bounds,
                );

                renderer.fill_text(
                    core::Text {
                        content: Renderer::SCROLL_DOWN_ICON.to_string(),
                        align_y: alignment::Vertical::Bottom,
                        ..arrow
                    },
                    Point::new(
                        bounds.center_x(),
                        bounds.y + bounds.height - Self::PADDING - 0.5,
                    ),
                    style.icon,
                    bounds,
                );
            }

            if self.horizontal {
                renderer.fill_text(
                    core::Text {
                        content: Renderer::SCROLL_LEFT_ICON.to_string(),
                        align_x: text::Alignment::Left,
                        ..arrow
                    },
                    Point::new(bounds.x + Self::PADDING + 1.0, bounds.center_y() + 1.0),
                    style.icon,
                    bounds,
                );

                renderer.fill_text(
                    core::Text {
                        content: Renderer::SCROLL_RIGHT_ICON.to_string(),
                        align_x: text::Alignment::Right,
                        ..arrow
                    },
                    Point::new(
                        bounds.x + bounds.width - Self::PADDING - 1.0,
                        bounds.center_y() + 1.0,
                    ),
                    style.icon,
                    bounds,
                );
            }
        });
    }

    fn index(&self) -> f32 {
        f32::MAX
    }
}

/// The new position of the pointer of a held rail, if it moved.
///
/// A moved pointer re-evaluates the autoscroll's pause and stop conditions,
/// so it wakes the animation with a redraw.
fn rail_moved(event: &Event, cursor: mouse::Cursor, last: Point) -> Option<Point> {
    if matches!(
        event,
        Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Touch(touch::Event::FingerMoved { .. })
    ) {
        cursor
            .observe()
            .position()
            .filter(|position| *position != last)
    } else {
        None
    }
}

/// The content update that [`State::interact`] requests to be delegated to the
/// child widget.
#[derive(Debug)]
struct Content {
    /// The [`mouse::Cursor`] to pass to the child widget
    cursor: mouse::Cursor,
}

/// The outcome of [`State::interact`]: the [`Shell`] effects to materialize and
/// whether the event must be delegated to the content.
#[derive(Debug, Default)]
struct Interact {
    /// The scroll notification to publish, if the scroll changed: the final
    /// state after the event, coalescing any intermediate changes
    scroll: Option<Scroll>,

    /// Whether the event must be captured
    capture: bool,

    /// Whether the layout must be invalidated
    invalidate_layout: bool,

    /// Whether a redraw must be requested
    request_redraw: bool,

    /// Whether the interaction stopped early: the event must not be delegated
    /// to the content, nor processed by [`State::update`]
    stop: bool,

    /// If `Some`, the event must be delegated to the content with the given
    /// cursor and viewport
    content: Option<Content>,
}

/// The outcome of [`State::update`]: the [`Shell`] effects to materialize
#[derive(Debug, Default)]
struct Update {
    /// The scroll notification to publish, if the scroll changed: the final
    /// state after the event, coalescing any intermediate changes
    scroll: Option<Scroll>,

    /// Whether the event must be captured
    capture: bool,

    /// Whether the layout must be invalidated
    invalidate_layout: bool,

    /// Whether a redraw must be requested
    request_redraw: bool,

    /// The finger whose press the content must forget, because it turned into
    /// a scroll
    cancel_touch: Option<(touch::Finger, Point)>,
}

#[derive(Debug, Clone)]
struct State {
    offset_y: Offset,
    offset_x: Offset,
    smooth_scroll: bool,
    direction: Direction,
    source: Option<Source>,
    glide: Option<Glide>,
    last_frame: Option<Instant>,
    trail: Trail,
    fling: Option<Fling>,
    /// The fingers that landed while another one scrolled, where they are;
    /// they belong to the scroll until they lift.
    other_fingers: Vec<(touch::Finger, Point)>,
    last_translation: Vector,
    interaction: Interaction,
    keyboard_modifiers: keyboard::Modifiers,
    last_notified: Option<Viewport>,
    /// The [`Source`] of the animation that was last reported, if any.
    notified_animation: Option<Source>,
    /// Whether the animation that was last reported ended since.
    notified_animation_ended: bool,
    last_scrolled: Option<Instant>,
    is_scrollbar_visible: bool,
    last_status: Option<Status>,
    last_id: Option<widget::Id>,
}

/// A smooth scroll: each axis eases, along one segment in time, from where
/// it starts to where it rests, in pixels from its base.
#[derive(Debug, Clone, Copy)]
struct Glide {
    x: Lane,
    y: Lane,
    started: Instant,
    duration: f32,
}

impl Glide {
    /// A glide at rest at the given offsets.
    fn at(x: Offset, y: Offset, now: Instant) -> Self {
        Self {
            x: Lane::at(x),
            y: Lane::at(y),
            started: now,
            duration: 1.0,
        }
    }

    fn lane(&self, axis: Axis) -> &Lane {
        match axis {
            Axis::X => &self.x,
            Axis::Y => &self.y,
        }
    }

    fn lane_mut(&mut self, axis: Axis) -> &mut Lane {
        match axis {
            Axis::X => &mut self.x,
            Axis::Y => &mut self.y,
        }
    }

    /// How far the segment is at `now`, in `[0, 1]`.
    fn progress(&self, now: Instant) -> f32 {
        (now.saturating_duration_since(self.started).as_secs_f32() / self.duration).clamp(0.0, 1.0)
    }

    /// Where the lanes are at `now`, in pixels from their bases.
    fn position_at(&self, now: Instant) -> Vector {
        let s = State::bezier_solve(self.progress(now));

        let position = |lane: &Lane| {
            lane.start + (lane.end - lane.start) * State::smooth_scroll_y(s, lane.slope)
        };

        Vector::new(position(&self.x), position(&self.y))
    }

    /// Records where the lanes are drawn at `now`.
    fn draw_at(&mut self, now: Instant) {
        let position = self.position_at(now);
        self.x.drawn = position.x;
        self.y.drawn = position.y;
    }

    /// The velocity of the lanes at `now`, in pixels per second.
    fn velocity_at(&self, now: Instant) -> Vector {
        let progress = self.progress(now);

        if progress >= 1.0 {
            return Vector::ZERO;
        }

        let s = State::bezier_solve(progress);

        let velocity = |lane: &Lane| {
            (lane.end - lane.start) * State::smooth_scroll_curve_slope(s, lane.slope)
                / self.duration
        };

        Vector::new(velocity(&self.x), velocity(&self.y))
    }
}

/// An axis of a [`Glide`].
#[derive(Debug, Clone, Copy)]
struct Lane {
    /// The offset the lane is relative to; a jump moves it. An absolute one
    /// is within the content when set, and stays put as the content shrinks.
    base: Offset,
    /// Where the segment starts, in pixels from the base.
    start: f32,
    /// Where the segment ends, in pixels from the base.
    end: f32,
    /// The initial slope of the segment's easing curve.
    slope: f32,
    /// Where the lane rests, in pixels from the base.
    rest: f32,
    /// Where the lane was last drawn, in pixels from the base.
    drawn: f32,
    /// Whether the lane scrolls by a delta (the wheel, `scroll_by`, a rail
    /// page), which a jump moves along; a jump stops any other lane.
    is_delta: bool,
}

impl Lane {
    /// A lane at rest at `base`.
    fn at(base: Offset) -> Self {
        Self {
            base,
            start: 0.0,
            end: 0.0,
            slope: 0.0,
            rest: 0.0,
            drawn: 0.0,
            is_delta: false,
        }
    }

    /// Moves the lane onto `base`, shifting its coordinates by `shift`.
    fn rebase(&mut self, base: Offset, shift: f32) {
        self.base = base;
        self.start += shift;
        self.end += shift;
        self.rest += shift;
        self.drawn += shift;
    }

    /// Stops the lane where it was drawn.
    fn stop(&mut self) {
        self.start = self.drawn;
        self.end = self.drawn;
        self.slope = 0.0;
        self.rest = self.drawn;
    }

    /// The absolute offset of the base.
    fn origin(&self, viewport: f32, content: f32) -> f32 {
        match self.base {
            Offset::Absolute(offset) => offset,
            Offset::Relative(_) => self.base.absolute(viewport, content),
        }
    }

    /// Where the lane heads, in absolute offsets.
    fn destination(&self, viewport: f32, content: f32) -> f32 {
        State::clamp_offset(
            self.origin(viewport, content) + self.rest,
            viewport,
            content,
        )
    }

    /// The offset the lane settles at: its base where it rests there, e.g. a
    /// snap, despite a leftover below a pixel.
    fn settled(&self, viewport: f32, content: f32) -> Offset {
        let origin = self.origin(viewport, content);
        let end = self.destination(viewport, content);

        if self.rest == 0.0 || (self.base.is_snapped() && (end - origin).abs() < 0.5) {
            self.base
        } else {
            Offset::Absolute(end)
        }
    }

    /// The offset the lane was drawn at: its base, until it moves.
    fn drawn_offset(&self, viewport: f32, content: f32) -> Offset {
        if self.drawn == 0.0 {
            self.base
        } else {
            Offset::Absolute(State::clamp_offset(
                self.origin(viewport, content) + self.drawn,
                viewport,
                content,
            ))
        }
    }
}

/// The recent positions of the finger that scrolls, from its events: the
/// events of a batch share the cursor of the last one.
#[derive(Debug, Clone, Default)]
struct Trail {
    samples: VecDeque<(Instant, Point)>,
    origin: Point,
    /// Whether the finger moved past [`touch::TAP_SLOP`].
    is_drag: bool,
}

impl Trail {
    fn start(&mut self, position: Point, time: Option<Instant>) {
        self.samples.clear();
        self.samples.push_back((time.unwrap_or_else(now), position));
        self.origin = position;
        self.is_drag = false;
    }

    fn push(&mut self, position: Point, time: Option<Instant>) {
        // Android repeats the position of a resting finger
        if self
            .samples
            .back()
            .is_some_and(|(_, last)| *last == position)
        {
            return;
        }

        let at = time.unwrap_or_else(now);

        self.samples.push_back((at, position));
        self.is_drag |= self.origin.distance(position) > touch::TAP_SLOP;

        // Keep one sample older than the window, for slow frames
        while self.samples.len() > 2
            && at.saturating_duration_since(self.samples[1].0) > FLING_WINDOW
        {
            let _ = self.samples.pop_front();
        }
    }

    /// The velocity of a finger lifted at `lifted`, in pixels per second.
    fn velocity(&self, lifted: Instant) -> Vector {
        let mut samples = self.samples.iter().rev();

        let (Some(&(last, end)), Some(&previous)) = (samples.next(), samples.next()) else {
            return Vector::ZERO;
        };

        // A long gap is a rest, unless slow frames hid a movement of samples
        // stamped when handled
        let rested = last.saturating_duration_since(previous.0) > FLING_REST
            && previous.1.distance(end) <= touch::TAP_SLOP;

        if !self.is_drag || rested || lifted.saturating_duration_since(last) > FLING_REST {
            return Vector::ZERO;
        }

        let (first, start) = samples
            .take_while(|(at, _)| last.saturating_duration_since(*at) <= FLING_WINDOW)
            .last()
            .copied()
            .unwrap_or(previous);

        let elapsed = last.saturating_duration_since(first);

        // Samples stamped at once tell nothing about the velocity
        if elapsed < Duration::from_millis(1) {
            return Vector::ZERO;
        }

        (end - start) * (1.0 / elapsed.as_secs_f32())
    }
}

/// The scroll that goes on after a finger lifts.
#[derive(Debug, Clone, Copy)]
struct Fling {
    /// The velocity of the offsets, in pixels per second.
    velocity: Vector,
    last_frame: Instant,
}

impl Fling {
    /// Moves an axis with the given `velocity` for `elapsed` seconds,
    /// returning its new offset and velocity.
    ///
    /// The result does not depend on how the time is split into frames.
    fn step(offset: f32, velocity: f32, elapsed: f32, end: f32) -> (f32, f32) {
        let left = Self::left(velocity);
        let decay = -elapsed.min(left) / FLING_TIME_CONSTANT;
        let offset = offset - velocity * FLING_TIME_CONSTANT * decay.exp_m1();

        if (velocity < 0.0 && offset <= 0.0) || (velocity > 0.0 && offset >= end) {
            return (offset.clamp(0.0, end), 0.0);
        }

        (offset, Self::decay(velocity, elapsed))
    }

    /// The time (in seconds) until an axis at `velocity` is too slow to go on.
    fn left(velocity: f32) -> f32 {
        FLING_TIME_CONSTANT * (velocity.abs() / FLING_STOP_VELOCITY).ln().max(0.0)
    }

    /// The velocity of an axis after `elapsed` seconds, without edges.
    fn decay(velocity: f32, elapsed: f32) -> f32 {
        if elapsed < Self::left(velocity) {
            velocity * (-elapsed / FLING_TIME_CONSTANT).exp()
        } else {
            0.0
        }
    }

    /// The velocity of the fling at `now`, as if nothing stopped it.
    fn velocity_at(&self, now: Instant) -> Vector {
        let elapsed = now.saturating_duration_since(self.last_frame).as_secs_f32();

        Vector::new(
            Self::decay(self.velocity.x, elapsed),
            Self::decay(self.velocity.y, elapsed),
        )
    }
}

/// Whether a finger `moved` past [`touch::TAP_SLOP`] along the axes a
/// scrollable can follow.
fn is_past_slop(moved: Vector, direction: Direction, bounds: Rectangle, content: Size) -> bool {
    let x = direction.horizontal().is_some() && content.width > bounds.width;
    let y = direction.vertical().is_some() && content.height > bounds.height;

    let moved = Vector::new(if x { moved.x } else { 0.0 }, if y { moved.y } else { 0.0 });

    moved.x.hypot(moved.y) > touch::TAP_SLOP
}

#[derive(Debug, Clone, Copy)]
enum Interaction {
    None,
    ScrollerGrabbed(Axis, f32),
    /// A finger pressed on content that captured the press; it scrolls once
    /// it moves past [`touch::TAP_SLOP`].
    TouchPending {
        id: touch::Finger,
        origin: Point,
        /// The fling the finger stopped, for its flick to carry on
        stopped: Option<Fling>,
    },
    TouchScrolling {
        id: touch::Finger,
        position: Point,
        /// Where the finger pressed, until the content loses it
        origin: Option<Point>,
        /// The fling the finger stopped, for its flick to carry on
        stopped: Option<Fling>,
    },
    AutoScrolling {
        origin: Point,
        current: Point,
        last_frame: Option<Instant>,
    },
    RailHeld(RailHeld),
}

impl Interaction {
    /// The finger of a touch interaction, if any.
    fn finger(&self) -> Option<touch::Finger> {
        match self {
            Interaction::TouchPending { id, .. } | Interaction::TouchScrolling { id, .. } => {
                Some(*id)
            }
            _ => None,
        }
    }

    /// The axis of the active scrollbar interaction — a scroller drag or a
    /// held rail — if any.
    fn axis(&self) -> Option<Axis> {
        match self {
            Interaction::ScrollerGrabbed(axis, _) => Some(*axis),
            Interaction::RailHeld(rail) => Some(rail.axis),
            _ => None,
        }
    }

    /// Whether the user is interacting with a scrollbar: dragging a
    /// scroller or holding a rail pressed.
    fn scrollers_grabbed(&self) -> bool {
        self.axis().is_some()
    }

    /// The axis and the fraction of the scroller grabbed, if a scroller is
    /// being dragged.
    fn scroller_grabbed(&self) -> Option<(Axis, f32)> {
        let Interaction::ScrollerGrabbed(axis, grabbed_at) = self else {
            return None;
        };

        Some((*axis, *grabbed_at))
    }
}

/// The state of a [`Scrollable`] whose rail is being held pressed.
///
/// A plain rail press scrolls one page (smoothly) and, after
/// [`State::RAIL_AUTOSCROLL_DELAY`], autoscrolls at a constant velocity
/// until the scroller reaches the pointer, mirroring Chromium's track
/// autoscroll (`cc::ScrollbarController`).
#[derive(Debug, Clone, Copy)]
struct RailHeld {
    /// The axis the rail was pressed on
    axis: Axis,

    /// The direction of the autoscroll, in offset units (`+1.0` or
    /// `-1.0`), fixed when the rail was pressed
    direction: f32,

    /// Which side of the scroller the rail was pressed on, in cursor
    /// units: `+1.0` below it, `-1.0` above it.
    ///
    /// This is independent of the anchor's mirroring, and selects the
    /// scroller edge the autoscroll stops at (its leading edge) and the
    /// track part that pauses it.
    cursor_direction: f32,

    /// The autoscroll velocity, in pixels per second
    velocity: f32,

    /// When the rail was pressed
    pressed_at: Instant,

    /// The latest pointer position
    pointer: Point,

    /// The last frame the autoscroll was stepped for, guarding against
    /// stepping twice for the same instant
    last_frame: Option<Instant>,
}

/// The outcome of stepping a held rail's autoscroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RailStep {
    /// The offset moved; the scroll should be notified and redrawn
    Moved,

    /// The autoscroll has not started yet (within the press delay); frames
    /// must keep coming
    Waiting,

    /// Nothing can move until the pointer moves again
    Idle,
}

/// The axis of the [`Scrollable`] content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Axis {
    /// The horizontal axis.
    X,

    /// The vertical axis.
    Y,
}

impl Axis {
    /// The length of the given size along this axis.
    fn length(self, size: impl Into<Size>) -> f32 {
        let size = size.into();
        match self {
            Axis::X => size.width,
            Axis::Y => size.height,
        }
    }

    /// The coordinate of the given `point` along this axis.
    fn coordinate(self, point: Point) -> f32 {
        match self {
            Axis::X => point.x,
            Axis::Y => point.y,
        }
    }

    /// The component of the given `vector` along this axis.
    fn get(self, vector: Vector) -> f32 {
        match self {
            Axis::X => vector.x,
            Axis::Y => vector.y,
        }
    }

    /// A [`Vector`] with the given `value` on this axis and `0.0` on the
    /// other.
    fn vector(self, value: f32) -> Vector {
        match self {
            Axis::X => Vector::new(value, 0.0),
            Axis::Y => Vector::new(0.0, value),
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self {
            offset_y: Offset::Absolute(0.0),
            offset_x: Offset::Absolute(0.0),
            smooth_scroll: true,
            direction: Direction::default(),
            source: None,
            glide: None,
            last_frame: None,
            trail: Trail::default(),
            fling: None,
            other_fingers: Vec::new(),
            last_translation: Vector::ZERO,
            interaction: Interaction::None,
            keyboard_modifiers: keyboard::Modifiers::default(),
            last_notified: None,
            notified_animation: None,
            notified_animation_ended: false,
            last_scrolled: None,
            is_scrollbar_visible: true,
            last_status: None,
            last_id: None,
        }
    }
}

impl operation::Scrollable for State {
    fn snap_to(
        &mut self,
        offset: RelativeOffset<Option<f32>>,
        animation: Animation,
        bounds: Rectangle,
        content: Size,
    ) {
        State::snap_to(self, offset, animation, bounds, content, Source::Operation);
    }

    fn scroll_to(
        &mut self,
        offset: AbsoluteOffset<Option<f32>>,
        animation: Animation,
        bounds: Rectangle,
        content: Size,
    ) {
        State::scroll_to(self, offset, animation, bounds, content, Source::Operation);
    }

    fn scroll_by(
        &mut self,
        offset: AbsoluteOffset,
        animation: Animation,
        bounds: Rectangle,
        content: Size,
    ) {
        State::scroll_by(self, offset, animation, bounds, content);
    }

    fn stop(&mut self, bounds: Rectangle, content: Size) {
        State::stop(self, bounds, content);
    }

    fn translate_to(
        &mut self,
        translation: Vector,
        animation: Animation,
        bounds: Rectangle,
        content: Size,
    ) {
        let offset =
            |scrollbar: &Scrollbar, translation: f32, viewport: f32, content: f32| match scrollbar
                .alignment
            {
                Anchor::Start => translation,
                Anchor::End => (content - viewport).max(0.0) - translation,
            };

        let offset = AbsoluteOffset {
            x: self
                .direction
                .horizontal()
                .map(|scrollbar| offset(scrollbar, translation.x, bounds.width, content.width)),
            y: self
                .direction
                .vertical()
                .map(|scrollbar| offset(scrollbar, translation.y, bounds.height, content.height)),
        };

        State::scroll_to(self, offset, animation, bounds, content, Source::Operation);
    }
}

/// An offset of a [`Scrollable`], in either absolute or relative units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Offset {
    /// An absolute offset, in pixels.
    Absolute(f32),

    /// A relative offset, as a fraction of the scrollable range.
    Relative(f32),
}

impl Offset {
    /// Returns whether this offset is snapped, i.e. relative.
    pub fn is_snapped(self) -> bool {
        matches!(self, Offset::Relative(_))
    }

    /// This offset, with an absolute one within the content.
    fn within(self, viewport: f32, content: f32) -> Self {
        match self {
            Offset::Absolute(_) => Offset::Absolute(self.absolute(viewport, content)),
            Offset::Relative(_) => self,
        }
    }

    fn absolute(self, viewport: f32, content: f32) -> f32 {
        match self {
            Offset::Absolute(absolute) => absolute.min((content - viewport).max(0.0)),
            Offset::Relative(percentage) => ((content - viewport) * percentage).max(0.0),
        }
    }

    fn translation(self, viewport: f32, content: f32, alignment: Anchor) -> f32 {
        let offset = self.absolute(viewport, content);

        match alignment {
            Anchor::Start => offset,
            Anchor::End => ((content - viewport).max(0.0) - offset).max(0.0),
        }
    }
}

/// The target of an in-progress smooth scroll.
///
/// The offsets are what the scroll settles at, so relative (snapped)
/// offsets stay snapped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// The X offset of the target, in [`Offset`] units.
    pub x: Offset,

    /// The Y offset of the target, in [`Offset`] units.
    pub y: Offset,

    /// The resolution of the offsets at the current bounds, the point the
    /// running segment eases towards.
    pub destination: Vector,
}

impl Target {
    /// Resolves the given offsets into a [`Target`].
    fn new(x: Offset, y: Offset, bounds: Rectangle, content: Size) -> Self {
        let destination = Vector::new(
            x.absolute(bounds.width, content.width),
            y.absolute(bounds.height, content.height),
        );

        Self { x, y, destination }
    }
}

/// The source of a scroll notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The user scrolled with a mouse wheel or touchpad.
    Wheel,

    /// The user scrolled by swiping with a touch.
    Touch,

    /// The user scrolled by dragging the scrollbar's scroller.
    Scrollbar,

    /// The user scrolled by auto-scrolling with the middle mouse button.
    AutoScroll,

    /// A scroll operation (`scroll_to`, `snap_to` or `scroll_by`) scrolled.
    Operation,

    /// A scroll [`Action`] scrolled.
    Action,

    /// The size of the content changed.
    Content,

    /// The size of the [`Scrollable`] changed.
    Resize,
}

/// An event describing a scroll of a [`Scrollable`].
#[derive(Debug, Clone, Copy)]
pub struct Scroll {
    /// The [`Viewport`] of the [`Scrollable`].
    pub viewport: Viewport,

    /// The original [`Viewport`] before the scroll event, if any.
    pub origin: Option<Viewport>,

    /// The [`Source`] of the scroll.
    pub source: Source,

    /// The [`Target`] of the scroll.
    ///
    /// A scroll that starts an animation is reported at once, before the
    /// [`Viewport`] moves, so its `origin` may equal its `viewport`.
    pub target: Option<Target>,
}

impl Scroll {
    /// Returns the [`Viewport`] that this scroll settles at.
    ///
    /// While a smooth scrolling animation is in progress, the returned
    /// [`Viewport`] carries the [`Target`]'s offsets — the offsets the
    /// scroll settles at — instead of the current ones.
    pub fn destination(&self) -> Viewport {
        Viewport {
            x: self
                .target
                .map(|target| target.x)
                .unwrap_or(self.viewport.x),
            y: self
                .target
                .map(|target| target.y)
                .unwrap_or(self.viewport.y),
            ..self.viewport
        }
    }
}

/// The current [`Viewport`] of the [`Scrollable`].
#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    /// The current X offset, in [`Offset`] units.
    pub x: Offset,

    /// The current Y offset, in [`Offset`] units.
    pub y: Offset,

    /// The bounds of the [`Scrollable`].
    pub bounds: Rectangle,

    /// The size of the content of the [`Scrollable`].
    pub content: Size,
}

impl Viewport {
    /// Returns the end of the [`Viewport`].
    pub fn end(&self) -> AbsoluteOffset {
        self.absolute_offset() + self.distance_to_end()
    }

    /// Returns a new [`Viewport`] aligned with the coordinates of the
    /// given one.
    pub fn slide(self, other: Self) -> Self {
        Self {
            x: other.x,
            y: other.y,
            ..self
        }
    }

    /// Returns the distance from the current scroll position to the end of
    /// the content, in pixels, per axis.
    ///
    /// This is the amount of content that can still be scrolled into view:
    /// it is zero when the content fits, or when the scroll is at the end.
    pub fn distance_to_end(&self) -> Vector {
        let AbsoluteOffset { x, y } = self.absolute_offset();

        Vector::new(
            (self.content.width - self.bounds.width - x).max(0.0),
            (self.content.height - self.bounds.height - y).max(0.0),
        )
    }

    /// Returns the [`AbsoluteOffset`] of the current [`Viewport`].
    pub fn absolute_offset(&self) -> AbsoluteOffset {
        let x = self.x.absolute(self.bounds.width, self.content.width);
        let y = self.y.absolute(self.bounds.height, self.content.height);

        AbsoluteOffset { x, y }
    }

    /// Returns the [`AbsoluteOffset`] of the current [`Viewport`], but with its
    /// alignment reversed.
    ///
    /// This method can be useful to switch the alignment of a [`Scrollable`]
    /// while maintaining its scrolling position.
    pub fn absolute_offset_reversed(&self) -> AbsoluteOffset {
        let AbsoluteOffset { x, y } = self.absolute_offset();

        AbsoluteOffset {
            x: (self.content.width - self.bounds.width).max(0.0) - x,
            y: (self.content.height - self.bounds.height).max(0.0) - y,
        }
    }

    /// Returns the [`RelativeOffset`] of the current [`Viewport`].
    pub fn relative_offset(&self) -> RelativeOffset {
        let AbsoluteOffset { x, y } = self.absolute_offset();

        let x = x / (self.content.width - self.bounds.width);
        let y = y / (self.content.height - self.bounds.height);

        RelativeOffset { x, y }
    }
}

/// An action to perform in response to a [`Scroll`].
///
/// This is the return type of the [`Scrollable::on_scroll`] handler. It lets
/// the handler react to a scroll notification by driving the [`Scrollable`]
/// further, or by publishing a message.
#[derive(Debug)]
pub enum Action<Message> {
    /// Do nothing.
    None,

    /// Scroll to the given [`AbsoluteOffset`], with the given [`Animation`].
    ///
    /// An axis set to `None` keeps its current position.
    ScrollTo(AbsoluteOffset<Option<f32>>, Animation),

    /// Snap to the given [`RelativeOffset`], with the given [`Animation`].
    ///
    /// An axis set to `None` keeps its current position.
    SnapTo(RelativeOffset<Option<f32>>, Animation),

    /// Publish the given message.
    Custom(Message),
}

impl<Message> Action<Message> {
    fn perform(
        self,
        state: &mut State,
        bounds: Rectangle,
        content: Size,
        shell: &mut Shell<'_, Message>,
    ) {
        match self {
            Action::None => {}
            Action::ScrollTo(absolute_offset, animation) => {
                state.scroll_to(absolute_offset, animation, bounds, content, Source::Action);
            }
            Action::SnapTo(relative_offset, animation) => {
                state.snap_to(relative_offset, animation, bounds, content, Source::Action);
            }
            Action::Custom(message) => {
                shell.publish(message);
            }
        }
    }
}

impl<Message> From<Message> for Action<Message> {
    fn from(message: Message) -> Self {
        Self::Custom(message)
    }
}

impl<Message> From<Option<Message>> for Action<Message> {
    fn from(message: Option<Message>) -> Self {
        match message {
            Some(message) => Self::Custom(message),
            None => Self::None,
        }
    }
}

/// The distance (in logical pixels) scrolled per wheel line.
///
/// Chromium scrolls a fixed 120 CSS pixels per classic wheel notch,
/// independent of the page's line height: the OS delta is normalized to
/// 120 units (`ui::MouseWheelEvent::kWheelDelta`) and passed through 1:1.
///
/// This value assumes the platform reports one line per notch (e.g. X11).
/// On platforms that report three lines per notch, `40.0` (Chromium's
/// `cc::kPixelsPerLineStep`) is the equivalent value.
const WHEEL_PX_PER_LINE: f32 = 120.0;

// The smooth scrolling behavior below (the easing curve, the animation
// durations, and the velocity-preserving retargeting) is derived from
// the Chromium project's wheel scroll animation
// (`cc/animation/scroll_offset_animation_curve.{h,cc}`), which is
// licensed under the BSD 3-Clause license:
// <https://chromium.googlesource.com/chromium/src/+/main/LICENSE>

/// The control points of the smooth scrolling easing curve.
///
/// This is the standard ease-in-out cubic bezier, as used by Chromium for
/// wheel scrolling: the scroll starts from rest, peaks mid-way, and
/// settles on the target at rest.
const SMOOTH_SCROLL_BEZIER_X1: f32 = 0.42;
const SMOOTH_SCROLL_BEZIER_X2: f32 = 0.58;

/// The divisor of the smooth scrolling animation duration, matching
/// Chromium's.
const SMOOTH_SCROLL_DURATION_DIVISOR: f32 = 60.0;

/// The delay (in seconds) between a wheel event and the next drawn frame.
///
/// Wheel events are processed between frames, and the smooth scrolling
/// animation is only stepped when the next frame is drawn. Starting the
/// animation one nominal frame *before* the event, where a nominal frame
/// is one unit of `SMOOTH_SCROLL_DURATION_DIVISOR`, ensures that the
/// first drawn frame already shows some progress, instead of repeating
/// the previous one.
///
/// A full frame is used rather than the mean delay of half a frame: it
/// guarantees that the first drawn frame visibly moves, even when the
/// event arrives right after a frame. The animation then settles one
/// frame early, which is imperceptible since the curve ends at rest.
const SMOOTH_SCROLL_FRAME_DELAY: f32 = 1.0 / SMOOTH_SCROLL_DURATION_DIVISOR;

/// The distances (in pixels) at which the smooth scrolling duration ramp
/// starts and ends.
const SMOOTH_SCROLL_DURATION_RAMP_START: f32 = WHEEL_PX_PER_LINE;
const SMOOTH_SCROLL_DURATION_RAMP_END: f32 = 480.0;

/// The shortest and longest smooth scrolling animation durations, in
/// `SMOOTH_SCROLL_DURATION_DIVISOR` units, matching Chromium's.
///
/// The duration is *inversely* proportional to the distance within these
/// bounds: short scrolls get a longer (softer) animation, while long
/// scrolls get a shorter (snappier) one.
const SMOOTH_SCROLL_DURATION_MIN: f32 = 6.0;
const SMOOTH_SCROLL_DURATION_MAX: f32 = 12.0;

/// The factor applied to the time it would take to cover the new distance
/// at the current velocity when retargeting a running animation, matching
/// Chromium's.
///
/// Bounding the new duration by this keeps a fast scroll from "rubber
/// banding" when a small new delta is added at high velocity.
const SMOOTH_SCROLL_RETARGET_VELOCITY_BOUND: f32 = 2.5;

/// The clamp for the initial slope of a retargeted animation, matching
/// Chromium's.
const SMOOTH_SCROLL_SLOPE_CLAMP: f32 = 1000.0;

// The held-rail behavior below (the press delay, the autoscroll
// velocity, and the page step) is derived from the Chromium
// project's compositor scrollbar controller (`cc/input/
// scrollbar_controller.{h,cc}` and `cc/input/scrollbar.h`), which is
// licensed under the BSD 3-Clause license:
// <https://chromium.googlesource.com/chromium/src/+/main/LICENSE>

/// The delay between a rail press and the start of the held-rail
/// autoscroll, matching Chromium's `cc::kInitialAutoscrollTimerDelay`.
///
/// During the delay, only the initial page step (animated like a wheel
/// scroll) is applied; a quick click therefore scrolls exactly one page.
const RAIL_AUTOSCROLL_DELAY: Duration = Duration::from_millis(250);

/// The factor converting a rail page step into the held-rail autoscroll
/// velocity, matching Chromium's `cc::kAutoscrollMultiplier`.
///
/// Chromium's main thread autoscroll applies the page step every 50 ms;
/// the equivalent constant velocity is the step times 20.
const RAIL_AUTOSCROLL_MULTIPLIER: f32 = 20.0;

/// The fraction of the viewport covered by a rail click's initial page
/// step, matching Chromium's `cc::kMinFractionToStepWhenPaging` (the
/// non-Mac page step).
const RAIL_PAGE_STEP_FRACTION: f32 = 0.875;

/// The distance (in pixels) within which the auto-scroll (middle mouse
/// button) movement is ignored.
const AUTOSCROLL_DEADZONE: f32 = 20.0;

/// The exponent of the auto-scroll velocity curve, which makes the
/// auto-scroll accelerate with the distance from the origin.
const AUTOSCROLL_SMOOTHNESS: f32 = 1.5;

/// The time constant (in seconds) of the exponential decay of a fling:
/// `0.998` per millisecond, the normal deceleration rate of `UIScrollView`.
const FLING_TIME_CONSTANT: f32 = 0.4995;

/// The velocities (in pixels per second) below which an axis does not start
/// to fling, and at which it stops.
const FLING_START_VELOCITY: f32 = 50.0;
const FLING_STOP_VELOCITY: f32 = 20.0;

/// The highest velocity (in pixels per second) of a finger, like Android's.
const FLING_MAX_VELOCITY: f32 = 8000.0;

/// How long (from the fling's last frame to the lift) and how fast (in
/// pixels per second) a flick must be to carry on the fling it stopped, so
/// that a finger that holds or nudges the list does not throw it.
const FLING_CARRY_WINDOW: Duration = Duration::from_millis(300);
const FLING_CARRY_MIN_VELOCITY: f32 = 300.0;

/// The highest velocity (in pixels per second) of flings that add up.
const FLING_MAX_CARRIED_VELOCITY: f32 = 3.0 * FLING_MAX_VELOCITY;

/// How far back the velocity of a finger is measured.
const FLING_WINDOW: Duration = Duration::from_millis(50);

/// How long a finger may be still before it is at rest.
const FLING_REST: Duration = Duration::from_millis(60);

/// The current time of an event.
fn now() -> Instant {
    #[cfg(test)]
    if let Some(now) = tests::CLOCK.get() {
        return now;
    }

    Instant::now()
}

impl State {
    /// The distance (in pixels) of a rail click's initial page step, given
    /// the length of the scrollable viewport.
    fn rail_page_step(viewport: f32) -> f32 {
        (viewport * RAIL_PAGE_STEP_FRACTION).max(1.0)
    }

    fn new() -> Self {
        State::default()
    }

    fn scroll(&mut self, delta: Vector<f32>, bounds: Rectangle, content: Size) {
        self.cancel();
        self.move_by(delta, bounds, content);
    }

    /// Moves the offsets by `delta`, within the content; an axis it does
    /// not move keeps its offset, e.g. a snap.
    fn move_by(&mut self, delta: Vector<f32>, bounds: Rectangle, content: Size) {
        for axis in [Axis::X, Axis::Y] {
            let (viewport, length) = (axis.length(bounds), axis.length(content));
            let delta = axis.get(delta);

            if delta != 0.0 && viewport < length {
                let offset = self.offset_mut(axis);

                *offset = Offset::Absolute(Self::clamp_offset(
                    offset.absolute(viewport, length) + delta,
                    viewport,
                    length,
                ));
            }
        }
    }

    /// Scrolls smoothly by `delta` from where the running glide rests,
    /// taking it over. The axes it moves move along with a jump.
    fn glide(&mut self, delta: Vector, bounds: Rectangle, content: Size, now: Instant) {
        let (pending, destination) = self.pending(delta, bounds, content);

        if destination == pending {
            // A notch on an axis that scrolls still stops a fling
            if (delta.x != 0.0 && content.width > bounds.width)
                || (delta.y != 0.0 && content.height > bounds.height)
            {
                self.stop_fling();
            }

            return;
        }

        let mut glide = self.glide_or_rest(bounds, content, now);

        for axis in [Axis::X, Axis::Y] {
            let (viewport, length) = (axis.length(bounds), axis.length(content));

            if axis.get(destination) != axis.get(pending) {
                let lane = glide.lane_mut(axis);

                lane.rest = axis.get(destination) - lane.origin(viewport, length);
                lane.is_delta = true;
            }
        }

        self.ease(glide, bounds, content, now);
    }

    /// Scrolls smoothly to the given offsets; an axis set to `None` keeps its
    /// course.
    fn animate_to(
        &mut self,
        x: Option<Offset>,
        y: Option<Offset>,
        bounds: Rectangle,
        content: Size,
        source: Source,
    ) {
        let _ = self.take_over(source, bounds, content, |state| {
            // Heading there already, in the same units: nothing to do
            if let Some(target) = state.absolute_target(bounds, content)
                && x.is_none_or(|x| x == target.x)
                && y.is_none_or(|y| y == target.y)
            {
                return;
            }

            let mut glide = state.glide_or_rest(bounds, content, now());

            for (axis, offset) in [(Axis::X, x), (Axis::Y, y)] {
                let Some(offset) = offset else {
                    continue;
                };

                let (viewport, length) = (axis.length(bounds), axis.length(content));
                let lane = glide.lane_mut(axis);
                let shift = lane.origin(viewport, length) - offset.absolute(viewport, length);

                lane.rebase(offset.within(viewport, length), shift);
                lane.rest = 0.0;
                lane.is_delta = false;
            }

            state.ease(glide, bounds, content, now());
        });
    }

    /// The running glide, or one at rest at the current offsets.
    fn glide_or_rest(&self, bounds: Rectangle, content: Size, now: Instant) -> Glide {
        self.glide.unwrap_or_else(|| {
            Glide::at(
                self.offset_x.within(bounds.width, content.width),
                self.offset_y.within(bounds.height, content.height),
                now,
            )
        })
    }

    /// Runs `glide`, stopping any fling; its segment restarts unless it
    /// rests where the running one does.
    fn ease(&mut self, glide: Glide, bounds: Rectangle, content: Size, now: Instant) {
        self.stop_fling();

        let running = self.destination(bounds, content);
        self.glide = Some(glide);

        if running == self.destination(bounds, content) {
            return;
        }

        // The scroll is requested between frames; start the segment one
        // nominal frame early so that the first drawn frame already shows
        // progress, but not before the last one, which would jump back
        let early = now - Duration::from_secs_f32(SMOOTH_SCROLL_FRAME_DELAY);

        self.retarget(
            bounds,
            content,
            self.last_frame.map_or(early, |frame| early.max(frame)),
        );
    }

    /// Where the running animation is heading, in absolute offsets, and where
    /// it would head with `delta` added, so that quick movements do not lose
    /// their (not yet scrolled) distance.
    fn pending(&self, delta: Vector, bounds: Rectangle, content: Size) -> (Vector, Vector) {
        let pending = self
            .destination(bounds, content)
            .unwrap_or_else(|| self.position(bounds, content));

        (pending, Self::clamp(pending + delta, bounds, content))
    }

    /// Restarts the segment of the glide at `now`, from where it is and at
    /// its velocity, towards where its lanes rest, so that scrolling flows
    /// instead of restarting.
    fn retarget(&mut self, bounds: Rectangle, content: Size, now: Instant) {
        let Some(mut glide) = self.glide else {
            return;
        };

        let position = glide.position_at(now);
        let velocity = glide.velocity_at(now);

        // Each lane starts from where it is, within the edges, and at its
        // velocity
        for axis in [Axis::X, Axis::Y] {
            let (viewport, length) = (axis.length(bounds), axis.length(content));
            let lane = glide.lane_mut(axis);
            let origin = lane.origin(viewport, length);
            let current = axis.get(position);
            let absolute = origin + current;
            let within = Self::clamp_offset(absolute, viewport, length);

            lane.start = if within == absolute {
                current
            } else {
                within - origin
            };
            lane.end = lane.destination(viewport, length) - origin;
        }

        let distance = Vector::new(glide.x.end - glide.x.start, glide.y.end - glide.y.start);

        // The signed dimension with the largest magnitude, like Chromium's
        let major = if distance.x.abs() > distance.y.abs() {
            Axis::X
        } else {
            Axis::Y
        };
        let max_dimension = major.get(distance);
        let major_velocity = major.get(velocity);

        // The new duration, bounded so that a small delta added at high
        // velocity does not "rubber band"; a bound with the wrong sign means
        // the new delta is against the current motion, and does not apply
        let mut duration = Self::smooth_scroll_duration(max_dimension.abs());
        if major_velocity.abs() > 0.01 {
            let bound = SMOOTH_SCROLL_RETARGET_VELOCITY_BOUND * max_dimension / major_velocity;

            if bound > 0.0 {
                duration = duration.min(bound);
            }
        }

        self.glide = Some(glide);

        if max_dimension.abs() < 0.01 || duration < 0.01 {
            // The new target is right on top of us: end the animation now
            self.settle(bounds, content);
            return;
        }

        // Adjust the initial slope of each lane so that it starts with its
        // velocity; a minor lane no more steeply than the major one can, and
        // none past an edge
        for axis in [Axis::X, Axis::Y] {
            let (viewport, length) = (axis.length(bounds), axis.length(content));
            let lane = glide.lane_mut(axis);
            let distance = axis.get(distance);

            lane.slope = if distance.abs() < 0.01 {
                0.0
            } else {
                let start = lane.origin(viewport, length) + lane.start;
                let end = (length - viewport).max(0.0);
                let (low, high) = Self::slope_range(start, distance, end);

                (axis.get(velocity) * (duration / distance))
                    .clamp(
                        -SMOOTH_SCROLL_SLOPE_CLAMP,
                        SMOOTH_SCROLL_RETARGET_VELOCITY_BOUND,
                    )
                    .clamp(low, high)
            };
        }

        glide.started = now;
        glide.duration = duration;

        self.glide = Some(glide);
        self.last_frame = Some(now);
    }

    /// Steps the smooth scrolling animation forward, towards the target
    /// offset.
    ///
    /// Returns `true` if the animation is still in progress.
    fn step(&mut self, now: Instant, bounds: Rectangle, content: Size) -> bool {
        let Some(mut glide) = self.glide else {
            return false;
        };

        if glide.progress(now) >= 1.0 {
            self.settle(bounds, content);
            return false;
        }

        glide.draw_at(now);
        self.glide = Some(glide);

        // A glide held at an edge, e.g. after the content shrank, has nothing
        // left to show
        if self.destination(bounds, content) == Some(self.drawn_position(bounds, content)) {
            self.settle(bounds, content);
            return false;
        }

        // Past an edge that moved towards where it rests, it goes on from
        // the edge instead of waiting there
        let is_past_edge = [Axis::X, Axis::Y].into_iter().any(|axis| {
            let (viewport, length) = (axis.length(bounds), axis.length(content));
            let lane = glide.lane(axis);
            let absolute = lane.origin(viewport, length) + lane.drawn;

            Self::clamp_offset(absolute, viewport, length) != absolute
        });

        if is_past_edge {
            self.retarget(bounds, content, now);

            let Some(glide) = &mut self.glide else {
                return false;
            };

            glide.draw_at(now);
        }

        self.draw(bounds, content);
        self.last_frame = Some(now);
        true
    }

    /// Sets the offsets to where the glide was drawn.
    fn draw(&mut self, bounds: Rectangle, content: Size) {
        if let Some(glide) = self.glide {
            self.offset_x = glide.x.drawn_offset(bounds.width, content.width);
            self.offset_y = glide.y.drawn_offset(bounds.height, content.height);
        }
    }

    /// Where the glide was drawn, in absolute offsets.
    fn drawn_position(&self, bounds: Rectangle, content: Size) -> Vector {
        self.glide.map_or_else(
            || self.position(bounds, content),
            |glide| {
                Vector::new(
                    glide
                        .x
                        .drawn_offset(bounds.width, content.width)
                        .absolute(bounds.width, content.width),
                    glide
                        .y
                        .drawn_offset(bounds.height, content.height)
                        .absolute(bounds.height, content.height),
                )
            },
        )
    }

    /// Starts a fling with the velocity of the finger that was just lifted,
    /// at `lifted` if the system reports it.
    fn start_fling(
        &mut self,
        stopped: Option<Fling>,
        direction: Direction,
        bounds: Rectangle,
        content: Size,
        lifted: Option<Instant>,
        now: Instant,
    ) {
        let velocity = direction.align(-self.trail.velocity(lifted.unwrap_or(now)));

        // Cover the time since the last move, up to a frame, so that the
        // first frame moves
        let frame = Duration::from_secs_f32(SMOOTH_SCROLL_FRAME_DELAY);
        let last_move = self.trail.samples.back().map_or(now, |(at, _)| *at);
        let started = last_move.max(now.checked_sub(frame).unwrap_or(now));

        // A quick flick the way the stopped fling went carries its velocity
        // on, as if the finger had not stopped it, like `UIScrollView`
        let carried = stopped
            .filter(|fling| now.saturating_duration_since(fling.last_frame) <= FLING_CARRY_WINDOW)
            .map_or(Vector::ZERO, |fling| fling.velocity_at(started));

        let limit = |scrollbar: Option<&Scrollbar>, velocity: f32, carried: f32| {
            if scrollbar.is_none() || velocity.abs() < FLING_START_VELOCITY {
                return 0.0;
            }

            let carried = if velocity * carried > 0.0 && velocity.abs() >= FLING_CARRY_MIN_VELOCITY
            {
                carried
            } else {
                0.0
            };

            (velocity.clamp(-FLING_MAX_VELOCITY, FLING_MAX_VELOCITY) + carried)
                .clamp(-FLING_MAX_CARRIED_VELOCITY, FLING_MAX_CARRIED_VELOCITY)
        };

        self.fling = Some(Fling {
            velocity: Vector::new(
                limit(direction.horizontal(), velocity.x, carried.x),
                limit(direction.vertical(), velocity.y, carried.y),
            ),
            last_frame: started,
        });

        // Drops the fling if there is nowhere to go
        let _ = self.step_fling(started, bounds, content);
    }

    /// Stops the fling, if any, so that no flick carries it on.
    fn stop_fling(&mut self) {
        self.stop_fling_on(true, true);
    }

    /// Stops the fling on the given axes, and the one a touch stopped, so
    /// that no flick carries it on there.
    fn stop_fling_on(&mut self, x: bool, y: bool) {
        let stop = |fling: &mut Option<Fling>| {
            if let Some(Fling { velocity, .. }) = fling {
                if x {
                    velocity.x = 0.0;
                }

                if y {
                    velocity.y = 0.0;
                }

                if *velocity == Vector::ZERO {
                    *fling = None;
                }
            }
        };

        stop(&mut self.fling);

        if let Interaction::TouchPending { stopped, .. }
        | Interaction::TouchScrolling { stopped, .. } = &mut self.interaction
        {
            stop(stopped);
        }
    }

    /// Moves the fling, if any, forward to `now`.
    ///
    /// Returns `true` if there was a fling.
    fn step_fling(&mut self, now: Instant, bounds: Rectangle, content: Size) -> bool {
        let Some(Fling {
            mut velocity,
            last_frame,
        }) = self.fling.take()
        else {
            return false;
        };

        let now = now.max(last_frame);
        let elapsed = (now - last_frame).as_secs_f32();

        let step = |axis: Axis, offset: &mut Offset, velocity: &mut f32| {
            if *velocity != 0.0 {
                let (viewport, content) = (axis.length(bounds), axis.length(content));
                let current = offset.absolute(viewport, content);
                let end = (content - viewport).max(0.0);

                let (position, remaining) = Fling::step(current, *velocity, elapsed, end);
                *offset = Offset::Absolute(position);
                *velocity = remaining;
            }
        };

        step(Axis::X, &mut self.offset_x, &mut velocity.x);
        step(Axis::Y, &mut self.offset_y, &mut velocity.y);

        if velocity != Vector::ZERO {
            self.fling = Some(Fling {
                velocity,
                last_frame: now,
            });
        }

        true
    }

    /// Cancels any in-progress smooth scrolling animation or fling, keeping the
    /// current offsets, and forgets the fling a touch stopped, so that no
    /// flick carries it on (the touch drag itself keeps it).
    ///
    /// This ensures that direct manipulation (scrollbar drags, touch scrolling,
    /// auto-scrolling) always takes priority over a pending wheel animation.
    /// Instant programmatic scrolling moves a glide along instead; see
    /// [`State::jump`].
    fn cancel(&mut self) {
        self.stop_fling();
        self.end_animation();
    }

    /// The animation and the absolute offsets, to tell whether a scroll
    /// changed anything.
    fn motion(&self, bounds: Rectangle, content: Size) -> (Option<Target>, Vector) {
        (
            self.absolute_target(bounds, content),
            self.position(bounds, content),
        )
    }

    /// The current absolute offsets.
    fn position(&self, bounds: Rectangle, content: Size) -> Vector {
        Target::new(self.offset_x, self.offset_y, bounds, content).destination
    }

    /// Where the glide heads, in absolute offsets.
    fn destination(&self, bounds: Rectangle, content: Size) -> Option<Vector> {
        let glide = self.glide?;

        Some(Vector::new(
            glide.x.destination(bounds.width, content.width),
            glide.y.destination(bounds.height, content.height),
        ))
    }

    /// The [`Target`] the glide settles at.
    fn absolute_target(&self, bounds: Rectangle, content: Size) -> Option<Target> {
        let glide = self.glide?;

        Some(Target::new(
            glide.x.settled(bounds.width, content.width),
            glide.y.settled(bounds.height, content.height),
            bounds,
            content,
        ))
    }

    /// Ends the glide where its lanes rest.
    fn settle(&mut self, bounds: Rectangle, content: Size) {
        if let Some(glide) = self.glide {
            self.offset_x = glide.x.settled(bounds.width, content.width);
            self.offset_y = glide.y.settled(bounds.height, content.height);
        }

        self.end_animation();
    }

    /// Runs `scroll`, which takes over the scroll for `source` only if it
    /// changed anything; returns whether it did. Stopping a fling alone is
    /// not a change.
    fn take_over(
        &mut self,
        source: Source,
        bounds: Rectangle,
        content: Size,
        scroll: impl FnOnce(&mut Self),
    ) -> bool {
        let before = self.motion(bounds, content);
        scroll(self);

        let changed = self.motion(bounds, content) != before;

        if changed {
            self.source = Some(source);
        }

        changed
    }

    /// Ends the running animation, if any, where it is.
    fn end_animation(&mut self) {
        self.glide = None;
        self.last_frame = None;
        self.notified_animation_ended |= self.notified_animation.is_some();
        self.notified_animation = None;
    }

    /// Clamps absolute scroll offsets to the range in which the given content
    /// can be scrolled inside the given bounds.
    fn clamp(offset: Vector, bounds: Rectangle, content: Size) -> Vector {
        Vector::new(
            Self::clamp_offset(offset.x, bounds.width, content.width),
            Self::clamp_offset(offset.y, bounds.height, content.height),
        )
    }

    /// Clamps an absolute scroll offset to the range in which the given content
    /// can be scrolled inside the given viewport.
    fn clamp_offset(offset: f32, viewport: f32, content: f32) -> f32 {
        if content > viewport {
            offset.clamp(0.0, content - viewport)
        } else {
            0.0
        }
    }

    /// The duration (in seconds) of a smooth scrolling segment covering the
    /// given distance (in pixels).
    ///
    /// The duration is inversely proportional to the distance within a ramp:
    /// short scrolls get a longer (softer) animation, while long scrolls get a
    /// shorter (snappier) one.
    fn smooth_scroll_duration(distance: f32) -> f32 {
        let slope = (SMOOTH_SCROLL_DURATION_MIN - SMOOTH_SCROLL_DURATION_MAX)
            / (SMOOTH_SCROLL_DURATION_RAMP_END - SMOOTH_SCROLL_DURATION_RAMP_START);
        let offset = SMOOTH_SCROLL_DURATION_MAX - SMOOTH_SCROLL_DURATION_RAMP_START * slope;

        (offset + distance * slope).clamp(SMOOTH_SCROLL_DURATION_MIN, SMOOTH_SCROLL_DURATION_MAX)
            / SMOOTH_SCROLL_DURATION_DIVISOR
    }

    /// The progress of the smooth scrolling easing curve at the bezier
    /// parameter `s` (see [`Self::bezier_solve`]), with the given initial
    /// slope.
    ///
    /// The curve is an ease-in-out cubic bezier whose initial control point is
    /// scaled by `slope` (a slope of `0.0` is the plain ease-in-out curve).
    fn smooth_scroll_y(s: f32, slope: f32) -> f32 {
        let y1 = SMOOTH_SCROLL_BEZIER_X1 * slope;
        let os = 1.0 - s;

        // y(s), with y2 = 1
        3.0 * y1 * s * os * os + 3.0 * s * s * os + s * s * s
    }

    /// The slope of the smooth scrolling easing curve (dy/dx) at the bezier
    /// parameter `s`, with the given initial slope.
    fn smooth_scroll_curve_slope(s: f32, slope: f32) -> f32 {
        let x1 = SMOOTH_SCROLL_BEZIER_X1;
        let x2 = SMOOTH_SCROLL_BEZIER_X2;
        let y1 = x1 * slope;
        let os = 1.0 - s;

        // x'(s) and y'(s), with y2 = 1
        let x_prime =
            3.0 * x1 * os * (1.0 - 3.0 * s) + 3.0 * x2 * s * (2.0 - 3.0 * s) + 3.0 * s * s;
        let y_prime = 3.0 * y1 * os * (1.0 - 3.0 * s) + 3.0 * s * (2.0 - 3.0 * s) + 3.0 * s * s;

        y_prime / x_prime
    }

    /// The range of initial slopes that keep a segment from `start` over
    /// `distance` within `[0, end]`.
    ///
    /// The curve is `y(s) = y1 a(s) + b(s)`, with `a, b >= 0`, so each `s`
    /// bounds `y1` linearly; a few samples are enough to stay within a pixel.
    fn slope_range(start: f32, distance: f32, end: f32) -> (f32, f32) {
        // The progress that keeps the segment within the edges
        let (low, high) = {
            let (a, b) = (-start / distance, (end - start) / distance);

            (a.min(b), a.max(b))
        };

        let mut range = (-SMOOTH_SCROLL_SLOPE_CLAMP, SMOOTH_SCROLL_SLOPE_CLAMP);

        for i in 1..32 {
            let s = i as f32 / 32.0;
            let os = 1.0 - s;
            let a = 3.0 * SMOOTH_SCROLL_BEZIER_X1 * s * os * os;
            let b = 3.0 * s * s * os + s * s * s;

            range.0 = range.0.max((low - b) / a);
            range.1 = range.1.min((high - b) / a);
        }

        // Both hold `0.0`: `y(s)` stays within `[0, 1]`
        (range.0.min(0.0), range.1.max(0.0))
    }

    /// Solves `x(s) = time` for `s` in `[0, 1]`, for the smooth scrolling
    /// bezier's x-axis.
    ///
    /// The x-axis is strictly increasing for the control points used here, so
    /// bisection converges unconditionally.
    fn bezier_solve(time: f32) -> f32 {
        if time <= 0.0 {
            return 0.0;
        }

        if time >= 1.0 {
            return 1.0;
        }

        let x1 = SMOOTH_SCROLL_BEZIER_X1;
        let x2 = SMOOTH_SCROLL_BEZIER_X2;

        let x = |s: f32| {
            let os = 1.0 - s;
            3.0 * x1 * s * os * os + 3.0 * x2 * s * s * os + s * s * s
        };

        let mut low = 0.0;
        let mut high = 1.0;

        for _ in 0..40 {
            let mid = (low + high) / 2.0;

            if x(mid) < time {
                low = mid;
            } else {
                high = mid;
            }
        }

        (low + high) / 2.0
    }

    /// Builds a [`Scroll`] notification for a new viewport or animation, and
    /// records that the user scrolled.
    fn notify_scroll(&mut self, bounds: Rectangle, content: Size) -> Option<Scroll> {
        let notification = self.notify_viewport(bounds, content);

        if notification.is_some() {
            self.last_scrolled = Some(now());
        }

        notification
    }

    /// Builds a [`Scroll`] notification for a new viewport or animation,
    /// recording it so that it is not reported again.
    fn notify_viewport(&mut self, bounds: Rectangle, content: Size) -> Option<Scroll> {
        if content.width <= bounds.width && content.height <= bounds.height {
            return None;
        }

        let viewport = Viewport {
            x: self.offset_x,
            y: self.offset_y,
            bounds,
            content,
        };

        // A new animation, or a new source of one, is reported before it
        // moves; an animation that ended, even in place, is reported too
        let animation = self.source.filter(|_| self.glide.is_some());
        let is_new_animation = (animation.is_some() && animation != self.notified_animation)
            || self.notified_animation_ended;
        self.notified_animation = animation;
        self.notified_animation_ended = false;

        // Don't publish redundant viewports to shell
        if let Some(last_notified) = self.last_notified {
            let last_absolute_offset = last_notified.absolute_offset();
            let current_absolute_offset = viewport.absolute_offset();

            let unchanged =
                |a: f32, b: f32| (a - b).abs() <= f32::EPSILON || (a.is_nan() && b.is_nan());

            if last_notified.bounds == bounds
                && last_notified.content == content
                && unchanged(last_absolute_offset.x, current_absolute_offset.x)
                && unchanged(last_absolute_offset.y, current_absolute_offset.y)
                && !is_new_animation
            {
                return None;
            }
        }

        // The notification's source: the scroll in progress or pending, or,
        // when the scroll position changed on its own, what changed in the
        // layout
        let source = if self.glide.is_some() {
            // An in-flight animation: report the segment's source, keeping it
            // so that the settle notification reports it too
            self.source
        } else {
            // A settled or pending scroll: consume the source
            self.source.take()
        }
        .unwrap_or_else(|| {
            if let Some(last_notified) = self.last_notified {
                if last_notified.content != content {
                    Source::Content
                } else {
                    Source::Resize
                }
            } else {
                // The first notification: the content was laid out
                Source::Content
            }
        });

        let origin = self.last_notified;
        self.last_notified = Some(viewport);

        Some(Scroll {
            viewport,
            origin,
            source,
            target: self.absolute_target(bounds, content),
        })
    }

    /// Jumps the scroll to the given `percentage` along the given axis,
    /// snapping it to the nearest logical position.
    fn scroll_to_percentage(
        &mut self,
        axis: Axis,
        percentage: f32,
        bounds: Rectangle,
        content: Size,
    ) {
        self.cancel();

        match axis {
            Axis::X => self.offset_x = Offset::Relative(percentage.clamp(0.0, 1.0)),
            Axis::Y => self.offset_y = Offset::Relative(percentage.clamp(0.0, 1.0)),
        }

        self.unsnap(axis, bounds, content);
    }

    /// Presses the rail of the given axis at `cursor_position`, starting
    /// the held-rail autoscroll.
    ///
    /// This mirrors Chromium's track press (`cc::ScrollbarController::
    /// HandlePointerDown`): a page step is applied immediately, animated
    /// like a wheel scroll (or immediately when smooth scrolling is
    /// disabled), and, while the button is held, a constant-velocity
    /// autoscroll runs after a delay until the scroller reaches the
    /// pointer (stepped on each frame, via [`Self::step_rail`]).
    fn press_rail(
        &mut self,
        axis: Axis,
        scrollbar: &internals::Scrollbar,
        cursor_position: Point,
        smooth: bool,
        now: Instant,
        bounds: Rectangle,
        content: Size,
    ) {
        let Some(scroller) = scrollbar.scroller else {
            return;
        };

        // Which side of the scroller was pressed, in cursor space: valid
        // for both anchors, as the scroller's bounds already account for
        // the `Anchor::End` mirroring
        let cursor_direction =
            if axis.coordinate(cursor_position) < axis.coordinate(scroller.bounds.position()) {
                -1.0
            } else {
                1.0
            };

        // The offset at which the scroller's leading edge (toward the
        // pointer) reaches the pointer: a `grabbed_at` of `0.0` is the
        // scroller's start edge, `1.0` its end edge
        let grabbed_at = if cursor_direction < 0.0 { 0.0 } else { 1.0 };
        let stop = Offset::Relative(scrollbar.scroll_percentage(axis, grabbed_at, cursor_position))
            .absolute(axis.length(bounds), axis.length(content));

        // The direction, in offset units: the offset-space sign of the stop
        // line, which accounts for the anchor's mirroring
        let direction = (stop - self.axis_offset(axis, bounds, content)).signum();
        if direction == 0.0 {
            // The pointer is on the stop line: there is nothing to scroll
            return;
        }

        let page_step = Self::rail_page_step(axis.length(bounds));

        // The initial page step: animated like a wheel scroll, or applied
        // immediately when smooth scrolling is disabled
        if smooth {
            self.glide(axis.vector(direction * page_step), bounds, content, now);
        } else {
            self.scroll(axis.vector(direction * page_step), bounds, content);
        }

        self.interaction = Interaction::RailHeld(RailHeld {
            axis,
            direction,
            cursor_direction,
            velocity: page_step * RAIL_AUTOSCROLL_MULTIPLIER,
            pressed_at: now,
            pointer: cursor_position,
            last_frame: None,
        });
    }

    /// Steps the held-rail autoscroll of the given axis on a frame.
    ///
    /// Returns `None` if the scrollbar disappeared while the rail was held,
    /// in which case the interaction must be dropped (like Chromium does
    /// when its scrollbar is unregistered); otherwise, the outcome of the
    /// step.
    fn step_rail(
        &mut self,
        rail: &mut RailHeld,
        now: Instant,
        scrollbar: Option<&internals::Scrollbar>,
        bounds: Rectangle,
        content: Size,
    ) -> Option<RailStep> {
        let axis = rail.axis;

        let scrollbar = scrollbar?;

        // The autoscroll starts after the press delay, while the initial
        // page step is still easing
        if now - rail.pressed_at < RAIL_AUTOSCROLL_DELAY {
            return Some(RailStep::Waiting);
        }

        // `last_frame` guards against stepping twice for the same instant
        if rail.last_frame == Some(now) {
            return Some(RailStep::Waiting);
        }

        // The time since the last step; the first step starts from the
        // nominal start of the autoscroll, not from the press
        let last_frame = rail.last_frame;
        rail.last_frame = Some(now);
        let time_delta = last_frame.map_or(
            (now - rail.pressed_at) - RAIL_AUTOSCROLL_DELAY,
            |last_frame| now - last_frame,
        );
        if time_delta.is_zero() {
            return Some(RailStep::Waiting);
        }

        let scroller = scrollbar.scroller?;

        let current = self.axis_offset(axis, bounds, content);

        // The offset at which the scroller's leading edge (the edge on the
        // pressed side, in cursor space) reaches the pointer
        let grabbed_at = if rail.cursor_direction > 0.0 {
            1.0
        } else {
            0.0
        };
        let stop = Offset::Relative(scrollbar.scroll_percentage(axis, grabbed_at, rail.pointer))
            .absolute(axis.length(bounds), axis.length(content));

        // The autoscroll pauses while the pointer is on the rail but no
        // longer on the pressed side of the (moving) scroller, and
        // continues while the pointer is off the rail, mirroring Chromium's
        // behavior when the pointer leaves the scrollbar layer
        let on_pressed_side = if rail.cursor_direction > 0.0 {
            axis.coordinate(rail.pointer)
                > axis.coordinate(scroller.bounds.position()) + axis.length(scroller.bounds)
        } else {
            axis.coordinate(rail.pointer) < axis.coordinate(scroller.bounds.position())
        };
        if scrollbar.total_bounds.contains(rail.pointer) && !on_pressed_side {
            return Some(RailStep::Idle);
        }

        // ... and it stops while the scroller's leading edge has reached
        // the pointer
        let remaining = if rail.direction > 0.0 {
            stop - current
        } else {
            current - stop
        };
        if remaining <= 0.0 {
            return Some(RailStep::Idle);
        }

        // A constant-velocity step, clamped so that the scroller does not
        // cross the pointer within the frame
        let delta = rail.direction * (rail.velocity * time_delta.as_secs_f32()).min(remaining);

        self.scroll(axis.vector(delta), bounds, content);

        Some(if self.axis_offset(axis, bounds, content) != current {
            RailStep::Moved
        } else {
            // The step was clamped away (e.g. at the end of the content):
            // nothing can move until the pointer moves again
            RailStep::Idle
        })
    }

    /// Snaps the scroll to the given [`RelativeOffset`], with the given
    /// [`Animation`].
    fn snap_to(
        &mut self,
        offset: RelativeOffset<Option<f32>>,
        animation: Animation,
        bounds: Rectangle,
        content: Size,
        source: Source,
    ) {
        // Snap the targeted axes relative to the content
        let x = offset.x.map(|x| Offset::Relative(x.clamp(0.0, 1.0)));
        let y = offset.y.map(|y| Offset::Relative(y.clamp(0.0, 1.0)));

        if self.should_scroll_smoothly(animation) {
            self.animate_to(x, y, bounds, content, source);
        } else {
            self.jump(x, y, bounds, content, source);
        }
    }

    /// Scrolls to the given [`AbsoluteOffset`], with the given [`Animation`].
    fn scroll_to(
        &mut self,
        offset: AbsoluteOffset<Option<f32>>,
        animation: Animation,
        bounds: Rectangle,
        content: Size,
        source: Source,
    ) {
        if !self.should_scroll_smoothly(animation) {
            self.jump(
                offset.x.map(|x| Offset::Absolute(x.max(0.0))),
                offset.y.map(|y| Offset::Absolute(y.max(0.0))),
                bounds,
                content,
                source,
            );

            return;
        }

        // Scroll the targeted axes to their clamped absolute offsets
        let x = offset
            .x
            .map(|x| Offset::Absolute(Self::clamp_offset(x, bounds.width, content.width)));
        let y = offset
            .y
            .map(|y| Offset::Absolute(Self::clamp_offset(y, bounds.height, content.height)));

        self.animate_to(x, y, bounds, content, source);
    }

    /// Moves to the given offsets at once, for the given [`Source`].
    ///
    /// A glide moves along: a lane that scrolls by a delta (the wheel,
    /// `scroll_by`, a rail page) keeps what it had left to go, at most what
    /// it added, and the glide keeps its source; any other lane stops. A
    /// fling stops on the axes the jump moves. [`State::stop`] stops both.
    ///
    /// An application that follows the end of a growing list should stop
    /// snapping once [`Scroll`] reports the wheel, which happens as soon as
    /// the wheel moves; otherwise each snap keeps only what the wheel has
    /// left to go.
    fn jump(
        &mut self,
        x: Option<Offset>,
        y: Option<Offset>,
        bounds: Rectangle,
        content: Size,
        source: Source,
    ) {
        let before = self.motion(bounds, content);

        if let Some(mut glide) = self.glide {
            for (axis, offset) in [(Axis::X, x), (Axis::Y, y)] {
                let lane = glide.lane_mut(axis);

                let Some(offset) = offset else {
                    if !lane.is_delta {
                        lane.stop();
                    }

                    continue;
                };

                // The jump shows at once, with what the lane had left to go
                // still to come
                let (viewport, length) = (axis.length(bounds), axis.length(content));
                let rest = lane.rest;
                lane.rebase(offset.within(viewport, length), -lane.drawn);

                if lane.is_delta {
                    lane.rest = lane.rest.clamp(rest.min(0.0), rest.max(0.0));
                } else {
                    lane.stop();
                }

                *self.offset_mut(axis) = offset;
            }

            self.glide = Some(glide);

            // Nothing left to show, e.g. pushed against an edge
            if self.destination(bounds, content) == Some(self.drawn_position(bounds, content)) {
                self.settle(bounds, content);

                if self.motion(bounds, content) != before {
                    self.source = Some(source);
                }
            } else if glide.x.rest != glide.x.end || glide.y.rest != glide.y.end {
                self.retarget(bounds, content, now());
            }

            return;
        }

        if let Some(x) = x {
            self.offset_x = x;
        }

        if let Some(y) = y {
            self.offset_y = y;
        }

        // A fling goes on along the axes the jump does not move
        let moved = self.position(bounds, content) - before.1;
        self.stop_fling_on(moved.x != 0.0, moved.y != 0.0);

        if self.motion(bounds, content) != before {
            self.source = Some(source);
        }
    }

    /// Stops the glide and the fling, including one a touch stopped, where
    /// they are; an axis the glide has not moved keeps its snap.
    fn stop(&mut self, bounds: Rectangle, content: Size) {
        let _ = self.take_over(Source::Operation, bounds, content, |state| {
            if let Some(glide) = state.glide {
                for axis in [Axis::X, Axis::Y] {
                    let lane = glide.lane(axis);

                    if lane.base.is_snapped() && lane.drawn.abs() < 0.5 {
                        *state.offset_mut(axis) = lane.base;
                    }
                }
            }

            state.cancel();
        });
    }

    /// Scrolls by the provided [`AbsoluteOffset`], with the given
    /// [`Animation`].
    fn scroll_by(
        &mut self,
        offset: AbsoluteOffset,
        animation: Animation,
        bounds: Rectangle,
        content: Size,
    ) {
        let delta = Vector::new(offset.x, offset.y);

        if self.should_scroll_smoothly(animation) {
            let _ = self.take_over(Source::Operation, bounds, content, |state| {
                state.glide(delta, bounds, content, now());
            });
        } else {
            // Only the axes that move change, keeping a snapped one as it is
            let axis = |offset: Offset, delta: f32, viewport: f32, content: f32| {
                let current = offset.absolute(viewport, content);
                let new = Self::clamp_offset(current + delta, viewport, content);

                (new != current).then_some(Offset::Absolute(new))
            };

            let x = axis(self.offset_x, delta.x, bounds.width, content.width);
            let y = axis(self.offset_y, delta.y, bounds.height, content.height);

            self.jump(x, y, bounds, content, Source::Operation);
        }
    }

    /// Whether the given [`Animation`] requests a smooth scroll, given the
    /// widget's smooth scrolling setting.
    fn should_scroll_smoothly(&self, animation: Animation) -> bool {
        match animation {
            Animation::Auto => self.smooth_scroll,
            Animation::Instant => false,
            Animation::Smooth => true,
        }
    }

    /// Handles the interaction of the user with the [`Scrollable`], up to (but
    /// not including) the delegation of the event to the content.
    ///
    /// Returns the [`Interact`] effects to materialize on the [`Shell`] and
    /// whether the event must be delegated to the content.
    fn interact(
        &mut self,
        event: &Event,
        bounds: Rectangle,
        content: Size,
        cursor: mouse::Cursor,
        cursor_over_scrollable: Option<Point>,
        scrollbars: &Scrollbars,
        mouse_over_scrollbar: Option<Axis>,
        direction: Direction,
        smooth_scroll: bool,
        click_to_scroll: bool,
    ) -> Interact {
        let mut interact = Interact::default();

        // Clear the scroll transaction, if the user is no longer scrolling
        if let Some(last_scrolled) = self.last_scrolled {
            let clear_transaction = match event {
                Event::Mouse(
                    mouse::Event::ButtonPressed(_)
                    | mouse::Event::ButtonReleased(_)
                    | mouse::Event::CursorLeft,
                ) => true,
                Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                    now().saturating_duration_since(last_scrolled) > Duration::from_millis(100)
                }
                _ => now().saturating_duration_since(last_scrolled) > Duration::from_millis(1500),
            };

            if clear_transaction {
                self.last_scrolled = None;
            }
        }

        // A finger that lands on a fling stops it, whatever it touches
        let stopped = if cursor_over_scrollable.is_some()
            && matches!(event, Event::Touch(touch::Event::FingerPressed { .. }))
        {
            self.fling.take()
        } else {
            None
        };

        let mut translation = self.last_translation;

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            // Step the smooth scrolling animation, if any; `last_frame`
            // guards against stepping twice for the same instant
            if self.last_frame != Some(*now) && self.step(*now, bounds, content) {
                // A programmatic scroll is not the user's
                let notification =
                    if matches!(self.source, Some(Source::Operation | Source::Action)) {
                        self.notify_viewport(bounds, content)
                    } else {
                        self.notify_scroll(bounds, content)
                    };

                if let Some(notification) = notification {
                    interact.scroll = Some(notification);
                }
            }

            if self.step_fling(*now, bounds, content) {
                self.source = Some(Source::Touch);

                if let Some(notification) = self.notify_scroll(bounds, content) {
                    interact.scroll = Some(notification);
                }

                interact.request_redraw = self.fling.is_some();
            }

            translation = self.translation(direction, bounds.size(), content);
            self.last_translation = translation;

            // Step the held-rail autoscroll, if any; the geometry is rebuilt
            // from the current translation, so that the pause and stop
            // conditions are evaluated against the scroller as of this frame
            if let Interaction::RailHeld(mut rail) = self.interaction {
                let scrollbars = Scrollbars::new(translation, direction, bounds, content);

                let scrollbar = match rail.axis {
                    Axis::X => scrollbars.x.as_ref(),
                    Axis::Y => scrollbars.y.as_ref(),
                };

                let step = self
                    .step_rail(&mut rail, *now, scrollbar, bounds, content)
                    .map(|step| (Interaction::RailHeld(rail), step));

                match step {
                    Some((interaction, step)) => {
                        self.interaction = interaction;

                        match step {
                            RailStep::Moved => {
                                self.source = Some(Source::Scrollbar);

                                if let Some(notification) = self.notify_scroll(bounds, content) {
                                    interact.scroll = Some(notification);
                                }

                                interact.request_redraw = true;
                            }
                            RailStep::Waiting => interact.request_redraw = true,
                            RailStep::Idle => {}
                        }
                    }
                    // The scrollbar disappeared while the rail was held: drop
                    // the interaction, like Chromium does when its scrollbar
                    // is unregistered
                    None => self.interaction = Interaction::None,
                }
            }

            if self.glide.is_some() {
                interact.request_redraw = true;
            } else if let Interaction::AutoScrolling {
                origin,
                current,
                last_frame,
            } = self.interaction
            {
                if last_frame == Some(*now) {
                    interact.request_redraw = true;
                } else {
                    self.interaction = Interaction::AutoScrolling {
                        origin,
                        current,
                        last_frame: None,
                    };

                    let mut delta = current - origin;

                    if delta.x.abs() < AUTOSCROLL_DEADZONE {
                        delta.x = 0.0;
                    }

                    if delta.y.abs() < AUTOSCROLL_DEADZONE {
                        delta.y = 0.0;
                    }

                    if delta.x != 0.0 || delta.y != 0.0 {
                        let time_delta =
                            last_frame.map_or(Duration::ZERO, |last_frame| *now - last_frame);

                        let scroll_factor = time_delta.as_secs_f32();

                        self.scroll(
                            direction.mask(direction.align(Vector::new(
                                delta.x.signum()
                                    * delta.x.abs().powf(AUTOSCROLL_SMOOTHNESS)
                                    * scroll_factor,
                                delta.y.signum()
                                    * delta.y.abs().powf(AUTOSCROLL_SMOOTHNESS)
                                    * scroll_factor,
                            ))),
                            bounds,
                            content,
                        );

                        self.source = Some(Source::AutoScroll);

                        let notification = self.notify_scroll(bounds, content);
                        let has_scrolled = notification.is_some();

                        if let Some(notification) = notification {
                            interact.scroll = Some(notification);
                        }

                        if has_scrolled || time_delta.is_zero() {
                            self.interaction = Interaction::AutoScrolling {
                                origin,
                                current,
                                last_frame: Some(*now),
                            };

                            interact.request_redraw = true;
                        }
                    }
                }
            }

            if interact.scroll.is_none() {
                interact.scroll = self.notify_viewport(bounds, content);
            }

            // A source that did not produce a notification must not be
            // attributed to a later one
            if self.glide.is_none() {
                self.source = None;
            }
        }

        // A held rail: track the pointer for the autoscroll's pause and stop
        // conditions; a moved pointer re-evaluates them, waking the animation
        if let Interaction::RailHeld(mut rail) = self.interaction
            && let Some(position) = rail_moved(event, cursor, rail.pointer)
        {
            rail.pointer = position;
            self.interaction = Interaction::RailHeld(rail);
            interact.request_redraw = true;
        }

        // A scroller being dragged follows the pointer 1:1, until the button
        // is released
        if let Some((axis, scroller_grabbed_at)) = self.interaction.scroller_grabbed() {
            match event {
                Event::Mouse(mouse::Event::CursorMoved { .. })
                | Event::Touch(touch::Event::FingerMoved { .. }) => {
                    if let Some(scrollbar) = scrollbars.scrollbar(axis) {
                        let Some(cursor_position) = cursor.observe().position() else {
                            interact.stop = true;
                            return interact;
                        };

                        self.scroll_to_percentage(
                            axis,
                            scrollbar.scroll_percentage(axis, scroller_grabbed_at, cursor_position),
                            bounds,
                            content,
                        );

                        self.source = Some(Source::Scrollbar);

                        if let Some(notification) = self.notify_scroll(bounds, content) {
                            interact.scroll = Some(notification);
                        }

                        interact.capture = true;
                    }
                }
                _ => {}
            }
        } else if let Some(axis) = mouse_over_scrollbar {
            // Otherwise, a press on a scrollbar under the cursor grabs its
            // scroller, jump-drags it (with `Shift`, or with a plain press
            // when `click_to_scroll` is enabled), or presses the rail
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                | Event::Touch(touch::Event::FingerPressed { .. }) => {
                    let Some(cursor_position) = cursor.position() else {
                        interact.stop = true;
                        return interact;
                    };

                    if let Some((scrollbar, hit)) = scrollbars.hit(axis, cursor_position) {
                        match hit {
                            // The scroller: jump to the click position and
                            // drag it from there
                            Hit::Scroller { grabbed_at } => {
                                self.scroll_to_percentage(
                                    axis,
                                    scrollbar.scroll_percentage(axis, grabbed_at, cursor_position),
                                    bounds,
                                    content,
                                );

                                self.interaction = Interaction::ScrollerGrabbed(axis, grabbed_at);
                            }
                            // A "jump click" on the rail — a `Shift`-click by
                            // default, or a plain click when `click_to_scroll`
                            // is enabled: jump the scroller to the click
                            // position and drag it from there, like
                            // Chromium's `Shift`+click on the track
                            Hit::Rail if self.keyboard_modifiers.shift() != click_to_scroll => {
                                self.scroll_to_percentage(
                                    axis,
                                    scrollbar.scroll_percentage(axis, 0.5, cursor_position),
                                    bounds,
                                    content,
                                );

                                self.interaction = Interaction::ScrollerGrabbed(axis, 0.5);
                            }
                            // A paging rail press — a plain click by default,
                            // or a `Shift`-click when `click_to_scroll` is
                            // enabled: a page step (animated like a wheel
                            // scroll) and, while the button is held, a
                            // constant-velocity autoscroll until the scroller
                            // reaches the pointer, like Chromium's track
                            // autoscroll
                            Hit::Rail => {
                                self.press_rail(
                                    axis,
                                    scrollbar,
                                    cursor_position,
                                    smooth_scroll,
                                    now(),
                                    bounds,
                                    content,
                                );

                                interact.request_redraw = true;
                            }
                        }

                        self.source = Some(Source::Scrollbar);

                        if let Some(notification) = self.notify_scroll(bounds, content) {
                            interact.scroll = Some(notification);
                        }

                        interact.capture = true;
                    }
                }
                _ => {}
            }
        }

        // A finger that lands while another scrolls is neither the content's
        // nor an enclosing scrollable's, until it lifts; once that one lifts,
        // the first to move takes the scroll over
        if let Event::Touch(touch) = event {
            let other = |id| {
                self.other_fingers
                    .iter()
                    .position(|(other, _)| *other == id)
            };

            let is_other = match *touch {
                touch::Event::FingerPressed { id, .. } => {
                    // A finger that lifted unseen
                    if let Some(index) = other(id) {
                        let _ = self.other_fingers.remove(index);
                    }

                    match (self.interaction, cursor_over_scrollable) {
                        (Interaction::TouchScrolling { id: scrolling, .. }, Some(position))
                            if scrolling != id =>
                        {
                            self.other_fingers.push((id, position));
                            true
                        }
                        (Interaction::TouchScrolling { .. }, _) => false,
                        // A new touch: any left are resting, or lifted unseen
                        _ => {
                            self.other_fingers.clear();
                            false
                        }
                    }
                }
                touch::Event::FingerMoved {
                    id,
                    position: at,
                    time,
                } => match other(id) {
                    Some(index) if matches!(self.interaction, Interaction::None) => {
                        let (id, position) = self.other_fingers.remove(index);

                        self.trail.start(at, time);
                        self.interaction = Interaction::TouchScrolling {
                            id,
                            position,
                            origin: None,
                            stopped: None,
                        };

                        false
                    }
                    Some(index) => {
                        if let Some(position) = cursor.observe().position() {
                            self.other_fingers[index].1 = position;
                        }

                        true
                    }
                    None => false,
                },
                touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. } => {
                    other(id)
                        .map(|index| self.other_fingers.remove(index))
                        .is_some()
                }
            };

            if is_other {
                interact.capture = true;
                interact.stop = true;
                return interact;
            }
        }

        // The content must not see the press; the finger may still drag
        if stopped.is_some()
            && mouse_over_scrollbar.is_none()
            && let Event::Touch(touch::Event::FingerPressed { id, position, time }) = event
            && let Some(origin) = cursor_over_scrollable
        {
            self.trail.start(*position, *time);
            self.interaction = Interaction::TouchPending {
                id: *id,
                origin,
                stopped,
            };
            interact.capture = true;
            interact.stop = true;
            return interact;
        }

        if matches!(self.interaction, Interaction::AutoScrolling { .. })
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. })
                    | Event::Touch(_)
                    | Event::Keyboard(_)
            )
        {
            self.interaction = Interaction::None;
            interact.capture = true;
            interact.invalidate_layout = true;
            interact.request_redraw = true;
            interact.stop = true;
            return interact;
        }

        if self.last_scrolled.is_none()
            || !matches!(event, Event::Mouse(mouse::Event::WheelScrolled { .. }))
        {
            let cursor = match cursor_over_scrollable {
                Some(cursor_position)
                    if mouse_over_scrollbar.is_none() && !self.interaction.scrollers_grabbed() =>
                {
                    mouse::Cursor::Available(cursor_position + translation)
                }
                _ => cursor.obstruct() + translation,
            };

            interact.content = Some(Content { cursor });
        }

        interact
    }

    /// Handles the part of the interaction that happens after the event is
    /// delegated to the content.
    ///
    /// Returns the [`Update`] effects to materialize on the [`Shell`].
    fn update(
        &mut self,
        event: &Event,
        bounds: Rectangle,
        content: Size,
        cursor: mouse::Cursor,
        cursor_over_scrollable: Option<Point>,
        mouse_over_scrollbar: Option<Axis>,
        direction: Direction,
        smooth_scroll: bool,
        auto_scroll: bool,
        is_event_captured: bool,
    ) -> Update {
        let mut update = Update::default();

        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                | Event::Touch(touch::Event::FingerLifted { .. } | touch::Event::FingerLost { .. })
        ) {
            // Another finger
            if let Event::Touch(
                touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. },
            ) = event
                && self
                    .interaction
                    .finger()
                    .is_some_and(|finger| finger != *id)
            {
                return update;
            }

            if let Interaction::TouchScrolling { stopped, .. } = self.interaction
                && self.other_fingers.is_empty()
                && let Event::Touch(touch::Event::FingerLifted { time, .. }) = event
            {
                self.start_fling(stopped, direction, bounds, content, *time, now());
                update.request_redraw = self.fling.is_some();
            }

            self.interaction = Interaction::None;
            return update;
        }

        // A press captured by the content (e.g. a button) still scrolls once
        // the finger moves past the slop; the content then forgets the press
        match (event, self.interaction) {
            (
                Event::Touch(touch::Event::FingerPressed {
                    id,
                    position: at,
                    time,
                }),
                Interaction::None,
            ) if is_event_captured => {
                if let Some(origin) = cursor_over_scrollable {
                    self.trail.start(*at, *time);
                    self.interaction = Interaction::TouchPending {
                        id: *id,
                        origin,
                        stopped: None,
                    };
                }

                return update;
            }
            (
                Event::Touch(touch::Event::FingerMoved {
                    id,
                    position: at,
                    time,
                }),
                Interaction::TouchPending {
                    id: pending,
                    origin,
                    stopped,
                },
            ) if *id == pending => {
                // The content consumes the drag (e.g. a text selection)
                if is_event_captured {
                    self.interaction = Interaction::None;
                    return update;
                }

                // An enclosing scrollable obstructs the cursor once the finger
                // leaves it
                let Some(position) = cursor.observe().position() else {
                    return update;
                };

                self.trail.push(*at, *time);

                // Only movement this scrollable can follow turns into a scroll;
                // any other is left to an enclosing one
                if !is_past_slop(position - origin, direction, bounds, content) {
                    return update;
                }

                self.interaction = Interaction::TouchScrolling {
                    id: pending,
                    position: origin,
                    origin: None,
                    stopped,
                };
                update.cancel_touch = Some((pending, position));
            }
            _ => {}
        }

        if is_event_captured {
            return update;
        }

        match event {
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if !cursor.land().is_over(bounds) {
                    return update;
                }

                let (delta, is_significant) = match *delta {
                    mouse::ScrollDelta::Lines { x, y } => {
                        let is_shift_pressed = self.keyboard_modifiers.shift();

                        // macOS automatically inverts the axes when Shift is
                        // pressed
                        let (x, y) = if cfg!(target_os = "macos") && is_shift_pressed {
                            (y, x)
                        } else {
                            (x, y)
                        };

                        let movement = if !is_shift_pressed {
                            Vector::new(x, y)
                        } else {
                            Vector::new(y, x)
                        };

                        (
                            -movement * WHEEL_PX_PER_LINE,
                            x.abs() >= 0.5 || y.abs() >= 0.5,
                        )
                    }
                    // Pixel deltas (e.g. from high-precision touchpads) are
                    // already smooth, so scrolling them immediately avoids
                    // double-smoothing them
                    mouse::ScrollDelta::Pixels { x, y } => (-Vector::new(x, y), false),
                };

                // Only the axes with a scrollbar move
                let aligned = direction.align(delta);
                let delta = direction.mask(aligned);

                let changed = self.take_over(Source::Wheel, bounds, content, |state| {
                    if smooth_scroll && is_significant {
                        state.glide(delta, bounds, content, now());
                    } else if delta != Vector::ZERO || aligned == Vector::ZERO {
                        // A delta only across this scrollable leaves it, and
                        // its fling, alone
                        state.scroll(delta, bounds, content);
                    }
                });

                // A notch that changes nothing is left to an enclosing
                // scrollable, unless the wheel scrolls this one already
                let notification = if changed {
                    self.notify_scroll(bounds, content)
                } else {
                    None
                };
                let has_scrolled = notification.is_some();

                if let Some(notification) = notification {
                    update.scroll = Some(notification);
                }

                // A source that did not produce a notification must not be
                // attributed to a later one
                if !has_scrolled && self.glide.is_none() {
                    self.source = None;
                }

                if has_scrolled || self.last_scrolled.is_some() {
                    update.capture = true;
                }

                if self.glide.is_some() {
                    update.request_redraw = true;
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle))
                if auto_scroll && matches!(self.interaction, Interaction::None) =>
            {
                let Some(origin) = cursor_over_scrollable else {
                    return update;
                };

                self.stop_fling();
                self.interaction = Interaction::AutoScrolling {
                    origin,
                    current: origin,
                    last_frame: None,
                };

                update.capture = true;
                update.invalidate_layout = true;
                update.request_redraw = true;
            }
            Event::Touch(event)
                if matches!(self.interaction, Interaction::TouchScrolling { .. })
                    || mouse_over_scrollbar.is_none() =>
            {
                match event {
                    touch::Event::FingerPressed {
                        id,
                        position: at,
                        time,
                    } => {
                        let Some(position) = cursor_over_scrollable else {
                            return update;
                        };

                        // Another finger scrolls already
                        if self.interaction.finger().is_some() {
                            return update;
                        }

                        self.trail.start(*at, *time);
                        self.interaction = Interaction::TouchScrolling {
                            id: *id,
                            position,
                            origin: Some(position),
                            stopped: None,
                        };
                    }
                    touch::Event::FingerMoved {
                        id: moved,
                        position: at,
                        time,
                    } => {
                        let Interaction::TouchScrolling {
                            id,
                            position: scroll_box_touched_at,
                            origin,
                            ..
                        } = self.interaction
                        else {
                            return update;
                        };

                        let Some(cursor_position) = cursor.observe().position() else {
                            return update;
                        };

                        // Another finger
                        if id != *moved {
                            update.capture = true;
                            return update;
                        }

                        self.trail.push(*at, *time);

                        let delta = Vector::new(
                            scroll_box_touched_at.x - cursor_position.x,
                            scroll_box_touched_at.y - cursor_position.y,
                        );

                        let offsets = |state: &Self| {
                            (
                                state.offset_x.absolute(bounds.width, content.width),
                                state.offset_y.absolute(bounds.height, content.height),
                            )
                        };
                        let before = offsets(self);

                        // The drag keeps the fling it stopped, for its flick
                        self.fling = None;
                        self.end_animation();
                        self.move_by(direction.align(delta), bounds, content);

                        self.source = Some(Source::Touch);

                        // Past the slop, the content moves under the finger:
                        // it loses the finger, as it would to a captured press
                        let lose = origin.is_some_and(|origin| {
                            is_past_slop(cursor_position - origin, direction, bounds, content)
                        }) && before != offsets(self);

                        if lose {
                            update.cancel_touch = Some((id, cursor_position));
                        }

                        update.scroll = self.notify_scroll(bounds, content);

                        if let Interaction::TouchScrolling {
                            position, origin, ..
                        } = &mut self.interaction
                        {
                            *position = cursor_position;

                            if lose {
                                *origin = None;
                            }
                        }
                    }
                    _ => {}
                }

                update.capture = true;
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if let Interaction::AutoScrolling {
                    origin, last_frame, ..
                } = self.interaction
                {
                    let delta = *position - origin;

                    self.interaction = Interaction::AutoScrolling {
                        origin,
                        current: *position,
                        last_frame,
                    };

                    if (delta.x.abs() >= AUTOSCROLL_DEADZONE
                        || delta.y.abs() >= AUTOSCROLL_DEADZONE)
                        && last_frame.is_none()
                    {
                        update.request_redraw = true;
                    }
                }
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                self.keyboard_modifiers = *modifiers;
            }
            _ => {}
        }

        update
    }

    /// Materializes the given axis's offset into an absolute one, so that it
    /// is no longer snapped to a logical position.
    fn unsnap(&mut self, axis: Axis, bounds: Rectangle, content: Size) {
        match axis {
            Axis::X => {
                self.offset_x =
                    Offset::Absolute(self.offset_x.absolute(bounds.width, content.width));
            }
            Axis::Y => {
                self.offset_y =
                    Offset::Absolute(self.offset_y.absolute(bounds.height, content.height));
            }
        }
    }

    /// The offset of the given axis.
    fn offset_mut(&mut self, axis: Axis) -> &mut Offset {
        match axis {
            Axis::X => &mut self.offset_x,
            Axis::Y => &mut self.offset_y,
        }
    }

    /// The absolute offset of the given axis, in pixels.
    fn axis_offset(&self, axis: Axis, bounds: Rectangle, content: Size) -> f32 {
        match axis {
            Axis::X => self.offset_x.absolute(bounds.width, content.width),
            Axis::Y => self.offset_y.absolute(bounds.height, content.height),
        }
    }

    /// Returns the scrolling translation of the [`State`], given a [`Direction`],
    /// the bounds of the [`Scrollable`] and its contents.
    fn translation(&self, direction: Direction, bounds: Size, content: Size) -> Vector {
        Vector::new(
            if let Some(horizontal) = direction.horizontal() {
                self.offset_x
                    .translation(bounds.width, content.width, horizontal.alignment)
            } else {
                0.0
            },
            if let Some(vertical) = direction.vertical() {
                self.offset_y
                    .translation(bounds.height, content.height, vertical.alignment)
            } else {
                0.0
            },
        )
    }
}

/// The part of a [`Scrollbar`] hit by a cursor position.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    /// The scroller (thumb) of the [`Scrollbar`], grabbed at the given
    /// fraction of its length.
    Scroller {
        /// The fraction of the scroller's length, from its start, at which
        /// it was grabbed.
        grabbed_at: f32,
    },

    /// The rail (track) of the [`Scrollbar`], outside of the scroller.
    Rail,
}

#[derive(Debug)]
/// State of both [`Scrollbar`]s.
struct Scrollbars {
    y: Option<internals::Scrollbar>,
    x: Option<internals::Scrollbar>,
}

impl Scrollbars {
    /// Create y and/or x scrollbar(s) if content is overflowing the [`Scrollable`] bounds.
    fn new(translation: Vector, direction: Direction, bounds: Rectangle, content: Size) -> Self {
        let show_scrollbar_x = direction
            .horizontal()
            .filter(|_scrollbar| content.width > bounds.width);

        let show_scrollbar_y = direction
            .vertical()
            .filter(|_scrollbar| content.height > bounds.height);

        let y_scrollbar = if let Some(vertical) = show_scrollbar_y {
            let Scrollbar {
                width,
                margin,
                scroller_width,
                spacing,
                padding,
                ..
            } = *vertical;

            // Adjust the height of the vertical scrollbar if the horizontal scrollbar
            // is present
            let x_scrollbar_height =
                show_scrollbar_x.map_or(0.0, |h| h.width.max(h.scroller_width) + h.margin);

            let total_scrollbar_width = width.max(scroller_width) + 2.0 * margin;

            // The padding is purely visual: it shrinks the top and bottom of the
            // scrollbar without affecting the layout
            let scrollbar_height = (bounds.height - x_scrollbar_height - 2.0 * padding).max(0.0);

            // Total bounds of the scrollbar + margin + scroller width
            let total_scrollbar_bounds = Rectangle {
                x: bounds.x + bounds.width - total_scrollbar_width,
                y: bounds.y + padding,
                width: total_scrollbar_width,
                height: scrollbar_height,
            };

            // Bounds of just the scrollbar
            let scrollbar_bounds = Rectangle {
                x: bounds.x + bounds.width - total_scrollbar_width / 2.0 - width / 2.0,
                y: bounds.y + padding,
                width,
                height: scrollbar_height,
            };

            let ratio = bounds.height / content.height;

            let scroller = if ratio >= 1.0 {
                None
            } else {
                // min height for easier grabbing with super tall content
                let scroller_height = (scrollbar_bounds.height * ratio).max(2.0);
                let scroller_offset =
                    translation.y * ratio * scrollbar_bounds.height / bounds.height;

                let scroller_bounds = Rectangle {
                    x: bounds.x + bounds.width - total_scrollbar_width / 2.0 - scroller_width / 2.0,
                    y: (scrollbar_bounds.y + scroller_offset).max(0.0),
                    width: scroller_width,
                    height: scroller_height,
                };

                Some(internals::Scroller {
                    bounds: scroller_bounds,
                })
            };

            Some(internals::Scrollbar {
                total_bounds: total_scrollbar_bounds,
                bounds: scrollbar_bounds,
                scroller,
                alignment: vertical.alignment,
                disabled: content.height <= bounds.height,
                floating: spacing.is_none(),
            })
        } else {
            None
        };

        let x_scrollbar = if let Some(horizontal) = show_scrollbar_x {
            let Scrollbar {
                width,
                margin,
                scroller_width,
                spacing,
                padding,
                ..
            } = *horizontal;

            // Need to adjust the width of the horizontal scrollbar if the vertical scrollbar
            // is present
            let scrollbar_y_width =
                y_scrollbar.map_or(0.0, |scrollbar| scrollbar.total_bounds.width);

            let total_scrollbar_height = width.max(scroller_width) + 2.0 * margin;

            // The padding is purely visual: it shrinks the left and right ends of
            // the scrollbar without affecting the layout
            let scrollbar_width = (bounds.width - scrollbar_y_width - 2.0 * padding).max(0.0);

            // Total bounds of the scrollbar + margin + scroller width
            let total_scrollbar_bounds = Rectangle {
                x: bounds.x + padding,
                y: bounds.y + bounds.height - total_scrollbar_height,
                width: scrollbar_width,
                height: total_scrollbar_height,
            };

            // Bounds of just the scrollbar
            let scrollbar_bounds = Rectangle {
                x: bounds.x + padding,
                y: bounds.y + bounds.height - total_scrollbar_height / 2.0 - width / 2.0,
                width: scrollbar_width,
                height: width,
            };

            let ratio = bounds.width / content.width;

            let scroller = if ratio >= 1.0 {
                None
            } else {
                // min width for easier grabbing with extra wide content
                let scroller_length = (scrollbar_bounds.width * ratio).max(2.0);
                let scroller_offset = translation.x * ratio * scrollbar_bounds.width / bounds.width;

                let scroller_bounds = Rectangle {
                    x: (scrollbar_bounds.x + scroller_offset).max(0.0),
                    y: bounds.y + bounds.height
                        - total_scrollbar_height / 2.0
                        - scroller_width / 2.0,
                    width: scroller_length,
                    height: scroller_width,
                };

                Some(internals::Scroller {
                    bounds: scroller_bounds,
                })
            };

            Some(internals::Scrollbar {
                total_bounds: total_scrollbar_bounds,
                bounds: scrollbar_bounds,
                scroller,
                alignment: horizontal.alignment,
                disabled: content.width <= bounds.width,
                floating: spacing.is_none(),
            })
        } else {
            None
        };

        Self {
            y: y_scrollbar,
            x: x_scrollbar,
        }
    }

    /// The [`internals::Scrollbar`] of the given axis, if it is shown.
    fn scrollbar(&self, axis: Axis) -> Option<&internals::Scrollbar> {
        match axis {
            Axis::X => self.x.as_ref(),
            Axis::Y => self.y.as_ref(),
        }
    }

    /// The [`Axis`] of the scrollbar the given `cursor` is over, if any.
    ///
    /// The scrollbars' total bounds don't overlap, so the cursor is over at
    /// most one of them; the vertical one takes precedence.
    fn is_mouse_over(&self, cursor: mouse::Cursor) -> Option<Axis> {
        let cursor_position = cursor.position()?;

        if self
            .y
            .as_ref()
            .is_some_and(|scrollbar| scrollbar.is_mouse_over(cursor_position))
        {
            Some(Axis::Y)
        } else if self
            .x
            .as_ref()
            .is_some_and(|scrollbar| scrollbar.is_mouse_over(cursor_position))
        {
            Some(Axis::X)
        } else {
            None
        }
    }

    fn is_y_disabled(&self) -> bool {
        self.y.map(|y| y.disabled).unwrap_or(false)
    }

    fn is_x_disabled(&self) -> bool {
        self.x.map(|x| x.disabled).unwrap_or(false)
    }

    /// The [`internals::Scrollbar`] of the given axis and the part of it hit by
    /// the given cursor position, if any.
    fn hit(&self, axis: Axis, cursor_position: Point) -> Option<(&internals::Scrollbar, Hit)> {
        let scrollbar = match axis {
            Axis::X => self.x.as_ref(),
            Axis::Y => self.y.as_ref(),
        }?;
        let scroller = scrollbar.scroller?;

        if !scrollbar.total_bounds.contains(cursor_position) {
            return None;
        }

        Some((
            scrollbar,
            if scroller.bounds.contains(cursor_position) {
                Hit::Scroller {
                    grabbed_at: (axis.coordinate(cursor_position)
                        - axis.coordinate(scroller.bounds.position()))
                        / axis.length(scroller.bounds),
                }
            } else {
                Hit::Rail
            },
        ))
    }

    fn is_any_floating(&self) -> bool {
        self.y.is_some_and(|scrollbar| scrollbar.floating)
            || self.x.is_some_and(|scrollbar| scrollbar.floating)
    }

    fn active(&self) -> bool {
        self.y.is_some() || self.x.is_some()
    }
}

pub(super) mod internals {
    use crate::core::{Point, Rectangle};

    use super::Anchor;

    #[derive(Debug, Copy, Clone)]
    pub struct Scrollbar {
        pub total_bounds: Rectangle,
        pub bounds: Rectangle,
        pub scroller: Option<Scroller>,
        pub alignment: Anchor,
        pub disabled: bool,
        pub floating: bool,
    }

    impl Scrollbar {
        /// Returns whether the mouse is over the scrollbar or not.
        pub fn is_mouse_over(&self, cursor_position: Point) -> bool {
            self.total_bounds.contains(cursor_position)
        }

        /// Returns the scrolled percentage from the cursor position, along
        /// the given axis.
        pub fn scroll_percentage(
            &self,
            axis: super::Axis,
            grabbed_at: f32,
            cursor_position: Point,
        ) -> f32 {
            let Some(scroller) = self.scroller else {
                return 0.0;
            };

            let percentage = (axis.coordinate(cursor_position)
                - axis.coordinate(self.bounds.position())
                - axis.length(scroller.bounds) * grabbed_at)
                / (axis.length(self.bounds) - axis.length(scroller.bounds));

            match self.alignment {
                Anchor::Start => percentage,
                Anchor::End => 1.0 - percentage,
            }
        }
    }

    /// The handle of a [`Scrollbar`].
    #[derive(Debug, Clone, Copy)]
    pub struct Scroller {
        /// The bounds of the [`Scroller`].
        pub bounds: Rectangle,
    }
}

/// The possible status of a [`Scrollable`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The [`Scrollable`] can be interacted with.
    Active {
        /// Whether or not the horizontal scrollbar is disabled meaning the content isn't overflowing.
        is_horizontal_scrollbar_disabled: bool,
        /// Whether or not the vertical scrollbar is disabled meaning the content isn't overflowing.
        is_vertical_scrollbar_disabled: bool,
    },
    /// The [`Scrollable`] is being hovered.
    Hovered {
        /// Indicates if the horizontal scrollbar is being hovered.
        is_horizontal_scrollbar_hovered: bool,
        /// Indicates if the vertical scrollbar is being hovered.
        is_vertical_scrollbar_hovered: bool,
        /// Whether or not the horizontal scrollbar is disabled meaning the content isn't overflowing.
        is_horizontal_scrollbar_disabled: bool,
        /// Whether or not the vertical scrollbar is disabled meaning the content isn't overflowing.
        is_vertical_scrollbar_disabled: bool,
    },
    /// The [`Scrollable`] is being dragged.
    Dragged {
        /// Indicates if the horizontal scrollbar is being dragged.
        is_horizontal_scrollbar_dragged: bool,
        /// Indicates if the vertical scrollbar is being dragged.
        is_vertical_scrollbar_dragged: bool,
        /// Whether or not the horizontal scrollbar is disabled meaning the content isn't overflowing.
        is_horizontal_scrollbar_disabled: bool,
        /// Whether or not the vertical scrollbar is disabled meaning the content isn't overflowing.
        is_vertical_scrollbar_disabled: bool,
    },
}

/// The appearance of a scrollable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The [`container::Style`] of a scrollable.
    pub container: container::Style,
    /// The vertical [`Rail`] appearance.
    pub vertical_rail: Rail,
    /// The horizontal [`Rail`] appearance.
    pub horizontal_rail: Rail,
    /// The [`Background`] of the gap between a horizontal and vertical scrollbar.
    pub gap: Option<Background>,
    /// The appearance of the [`AutoScroll`] overlay.
    pub auto_scroll: AutoScroll,
}

/// The appearance of the scrollbar of a scrollable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rail {
    /// The [`Background`] of a scrollbar.
    pub background: Option<Background>,
    /// The [`Border`] of a scrollbar.
    pub border: Border,
    /// The appearance of the [`Scroller`] of a scrollbar.
    pub scroller: Scroller,
}

/// The appearance of the scroller of a scrollable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scroller {
    /// The [`Background`] of the scroller.
    pub background: Background,
    /// The [`Border`] of the scroller.
    pub border: Border,
}

/// The appearance of the autoscroll overlay of a scrollable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoScroll {
    /// The [`Background`] of the [`AutoScroll`] overlay.
    pub background: Background,
    /// The [`Border`] of the [`AutoScroll`] overlay.
    pub border: Border,
    /// Thje [`Shadow`] of the [`AutoScroll`] overlay.
    pub shadow: Shadow,
    /// The [`Color`] for the arrow icons of the [`AutoScroll`] overlay.
    pub icon: Color,
}

/// The theme catalog of a [`Scrollable`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class with the given status.
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}

/// A styling function for a [`Scrollable`].
pub type StyleFn<'a, Theme> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

impl Catalog for Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// The default style of a [`Scrollable`].
pub fn default(theme: &Theme, status: Status) -> Style {
    let palette = theme.palette();

    let scrollbar = Rail {
        background: Some(palette.background.weak.color.into()),
        border: border::rounded(2),
        scroller: Scroller {
            background: palette.background.strongest.color.into(),
            border: border::rounded(2),
        },
    };

    let auto_scroll = AutoScroll {
        background: palette.background.base.color.scale_alpha(0.9).into(),
        border: border::rounded(u32::MAX)
            .width(1)
            .color(palette.background.base.text.scale_alpha(0.8)),
        shadow: Shadow {
            color: Color::BLACK.scale_alpha(0.7),
            offset: Vector::ZERO,
            blur_radius: 2.0,
        },
        icon: palette.background.base.text.scale_alpha(0.8),
    };

    match status {
        Status::Active { .. } => Style {
            container: container::Style::default(),
            vertical_rail: scrollbar,
            horizontal_rail: scrollbar,
            gap: None,
            auto_scroll,
        },
        Status::Hovered {
            is_horizontal_scrollbar_hovered,
            is_vertical_scrollbar_hovered,
            ..
        } => {
            let hovered_scrollbar = Rail {
                scroller: Scroller {
                    background: palette.primary.strong.color.into(),
                    ..scrollbar.scroller
                },
                ..scrollbar
            };

            Style {
                container: container::Style::default(),
                vertical_rail: if is_vertical_scrollbar_hovered {
                    hovered_scrollbar
                } else {
                    scrollbar
                },
                horizontal_rail: if is_horizontal_scrollbar_hovered {
                    hovered_scrollbar
                } else {
                    scrollbar
                },
                gap: None,
                auto_scroll,
            }
        }
        Status::Dragged {
            is_horizontal_scrollbar_dragged,
            is_vertical_scrollbar_dragged,
            ..
        } => {
            let dragged_scrollbar = Rail {
                scroller: Scroller {
                    background: palette.primary.base.color.into(),
                    ..scrollbar.scroller
                },
                ..scrollbar
            };

            Style {
                container: container::Style::default(),
                vertical_rail: if is_vertical_scrollbar_dragged {
                    dragged_scrollbar
                } else {
                    scrollbar
                },
                horizontal_rail: if is_horizontal_scrollbar_dragged {
                    dragged_scrollbar
                } else {
                    scrollbar
                },
                gap: None,
                auto_scroll,
            }
        }
    }
}
