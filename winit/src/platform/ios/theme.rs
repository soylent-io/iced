//! System theme through UIKit.
use crate::core::theme;
use crate::futures::futures::channel::mpsc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{ClassType, MainThreadMarker, Message, available, msg_send};
use objc2_foundation::NSArray;
use objc2_ui_kit::{
    UIApplication, UIApplicationState, UIScreen, UITraitCollection, UITraitEnvironment,
    UITraitUserInterfaceStyle, UIUserInterfaceStyle, UIViewController,
};

use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::{Mutex, PoisonError};

struct State {
    sender: Option<mpsc::UnboundedSender<theme::Mode>>,
    last: Option<theme::Mode>,
}

static STATE: Mutex<State> = Mutex::new(State {
    sender: None,
    last: None,
});

thread_local! {
    // The view controller of the window. Its traits follow the style of the
    // app, which may override the system one.
    static CONTROLLER: RefCell<Option<Retained<UIViewController>>> =
        const { RefCell::new(None) };
}

/// Returns the changes of the system theme. Replaces any earlier receiver.
pub fn themes() -> mpsc::UnboundedReceiver<theme::Mode> {
    let (sender, receiver) = mpsc::unbounded();

    STATE.lock().unwrap_or_else(PoisonError::into_inner).sender = Some(sender);

    receiver
}

fn notify(mode: theme::Mode) {
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);

    if state.last.replace(mode) != Some(mode)
        && let Some(sender) = &state.sender
    {
        let _ = sender.unbounded_send(mode);
    }
}

#[allow(unsafe_code)]
fn mode(traits: &UITraitCollection) -> theme::Mode {
    // SAFETY: Traits are read on the main thread.
    match unsafe { traits.userInterfaceStyle() } {
        UIUserInterfaceStyle::Dark => theme::Mode::Dark,
        UIUserInterfaceStyle::Light => theme::Mode::Light,
        _ => theme::Mode::None,
    }
}

/// Reads the system theme on resume, and reports it if it changed.
pub fn resumed() -> Option<theme::Mode> {
    let main_thread = MainThreadMarker::new()?;

    // Before the window exists, the screen gives the style.
    let traits = CONTROLLER
        .with_borrow(|controller| {
            controller
                .as_ref()
                .map(|controller| controller.traitCollection())
        })
        .unwrap_or_else(|| {
            #[allow(deprecated)]
            UIScreen::mainScreen(main_thread).traitCollection()
        });

    let mode = mode(&traits);

    notify(mode);

    Some(mode)
}

/// Keeps the view controller of the window for [`resumed`], and reports the
/// changes of its theme. Changes need iOS 17; earlier versions see them on
/// resume only.
#[allow(unsafe_code)]
pub fn observe_theme(window: &winit::window::Window) {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else {
        return;
    };

    let RawWindowHandle::UiKit(handle) = handle.as_raw() else {
        return;
    };

    let Some(controller) = handle.ui_view_controller else {
        return;
    };

    // SAFETY: winit's view controller lives as long as the window.
    let controller: &UIViewController = unsafe { controller.cast().as_ref() };

    CONTROLLER.set(Some(controller.retain()));

    if !available!(ios = 17.0) {
        log::info!("Theme changes are seen on resume only (iOS < 17)");
        return;
    }

    let traits = NSArray::from_slice(&[UITraitUserInterfaceStyle::class()]);

    let handler = RcBlock::new(
        |environment: NonNull<ProtocolObject<dyn UITraitEnvironment>>,
         _previous: NonNull<UITraitCollection>| {
            let Some(main_thread) = MainThreadMarker::new() else {
                return;
            };

            // iOS renders the app switcher snapshots in both styles; resume
            // reads the style again.
            if UIApplication::sharedApplication(main_thread).applicationState()
                == UIApplicationState::Background
            {
                return;
            }

            // SAFETY: UIKit passes the observed view controller.
            notify(mode(&unsafe { environment.as_ref() }.traitCollection()));
        },
    );

    // SAFETY: The arguments match `registerForTraitChanges:withHandler:` of
    // iOS 17. The registration lives as long as the view controller.
    let _: Option<Retained<AnyObject>> =
        unsafe { msg_send![controller, registerForTraitChanges: &*traits, withHandler: &*handler] };
}
