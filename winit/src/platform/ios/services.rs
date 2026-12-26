//! Clipboard through UIKit.
use crate::core::clipboard::Error;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_foundation::NSString;
use objc2_ui_kit::UIPasteboard;

/// Returns the general pasteboard, if on the main thread.
fn pasteboard() -> Result<Retained<UIPasteboard>, Error> {
    let _ = MainThreadMarker::new().ok_or(Error::ClipboardUnavailable)?;

    Ok(UIPasteboard::generalPasteboard())
}

/// Reads the text of the general pasteboard. Must run on the main thread.
#[allow(unsafe_code)]
pub fn read_clipboard_text() -> Result<String, Error> {
    let pasteboard = pasteboard()?;

    // SAFETY: On the main thread.
    unsafe { pasteboard.string() }
        .map(|text| text.to_string())
        .ok_or(Error::ContentNotAvailable)
}

/// Writes the text of the general pasteboard. Must run on the main thread.
#[allow(unsafe_code)]
pub fn write_clipboard_text(text: &str) -> Result<(), Error> {
    let pasteboard = pasteboard()?;

    // SAFETY: On the main thread.
    unsafe { pasteboard.setString(Some(&NSString::from_str(text))) };

    Ok(())
}
