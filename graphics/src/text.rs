//! Draw text.
pub mod cache;
pub mod editor;
pub mod paragraph;

pub use cache::Cache;
pub use editor::Editor;
pub use paragraph::Paragraph;

pub use cosmic_text;

use crate::core::alignment;
use crate::core::font::{self, Font};
use crate::core::text::{Alignment, Ellipsis, Shaping, Wrapping};
use crate::core::{Color, Pixels, Point, Rectangle, Size, Transformation};

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock, RwLock, Weak};

/// A text primitive.
#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    /// A paragraph.
    #[allow(missing_docs)]
    Paragraph {
        paragraph: paragraph::Weak,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
        transformation: Transformation,
    },
    /// An editor.
    #[allow(missing_docs)]
    Editor {
        editor: editor::Weak,
        position: Point,
        color: Color,
        clip_bounds: Rectangle,
        transformation: Transformation,
    },
    /// Some cached text.
    Cached {
        /// The contents of the text.
        content: String,
        /// The bounds of the text.
        bounds: Rectangle,
        /// The color of the text.
        color: Color,
        /// The size of the text in logical pixels.
        size: Pixels,
        /// The line height of the text.
        line_height: Pixels,
        /// The font of the text.
        font: Font,
        /// The horizontal alignment of the text.
        align_x: Alignment,
        /// The vertical alignment of the text.
        align_y: alignment::Vertical,
        /// The shaping strategy of the text.
        shaping: Shaping,
        /// The wrapping strategy of the text.
        wrapping: Wrapping,
        /// The ellipsis strategy of the text.
        ellipsis: Ellipsis,
        /// The clip bounds of the text.
        clip_bounds: Rectangle,
    },
    /// Some raw text.
    #[allow(missing_docs)]
    Raw {
        raw: Raw,
        transformation: Transformation,
    },
}

impl Text {
    /// Returns the visible bounds of the [`Text`].
    pub fn visible_bounds(&self) -> Option<Rectangle> {
        match self {
            Text::Paragraph {
                position,
                paragraph,
                clip_bounds,
                transformation,
                ..
            } => Rectangle::new(*position, paragraph.min_bounds)
                .intersection(clip_bounds)
                .map(|bounds| bounds * *transformation),
            Text::Editor {
                editor,
                position,
                clip_bounds,
                transformation,
                ..
            } => Rectangle::new(*position, editor.bounds)
                .intersection(clip_bounds)
                .map(|bounds| bounds * *transformation),
            Text::Cached {
                bounds,
                clip_bounds,
                ..
            } => bounds.intersection(clip_bounds),
            Text::Raw { raw, .. } => Some(raw.clip_bounds),
        }
    }
}

/// The regular variant of the [Fira Sans] font.
///
/// It is loaded as part of the default fonts when the `fira-sans`
/// feature is enabled.
///
/// [Fira Sans]: https://mozilla.github.io/Fira/
#[cfg(feature = "fira-sans")]
pub const FIRA_SANS_REGULAR: &[u8] = include_bytes!("../fonts/FiraSans-Regular.ttf").as_slice();

