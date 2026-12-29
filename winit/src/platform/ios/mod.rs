//! The iOS shell.
#[cfg(target_os = "ios")]
mod insets;
#[cfg(target_os = "ios")]
mod services;
#[cfg(target_os = "ios")]
mod text_scale;
#[cfg(target_os = "ios")]
mod theme;

#[cfg(target_os = "ios")]
pub use insets::*;
#[cfg(target_os = "ios")]
pub use services::*;
#[cfg(target_os = "ios")]
pub use text_scale::*;
#[cfg(target_os = "ios")]
pub use theme::*;

// Desktop builds only test it.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
mod ime;
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
mod keys;

#[cfg(target_os = "ios")]
mod text_input;
#[cfg(target_os = "ios")]
mod view;

#[cfg(target_os = "ios")]
pub use text_input::{drain, request_input_method, wakes};
