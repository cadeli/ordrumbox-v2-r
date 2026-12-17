//! The text font, built into the program and drawn with `fontdue`, so text
//! looks the same on every system (`assets/fonts/`, each license beside its
//! file): Pixel Operator Mono 8 (CC0), a pixel font, in cells under
//! [`SMOOTH_QUARTERS`], and Atkinson Hyperlegible Mono (OFL), a font made
//! to be read, in larger ones (a HiDPI display), where the pixel font would
//! only grow blocky. `$ORDRUMBOX_FONT` names another file, used at every
//! size. The symbols a font lacks are drawn by `symbols.rs`.
//!
//! Text sits on a grid of [`WIDTH`] × [`SIZE`] font pixels per character, the
//! layout's unit: glyphs are sized so a capital is 7 font pixels high on an
//! 8-high line, and centred in their cell, about as wide as the font's own
//! advance: letters keep their natural spacing.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use fontdue::{Font, FontSettings};

use crate::scale::Scale;

mod symbols;

/// Cell height in font pixels: a line is `SIZE * scale` high.
pub const SIZE: i32 = 8;
/// The top of a line of text centred in a row from `top`, `height` high.
#[must_use]
pub fn line_top(top: i32, height: i32, scale: Scale) -> i32 {
    top + (height - SIZE * scale) / 2
}

/// Cell width in font pixels: one character is `WIDTH * scale` wide.
pub const WIDTH: i32 = 6;
/// Font pixels from the top of a cell to the baseline (a capital's height).
const BASELINE: i32 = 7;
/// Height of a line of a long text (a notice, a modal, a description), per
/// scale unit: a line and a half, for the eye to find the next one.
pub const READING_LINE: i32 = 12;
/// Environment variable naming a font file to use instead.
pub const ENV_VAR: &str = "ORDRUMBOX_FONT";

/// The built-in pixel font, for cells under [`SMOOTH_QUARTERS`].
const PIXEL: &[u8] = include_bytes!("../../../assets/fonts/PixelOperatorMono8.ttf");
/// The built-in font for cells of [`SMOOTH_QUARTERS`] and more.
const SMOOTH: &[u8] = include_bytes!("../../../assets/fonts/AtkinsonHyperlegibleMono-Medium.ttf");
/// The cells, in quarters of a scale unit, from which text is drawn in the
/// smooth font: 12 pixels high, where it has the room to be read.
pub const SMOOTH_QUARTERS: i32 = 6;

// The symbols the views draw, each one in the built-in font or drawn by
// `symbols.rs` (tested).

/// A new line, a pattern made again.
pub const REGENERATE: &str = "\u{266b}";
/// Step to the choice before.
pub const PREVIOUS: &str = "\u{25c4}";
/// Step to the choice after; also a folded section.
pub const NEXT: &str = "\u{25ba}";
/// An unfolded section.
pub const UNFOLDED: &str = "\u{25bc}";
/// Between a value set and the value it plays as.
pub const PLAYS_AS: &str = "\u{2192}";
/// A track in auto mode: a new line every loop.
pub const AUTO_MODE: &str = "\u{21bb}";
/// A locked track: nothing changes its notes.
pub const LOCKED: &str = "\u{1f512}";
/// Where a text cut short was cut.
pub const ELLIPSIS: &str = "\u{2026}";

/// A rasterised glyph: coverage (0–255) rows, and where they go in the cell.
#[derive(Debug)]
pub struct Glyph {
    pub width: usize,
    pub coverage: Vec<u8>,
    /// Offset of the bitmap's top-left corner from the cell's top-left corner.
    pub left: i32,
    pub top: i32,
}

/// One font, sized to the cells.
#[derive(Debug)]
struct Face {
    font: Font,
    /// Pixel size per scale unit: a capital `BASELINE` font pixels high.
    px_per_scale: f32,
}

impl Face {
    /// The font of a TrueType file's bytes, sized so its capital H is
    /// `BASELINE` font pixels high: a pixel font, drawn on whole pixels.
    fn by_capital(bytes: &[u8]) -> Result<Self, String> {
        let (font, metrics) = Self::parse(bytes)?;
        Ok(Self { px_per_scale: capital_px(metrics), font })
    }