/// Returns the global [`FontSystem`].
pub fn font_system() -> &'static RwLock<FontSystem> {
    static FONT_SYSTEM: OnceLock<RwLock<FontSystem>> = OnceLock::new();

    FONT_SYSTEM.get_or_init(|| {
        let fonts = [
            cosmic_text::fontdb::Source::Binary(Arc::new(
                include_bytes!("../fonts/Iced-Icons.ttf").as_slice(),
            )),
            #[cfg(feature = "fira-sans")]
            cosmic_text::fontdb::Source::Binary(Arc::new(
                include_bytes!("../fonts/FiraSans-Regular.ttf").as_slice(),
            )),
        ];

        // fontdb doesn't scan for system fonts on Android.
        #[cfg(target_os = "android")]
        let fonts = fonts.into_iter().chain(android_fonts());

        #[allow(unused_mut)]
        let mut raw = cosmic_text::FontSystem::new_with_fonts(fonts);

        // The sandbox may block fontdb's directory scan on iOS: load the
        // font files of CoreText that the scan missed.
        #[cfg(target_os = "ios")]
        {
            let db = raw.db_mut();

            let scanned: HashSet<_> = db
                .faces()
                .filter_map(|face| match &face.source {
                    cosmic_text::fontdb::Source::File(path) => Some(path.clone()),
                    _ => None,
                })
                .collect();

            for path in ios_system_fonts().difference(&scanned) {
                let _ = db.load_font_source(cosmic_text::fontdb::Source::File(path.clone()));
            }
        }

        #[cfg(feature = "fira-sans")]
        raw.db_mut().set_sans_serif_family("Fira Sans");

        // On iOS, SF, the system font, has private family names (".SF UI…")
        // that change between releases, so the public Helvetica Neue stands
        // in. CJK, Arabic and emoji resolve through cosmic-text's scan of all
        // faces (PingFang, Geeza Pro, Apple Color Emoji), as its fallback
        // lists on iOS are the Linux ones.
        #[cfg(any(target_os = "macos", target_os = "ios"))]
        {
            #[cfg(all(target_os = "macos", not(feature = "fira-sans")))]
            raw.db_mut().set_sans_serif_family(".SF NS");
            #[cfg(all(target_os = "ios", not(feature = "fira-sans")))]
            raw.db_mut().set_sans_serif_family("Helvetica Neue");
            raw.db_mut().set_serif_family("Times New Roman");
            raw.db_mut().set_monospace_family("Menlo");
        }

        #[cfg(target_os = "windows")]
        {
            #[cfg(not(feature = "fira-sans"))]
            raw.db_mut().set_sans_serif_family("Segoe UI");
            raw.db_mut().set_serif_family("Times New Roman");
            raw.db_mut().set_monospace_family("Consolas");
        }

        #[cfg(target_os = "android")]
        {
            #[cfg(not(feature = "fira-sans"))]
            raw.db_mut().set_sans_serif_family("Roboto");
            raw.db_mut().set_serif_family("Noto Serif");
            raw.db_mut().set_monospace_family("Droid Sans Mono");
        }

        RwLock::new(FontSystem {
            raw,
            loaded_fonts: HashSet::new(),
            version: Version::default(),
        })
    })
}

/// Returns the system fonts of Android, without the color emoji fonts that
/// iced can't draw.
///
/// Android 13+ ships Noto Color Emoji as a COLRv1 font, and Android 15+ has
/// no other. It would claim emoji and symbols and draw nothing. With the
/// `android-emoji` feature, a bundled COLRv0 font takes its place.
#[cfg(target_os = "android")]
fn android_fonts() -> Vec<cosmic_text::fontdb::Source> {
    let mut fonts = Vec::new();
    let mut has_emoji = false;

    let paths = ["/system/fonts", "/product/fonts"]
        .into_iter()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()));

    for path in paths {
        let is_font = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                ["ttf", "otf", "ttc", "otc"]
                    .iter()
                    .any(|font| extension.eq_ignore_ascii_case(font))
            });

        if !is_font {
            continue;
        }

        if path.to_string_lossy().contains("Emoji") {
            let is_drawable = std::fs::File::open(&path)
                .and_then(|mut file| is_drawable_emoji(&mut file))
                .unwrap_or(false);

            if !is_drawable {
                log::info!("Skipping emoji font {}", path.display());
                continue;
            }

            // A flags font covers no other emoji
            has_emoji |= !path.to_string_lossy().contains("Flags");
        }

        fonts.push(cosmic_text::fontdb::Source::File(path));
    }

    // Before the symbol fonts, which have some emoji in black and white
    #[cfg(feature = "android-emoji")]
    if !has_emoji {
        log::info!("Using the bundled Twemoji font for emoji");

        fonts.insert(0, cosmic_text::fontdb::Source::Binary(Arc::new(TWEMOJI)));
    }

    #[cfg(not(feature = "android-emoji"))]
    let _ = has_emoji;

    fonts
}

/// Mozilla's Twemoji font, with COLRv0 layers. Font Apache-2.0 by Mozilla,
/// art CC-BY 4.0 by Twitter; see `fonts/LICENSE-Twemoji.md`.
#[cfg(any(all(target_os = "android", feature = "android-emoji"), test))]
const TWEMOJI: &[u8] = include_bytes!("../fonts/Twemoji.Mozilla.ttf");

