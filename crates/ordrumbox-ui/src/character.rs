//! The characters of the cartoon look: a silhouette per kind of instrument,
//! which its notes take in the grid, and the face it has beside its track.

use crate::canvas::{Canvas, Rgb};
use crate::theme::{self, WHITE};
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::names::normalize_name;
use std::f64::consts::{PI, TAU};

/// A closed outline, in radii from the character's centre.
type Outline = Vec<(f64, f64)>;

/// A kind of instrument, by its silhouette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Character {
    /// The kicks.
    Disc,
    /// The snares.
    Burst,
    /// The closed hi-hats.
    Triangle,
    /// The open hi-hats.
    Dome,
    /// The claps.
    Flower,
    /// The cowbells.
    Bell,
    /// The toms and the hand drums.
    Drum,
    /// The cymbals.
    Star,
    /// The other percussions.
    Hexagon,
    /// The basses and the synth lines.
    Pill,
    /// The brass and the winds.
    Horn,
    /// The keyboards and what else plays chords.
    Keys,
}

/// What a face does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Idle,
    /// Its track sounds.
    Playing,
    /// Its track is muted.
    Asleep,
}

/// Parts of a name that tell the characters of one family apart.
const OPEN_HATS: [&str; 2] = ["OHH", "OPEN"];
const CYMBALS: [&str; 5] = ["CRASH", "RIDE", "CYM", "SPLASH", "CHINA"];
const DRUMS: [&str; 4] = ["TOM", "CONGA", "BONGO", "TIMBALE"];
const WINDS: [&str; 6] = ["BRASS", "TRUMPET", "HORN", "SAX", "PIPE", "FLUTE"];

/// The outline of a character drawn at radius 1, and its thinnest, in pixels.
const OUTLINE: f64 = 0.11;
const MIN_OUTLINE: f64 = 1.5;
/// The smallest radius, in pixels, a face is given a mouth and eyelids at.
const DETAILED_RADIUS: f64 = 12.0;

/// How far each eye is from the middle of the two, in radii of an eye.
const EYE_APART: f64 = 0.35 / 0.31;

/// How thick the outline of a character of `radius` is.
#[must_use]
pub fn outline_width(radius: f64) -> f64 {
    (radius * OUTLINE).max(MIN_OUTLINE)
}

impl Character {
    /// The character of the track named `name`.
    #[must_use]
    pub fn of(name: &str) -> Self {
        let normalized = normalize_name(name);
        let is_one_of = |parts: &[&str]| parts.iter().any(|part| normalized.contains(part));
        match instrument_family(name) {
            InstrumentFamily::Kick => Self::Disc,
            InstrumentFamily::Snare => Self::Burst,
            InstrumentFamily::Hat if is_one_of(&OPEN_HATS) => Self::Dome,
            InstrumentFamily::Hat => Self::Triangle,
            InstrumentFamily::Clap => Self::Flower,
            InstrumentFamily::Cowbell => Self::Bell,
            InstrumentFamily::Bass => Self::Pill,
            InstrumentFamily::Piano if is_one_of(&WINDS) => Self::Horn,
            InstrumentFamily::Piano | InstrumentFamily::Organ => Self::Keys,
            InstrumentFamily::Perc if is_one_of(&CYMBALS) => Self::Star,
            InstrumentFamily::Perc if is_one_of(&DRUMS) => Self::Drum,
            InstrumentFamily::Perc => Self::Hexagon,
        }
    }

    /// Its outlines at radius 1, and how much they grow to round its corners.
    fn outlines(self) -> (Vec<Outline>, f64) {
        match self {
            Self::Disc => (vec![around(32, |_| 1.0)], 0.0),
            Self::Burst => (vec![star(10, 0.98, 0.68)], 0.07),
            Self::Triangle => (vec![vec![(0.0, -0.85), (0.85, 0.65), (-0.85, 0.65)]], 0.14),
            Self::Dome => {
                let arc = (0..=16).map(|i| (PI + PI * f64::from(i) / 16.0).sin_cos());
                (vec![arc.map(|(y, x)| (0.9 * x, 0.5 + 0.95 * y)).collect()], 0.1)
            }
            Self::Flower => (vec![around(40, |angle| 0.8 * (1.0 + 0.24 * (5.0 * angle + PI / 2.0).cos()))], 0.0),
            Self::Bell => (vec![vec![(-0.4, -0.7), (0.4, -0.7), (0.72, 0.65), (-0.72, 0.65)]], 0.16),
            Self::Drum => (vec![block(0.0, 0.5, 0.5)], 0.36),
            Self::Star => (vec![star(4, 1.0, 0.4)], 0.08),
            Self::Hexagon => (vec![around(6, |_| 0.8)], 0.16),
            Self::Pill => (vec![block(0.0, 0.42, 0.06)], 0.55),
            Self::Horn => {
                let top = [(-0.92, -0.16), (0.15, -0.24), (0.58, -0.45), (0.85, -0.85)];
                let bottom = top.iter().rev().map(|&(x, y)| (x, -y));
                (vec![top.into_iter().chain(bottom).collect()], 0.09)
            }
            Self::Keys => {
                let key = |i: i32| block(-0.78 + 0.52 * f64::from(i), 0.09, 0.85 - 0.12 * f64::from(i));
                ((0..4).map(key).collect(), 0.1)
            }
        }
    }

