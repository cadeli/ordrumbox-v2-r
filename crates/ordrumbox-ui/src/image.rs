//! Images built into the program: 8-bit RGBA pixels decoded at build time
//! (`build.rs`), and their size at a UI scale.

use crate::scale::Scale;

mod resampled;
pub use resampled::{CrewCache, Resampled};

/// An RGBA image, row by row, drawn at its pixel size times the UI scale.
#[derive(Debug, Clone, Copy)]
pub struct Image {
    width: usize,
    height: usize,
    rgba: &'static [u8],
}

/// The orDrumbox logo (`assets/images/logo2.png`), at the top of Help > About
/// and, small, on the header's metal before the PLAY card.
pub const LOGO: Image = Image { width: 320, height: 64, rgba: include_bytes!(concat!(env!("OUT_DIR"), "/logo.rgba")) };

/// The DJ at his turntables (`assets/images/dj.png`), at the right end of the
/// live bar in the cartoon look.
pub const DJ: Image = Image { width: 288, height: 320, rgba: include_bytes!(concat!(env!("OUT_DIR"), "/dj.rgba")) };

/// How many faces [`crew`] has, each `CREW_SIZE` pixels wide and high.
pub const CREW_COUNT: usize = 9;
const CREW_SIZE: usize = 256;
/// The faces, one under the other (`assets/images/crew.png`).
const CREW: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/crew.rgba"));

/// Face `index` of the DJ's friends, each on its record: those of the sounds
/// bred in the synth editor. The last one past the end.
#[must_use]
pub fn crew(index: usize) -> Image {
    let bytes = CREW_SIZE * CREW_SIZE * 4;
    let start = index.min(CREW_COUNT - 1) * bytes;
    Image { width: CREW_SIZE, height: CREW_SIZE, rgba: &CREW[start..start + bytes] }
}

impl Image {
    /// Its size in source pixels.
    #[must_use]
    pub const fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Its width when drawn `height` pixels high, its aspect kept.
    #[must_use]
    pub fn width_for(&self, height: i32) -> i32 {
        let (Ok(w), Ok(h)) = (i32::try_from(self.width), i32::try_from(self.height)) else { return 0 };
        if h == 0 { 0 } else { height.saturating_mul(w) / h }
    }

    /// Its width in pixels at `scale`.
    #[must_use]
    pub fn width_at(&self, scale: Scale) -> i32 {
        scaled(self.width, scale)
    }

    /// Its height in pixels at `scale`.
    #[must_use]
    pub fn height_at(&self, scale: Scale) -> i32 {
        scaled(self.height, scale)
    }

    /// The colour (`0x00RRGGBB`) and opacity of the pixel at `(x, y)`, or
    /// `None` outside the image.
    #[must_use]
    pub fn pixel(&self, x: usize, y: usize) -> Option<(u32, u8)> {
        if x >= self.width {
            return None;
        }
        let start = (y * self.width + x) * 4;
        let &[r, g, b, a] = self.rgba.get(start..start + 4)? else { return None };
        Some(((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b), a))
    }
}

/// `pixels` image pixels at `scale`, one pixel at ×1.
fn scaled(pixels: usize, scale: Scale) -> i32 {
    i32::try_from(pixels).map_or(i32::MAX, |p| p.saturating_mul(scale.quarters()) / Scale::ONE.quarters())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dj_s_pixels_fill_the_dj_on_a_transparent_ground() {
        assert_eq!(DJ.rgba.len(), DJ.width * DJ.height * 4);
        assert_eq!(DJ.pixel(0, 0).map(|(_, alpha)| alpha), Some(0));
    }

    #[test]
    fn the_crew_is_nine_records_apart() {
        assert_eq!(CREW.len(), CREW_COUNT * CREW_SIZE * CREW_SIZE * 4);
        let grounds: Vec<_> = (0..CREW_COUNT).map(|i| crew(i).pixel(6, CREW_SIZE / 2)).collect();
        for (i, ground) in grounds.iter().enumerate() {
            assert_eq!(ground.map(|(_, alpha)| alpha), Some(255), "face {i}");
            assert!(!grounds[i + 1..].contains(ground), "face {i} has a record of its own colour");
        }
    }

    #[test]
    fn the_logo_pixels_fill_the_logo() {
        assert_eq!(LOGO.rgba.len(), LOGO.width * LOGO.height * 4);
        assert!(LOGO.pixel(LOGO.width - 1, LOGO.height - 1).is_some());
        assert!(LOGO.pixel(LOGO.width, 0).is_none());
        assert!(LOGO.pixel(0, LOGO.height).is_none());
    }

    #[test]
    fn the_logo_grows_with_the_scale() {
        assert_eq!((LOGO.width_at(Scale::ONE), LOGO.height_at(Scale::ONE)), (320, 64));
        assert_eq!((LOGO.width_at(Scale::whole(2)), LOGO.height_at(Scale::whole(2))), (640, 128));
        assert_eq!(LOGO.width_at(Scale::from_quarters(5)), 400);
        assert_eq!(LOGO.width_for(10), 50, "its aspect kept");
    }
}