/// Whether a font has color glyphs that iced can draw: bitmaps (`CBDT`,
/// `sbix`) or COLRv0 layers. Of a collection, every font must.
#[cfg(any(target_os = "android", test))]
fn is_drawable_emoji(font: &mut (impl std::io::Read + std::io::Seek)) -> std::io::Result<bool> {
    use std::io::SeekFrom;

    let mut header = [0; 12];
    font.read_exact(&mut header)?;

    if header[..4] != *b"ttcf" {
        return is_drawable_face(font, header);
    }

    let count = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);

    // A damaged header
    if count > 256 {
        return Ok(false);
    }

    let mut offsets = vec![0; count as usize * 4];
    font.read_exact(&mut offsets)?;

    for offset in offsets.as_chunks::<4>().0 {
        let _ = font.seek(SeekFrom::Start(u64::from(u32::from_be_bytes(*offset))))?;
        font.read_exact(&mut header)?;

        if !is_drawable_face(font, header)? {
            return Ok(false);
        }
    }

    Ok(count > 0)
}

/// [`is_drawable_emoji`] for a single font, after its `header`.
#[cfg(any(target_os = "android", test))]
fn is_drawable_face(
    font: &mut (impl std::io::Read + std::io::Seek),
    header: [u8; 12],
) -> std::io::Result<bool> {
    use std::io::SeekFrom;

    let tables = u16::from_be_bytes([header[4], header[5]]);

    let mut directory = vec![0; usize::from(tables) * 16];
    font.read_exact(&mut directory)?;

    let records = directory.as_chunks::<16>().0;

    if records
        .iter()
        .any(|record| matches!(&record[..4], b"CBDT" | b"sbix"))
    {
        return Ok(true);
    }

    let Some(colr) = records.iter().find(|record| &record[..4] == b"COLR") else {
        return Ok(false);
    };

    let offset = u32::from_be_bytes([colr[8], colr[9], colr[10], colr[11]]);

    let mut version = [0; 2];
    let _ = font.seek(SeekFrom::Start(u64::from(offset)))?;
    font.read_exact(&mut version)?;

    Ok(version == [0, 0])
}

/// Returns the font files of the available fonts of CoreText.
///
/// `CTFontManagerCopyAvailableFontURLs` is macOS-only, so the URLs come from
/// the descriptors of the available fonts.
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
fn ios_system_fonts() -> HashSet<std::path::PathBuf> {
    use objc2_core_foundation::{CFArray, CFRetained, CFURL};
    use objc2_core_text::{CTFontCollection, CTFontDescriptor, kCTFontURLAttribute};

    // SAFETY: No options.
    let collection = unsafe { CTFontCollection::from_available_fonts(None) };

    // SAFETY: The collection is valid.
    let Some(descriptors) = (unsafe { collection.matching_font_descriptors() }) else {
        return HashSet::new();
    };

    // SAFETY: The array holds `CTFontDescriptor`s.
    let descriptors =
        unsafe { CFRetained::cast_unchecked::<CFArray<CTFontDescriptor>>(descriptors) };

    // A font collection file has a descriptor per face.
    descriptors
        .into_iter()
        .filter_map(|descriptor| {
            // SAFETY: The attribute is a valid key.
            let url = unsafe { descriptor.attribute(kCTFontURLAttribute) }?;

            url.downcast::<CFURL>().ok()?.to_file_path()
        })
        .collect()
}

/// A set of system fonts.
pub struct FontSystem {
    raw: cosmic_text::FontSystem,
    loaded_fonts: HashSet<usize>,
    version: Version,
}

impl FontSystem {
    /// Returns the raw [`cosmic_text::FontSystem`].
    pub fn raw(&mut self) -> &mut cosmic_text::FontSystem {
        &mut self.raw
    }

    /// Loads a font from its bytes.
    pub fn load_font(&mut self, bytes: Cow<'static, [u8]>) {
        if let Cow::Borrowed(bytes) = bytes {
            let address = bytes.as_ptr() as usize;

            if !self.loaded_fonts.insert(address) {
                return;
            }
        }

        let _ = self
            .raw
            .db_mut()
            .load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(
                bytes.into_owned(),
            )));

        self.version = Version(self.version.0 + 1);
    }

    /// Returns an iterator over the family names of all font faces
    /// in the font database.
    pub fn families(&self) -> impl Iterator<Item = &str> {
        self.raw
            .db()
            .faces()
            .filter_map(|face| face.families.first())
            .map(|(name, _)| name.as_str())
    }

    /// Returns the current [`Version`] of the [`FontSystem`].
    ///
    /// Loading a font will increase the version of a [`FontSystem`].
    pub fn version(&self) -> Version {
        self.version
    }
}

/// A version number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Version(u32);

