//! The text size of Dynamic Type.
#![allow(unsafe_code)]
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_foundation::{NSNotification, NSNotificationCenter};
use objc2_ui_kit::{UIContentSizeCategoryDidChangeNotification, UIFont, UIFontTextStyleBody};

use std::cell::Cell;
use std::ptr::NonNull;

thread_local! {
    static SCALE: Cell<Option<f32>> = const { Cell::new(None) };
    static IS_OBSERVED: Cell<bool> = const { Cell::new(false) };
}

/// Reads the text size on resume and observes its changes, which
/// [`take_text_scale`] takes.
pub fn observe_text_scale() {
    if MainThreadMarker::new().is_none() {
        return;
    }

    read();

    if IS_OBSERVED.replace(true) {
        return;
    }

    let block = RcBlock::new(|_notification: NonNull<NSNotification>| read());

    // SAFETY: without a queue, the block runs on the posting thread: UIKit
    // posts it on the main thread. The center keeps the observer until
    // removed.
    let _ = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(UIContentSizeCategoryDidChangeNotification),
            None,
            None,
            &block,
        )
    };
}

/// The text size, relative to the default, if read since the last call.
pub fn take_text_scale() -> Option<f32> {
    SCALE.take()
}

/// Reads the size of the body text style over its default, 17 points.
fn read() {
    // SAFETY: The constant is a valid text style, and its font has a size.
    let size = unsafe { UIFont::preferredFontForTextStyle(UIFontTextStyleBody).pointSize() };

    SCALE.set(Some(size as f32 / 17.0));
}
