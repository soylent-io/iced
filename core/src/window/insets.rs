use crate::Padding;

/// The parts of a window that the system covers, in logical pixels.
///
/// ## Platform-specific
///
/// - **Android / iOS:** the system bars, display cutouts and the on-screen
///   keyboard.
/// - **Desktop / Web:** always zero.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Insets {
    /// The space taken by system bars and display cutouts on each side.
    pub safe_area: Padding,
    /// The height of the on-screen keyboard over the bottom of the window.
    pub keyboard: f32,
}

impl Insets {
    /// No insets.
    pub const ZERO: Self = Self {
        safe_area: Padding::ZERO,
        keyboard: 0.0,
    };
}