/// A weak reference to a [`cosmic_text::Buffer`] that can be drawn.
#[derive(Debug, Clone)]
pub struct Raw {
    /// A weak reference to a [`cosmic_text::Buffer`].
    pub buffer: Weak<cosmic_text::Buffer>,
    /// The position of the text.
    pub position: Point,
    /// The color of the text.
    pub color: Color,
    /// The clip bounds of the text.
    pub clip_bounds: Rectangle,
}

impl PartialEq for Raw {
    fn eq(&self, _other: &Self) -> bool {
        // TODO: There is no proper way to compare raw buffers
        // For now, no two instances of `Raw` text will be equal.
        // This should be fine, but could trigger unnecessary redraws
        // in the future.
        false
    }
}

/// Measures the dimensions of the given [`cosmic_text::Buffer`].
pub fn measure(buffer: &cosmic_text::Buffer) -> (Size, bool) {
    let (width, height, has_rtl) =
        buffer
            .layout_runs()
            .fold((0.0, 0.0, false), |(width, height, has_rtl), run| {
                (
                    run.line_w.max(width),
                    height + run.line_height,
                    has_rtl || run.rtl,
                )
            });

    (Size::new(width, height), has_rtl)
}

/// Aligns the given [`cosmic_text::Buffer`] with the given [`Alignment`]
/// and returns its minimum [`Size`].
pub fn align(
    buffer: &mut cosmic_text::Buffer,
    font_system: &mut cosmic_text::FontSystem,
    alignment: Alignment,
) -> Size {
    let (min_bounds, has_rtl) = measure(buffer);
    let mut needs_relayout = has_rtl;

    if let Some(align) = to_align(alignment) {
        let has_multiple_lines = buffer.lines.len() > 1
            || buffer
                .lines
                .first()
                .is_some_and(|line| line.layout_opt().is_some_and(|layout| layout.len() > 1));

        if has_multiple_lines {
            for line in &mut buffer.lines {
                let _ = line.set_align(Some(align));
            }

            needs_relayout = true;
        } else if let Some(line) = buffer.lines.first_mut() {
            needs_relayout |= line.set_align(None);
        }
    }

    // TODO: Avoid relayout with some changes to `cosmic-text` (?)
    if needs_relayout {
        log::trace!("Relayouting paragraph...");

        buffer.set_size(Some(min_bounds.width), Some(min_bounds.height));
        buffer.shape_until_scroll(font_system, false);
    }

    min_bounds
}

/// Returns the attributes of the given [`Font`].
pub fn to_attributes(font: Font) -> cosmic_text::Attrs<'static> {
    cosmic_text::Attrs::new()
        .family(to_family(font.family))
        .weight(to_weight(font.weight))
        .stretch(to_stretch(font.stretch))
        .style(to_style(font.style))
}

fn to_family(family: font::Family) -> cosmic_text::Family<'static> {
    match family {
        font::Family::Name(name) => cosmic_text::Family::Name(name),
        font::Family::SansSerif => cosmic_text::Family::SansSerif,
        font::Family::Serif => cosmic_text::Family::Serif,
        font::Family::Cursive => cosmic_text::Family::Cursive,
        font::Family::Fantasy => cosmic_text::Family::Fantasy,
        font::Family::Monospace => cosmic_text::Family::Monospace,
    }
}

fn to_weight(weight: font::Weight) -> cosmic_text::Weight {
    match weight {
        font::Weight::Thin => cosmic_text::Weight::THIN,
        font::Weight::ExtraLight => cosmic_text::Weight::EXTRA_LIGHT,
        font::Weight::Light => cosmic_text::Weight::LIGHT,
        font::Weight::Normal => cosmic_text::Weight::NORMAL,
        font::Weight::Medium => cosmic_text::Weight::MEDIUM,
        font::Weight::Semibold => cosmic_text::Weight::SEMIBOLD,
        font::Weight::Bold => cosmic_text::Weight::BOLD,
        font::Weight::ExtraBold => cosmic_text::Weight::EXTRA_BOLD,
        font::Weight::Black => cosmic_text::Weight::BLACK,
    }
}

fn to_stretch(stretch: font::Stretch) -> cosmic_text::Stretch {
    match stretch {
        font::Stretch::UltraCondensed => cosmic_text::Stretch::UltraCondensed,
        font::Stretch::ExtraCondensed => cosmic_text::Stretch::ExtraCondensed,
        font::Stretch::Condensed => cosmic_text::Stretch::Condensed,
        font::Stretch::SemiCondensed => cosmic_text::Stretch::SemiCondensed,
        font::Stretch::Normal => cosmic_text::Stretch::Normal,
        font::Stretch::SemiExpanded => cosmic_text::Stretch::SemiExpanded,
        font::Stretch::Expanded => cosmic_text::Stretch::Expanded,
        font::Stretch::ExtraExpanded => cosmic_text::Stretch::ExtraExpanded,
        font::Stretch::UltraExpanded => cosmic_text::Stretch::UltraExpanded,
    }
}

