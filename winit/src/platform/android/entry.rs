//! The Android entry point.
//!
//! `android_main` stores the [`AndroidApp`] with [`set_app`] before calling
//! the application's `main`; [`run`](crate::run) builds the event loop with it.
use crate::Error;

use std::sync::Mutex;

pub use winit::platform::android::activity::AndroidApp;

/// The app of the latest `android_main`: a relaunched activity in the same
/// process calls it again with a new app.
static APP: Mutex<Option<AndroidApp>> = Mutex::new(None);

/// Stores the [`AndroidApp`] passed to `android_main`.
pub fn set_app(app: AndroidApp) {
    *APP.lock().expect("Lock Android app") = Some(app);
}

/// Hands the stored [`AndroidApp`] to the event loop.
pub(crate) fn configure_event_loop<T>(
    builder: &mut winit::event_loop::EventLoopBuilder<T>,
) -> Result<(), Error> {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    let app = APP
        .lock()
        .expect("Lock Android app")
        .clone()
        .ok_or(Error::MissingAndroidApp)?;
    let _ = builder.with_android_app(app);

    Ok(())
}

/// Reports the result of the application's `main` from `android_main`.
///
/// Unlike `std::process::Termination`, which writes to stderr, this logs,
/// which reaches logcat.
#[doc(hidden)]
pub trait Report {
    /// Logs the error, if any.
    fn report(self);
}

impl Report for () {
    fn report(self) {}
}

impl<E: std::fmt::Debug> Report for Result<(), E> {
    fn report(self) {
        if let Err(error) = self {
            log::error!("The application failed: {error:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // NativeActivity links against `android_main`; tests never set the app.
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    fn android_main(_app: AndroidApp) {}

    #[test]
    fn run_without_app_fails() {
        let mut builder = winit::event_loop::EventLoop::<()>::with_user_event();

        assert!(matches!(
            configure_event_loop(&mut builder),
            Err(Error::MissingAndroidApp)
        ));
    }
}