    /// Its silhouette in `color`, without an outline, `radius` pixels around `(cx, cy)`.
    pub fn draw_silhouette(self, canvas: &mut Canvas, center: (f64, f64), radius: f64, color: Rgb) {
        self.draw_grown(canvas, center, radius, &[(0.0, color)]);
    }

    /// Its silhouette in `color`, outlined, `radius` pixels around `(cx, cy)`,
    /// the outline past them.
    pub fn draw(self, canvas: &mut Canvas, center: (f64, f64), radius: f64, color: Rgb) {
        self.draw_grown(canvas, center, radius, &[(outline_width(radius), theme::ink()), (0.0, color)]);
    }

    /// Its silhouette once per layer: grown by so many pixels, in a colour.
    fn draw_grown(self, canvas: &mut Canvas, (cx, cy): (f64, f64), radius: f64, layers: &[(f64, Rgb)]) {
        let (outlines, round) = self.outlines();
        let placed: Vec<Outline> = outlines
            .iter()
            .map(|outline| outline.iter().map(|&(x, y)| (cx + radius * x, cy + radius * y)).collect())
            .collect();
        let round = radius * round;
        for &(grown, color) in layers {
            for outline in &placed {
                canvas.fill_polygon(outline, round + grown, color);
            }
        }
    }

    /// The character with its face: `draw`, and the eyes and mouth of `mood`.
    pub fn draw_face(self, canvas: &mut Canvas, (cx, cy): (f64, f64), radius: f64, color: Rgb, mood: Mood) {
        self.draw(canvas, (cx, cy), radius, color);
        let eyes = (cx, cy + radius * self.eye_drop());
        draw_eyes(canvas, eyes, radius * 0.31, color, mood);
        if radius >= DETAILED_RADIUS && mood != Mood::Asleep {
            // The DJ's smirk, to the right.
            let (x, y) = (eyes.0 + radius * 0.3, eyes.1 + radius * 0.46);
            let corner = (x + radius * 0.14, y - radius * 0.1);
            canvas.fill_capsule((x - radius * 0.3, y), (x, y), radius * 0.05, theme::ink());
            canvas.fill_capsule((x, y), corner, radius * 0.05, theme::ink());
        }
    }

    /// How far under its centre its eyes are, where it is the widest.
    const fn eye_drop(self) -> f64 {
        match self {
            Self::Triangle => 0.3,
            Self::Dome | Self::Bell => 0.1,
            _ => -0.05,
        }
    }
}

/// The two eyes of a face of `color`, each of `radius`, side by side round `(x, y)`.
pub fn draw_eyes(canvas: &mut Canvas, (x, y): (f64, f64), radius: f64, color: Rgb, mood: Mood) {
    for side in [-1.0, 1.0] {
        draw_eye(canvas, (x + side * radius * EYE_APART, y), radius, color, mood);
    }
}