fn to_style(style: font::Style) -> cosmic_text::Style {
    match style {
        font::Style::Normal => cosmic_text::Style::Normal,
        font::Style::Italic => cosmic_text::Style::Italic,
        font::Style::Oblique => cosmic_text::Style::Oblique,
    }
}

fn to_align(alignment: Alignment) -> Option<cosmic_text::Align> {
    match alignment {
        Alignment::Default => None,
        Alignment::Left => Some(cosmic_text::Align::Left),
        Alignment::Center => Some(cosmic_text::Align::Center),
        Alignment::Right => Some(cosmic_text::Align::Right),
        Alignment::Justified => Some(cosmic_text::Align::Justified),
    }
}

/// Converts some [`Shaping`] strategy to a [`cosmic_text::Shaping`] strategy.
pub fn to_shaping(shaping: Shaping, text: &str) -> cosmic_text::Shaping {
    match shaping {
        Shaping::Auto => {
            if text.is_ascii() {
                cosmic_text::Shaping::Basic
            } else {
                cosmic_text::Shaping::Advanced
            }
        }
        Shaping::Basic => cosmic_text::Shaping::Basic,
        Shaping::Advanced => cosmic_text::Shaping::Advanced,
    }
}

/// Converts some [`Wrapping`] strategy to a [`cosmic_text::Wrap`] strategy.
pub fn to_wrap(wrapping: Wrapping) -> cosmic_text::Wrap {
    match wrapping {
        Wrapping::None => cosmic_text::Wrap::None,
        Wrapping::Word => cosmic_text::Wrap::Word,
        Wrapping::Glyph => cosmic_text::Wrap::Glyph,
        Wrapping::WordOrGlyph => cosmic_text::Wrap::WordOrGlyph,
    }
}

/// Converts some [`Ellipsis`] strategy to a [`cosmic_text::Ellipsize`] strategy.
pub fn to_ellipsize(ellipsis: Ellipsis, max_height: f32) -> cosmic_text::Ellipsize {
    let limit = cosmic_text::EllipsizeHeightLimit::Height(max_height);

    match ellipsis {
        Ellipsis::None => cosmic_text::Ellipsize::None,
        Ellipsis::Start => cosmic_text::Ellipsize::Start(limit),
        Ellipsis::Middle => cosmic_text::Ellipsize::Middle(limit),
        Ellipsis::End => cosmic_text::Ellipsize::End(limit),
    }
}

/// Converts some [`Color`] to a [`cosmic_text::Color`].
pub fn to_color(color: Color) -> cosmic_text::Color {
    let [r, g, b, a] = color.into_rgba8();

    cosmic_text::Color::rgba(r, g, b, a)
}

/// Whether glyph stems are darkened, as native text is on Apple platforms.
pub const STEM_DARKENING: bool = cfg!(target_vendor = "apple");

/// Returns the stem darkening of some text, given its size in physical pixels
/// and its color, to match the weight of native text on Apple platforms.
///
/// Glyph coverage grows by this amount times its gradient. Light text is
/// darkened more, as it looks thinner on dark backgrounds. It is zero unless
/// [`STEM_DARKENING`] is set.
pub fn stem_darkening(size: f32, color: Color) -> f32 {
    if !STEM_DARKENING {
        return 0.0;
    }

    // Luma of the sRGB-encoded color
    let luma = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;

    (size * (0.008 + 0.015 * luma)).min(1.0)
}

/// Returns the ideal hint factor given the size and scale factor of some text.
pub fn hint_factor(_size: Pixels, _scale_factor: Option<f32>) -> Option<f32> {
    // TODO: Fix hinting in `cosmic-text`
    // const MAX_HINTING_SIZE: f32 = 18.0;

    // let hint_factor = scale_factor?;

    // if size.0 * hint_factor < MAX_HINTING_SIZE {
    //     Some(hint_factor)
    // } else {
    //     None
    // }

    None // Disable all text hinting for now
}

