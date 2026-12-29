//! Platform hooks of the shell.
//!
//! Mobile code lives here, so that shared files only call into small hooks.
use crate::Control;

use std::collections::VecDeque;

#[cfg(any(target_os = "android", iced_check_android, test))]
pub mod android;

#[cfg(any(target_os = "ios", test))]
pub mod ios;

#[cfg(any(target_os = "android", iced_check_android, target_os = "ios", test))]
// Desktop builds only test it.
#[cfg_attr(
    not(any(target_os = "android", iced_check_android, target_os = "ios")),
    allow(dead_code)
)]
pub mod ime;

#[cfg(target_os = "android")]
pub(crate) use android::entry::configure_event_loop;

/// Prepares the event loop for the platform.
#[cfg(not(target_os = "android"))]
pub(crate) fn configure_event_loop<T>(
    _builder: &mut winit::event_loop::EventLoopBuilder<T>,
) -> Result<(), crate::Error> {
    Ok(())
}

/// Runs when the event loop resumes.
///
/// Returns the system theme, where winit doesn't know it.
pub(crate) fn resumed(
    _event_loop: &winit::event_loop::ActiveEventLoop,
) -> Option<crate::core::theme::Mode> {
    #[cfg(target_os = "android")]
    android::resumed(_event_loop);

    #[cfg(target_os = "ios")]
    ios::observe_text_scale();

    #[cfg(target_os = "ios")]
    return ios::resumed();

    #[cfg(not(target_os = "ios"))]
    None
}

/// Runs after the event loop has ended.
pub(crate) fn exited() {
    #[cfg(target_os = "android")]
    android::exited();
}

/// Runs when the shell creates a window.
pub(crate) fn window_created(_window: &winit::window::Window) {
    #[cfg(target_os = "ios")]
    ios::observe_theme(_window);
}

/// The size the render surface covers.
///
/// winit's iOS `inner_size` is the safe area, but its `Resized` events and
/// the Metal layer use the full view bounds.
pub(crate) fn surface_size(window: &winit::window::Window) -> winit::dpi::PhysicalSize<u32> {
    if cfg!(target_os = "ios") {
        window.outer_size()
    } else {
        window.inner_size()
    }
}

/// The scale factor of a window.
pub(crate) fn scale_factor(window: &winit::window::Window) -> f64 {
    corrected(window.scale_factor())
}

/// A scale factor reported by winit.
///
/// On Android, winit keeps the density the activity started with, so it
/// misses a change of the display size.
pub(crate) fn corrected(scale_factor: f64) -> f64 {
    #[cfg(target_os = "android")]
    if let Some(scale_factor) = android::scale_factor() {
        return scale_factor;
    }

    scale_factor
}

/// The scale factor of a window after winit reported `scale_factor` for it.
///
/// On Android, winit reports every configuration change this way, also a
/// font scale change; [`text_size_changed`] picks that up.
pub(crate) fn rescaled(scale_factor: f64) -> f64 {
    #[cfg(target_os = "android")]
    android::read_configuration();

    corrected(scale_factor)
}

/// The text size of the system, relative to its default, and the default
/// text size of the application.
#[cfg(any(target_os = "android", target_os = "ios"))]
static TEXT_SIZE: std::sync::Mutex<(f32, crate::core::Pixels)> =
    std::sync::Mutex::new((1.0, crate::core::Pixels(16.0)));

/// Scales the default text size of the application by the text size of the
/// system, on mobile.
pub(crate) fn text_size(text_size: crate::core::Pixels) -> crate::core::Pixels {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let mut current = TEXT_SIZE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        current.1 = text_size;

        text_size * current.0
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    text_size
}

/// The default text size of the application, if the text size of the system
/// changed since the last call: it goes through [`text_size`] again.
pub(crate) fn text_size_changed() -> Option<crate::core::Pixels> {
    #[cfg(target_os = "android")]
    let scale = android::take_text_scale()?;

    #[cfg(target_os = "ios")]
    let scale = ios::take_text_scale()?;

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let mut current = TEXT_SIZE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if current.0 == scale {
            return None;
        }

        current.0 = scale;

        Some(current.1)
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    None
}

/// Whether the root content of a window is laid out inside its safe area.
pub(crate) fn has_safe_area(_settings: &crate::core::window::Settings) -> bool {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return !_settings.platform_specific.edge_to_edge;

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    false
}

