//! The insets of the iOS window: the safe area of winit's view and the
//! on-screen keyboard, from its notifications.
#![allow(unsafe_code)]
use crate::core::Padding;
use crate::core::window::Insets;
use crate::futures::futures::channel::mpsc;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSValue};
use objc2_ui_kit::{
    NSValueUIGeometryExtensions, UICoordinateSpace, UIKeyboardFrameEndUserInfoKey,
    UIKeyboardWillChangeFrameNotification, UIKeyboardWillHideNotification,
    UIKeyboardWillShowNotification, UIView,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

use std::cell::Cell;
use std::ptr::NonNull;

thread_local! {
    static KEYBOARD: Cell<Keyboard> = const {
        Cell::new(Keyboard {
            frame: None,
            is_shown: false,
        })
    };
}

#[derive(Clone, Copy)]
struct Keyboard {
    // The end frame, in screen coordinates.
    frame: Option<CGRect>,
    is_shown: bool,
}

impl Keyboard {
    /// The frame of the shown keyboard.
    fn shown(self) -> Option<CGRect> {
        self.frame.filter(|_| self.is_shown)
    }
}

/// Observes the keyboard frame and visibility. The receiver gets a message when
/// the keyboard inset may have changed.
///
/// Call it once, on the main thread.
pub fn keyboard_changes() -> mpsc::UnboundedReceiver<()> {
    let (sender, receiver) = mpsc::unbounded();

    if MainThreadMarker::new().is_none() {
        log::warn!("Keyboard not observed: not on the main thread");
        return receiver;
    }

    // SAFETY: the names are valid string constants.
    let (will_change_frame, will_show, will_hide) = unsafe {
        (
            UIKeyboardWillChangeFrameNotification,
            UIKeyboardWillShowNotification,
            UIKeyboardWillHideNotification,
        )
    };

    // A keyboard dismissed while it settles, as after a rotation, hides with
    // its on-screen frame as end frame: only `WillHide` tells it hides.
    let block = RcBlock::new(move |notification: NonNull<NSNotification>| {
        // SAFETY: the center passes a valid notification.
        let notification = unsafe { notification.as_ref() };
        let name = notification.name();
        let mut keyboard = KEYBOARD.get();

        if *name == *will_hide {
            keyboard.is_shown = false;
        } else {
            keyboard.is_shown |= *name == *will_show;
            keyboard.frame = end_frame(notification);
        }

        if KEYBOARD.replace(keyboard).shown() != keyboard.shown() {
            let _ = sender.unbounded_send(());
        }
    });

    for name in [will_change_frame, will_show, will_hide] {
        // SAFETY: without a queue, the block runs on the posting thread: UIKit
        // posts keyboard notifications on the main thread. The center keeps
        // the observer until removed.
        let _ = unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(name),
                None,
                None,
                &block,
            )
        };
    }

    receiver
}

/// Returns the insets of the window in physical pixels, if it has a view.
pub fn insets(window: &winit::window::Window) -> Option<Insets> {
    let _ = MainThreadMarker::new()?;

    let RawWindowHandle::UiKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };

    // SAFETY: winit's view lives as long as the window, and this runs on the
    // main thread.
    let view: &UIView = unsafe { handle.ui_view.cast().as_ref() };

    let scale = window.scale_factor();
    let safe_area = view.safeAreaInsets();
    let keyboard = KEYBOARD
        .get()
        .shown()
        .map_or(0.0, |frame| keyboard_height(view, frame));

    Some(Insets {
        safe_area: Padding {
            top: (safe_area.top * scale) as f32,
            right: (safe_area.right * scale) as f32,
            bottom: (safe_area.bottom * scale) as f32,
            left: (safe_area.left * scale) as f32,
        },
        keyboard: (keyboard * scale) as f32,
    })
}

fn end_frame(notification: &NSNotification) -> Option<CGRect> {
    let info = notification.userInfo()?;

    // SAFETY: the key is a valid string constant.
    let value = info.objectForKey(unsafe { UIKeyboardFrameEndUserInfoKey })?;
    let value = value.downcast::<NSValue>().ok()?;

    // SAFETY: UIKit stores the frame as a `CGRect` value.
    Some(unsafe { value.CGRectValue() })
}

/// The height the keyboard covers at the bottom of the view, in points.
fn keyboard_height(view: &UIView, frame: CGRect) -> f64 {
    let Some(window) = view.window() else {
        return 0.0;
    };

    let frame = view.convertRect_fromCoordinateSpace(frame, &window.screen().coordinateSpace());
    let bounds = view.bounds();
    let bottom = bounds.max().y;

    // A floating or undocked keyboard leaves the bottom free.
    if frame.is_empty() || frame.max().y < bottom {
        return 0.0;
    }

    (bottom - frame.min().y).clamp(0.0, bounds.size.height)
}
