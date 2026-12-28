//! Show the cut, copy, paste and select-all menu of a text field.
//!
//! A long press on a `text_input` or `text_editor` opens it.
use crate::core::alignment;
use crate::core::border;
use crate::core::mouse;
use crate::core::overlay;
use crate::core::renderer;
use crate::core::text::{self, Paragraph as _, Text};
use crate::core::touch;
use crate::core::widget;
use crate::core::{Background, Color, Event, Font, Pixels, Point, Rectangle, Shell, Size, Vector};
use crate::overlay::Position;

pub use crate::core::text::editor::MenuItem;

/// The gap between the menu and the text it acts on.
const GAP: f32 = 8.0;

/// The padding around the label of an item.
const PADDING: Vector = Vector::new(12.0, 8.0);

/// The colors of an [`EditMenu`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background [`Color`] of the menu.
    pub background: Color,
    /// The [`Color`] of the labels of the menu.
    pub text: Color,
}

impl Style {
    /// The [`Style`] of the menu of a text field: its value color as the
    /// background and its background color as the text.
    pub fn new(value: Color, background: Background) -> Self {
        Self {
            background: value,
            text: match background {
                Background::Color(color) => color,
                Background::Gradient(_) => Color::WHITE,
            },
        }
    }
}

/// The edit menu of a text field, drawn by iced as an overlay.
pub(crate) struct EditMenu<'a, Message, Theme> {
    items: Vec<(MenuItem, Rectangle)>,
    bounds: Rectangle,
    text_size: Pixels,
    font: Font,
    pressed: &'a mut Option<MenuItem>,
    on_select: Box<dyn FnMut(MenuItem, &mut Shell<'_, Message>) + 'a>,
    style: Box<dyn Fn(&Theme) -> Style + 'a>,
}

impl<'a, Message, Theme> EditMenu<'a, Message, Theme> {
    /// Creates an [`EditMenu`] with the given items, placed above the `anchor`
    /// (or below it, if there is no room above) and inside the `window`.
    ///
    /// Returns `None` if there are no items.
    pub fn new<Renderer: text::Renderer>(
        items: &[MenuItem],
        anchor: Rectangle,
        window: Size,
        renderer: &Renderer,
        pressed: &'a mut Option<MenuItem>,
        on_select: impl FnMut(MenuItem, &mut Shell<'_, Message>) + 'a,
        style: impl Fn(&Theme) -> Style + 'a,
    ) -> Option<Self> {
        if items.is_empty() {
            return None;
        }

        let text_size = renderer.text_size();
        let font = renderer.font();
        let height = f32::from(text_size) * 1.3 + PADDING.y * 2.0;

        // Only measured: the renderer keeps no paragraph alive past a frame,
        // and this overlay is rebuilt each frame, so labels use `fill_text`.
        let widths: Vec<f32> = items
            .iter()
            .map(|item| {
                Renderer::Paragraph::with_text(text(
                    *item,
                    Size::INFINITE,
                    text_size,
                    font,
                    renderer,
                ))
                .min_width()
                .ceil()
                    + PADDING.x * 2.0
            })
            .collect();

        let size = Size::new(widths.iter().sum(), height);
        let position = if anchor.y - GAP - height >= 0.0 {
            Position::Top
        } else {
            Position::Bottom
        };

        let bounds = position.resolve(
            anchor,
            size,
            GAP,
            Point::ORIGIN,
            Rectangle::with_size(window),
            true,
        );

        let mut x = bounds.x;

        let items = items
            .iter()
            .zip(widths)
            .map(|(item, width)| {
                let item_bounds = Rectangle::new(Point::new(x, bounds.y), Size::new(width, height));
                x += width;

                (*item, item_bounds)
            })
            .collect();

        Some(Self {
            items,
            bounds,
            text_size,
            font,
            pressed,
            on_select: Box::new(on_select),
            style: Box::new(style),
        })
    }

    fn item_at(&self, cursor: mouse::Cursor) -> Option<MenuItem> {
        let position = cursor.position()?;

        self.items
            .iter()
            .find(|(_, bounds)| bounds.contains(position))
            .map(|(item, _)| *item)
    }

    /// Turns the [`EditMenu`] into an [`overlay::Element`].
    pub fn overlay<Renderer: text::Renderer + 'a>(
        self,
    ) -> overlay::Element<'a, Message, Theme, Renderer>
    where
        Message: 'a,
        Theme: 'a,
    {
        overlay::Element::new(Box::new(self))
    }
}

impl<Message, Theme, Renderer> overlay::Overlay<Message, Theme, Renderer>
    for EditMenu<'_, Message, Theme>
where
    Renderer: text::Renderer,
{
    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        _cursor: mouse::Cursor,
    ) {
        let style = (self.style)(theme);

        renderer.with_layer(self.bounds, |renderer| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: self.bounds,
                    border: border::rounded(8),
                    ..renderer::Quad::default()
                },
                style.background,
            );

            for (i, (item, bounds)) in self.items.iter().enumerate() {
                if *self.pressed == Some(*item) {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: *bounds,
                            border: border::rounded(8),
                            ..renderer::Quad::default()
                        },
                        style.text.scale_alpha(0.2),
                    );
                }

                if i > 0 {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: bounds.x,
                                y: bounds.y + PADDING.y,
                                width: 1.0,
                                height: bounds.height - PADDING.y * 2.0,
                            },
                            ..renderer::Quad::default()
                        },
                        style.text.scale_alpha(0.3),
                    );
                }

                renderer.fill_text(
                    text(*item, bounds.size(), self.text_size, self.font, renderer)
                        .with_content(label(*item).to_owned()),
                    bounds.center(),
                    style.text,
                    *bounds,
                );
            }
        });
    }

    fn operate(&mut self, _renderer: &Renderer, operation: &mut dyn widget::Operation) {
        for (item, bounds) in &self.items {
            operation.text(None, *bounds, &mut label(*item).to_owned());
        }
    }

    fn update(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
    ) {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if cursor.is_over(self.bounds) {
                    *self.pressed = self.item_at(cursor);

                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if let Some(item) = self.pressed.take() {
                    if self.item_at(cursor) == Some(item) {
                        (self.on_select)(item, shell);
                    }

                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Touch(touch::Event::FingerLost { .. }) if self.pressed.take().is_some() => {
                shell.request_redraw();
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, cursor: mouse::Cursor, _renderer: &Renderer) -> mouse::Interaction {
        if cursor.is_over(self.bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }
}

fn label(item: MenuItem) -> &'static str {
    match item {
        MenuItem::Cut => "Cut",
        MenuItem::Copy => "Copy",
        MenuItem::Paste => "Paste",
        MenuItem::SelectAll => "Select All",
    }
}

fn text<Renderer: text::Renderer>(
    item: MenuItem,
    bounds: Size,
    size: Pixels,
    font: Font,
    renderer: &Renderer,
) -> Text<&'static str> {
    Text {
        content: label(item),
        bounds,
        size,
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
        ellipsis: text::Ellipsis::None,
        hint_factor: renderer.hint_factor(),
    }
}
