//! Images built into the program: 8-bit RGBA pixels decoded at build time
//! (`build.rs`), and their size at a UI scale.

use crate::scale::Scale;

mod resampled;
mod scaled;
pub use resampled::{FaceCache, Resampled};
pub use scaled::{Scaled, ScaledCache};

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

/// How many poses the DJ and each musician go through as they play, each `POSE_SIZE` pixels.
pub const POSE_COUNT: usize = 8;
/// The DJ's pose while nothing plays: both hands on the records.
pub const DJ_REST: usize = 2;
const POSE_SIZE: (usize, usize) = (288, 320);
/// The DJ at his turntables, in the live bar of the cartoon look and at the
/// back of the stage: his poses in order, one under the other
/// (`assets/images/dj.png`). He smirks over his records, then looks down at
/// them, mouth open, a hand in the air, and is back to start again.
const DJ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/dj.rgba"));

/// The musicians' pose while nothing plays: the sticks up, the strings let go.
pub const MUSICIAN_REST: usize = 1;
/// The drummer's poses, one under the other (`assets/images/drummer.png`): the
/// hi-hat on each half beat, the snare and the kick on the second beat, the
/// crash at the end.
const DRUMMER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/drummer.rgba"));
/// The guitarist's poses, one under the other (`assets/images/guitarist.png`):
/// he strums, throws his hand up, and brings it down on the strings.
const GUITARIST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/guitarist.rgba"));

/// A friend of the DJ's who plays along beside the family of a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Musician {
    /// A rasta, dreadlocks under his tam, behind his drums.
    Drummer,
    /// A rocker in sunglasses, his amp beside him.
    Guitarist,
}

impl Musician {
    /// The musician in `pose`, the last one past the end.
    #[must_use]
    pub fn image(self, pose: usize) -> Image {
        let sheet = match self {
            Self::Drummer => DRUMMER,
            Self::Guitarist => GUITARIST,
        };
        Image::of_sheet(sheet, POSE_SIZE, POSE_COUNT, pose)
    }
}

/// How many faces the crew has, each `CREW_SIZE` pixels wide and high.
pub const CREW_COUNT: usize = 9;
const CREW_SIZE: usize = 256;
/// The faces of the crew, one under the other (`assets/images/crew.png`).
const CREW: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/crew.rgba"));

/// The kits that have a face of their own, in the order of the faces.
const KIT_CREW_NAMES: [&str; 25] = [
    "matt",
    "electro",
    "generated",
    "human",
    "8bits",
    "delagrange",
    "punch_synth",
    "808_like",
    "909_like",
    "latin_perc",
    "606_like",
    "cr78_like",
    "simmons_like",
    "trap_808",
    "minimal",
    "vintage60",
    "metallic",
    "formant",
    "industrial",
    "glitch",
    "modal",
    "fm",
    "zap",
    "ghost",
    "drone",
];
const KIT_CREW_SIZE: usize = 160;
/// The faces of the kits, one under the other (`assets/images/kit-crew.png`).
const KIT_CREW: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/kit-crew.rgba"));

/// A friend of the DJ's, on a record or playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    /// Of a sound bred in the synth editor, by its place in the crew.
    Bred(usize),
    /// Of a kit, by its place among the kits' faces ([`Face::of_kit`]).
    Kit(usize),
    /// Of a musician, in a pose ([`Musician::image`]).
    Playing(Musician, usize),
}

impl Face {
    /// The face of the kit named `name`: its own, else one its name always gives.
    #[must_use]
    pub fn of_kit(name: &str) -> Self {
        let own = KIT_CREW_NAMES.iter().position(|kit| *kit == name);
        Self::Kit(own.unwrap_or_else(|| name.bytes().map(usize::from).sum::<usize>() % KIT_CREW_NAMES.len()))
    }

