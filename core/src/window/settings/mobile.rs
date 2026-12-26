//! Platform specific settings for Android and iOS.

/// The platform specific window settings of an application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PlatformSpecific {
    /// Lays out the root content over the whole screen, including the areas
    /// behind the system bars, display cutouts and the on-screen keyboard.
    ///
    /// By default, it is `false`: the content is laid out inside the safe
    /// area, and the background still fills the screen.
    pub edge_to_edge: bool,
}