/// An eye of `radius` in a face of `color`: a lid half down like the DJ's,
/// wide open while its track sounds, shut when it sleeps.
fn draw_eye(canvas: &mut Canvas, (x, y): (f64, f64), radius: f64, color: Rgb, mood: Mood) {
    let line = radius * 0.2;
    if mood == Mood::Asleep {
        canvas.fill_capsule((x - radius * 0.8, y), (x, y + radius * 0.35), line, theme::ink());
        canvas.fill_capsule((x, y + radius * 0.35), (x + radius * 0.8, y), line, theme::ink());
        return;
    }
    let ink = theme::ink();
    canvas.fill_disc((x, y), radius + line, (ink, ink));
    canvas.fill_disc((x, y), radius, (WHITE, WHITE));
    canvas.fill_disc((x + radius * 0.2, y + radius * 0.25), radius * 0.5, (ink, ink));
    if mood == Mood::Idle {
        let lid: Outline = (0..=12)
            .map(|i| (PI + PI * f64::from(i) / 12.0).sin_cos())
            .map(|(sin, cos)| (x + radius * cos, y + radius * sin))
            .collect();
        canvas.fill_polygon(&lid, 0.0, color);
        canvas.fill_capsule((x - radius, y), (x + radius, y), line * 0.8, ink);
    }
}

/// `count` points round the centre, each as far as `distance` says of its angle.
fn around(count: i32, distance: impl Fn(f64) -> f64) -> Outline {
    let angles = (0..count).map(|i| TAU * f64::from(i) / f64::from(count));
    angles.map(|angle| (distance(angle) * angle.cos(), distance(angle) * angle.sin())).collect()
}

/// A star of `points` points, from `outer` to `inner`, one of them up.
fn star(points: i32, outer: f64, inner: f64) -> Outline {
    let corner = |i: i32| (PI * f64::from(i) / f64::from(points) - PI / 2.0, if i % 2 == 0 { outer } else { inner });
    (0..2 * points).map(corner).map(|(angle, r)| (r * angle.cos(), r * angle.sin())).collect()
}

/// A rectangle centred on `(x, 0)`, `half_width` and `half_height` from it.
fn block(x: f64, half_width: f64, half_height: f64) -> Outline {
    let (left, right) = (x - half_width, x + half_width);
    vec![(left, -half_height), (right, -half_height), (right, half_height), (left, half_height)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Character; 12] = [
        Character::Disc,
        Character::Burst,
        Character::Triangle,
        Character::Dome,
        Character::Flower,
        Character::Bell,
        Character::Drum,
        Character::Star,
        Character::Hexagon,
        Character::Pill,
        Character::Horn,
        Character::Keys,
    ];

    #[test]
    fn each_kind_of_instrument_has_its_character() {
        for (name, character) in [
            ("KICK", Character::Disc),
            ("808 kick", Character::Disc),
            ("SNARE", Character::Burst),
            ("CHH", Character::Triangle),
            ("OHH", Character::Dome),
            ("OPEN HAT", Character::Dome),
            ("CLAP", Character::Flower),
            ("COWBELL", Character::Bell),
            ("LO_TOM", Character::Drum),
            ("CONGAS", Character::Drum),
            ("CRASH", Character::Star),
            ("RIDE", Character::Star),
            ("SHAKER", Character::Hexagon),
            ("BASS", Character::Pill),
            ("BRASS", Character::Horn),
            ("PIANO", Character::Keys),
            ("STRINGS", Character::Keys),
            ("", Character::Hexagon),
        ] {
            assert_eq!(Character::of(name), character, "{name}");
        }
    }

    #[test]
    fn a_character_stays_within_its_radius_and_no_two_look_the_same() {
        const SIZE: usize = 60;
        let drawn = ALL.map(|character| {
            for (x, y) in character.outlines().0.into_iter().flatten() {
                let reach = x.abs().max(y.abs()) + character.outlines().1;
                assert!(reach <= 1.1, "{character:?} reaches {reach}");
            }
            let mut pixels = vec![1; SIZE * SIZE];
            character.draw(&mut Canvas::new(&mut pixels, SIZE, SIZE), (30.0, 30.0), 20.0, WHITE);
            assert!(pixels[..SIZE * 5].iter().all(|&p| p == 1), "{character:?} leaves its box");
            pixels
        });
        for (i, one) in drawn.iter().enumerate() {
            assert!(drawn[i + 1..].iter().all(|other| other != one), "{:?}", ALL[i]);
        }
    }

    #[test]
    fn a_face_shows_its_mood() {
        let faces = [Mood::Idle, Mood::Playing, Mood::Asleep].map(|mood| {
            let mut pixels = vec![0; 60 * 60];
            Character::Disc.draw_face(&mut Canvas::new(&mut pixels, 60, 60), (30.0, 30.0), 20.0, theme::GREEN, mood);
            pixels.iter().filter(|&&p| p == WHITE).count()
        });
        assert!(faces[1] > faces[0], "wide open while it plays");
        assert_eq!(faces[2], 0, "shut when it sleeps");
    }
}
