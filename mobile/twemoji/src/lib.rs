//! Mozilla's Twemoji font, with COLRv0 layers.
//!
//! The font is Apache-2.0 by Mozilla; its art is CC-BY 4.0 by Twitter. An
//! app that ships it must credit "Twemoji by Twitter, CC-BY 4.0". See
//! `LICENSE.md`.
//!
//! It lives in its own crate, so `iced_graphics` carries it only with the
//! `android-emoji` feature.

/// The bytes of the font.
pub const FONT: &[u8] = include_bytes!("../Twemoji.Mozilla.ttf");
