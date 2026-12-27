//! The text input bridge: `IcedTextInputView` reports UIKit's edits here,
//! and they wake the event loop, which takes them with [`drain`].
#![allow(unsafe_code)]
use super::view::{IcedTextInputView, resign_keyboard};

use crate::core::window;
use crate::core::{self, InputMethod};
use crate::futures::futures::channel::mpsc;
use crate::platform::ime::{Edit, Session};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_ui_kit::UIView;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

use std::cell::RefCell;

struct State {
    session: Session,
    view: Option<Retained<IcedTextInputView>>,
    wakes: Option<mpsc::UnboundedSender<()>>,
    is_woken: bool,
    // The last request.
    sent: Option<InputMethod>,
    // A field gained focus, and the view is not first responder yet.
    wants_focus: bool,
    // Whether the view shows iced's text, after iced took its edits.
    is_synced: bool,
}

impl State {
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

thread_local! {
    // UIKit runs on the main thread, and so does the event loop.
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            session: Session::new(),
            view: None,
            wakes: None,
            is_woken: false,
            sent: None,
            wants_focus: false,
            is_synced: false,
        })
    };
}

/// Queues edits of UIKit.
pub(super) fn edit(edits: impl IntoIterator<Item = Edit>) {
    let mut edits = edits.into_iter().peekable();

    if edits.peek().is_none() {
        return;
    }

    STATE.with_borrow_mut(|state| {
        edits.for_each(|edit| state.session.edit(edit));
        state.is_synced = false;
        state.wake();
    });
}

/// Reports that the keyboard went away. Only the user dismisses it while
/// iced has a field focused.
pub(super) fn dismiss() {
    STATE.with_borrow_mut(|state| {
        if state.sent.as_ref().is_some_and(InputMethod::is_enabled) {
            state.wants_focus = false;
            state.session.dismiss();
            state.wake();
        }
    });
}

/// Returns the wake-ups of the event loop: reports wait in [`drain`].
/// Replaces any earlier receiver.
pub fn wakes() -> mpsc::UnboundedReceiver<()> {
    let (sender, receiver) = mpsc::unbounded();

    STATE.with_borrow_mut(|state| {
        state.wakes = Some(sender);
        state.is_woken = false;

        if state.session.is_pending() {
            state.wake();
        }
    });

    receiver
}

/// Mirrors the [`InputMethod`] of a window in `IcedTextInputView`, which
/// shows the keyboard while a field has focus.
pub fn request_input_method(
    id: window::Id,
    window: &winit::window::Window,
    input_method: &InputMethod,
) {
    // UIKit calls back into the view: no borrow of `STATE` is held then.
    let Some((wants_focus, is_pending, view)) = STATE.with_borrow_mut(|state| {
        state.session.set_window(id);

        let was_enabled = if state.sent.as_ref() == Some(input_method) {
            // A disabled request always reaches the view: UIKit may have
            // kept or brought back a keyboard, whose frame change redraws.
            if input_method.is_enabled() && !state.wants_focus && state.is_synced {
                return None;
            }

            input_method.is_enabled()
        } else {
            let previous = state.sent.replace(input_method.clone());

            previous.as_ref().is_some_and(InputMethod::is_enabled)
        };

        if state
            .session
            .request(was_enabled, input_method.is_enabled())
        {
            state.wants_focus = input_method.is_enabled();
            state.wake();
        }

        let is_pending = state.session.is_pending();
        state.is_synced = !is_pending;

        Some((state.wants_focus, is_pending, state.view.clone()))
    }) else {
        return;
    };

    match input_method {
        InputMethod::Enabled {
            cursor,
            purpose,
            preedit,
            surrounding,
        } => {
            // Retried on the next request while UIKit has no view.
            let Some(view) = view.or_else(|| attach(window)) else {
                return;
            };

            view.set_cursor(*cursor);
            view.set_purpose(*purpose);

            if wants_focus {
                let is_focused = view.focus();

                STATE.with_borrow_mut(|state| state.wants_focus = !is_focused);
            } else if !is_pending
                && preedit
                    .as_ref()
                    .is_none_or(|preedit| preedit.content.is_empty())
            {
                // iced took every edit, yet shows no composition: the focus
                // moved to another field. End the old composition.
                view.end_composition();
            }

            // iced's text holds every edit now.
            if !is_pending {
                view.sync(surrounding.as_ref());
            }
        }
        InputMethod::Disabled => match view {
            Some(view) => view.unfocus(),
            // No field was focused yet, but winit's view may hold a keyboard.
            None => {
                if let Some(parent) = winit_view(window) {
                    resign_keyboard(&parent);
                }
            }
        },
    }
}

/// Returns the `UIView` of the window.
fn winit_view(window: &winit::window::Window) -> Option<Retained<UIView>> {
    let RawWindowHandle::UiKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };

    // SAFETY: winit's handle points to its `UIView`, which the window keeps.
    unsafe { Retained::retain(handle.ui_view.as_ptr().cast::<UIView>()) }
}

/// Adds an `IcedTextInputView` to the view of the window.
fn attach(window: &winit::window::Window) -> Option<Retained<IcedTextInputView>> {
    let mtm = MainThreadMarker::new()?;
    let parent = winit_view(window)?;
    let view = IcedTextInputView::new(mtm, &parent);

    STATE.with_borrow_mut(|state| state.view = Some(view.clone()));

    Some(view)
}

/// Takes the events of UIKit. Returns the window whose keyboard the user
/// dismissed, if any.
///
/// Events wait until the input method has a window.
pub fn drain(events: &mut Vec<(window::Id, core::Event)>) -> Option<window::Id> {
    STATE.with_borrow_mut(|state| {
        state.is_woken = false;

        let (window, is_dismissed) = state.session.drain(events)?;

        is_dismissed.then_some(window)
    })
}
