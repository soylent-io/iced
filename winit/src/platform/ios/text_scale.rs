//! The text size of Dynamic Type.
#![allow(unsafe_code)]
use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_foundation::{NSNotification, NSNotificationCenter};
use objc2_ui_kit::{
    UIApplication, UIContentSizeCategory, UIContentSizeCategoryAccessibilityExtraExtraExtraLarge,
    UIContentSizeCategoryAccessibilityExtraExtraLarge,
    UIContentSizeCategoryAccessibilityExtraLarge, UIContentSizeCategoryAccessibilityLarge,
    UIContentSizeCategoryAccessibilityMedium, UIContentSizeCategoryDidChangeNotification,
    UIContentSizeCategoryExtraExtraExtraLarge, UIContentSizeCategoryExtraExtraLarge,
    UIContentSizeCategoryExtraLarge, UIContentSizeCategoryExtraSmall, UIContentSizeCategoryMedium,
    UIContentSizeCategorySmall,
};

use std::cell::Cell;
use std::ptr::NonNull;

thread_local! {
    static SCALE: Cell<Option<f32>> = const { Cell::new(None) };
    static IS_OBSERVED: Cell<bool> = const { Cell::new(false) };
}

/// Reads the text size on resume and observes its changes, which
/// [`take_text_scale`] takes.
pub fn observe_text_scale() {
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };

    update(&UIApplication::sharedApplication(main_thread).preferredContentSizeCategory());

    if IS_OBSERVED.replace(true) {
        return;
    }

    let block = RcBlock::new(|_notification: NonNull<NSNotification>| {
        if let Some(main_thread) = MainThreadMarker::new() {
            update(&UIApplication::sharedApplication(main_thread).preferredContentSizeCategory());
        }
    });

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

/// The text size, relative to the default, if it changed since the last call.
pub fn take_text_scale() -> Option<f32> {
    SCALE.take()
}

fn update(category: &UIContentSizeCategory) {
    SCALE.set(Some(scale(category)));
}

/// The size of the body text style at `category` over its default, 17 points.
fn scale(category: &UIContentSizeCategory) -> f32 {
    // SAFETY: The constants are valid strings.
    let sizes = unsafe {
        [
            (UIContentSizeCategoryExtraSmall, 14.0),
            (UIContentSizeCategorySmall, 15.0),
            (UIContentSizeCategoryMedium, 16.0),
            (UIContentSizeCategoryExtraLarge, 19.0),
            (UIContentSizeCategoryExtraExtraLarge, 21.0),
            (UIContentSizeCategoryExtraExtraExtraLarge, 23.0),
            (UIContentSizeCategoryAccessibilityMedium, 28.0),
            (UIContentSizeCategoryAccessibilityLarge, 33.0),
            (UIContentSizeCategoryAccessibilityExtraLarge, 40.0),
            (UIContentSizeCategoryAccessibilityExtraExtraLarge, 47.0),
            (UIContentSizeCategoryAccessibilityExtraExtraExtraLarge, 53.0),
        ]
    };

    // Large, the default, and unspecified ones
    let size = sizes
        .into_iter()
        .find(|(known, _)| category.isEqualToString(known))
        .map_or(17.0, |(_, size)| size);

    size / 17.0
}