/// Computes selection regions in the given buffer.
pub fn regions(
    buffer: &cosmic_text::Buffer,
    start: cosmic_text::Cursor,
    end: cosmic_text::Cursor,
) -> Vec<Rectangle> {
    let mut regions = Vec::new();
    let scroll = buffer.scroll();

    for run in buffer.layout_runs() {
        let line_i = run.line_i;
        let line_w = run.line_w;
        let line_top = run.line_top;
        let line_height = run.line_height;
        let line_break = run.line_height / 2.0;

        if line_i >= start.line && line_i <= end.line {
            let mut highlights = run.highlight(start, end).peekable();

            if highlights.peek().is_none() && run.glyphs.is_empty() && end.line > line_i {
                regions.push(Rectangle {
                    x: 0.0,
                    y: line_top,
                    width: line_break,
                    height: line_height,
                });
            }

            while let Some((x, width)) = highlights.next() {
                let mut min = x;
                let mut max = x + width;

                // Extend the last rect to the line edge for
                // multi-line selections
                if highlights.peek().is_none() && end.line > line_i {
                    if run.rtl {
                        min = 0.0;
                    } else {
                        max = line_w + line_break;
                    }
                }

                regions.push(Rectangle {
                    x: min - scroll.horizontal,
                    y: line_top,
                    width: (max - min).max(0.0),
                    height: line_height,
                });
            }
        }
    }

    regions
}

/// A text renderer coupled to `iced_graphics`.
pub trait Renderer {
    /// Draws the given [`Raw`] text.
    fn fill_raw(&mut self, raw: Raw);
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::Cursor;

    /// A font with a single table of the given tag, holding `data`.
    fn font(tag: [u8; 4], data: &[u8]) -> Cursor<Vec<u8>> {
        let mut font = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        font.extend_from_slice(&tag);
        font.extend_from_slice(&[0; 4]);
        font.extend_from_slice(&28u32.to_be_bytes());
        font.extend_from_slice(&(data.len() as u32).to_be_bytes());
        font.extend_from_slice(data);

        Cursor::new(font)
    }

    #[test]
    fn colr_v0_and_bitmaps_are_drawable() {
        assert!(is_drawable_emoji(&mut Cursor::new(TWEMOJI)).unwrap());
        assert!(is_drawable_emoji(&mut font(*b"CBDT", &[0, 3])).unwrap());
        assert!(is_drawable_emoji(&mut font(*b"COLR", &[0, 0])).unwrap());
    }

    #[test]
    fn colr_v1_and_outlines_are_not() {
        assert!(!is_drawable_emoji(&mut font(*b"COLR", &[0, 1])).unwrap());
        assert!(!is_drawable_emoji(&mut font(*b"glyf", &[0, 0])).unwrap());
        assert!(
            is_drawable_emoji(&mut Cursor::new(include_bytes!("../fonts/Iced-Icons.ttf")))
                .is_ok_and(|drawable| !drawable)
        );
    }

    #[test]
    fn collection_counts_each_font() {
        // `ttcf` 1.0 with two fonts, at offsets 20 and 50
        let collection = |second: [u8; 2]| {
            let mut collection = b"ttcf\0\x01\0\0\0\0\0\x02".to_vec();
            collection.extend_from_slice(&20u32.to_be_bytes());
            collection.extend_from_slice(&50u32.to_be_bytes());

            for (start, version) in [(20u32, [0, 0]), (50, second)] {
                let mut face = font(*b"COLR", &version).into_inner();
                face[20..24].copy_from_slice(&(start + 28).to_be_bytes());
                collection.append(&mut face);
            }

            Cursor::new(collection)
        };

        assert!(is_drawable_emoji(&mut collection([0, 0])).unwrap());
        assert!(!is_drawable_emoji(&mut collection([0, 1])).unwrap());
    }

    #[test]
    fn bitmaps_count_after_colr_v1() {
        // Two tables, `COLR` v1 first; both point at the version
        let mut face = vec![0, 1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0];

        for tag in [*b"COLR", *b"sbix"] {
            face.extend_from_slice(&tag);
            face.extend_from_slice(&[0; 4]);
            face.extend_from_slice(&44u32.to_be_bytes());
            face.extend_from_slice(&2u32.to_be_bytes());
        }

        face.extend_from_slice(&[0, 1]);

        assert!(is_drawable_emoji(&mut Cursor::new(face)).unwrap());
    }

    #[test]
    fn damaged_collection_is_not() {
        let header = b"ttcf\0\x01\0\0\xff\xff\xff\xff";

        assert!(!is_drawable_emoji(&mut Cursor::new(header)).unwrap());
    }
}
