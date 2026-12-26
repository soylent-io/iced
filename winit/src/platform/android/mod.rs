//! The Android shell: the entry point, plus text input, insets, clipboard and
//! theme
//! through `IcedHelper`, a Java class that `build.rs` compiles to dex. It is
//! embedded in the library and loaded at startup.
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
    use super::ime::{self, Composer, Edit};
    use super::java;

    use crate::core::clipboard;
    use crate::core::input_method;
    use crate::core::theme;
    use crate::core::window;
    use crate::core::{self, InputMethod};
    use crate::futures::futures::channel::mpsc;

    use std::sync::{Mutex, MutexGuard, PoisonError};

    /// A report of the helper.
    #[derive(Debug)]
    pub(super) enum Event {
        Edit(Edit),
        Dismissed,
        /// In physical pixels.
        Insets(window::Insets),
        Theme(theme::Mode),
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

    /// Wakes the event loop.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Signal {
        /// Reports wait in [`drain`].
        Wake,
        /// The system theme changed.
        Theme(theme::Mode),
    }

    struct State {
        // The window of the input method.
        window: Option<window::Id>,
        events: Vec<core::Event>,
        is_dismissed: bool,
        // The latest insets, and the window `drain` gave them to.
        insets: Option<window::Insets>,
        insets_window: Option<window::Id>,
        signals: Option<mpsc::UnboundedSender<Signal>>,
        is_woken: bool,
        composer: Composer,
        // Edits waiting in `events`.
        queued: u64,
        // Edits taken by `drain`. `IcedHelper` ignores iced's state until
        // it has applied all the edits it sent.
        applied: u64,
        // The last request to the helper, with `applied`; `u64::MAX` resends.
        sent: Option<(InputMethod, u64)>,
    }

    static STATE: Mutex<State> = Mutex::new(State {
        window: None,
        events: Vec::new(),
        is_dismissed: false,
        insets: None,
        insets_window: None,
        signals: None,
        is_woken: false,
        composer: Composer::new(),
        queued: 0,
        applied: 0,
        sent: None,
    });

    fn state() -> MutexGuard<'static, State> {
        STATE.lock().unwrap_or_else(PoisonError::into_inner)
    }

    impl State {
        fn signal(&mut self, signal: Signal) {
            if let Some(signals) = &self.signals
                && signals.unbounded_send(signal).is_err()
            {
                self.signals = None;
            }
        }

        fn wake(&mut self) {
            if !self.is_woken {
                self.is_woken = true;
                self.signal(Signal::Wake);
            }
        }
    }

    pub(super) fn push(event: Event) {
        let mut state = state();

        match event {
            Event::Edit(edit) => {
                let State {
                    composer, events, ..
                } = &mut *state;

                composer.edit(edit, events);
                state.queued += 1;
                state.wake();
            }
            Event::Dismissed => {
                state.is_dismissed = true;
                state.wake();
            }
            Event::Insets(insets) => {
                state.insets = Some(insets);
                state.insets_window = None;
                state.wake();
            }
            Event::Theme(mode) => {
                state.signal(Signal::Theme(mode));
            }
        }
    }

    /// Loads the helper into the activity of the app, if needed.
    ///
    /// Returns the system theme when it loads a new helper.
    #[cfg(target_os = "android")]
    pub fn resumed(event_loop: &winit::event_loop::ActiveEventLoop) -> Option<theme::Mode> {
        use winit::platform::android::ActiveEventLoopExtAndroid;

        let app = event_loop.android_app();

        // SAFETY: `AndroidApp` holds the VM and a global reference to the
        // current activity.
        #[allow(unsafe_code)]
        let is_new = unsafe { java::attach(app.vm_as_ptr(), app.activity_as_ptr()) };

        if !is_new {
            return None;
        }

        // Later changes arrive through `nativeTheme`.
        let theme = java::system_theme();
        let mut state = state();

        // A new helper has sent no edits and knows no field.
        state.applied = 0;
        state.queued = 0;
        state.sent = state.sent.take().map(|(sent, _)| (sent, u64::MAX));
        state.wake();

        if let Some(mode) = theme {
            state.signal(Signal::Theme(mode));
        }

        theme
    }

    /// Returns the [`Signal`]s of the helper. Replaces any earlier receiver.
    pub fn signals() -> mpsc::UnboundedReceiver<Signal> {
        let (sender, receiver) = mpsc::unbounded();
        let mut state = state();

        state.signals = Some(sender);
        state.is_woken = false;

        if !state.events.is_empty()
            || state.is_dismissed
            || (state.insets.is_some() && state.insets_window.is_none())
        {
            state.wake();
        }

        receiver
    }

    /// Mirrors the [`InputMethod`] of a window in the helper.
    pub fn request_input_method(window: window::Id, input_method: &InputMethod) {
        let mut state = state();
        let applied = state.applied;

        state.window = Some(window);

        let was_enabled = match &state.sent {
            Some((sent, sent_applied)) if sent == input_method && *sent_applied == applied => {
                return;
            }
            Some((sent, _)) => sent.is_enabled(),
            None => false,
        };

        if input_method.is_enabled() != was_enabled {
            state.composer.reset();

            state.events.push(core::Event::InputMethod(if was_enabled {
                input_method::Event::Closed
            } else {
                input_method::Event::Opened
            }));

            state.wake();
        }

        state.sent = Some((input_method.clone(), applied));
        drop(state);

        java::update(&ime::Request::new(input_method), applied);
    }

    /// Takes the events of the helper, and its other reports.
    ///
    /// Reports wait until the helper has a window.
    pub fn drain(events: &mut Vec<(window::Id, core::Event)>) -> Option<Drained> {
        let mut state = state();

        state.is_woken = false;

        let window = state.window?;

        events.extend(state.events.drain(..).map(|event| (window, event)));
        state.applied += std::mem::take(&mut state.queued);

        let is_new = state.insets_window.replace(window) != Some(window);

        Some(Drained {
            window,
            is_dismissed: std::mem::take(&mut state.is_dismissed),
            insets: state.insets.filter(|_| is_new),
        })
    }

    /// Reads the clipboard through the helper's `ClipboardManager`.
    ///
    /// Blocks on the system service.
    pub fn read_clipboard(kind: clipboard::Kind) -> Result<clipboard::Content, clipboard::Error> {
        match kind {
            clipboard::Kind::Text => match java::clipboard_text() {
                Some(Some(text)) => Ok(clipboard::Content::Text(text)),
                Some(None) => Err(clipboard::Error::ContentNotAvailable),
                None => Err(clipboard::Error::ClipboardUnavailable),
            },
            kind => {
                log::warn!("unsupported clipboard kind: {kind:?}");

                Err(clipboard::Error::ContentNotAvailable)
            }
        }
    }

    /// Writes the clipboard through the helper's `ClipboardManager`.
    ///
    /// Blocks on the system service.
    pub fn write_clipboard(content: clipboard::Content) -> Result<(), clipboard::Error> {
        match content {
            clipboard::Content::Text(text) => {
                java::set_clipboard_text(&text).ok_or(clipboard::Error::ClipboardUnavailable)
            }
            content => {
                log::warn!("unsupported clipboard content: {content:?}");

                Err(clipboard::Error::ClipboardUnavailable)
            }
        }
    }
}