    /// Its image; the last one of its sheet past the end.
    #[must_use]
    pub fn image(self) -> Image {
        match self {
            Self::Bred(index) => Image::of_sheet(CREW, (CREW_SIZE, CREW_SIZE), CREW_COUNT, index),
            Self::Kit(index) => Image::of_sheet(KIT_CREW, (KIT_CREW_SIZE, KIT_CREW_SIZE), KIT_CREW_NAMES.len(), index),
            Self::Playing(musician, pose) => musician.image(pose),
        }
    }
}

/// The DJ in `pose`, the last one past the end.
#[must_use]
pub fn dj(pose: usize) -> Image {
    Image::of_sheet(DJ, POSE_SIZE, POSE_COUNT, pose)
}

impl Image {
    /// The image at `index` of the `count` of `sheet`, one under the other,
    /// each `width` × `height`; the last one past the end.
    fn of_sheet(sheet: &'static [u8], (width, height): (usize, usize), count: usize, index: usize) -> Self {
        let bytes = width * height * 4;
        let start = index.min(count - 1) * bytes;
        Self { width, height, rgba: &sheet[start..start + bytes] }
    }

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
    fn the_poses_of_each_differ_and_keep_to_their_place() {
        for sheet in [DJ, DRUMMER, GUITARIST] {
            check_poses(sheet);
        }
        assert_eq!(dj(POSE_COUNT).rgba, dj(POSE_COUNT - 1).rgba);
        assert_eq!(Musician::Drummer.image(0).rgba, &DRUMMER[..POSE_SIZE.0 * POSE_SIZE.1 * 4]);
        assert_eq!(Musician::Guitarist.image(0).rgba, &GUITARIST[..POSE_SIZE.0 * POSE_SIZE.1 * 4]);
    }

    fn check_poses(sheet: &'static [u8]) {
        assert_eq!(sheet.len(), POSE_COUNT * POSE_SIZE.0 * POSE_SIZE.1 * 4);
        let poses: Vec<_> = (0..POSE_COUNT).map(|i| Image::of_sheet(sheet, POSE_SIZE, POSE_COUNT, i)).collect();
        for (i, pose) in poses.iter().enumerate() {
            let is_clear = |y| (0..POSE_SIZE.0).all(|x| pose.pixel(x, y).is_some_and(|(_, alpha)| alpha == 0));
            assert!(is_clear(0) && is_clear(POSE_SIZE.1 - 1), "pose {i} runs into the next one");
            assert!(poses[i + 1..].iter().all(|other| other.rgba != pose.rgba), "pose {i} is drawn twice");
        }
    }

    #[test]
    fn the_crew_is_nine_records_apart() {
        assert_eq!(CREW.len(), CREW_COUNT * CREW_SIZE * CREW_SIZE * 4);
        let grounds: Vec<_> = (0..CREW_COUNT).map(|i| Face::Bred(i).image().pixel(6, CREW_SIZE / 2)).collect();
        for (i, ground) in grounds.iter().enumerate() {
            assert_eq!(ground.map(|(_, alpha)| alpha), Some(255), "face {i}");
            assert!(!grounds[i + 1..].contains(ground), "face {i} has a record of its own colour");
        }
    }

    #[test]
    fn each_kit_shipped_has_a_face_of_its_own() {
        assert_eq!(KIT_CREW.len(), KIT_CREW_NAMES.len() * KIT_CREW_SIZE * KIT_CREW_SIZE * 4);
        let faces: Vec<_> = (0..KIT_CREW_NAMES.len()).map(|i| Face::Kit(i).image().rgba).collect();
        for (i, name) in KIT_CREW_NAMES.iter().enumerate() {
            assert_eq!(Face::of_kit(name), Face::Kit(i));
            assert!(!faces[i + 1..].contains(&faces[i]), "{name}");
        }
        assert_eq!(Face::of_kit("My kit"), Face::of_kit("My kit"));
        let shipped = ordrumbox_test_support::asset_text("kits.json");
        for name in KIT_CREW_NAMES {
            assert!(shipped.contains(&format!("\"{name}\"")), "{name} is a kit");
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
