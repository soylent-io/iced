use crate::widget::Id;
use crate::widget::operation::scrollable::Scrollable;
use crate::widget::operation::{self, Animation, Focusable, Operation, Outcome};
use crate::{Rectangle, Size, Vector};

/// Produces an [`Operation`] that scrolls the scrollables around the focused
/// widget until it is visible inside each of them and inside `viewport`.
///
pub fn ensure_visible<T>(viewport: Rectangle) -> impl Operation<T>
where
    T: Send + 'static,
{
    operation::then(
        Find {
            viewport,
            count: 0,
            pending: None,
            enclosing: Vec::new(),
            scrolls: None,
        },
        |scrolls| Scroll { scrolls, count: 0 },
    )
}

/// A scrollable, as its [`Operation::scrollable`] call reports it.
#[derive(Debug, Clone, Copy)]
struct Area {
    index: usize,
    bounds: Rectangle,
    content: Size,
    translation: Vector,
}

/// Finds the focused widget and the scrolls that reveal it.
struct Find {
    viewport: Rectangle,
    // The scrollables seen so far.
    count: usize,
    // A scrollable whose content is traversed next.
    pending: Option<Area>,
    // The scrollables around the current widget, outermost first.
    enclosing: Vec<Area>,
    // The index of each scrollable to move, and its new translation.
    scrolls: Option<Vec<(usize, Vector)>>,
}

impl Operation<Vec<(usize, Vector)>> for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Vec<(usize, Vector)>>)) {
        if self.scrolls.is_some() {
            return;
        }

        if let Some(area) = self.pending.take() {
            self.enclosing.push(area);
            operate(self);
            let _ = self.enclosing.pop();
        } else {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content: Size,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.pending = Some(Area {
            index: self.count,
            bounds,
            content,
            translation,
        });
        self.count += 1;
    }

    fn focusable(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.scrolls = Some(scrolls(bounds, &self.enclosing, self.viewport));
        }
    }

    fn finish(&self) -> Outcome<Vec<(usize, Vector)>> {
        match &self.scrolls {
            Some(scrolls) if !scrolls.is_empty() => Outcome::Some(scrolls.clone()),
            _ => Outcome::None,
        }
    }
}

/// Applies the scrolls that [`Find`] computed.
struct Scroll {
    // Innermost first, so the next index to reach is last.
    scrolls: Vec<(usize, Vector)>,
    count: usize,
}

impl<T> Operation<T> for Scroll {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        if !self.scrolls.is_empty() {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content: Size,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if let Some(&(index, translation)) = self.scrolls.last()
            && index == self.count
        {
            state.translate_to(translation, Animation::Auto, bounds, content);
            let _ = self.scrolls.pop();
        }

        self.count += 1;
    }
}

/// The scrolls that reveal `target` inside the `enclosing` scrollables,
/// innermost first, and the outermost inside `viewport`.
fn scrolls(mut target: Rectangle, enclosing: &[Area], viewport: Rectangle) -> Vec<(usize, Vector)> {
    let mut scrolls = Vec::new();

    for (i, area) in enclosing.iter().enumerate().rev() {
        let visible = if i == 0 {
            area.bounds.intersection(&viewport).unwrap_or(area.bounds)
        } else {
            area.bounds
        };

        let shown = target - area.translation;

        let wanted = area.translation + reveal(shown, visible);
        let translation = Vector::new(
            wanted
                .x
                .clamp(0.0, (area.content.width - area.bounds.width).max(0.0)),
            wanted
                .y
                .clamp(0.0, (area.content.height - area.bounds.height).max(0.0)),
        );

        if translation != area.translation {
            scrolls.push((area.index, translation));
        }

        // Where the target shows, around this scrollable.
        target -= translation;
        target = target.intersection(&area.bounds).unwrap_or(target);
    }

    scrolls
}

/// How far to scroll to show `target` inside `view`; the start wins on an
/// axis where it does not fit.
fn reveal(target: Rectangle, view: Rectangle) -> Vector {
    Vector::new(
        axis(target.x, target.width, view.x, view.width),
        axis(target.y, target.height, view.y, view.height),
    )
}

fn axis(start: f32, size: f32, view: f32, view_size: f32) -> f32 {
    if start < view || size > view_size {
        start - view
    } else if start + size > view + view_size {
        start + size - (view + view_size)
    } else {
        0.0
    }
}
