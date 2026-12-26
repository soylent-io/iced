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

    /// The [`Padding`] that keeps content clear of the insets: the safe area,
    /// with the bottom raised above the keyboard.
    pub fn padding(self) -> Padding {
        self.safe_area
            .bottom(self.safe_area.bottom.max(self.keyboard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_raises_the_bottom() {
        let safe_area = Padding {
            top: 47.0,
            right: 0.0,
            bottom: 34.0,
            left: 0.0,
        };

        let padding = |keyboard| {
            Insets {
                safe_area,
                keyboard,
            }
            .padding()
        };

        assert_eq!(padding(0.0), safe_area);
        assert_eq!(padding(336.0).bottom, 336.0);
        assert_eq!(padding(336.0).top, 47.0);
    }
}