    /// The font of a TrueType file's bytes, sized so its advance is the
    /// cell's width, its capital at most `BASELINE` font pixels high: letters
    /// keep the spacing they were drawn with.
    fn by_advance(bytes: &[u8]) -> Result<Self, String> {
        let (font, metrics) = Self::parse(bytes)?;
        Ok(Self { px_per_scale: capital_px(metrics).min(WIDTH as f32 * 1000.0 / metrics.advance_width), font })
    }

    /// The font of a file's bytes and its capital H's metrics at 1000 px: large
    /// enough that their rounding leaves a pixel font on whole pixels.
    fn parse(bytes: &[u8]) -> Result<(Font, fontdue::Metrics), String> {
        let font = Font::from_bytes(bytes, FontSettings::default()).map_err(str::to_owned)?;
        let metrics = font.metrics('H', 1000.0);
        if metrics.height == 0 || metrics.advance_width <= 0.0 {
            return Err("no capital H".to_owned());
        }
        Ok((font, metrics))
    }

    /// Whether the font has a glyph of `c`.
    fn has(&self, c: char) -> bool {
        self.font.lookup_glyph_index(c) != 0
    }

    /// The font's glyph of `c` (its own box for a character it lacks) in cells
    /// of `quarters` quarters of a scale unit.
    fn rasterize(&self, c: char, quarters: i32) -> Glyph {
        let (metrics, coverage) = self.font.rasterize(c, self.px_per_scale * quarters as f32 / 4.0);
        let cell = advance(quarters);
        // Centred on the advance in the cell, standing on the baseline.
        let left = (cell - metrics.advance_width.round() as i32) / 2 + metrics.xmin;
        let top = BASELINE * quarters / 4 - (metrics.ymin + metrics.height as i32);
        Glyph { width: metrics.width, coverage, left, top }
    }
}

/// The pixel size per scale unit at which a capital of `metrics` (taken at
/// 1000 px) is `BASELINE` font pixels high.
fn capital_px(metrics: fontdue::Metrics) -> f32 {
    BASELINE as f32 * 1000.0 / metrics.height as f32
}

#[derive(Debug)]
struct Loaded {
    /// The font of cells under [`SMOOTH_QUARTERS`].
    pixel: Face,
    /// The font of cells of [`SMOOTH_QUARTERS`] and more.
    smooth: Face,
    /// Glyphs drawn so far, by character and size in quarters of a scale unit.
    glyphs: Mutex<HashMap<(char, i32), &'static Glyph>>,
}

impl Loaded {
    /// One font file at every size.
    fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self { pixel: Face::by_capital(bytes)?, smooth: Face::by_advance(bytes)?, glyphs: Mutex::default() })
    }

    /// The built-in fonts.
    #[expect(clippy::expect_used, reason = "constants of the program, read by a test")]
    fn built_in() -> Self {
        Self {
            pixel: Face::by_capital(PIXEL).expect("the built-in pixel font"),
            smooth: Face::by_advance(SMOOTH).expect("the built-in smooth font"),
            glyphs: Mutex::default(),
        }
    }

    /// The font of cells of `quarters` quarters of a scale unit.
    fn face(&self, quarters: i32) -> &Face {
        if quarters < SMOOTH_QUARTERS { &self.pixel } else { &self.smooth }
    }

    /// The glyph of `c` in cells of `quarters`: the font of that size's, else
    /// the pixel font's (a character the smooth font lacks), else a symbol of
    /// `symbols.rs`, else the box of the font of that size.
    fn draw(&self, c: char, quarters: i32) -> Glyph {
        let face = self.face(quarters);
        if face.has(c) {
            return face.rasterize(c, quarters);
        }
        if self.pixel.has(c) {
            return self.pixel.rasterize(c, quarters);
        }
        symbols::glyph(c, quarters).unwrap_or_else(|| face.rasterize(c, quarters))
    }

    /// Whether `c` is drawn in cells of `quarters` (not as a box).
    #[cfg(test)]
    fn has(&self, c: char, quarters: i32) -> bool {
        self.face(quarters).has(c) || self.pixel.has(c) || symbols::glyph(c, quarters).is_some()
    }
}