/// Runs `operation` and the operations it chains to.
pub(crate) fn operate<'a, Message: 'a, Theme: 'a, Renderer>(
    user_interface: &mut crate::runtime::UserInterface<'a, Message, Theme, Renderer>,
    renderer: &Renderer,
    mut operation: Box<dyn crate::core::widget::Operation>,
) where
    Renderer: crate::core::Renderer,
{
    use crate::core::widget::operation::Outcome;

    loop {
        user_interface.operate(renderer, operation.as_mut());

        match operation.finish() {
            Outcome::Chain(next) => operation = next,
            Outcome::None | Outcome::Some(()) => break,
        }
    }
}

/// Whether the target is a mobile platform (Android or iOS).
///
/// Mobile platforms have a single, full-screen window, render surfaces that
/// come and go with the app lifecycle, and no exit when the window goes away.
pub const IS_MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));

/// Lifecycle state of the event loop, as seen by the `Runner`.
#[derive(Debug)]
pub struct Lifecycle {
    is_mobile: bool,
    resumed: bool,
    has_window: bool,
    pending: VecDeque<Control>,
    has_input: bool,
}

impl Default for Lifecycle {
    fn default() -> Self {
        Self::new(IS_MOBILE)
    }
}

impl Lifecycle {
    fn new(is_mobile: bool) -> Self {
        Self {
            is_mobile,
            resumed: false,
            has_window: false,
            pending: VecDeque::new(),
            has_input: false,
        }
    }

    /// Filters a [`Control`] before the event loop runs it.
    ///
    /// On mobile, window creation waits for the first `resumed`, and only the
    /// first window is created. Returns `None` if the control was taken.
    pub fn filter(&mut self, control: Control) -> Option<Control> {
        if !self.is_mobile || !matches!(control, Control::CreateWindow { .. }) {
            return Some(control);
        }

        if !self.resumed {
            self.pending.push_back(control);
            return None;
        }

        if self.has_window {
            log::warn!(
                "Only a single window is supported on this platform. Ignoring window::open."
            );
            return None;
        }

        self.has_window = true;

        Some(control)
    }

    /// Marks the event loop as resumed: surfaces can be created now.
    pub fn resume(&mut self) {
        self.resumed = true;
    }

    /// Notes input that `AboutToWait` handles.
    #[cfg_attr(not(any(target_os = "android", iced_check_android)), allow(dead_code))]
    pub fn input(&mut self) {
        self.has_input = true;
    }

    /// Whether there was input since the last call.
    #[cfg_attr(not(any(target_os = "android", iced_check_android)), allow(dead_code))]
    pub fn take_input(&mut self) -> bool {
        std::mem::take(&mut self.has_input)
    }

    /// Takes the next [`Control`] deferred until resume, if any.
    pub fn next_pending(&mut self) -> Option<Control> {
        if self.resumed {
            self.pending.pop_front()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::core::window;
    use crate::futures::futures::channel::oneshot;

    fn create_window() -> (Control, oneshot::Receiver<window::Id>) {
        let (on_open, receiver) = oneshot::channel();

        let control = Control::CreateWindow {
            id: window::Id::unique(),
            settings: window::Settings::default(),
            title: String::new(),
            monitor: None,
            on_open,
            scale_factor: 1.0,
        };

        (control, receiver)
    }

    #[test]
    fn desktop_creates_windows_immediately() {
        let mut lifecycle = Lifecycle::new(false);

        assert!(lifecycle.filter(create_window().0).is_some());
        assert!(lifecycle.filter(create_window().0).is_some());
    }

    #[test]
    fn mobile_defers_window_until_resumed() {
        let mut lifecycle = Lifecycle::new(true);

        assert!(lifecycle.filter(create_window().0).is_none());
        assert!(lifecycle.next_pending().is_none());

        lifecycle.resume();

        let control = lifecycle.next_pending().expect("Deferred window");
        assert!(lifecycle.filter(control).is_some());
        assert!(lifecycle.next_pending().is_none());
    }

    #[test]
    fn mobile_ignores_second_window() {
        let mut lifecycle = Lifecycle::new(true);
        lifecycle.resume();

        assert!(lifecycle.filter(create_window().0).is_some());

        let (control, mut receiver) = create_window();
        assert!(lifecycle.filter(control).is_none());
        assert!(receiver.try_recv().is_err(), "open is cancelled");
    }

    #[test]
    fn input_is_taken_once() {
        let mut lifecycle = Lifecycle::new(true);

        assert!(!lifecycle.take_input());

        lifecycle.input();
        lifecycle.input();

        assert!(lifecycle.take_input());
        assert!(!lifecycle.take_input());
    }

    #[test]
    fn mobile_passes_other_controls() {
        let mut lifecycle = Lifecycle::new(true);

        assert!(matches!(
            lifecycle.filter(Control::Exit),
            Some(Control::Exit)
        ));
    }
}
