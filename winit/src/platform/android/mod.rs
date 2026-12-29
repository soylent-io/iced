//! The Android shell: the entry point, plus text input, insets, clipboard
//! and system bars through `IcedHelper`, a Java class that `build.rs`
//! compiles to dex. It is embedded in the library and loaded at startup.
//!
//! The helper reports from the UI thread. Its reports are queued here and
//! wake the event loop, which takes them with [`drain`].
#[cfg(target_os = "android")]
pub mod entry;

// Desktop builds only test it.
#[cfg_attr(not(any(target_os = "android", iced_check_android)), allow(dead_code))]
pub mod ime;

#[cfg(any(target_os = "android", iced_check_android))]
mod java;

#[cfg(any(target_os = "android", iced_check_android))]
pub use shell::*;

#[cfg(any(target_os = "android", iced_check_android))]
// Host checks don't load the helper.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod shell {
    use super::ime;
    use super::java;

    use crate::core::Color;
    use crate::core::clipboard;
    use crate::core::theme;
    use crate::core::window;
    use crate::core::{self, InputMethod};
    use crate::futures::futures::channel::mpsc;
    use crate::platform::ime::{Edit, Session};

    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// A report of the helper.
    #[derive(Debug)]
    pub(super) enum Event {
        Edit(Edit),
        Dismissed,
        /// In physical pixels.
        Insets(window::Insets),
    }

    /// The reports [`drain`] takes for a window.
    #[derive(Debug)]
    pub struct Drained {
        /// The window of the reports.
        pub window: window::Id,
        /// Whether the user dismissed the keyboard, which unfocuses the field.
        pub is_dismissed: bool,
        /// The insets in physical pixels, if new or the window is.
        pub insets: Option<window::Insets>,
    }

    struct State {
        session: Session,
        // The latest insets, and the window `drain` gave them to.
        insets: Option<window::Insets>,
        insets_window: Option<window::Id>,
        wakes: Option<mpsc::UnboundedSender<()>>,
        is_woken: bool,
        // The background the system bars last matched.
        bars: Option<Color>,
        // Edits waiting in `session`.
        queued: u64,
        // Edits taken by `drain`. `IcedHelper` ignores iced's state until
        // it has applied all the edits it sent.
        applied: u64,
        // The last request to the helper, with `applied`; `u64::MAX` resends.
        sent: Option<(InputMethod, u64)>,
        // Whether keys edited the field since the last request.
        typed: bool,
        // The scale factor of the configuration's density.
        scale_factor: Option<f64>,
        // The font scale of the configuration, until `take_text_scale`.
        text_scale: Option<f32>,
    }

    static STATE: Mutex<State> = Mutex::new(State::new());

    fn state() -> MutexGuard<'static, State> {
        STATE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl State {
        const fn new() -> Self {
            Self {
                session: Session::new(),
                insets: None,
                insets_window: None,
                wakes: None,
                is_woken: false,
                bars: None,
                queued: 0,
                applied: 0,
                sent: None,
                typed: false,
                scale_factor: None,
                text_scale: None,
            }
        }

        fn wake(&mut self) {
            if self.is_woken {
                return;
            }

            self.is_woken = true;

            if let Some(wakes) = &self.wakes
                && wakes.unbounded_send(()).is_err()
            {
                self.wakes = None;
            }
        }
    }

    pub(super) fn push(event: Event) {
        let mut state = state();

        match event {
            Event::Edit(edit) => {
                state.session.edit(edit);
                state.queued += 1;
                state.wake();
            }
            Event::Dismissed => {
                state.session.dismiss();
                state.wake();
            }
            Event::Insets(insets) => {
                state.insets = Some(insets);
                state.insets_window = None;
                state.wake();
            }
        }
    }

    /// Loads the helper into the activity of the app, if needed.
    #[cfg(target_os = "android")]
    pub fn resumed(event_loop: &winit::event_loop::ActiveEventLoop) {
        use winit::platform::android::ActiveEventLoopExtAndroid;

        let app = event_loop.android_app();

        // SAFETY: `AndroidApp` holds the VM and a global reference to the
        // current activity.
        #[allow(unsafe_code)]
        let is_new = unsafe { java::attach(app.vm_as_ptr(), app.activity_as_ptr()) };

        read_configuration();

        if !is_new {
            return;
        }

        let mut state = state();

        // A helper that loaded late missed earlier requests: resend.
        state.sent = state.sent.take().map(|(sent, _)| (sent, u64::MAX));
        state.wake();
        drop(state);

        // Until a window draws, the bars follow the system theme.
        if let Some(theme) = event_loop.system_theme() {
            let _ = java::set_system_bars(theme == winit::window::Theme::Light, None);
        }
    }

    /// Reads the density and font scale of the activity's configuration.
    ///
    /// winit reads the density from the configuration the activity started
    /// with, which misses later changes of the display size.
    pub(crate) fn read_configuration() {
        let Some((font_scale, density)) = java::configuration() else {
            return;
        };

        let mut state = state();

        state.scale_factor = (density > 0).then(|| f64::from(density) / 160.0);
        state.text_scale = Some(font_scale);
    }

    /// The scale factor of the current density, if known.
    pub(crate) fn scale_factor() -> Option<f64> {
        state().scale_factor
    }

    /// The font scale read last, if not taken yet.
    pub(crate) fn take_text_scale() -> Option<f32> {
        state().text_scale.take()
    }

    /// Forgets the activity once the event loop has ended: a recreated
    /// activity calls `android_main` again, with a new event loop.
    pub fn exited() {
        java::detach();
        *state() = State::new();
    }

    /// Returns the wakes of the helper: reports wait in [`drain`]. Replaces
    /// any earlier receiver.
    pub fn wakes() -> mpsc::UnboundedReceiver<()> {
        let (sender, receiver) = mpsc::unbounded();
        let mut state = state();

        state.wakes = Some(sender);
        state.is_woken = false;

        if state.session.is_pending() || (state.insets.is_some() && state.insets_window.is_none()) {
            state.wake();
        }

        receiver
    }

    /// Mirrors the [`InputMethod`] of a window in the helper.
    pub fn request_input_method(window: window::Id, input_method: &InputMethod) {
        let mut state = state();
        let applied = state.applied;
        let typed = std::mem::take(&mut state.typed);

        state.session.set_window(window);

        let was_enabled = match &state.sent {
            Some((sent, sent_applied)) if sent == input_method && *sent_applied == applied => {
                return;
            }
            Some((sent, _)) => sent.is_enabled(),
            None => false,
        };

        if state
            .session
            .request(was_enabled, input_method.is_enabled())
        {
            state.wake();
        }

        state.sent = Some((input_method.clone(), applied));
        drop(state);

        java::update(&ime::Request::new(input_method), applied, typed);
    }

    /// Takes the events of the helper, and its other reports.
    ///
    /// Reports wait until the helper has a window.
    pub fn drain(events: &mut Vec<(window::Id, core::Event)>) -> Option<Drained> {
        let mut state = state();

        state.is_woken = false;

        let (window, is_dismissed) = state.session.drain(events)?;
        state.applied += std::mem::take(&mut state.queued);

        let is_new = state.insets_window.replace(window) != Some(window);

        Some(Drained {
            window,
            is_dismissed,
            insets: state.insets.filter(|_| is_new),
        })
    }

    /// Matches the system bars to the background of a window: dark icons on
    /// a light background, light icons on a dark one.
    pub fn update_system_bars(background: Color) {
        let mut state = state();

        if state.bars == Some(background) {
            return;
        }

        let light = !theme::palette::is_dark(background);

        // The helper only posts to the UI thread.
        if java::set_system_bars(light, Some(background)).is_some() {
            state.bars = Some(background);
        }
    }

    /// Reacts to the `events` a user interface handled with `statuses`.
    ///
    /// Notes typing for the next request, and does what Back does by default
    /// if it ignored a press of Back: Android only sees that iced handled it.
    pub fn interacted(events: &[core::Event], statuses: &[core::event::Status]) {
        use crate::core::keyboard::{self, key};

        if ime::is_typed(events, statuses) {
            state().typed = true;
        }

        let is_ignored = events.iter().zip(statuses).any(|(event, status)| {
            matches!(
                event,
                core::Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key::Named::BrowserBack),
                    repeat: false,
                    ..
                })
            ) && *status == core::event::Status::Ignored
        });

        if is_ignored {
            java::back();
        }
    }

    /// Reads the clipboard text through the helper's `ClipboardManager`.
    ///
    /// Blocks on the system service.
    pub fn read_clipboard_text() -> Result<String, clipboard::Error> {
        match java::clipboard_text() {
            Some(Some(text)) => Ok(text),
            Some(None) => Err(clipboard::Error::ContentNotAvailable),
            None => Err(clipboard::Error::ClipboardUnavailable),
        }
    }

    /// Writes the clipboard text through the helper's `ClipboardManager`.
    ///
    /// Blocks on the system service.
    pub fn write_clipboard_text(text: &str) -> Result<(), clipboard::Error> {
        java::set_clipboard_text(text).ok_or(clipboard::Error::ClipboardUnavailable)
    }
}