// audit: allow(globals): the font is loaded once, at start, and read by every
// text drawn; its glyphs are leaked to live as long as it does.
static FONT: OnceLock<Loaded> = OnceLock::new();

/// Read the font: the file `$ORDRUMBOX_FONT` names, else the built-in one.
/// The error says why that file cannot be used. Calling it again keeps the
/// font already loaded.
pub fn load() -> Result<(), String> {
    if FONT.get().is_some() {
        return Ok(());
    }
    let font = match std::env::var_os(ENV_VAR).filter(|v| !v.is_empty()) {
        Some(path) => std::fs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| Loaded::from_bytes(&bytes))
            .map_err(|e| format!("{ENV_VAR}={}: {e}", Path::new(&path).display()))?,
        None => Loaded::built_in(),
    };
    // Tests load it from several threads at once: the first one stays.
    FONT.get_or_init(|| font);
    Ok(())
}

/// The font: the one `main` loaded, else the built-in one (tests).
fn loaded() -> &'static Loaded {
    FONT.get_or_init(Loaded::built_in)
}

/// Quarters of a scale unit in the small font: its cells are three quarters
/// of the regular ones.
pub const SMALL_QUARTERS: i32 = 3;

/// The width of a character in cells of `quarters` quarters of a scale unit,
/// in pixels, rounded.
pub fn advance(quarters: i32) -> i32 {
    (WIDTH * quarters + 2) / 4
}

/// The glyph of `c` (see `Loaded::draw`) in cells of `SIZE × quarters / 4` pixels: `4 * scale` is the regular font,
/// `SMALL_QUARTERS * scale` the small one.
pub fn glyph_quarters(c: char, quarters: i32) -> &'static Glyph {
    let font = loaded();
    let mut glyphs = font.glyphs.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // Kept for the whole run: one per character and size shown.
    glyphs.entry((c, quarters)).or_insert_with(|| Box::leak(Box::new(font.draw(c, quarters))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capital_stands_on_the_baseline() {
        // Scale ×1 (the pixel font) and ×2 (the smooth one).
        for quarters in [4, 8] {
            let h = glyph_quarters('H', quarters);
            let rows = h.coverage.len() / h.width.max(1);
            // The smooth font is not on whole pixels: its edge may grey one more.
            assert!(h.top >= -1 && h.top + rows as i32 <= BASELINE * quarters / 4 + 1, "{h:?}");
            assert!(h.left >= 0 && h.left + h.width as i32 <= WIDTH * quarters / 4, "{h:?}");
            assert!(h.coverage.iter().any(|&c| c > 128));
            assert!(std::ptr::eq(glyph_quarters('H', quarters), h), "drawn once");
        }
    }

    #[test]
    fn letters_stay_in_their_cell_in_the_smooth_font() {
        // The cell's width, give or take a pixel of edge, and its height with
        // a font pixel more above (`$`) and below (descenders).
        for quarters in [SMOOTH_QUARTERS, 8, 16] {
            for c in ('!'..='~').chain("…—€".chars()) {
                let g = glyph_quarters(c, quarters);
                let rows = (g.coverage.len() / g.width.max(1)) as i32;
                let (cell_w, cell_h) = (advance(quarters), SIZE * quarters / 4);
                assert!(g.left >= -1 && g.left + g.width as i32 <= cell_w + 1, "{c:?} at {quarters}: {g:?}");
                assert!(
                    g.top >= -quarters / 4 - 1 && g.top + rows <= cell_h + quarters / 4 + 1,
                    "{c:?} at {quarters}: {g:?}"
                );
            }
        }
    }

    #[test]
    fn the_built_in_fonts_have_every_character_the_views_draw() {
        let font = Loaded::built_in();
        let symbols = [REGENERATE, PREVIOUS, NEXT, UNFOLDED, PLAYS_AS, AUTO_MODE, LOCKED, ELLIPSIS].concat();
        let text: Vec<char> = (' '..='~').chain("→←↔—–×±·…°µéÉàç".chars()).chain(symbols.chars()).collect();
        for quarters in [4, 8] {
            let missing: String = text.iter().filter(|&&c| !font.has(c, quarters)).collect();
            assert!(missing.is_empty(), "neither in the built-in fonts nor drawn at {quarters}: {missing}");
        }
    }
}
