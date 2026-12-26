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
use crate::core::{Background, Color, Event, Point, Rectangle, Shell, Size, Vector};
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
pub(crate) struct EditMenu<'a, Message, Theme, Renderer: text::Renderer> {
    items: Vec<(MenuItem, Rectangle, Renderer::Paragraph)>,
    bounds: Rectangle,
    pressed: &'a mut Option<MenuItem>,
    on_select: Box<dyn FnMut(MenuItem, &mut Shell<'_, Message>) + 'a>,
    style: Box<dyn Fn(&Theme) -> Style + 'a>,
}

impl<'a, Message, Theme, Renderer> EditMenu<'a, Message, Theme, Renderer>
where
    Renderer: text::Renderer,
{
    /// Creates an [`EditMenu`] with the given items, placed above the `anchor`
    /// (or below it, if there is no room above) and inside the `window`.
    ///
    /// Returns `None` if there are no items.
    pub fn new(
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

        let text_size = f32::from(renderer.text_size());
        let height = text_size * 1.3 + PADDING.y * 2.0;

        let paragraphs: Vec<_> = items
            .iter()
            .map(|item| {
                Renderer::Paragraph::with_text(Text {
                    content: label(*item),
                    bounds: Size::INFINITE,
                    size: text_size.into(),
                    line_height: text::LineHeight::default(),
                    font: renderer.font(),
                    align_x: text::Alignment::Default,
                    align_y: alignment::Vertical::Top,
                    shaping: text::Shaping::Basic,
                    wrapping: text::Wrapping::None,
                    ellipsis: text::Ellipsis::None,
                    hint_factor: renderer.hint_factor(),
                })
            })
            .collect();

        let width =
            |paragraph: &Renderer::Paragraph| paragraph.min_width().ceil() + PADDING.x * 2.0;
        let size = Size::new(paragraphs.iter().map(width).sum(), height);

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
            .zip(paragraphs)
            .map(|(item, paragraph)| {
                let item_bounds = Rectangle::new(
                    Point::new(x, bounds.y),
                    Size::new(width(&paragraph), height),
                );
                x += item_bounds.width;

                (*item, item_bounds, paragraph)
            })
            .collect();

        Some(Self {
            items,
            bounds,
            pressed,
            on_select: Box::new(on_select),
            style: Box::new(style),
        })
    }

    fn item_at(&self, cursor: mouse::Cursor) -> Option<MenuItem> {
        let position = cursor.position()?;

        self.items
            .iter()
            .find(|(_, bounds, _)| bounds.contains(position))
            .map(|(item, _, _)| *item)
    }

    /// Turns the [`EditMenu`] into an [`overlay::Element`].
    pub fn overlay(self) -> overlay::Element<'a, Message, Theme, Renderer>
    where
        Message: 'a,
        Theme: 'a,
        Renderer: 'a,
    {
        overlay::Element::new(Box::new(self))
    }
}

impl<Message, Theme, Renderer> overlay::Overlay<Message, Theme, Renderer>
    for EditMenu<'_, Message, Theme, Renderer>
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

            for (i, (item, bounds, paragraph)) in self.items.iter().enumerate() {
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

                let text = paragraph.min_bounds();

                renderer.fill_paragraph(
                    paragraph,
                    Point::new(
                        bounds.center_x() - text.width / 2.0,
                        bounds.center_y() - text.height / 2.0,
                    ),
                    style.text,
                    *bounds,
                );
            }
        });
    }

    fn operate(&mut self, _renderer: &Renderer, operation: &mut dyn widget::Operation) {
        for (item, bounds, _) in &self.items {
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
