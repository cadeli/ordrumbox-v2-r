//! The wheel of the chords that fit the pattern's key: a slice for each, the
//! key's own at the top. Where a slice is, what is under the pointer, and
//! the drawing.

use ordrumbox_core::midi_keys::MIDDLE_C;
use ordrumbox_core::scales::OCTAVE;
use ordrumbox_logic::chord_wheel::{DEGREE_COUNT, WheelChord};
use ordrumbox_logic::composition::Voicing;

use crate::canvas::{Canvas, fit, text_width};
use crate::font;
use crate::image::{Face, FaceCache};
use crate::panel::hardware::{self, LCD_TEXT};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, Look, Rgb};

/// The part of the wheel's room its slices reach, that the one chosen does, and that the middle takes.
const RIM: f64 = 0.92;
const CHOSEN_RIM: f64 = 1.0;
const HUB: f64 = 0.36;
/// The part of the middle the DJ's record takes.
const DJ: f64 = 0.9;
/// How high the DJ jumps when a chord is heard, in parts of the middle's radius.
const JUMP: f64 = 0.15;
/// The degrees a slice takes, and those left between two.
const SLICE: f64 = 360.0 / DEGREE_COUNT as f64;
const GAP: f64 = 2.5;
/// Where the middle of the first slice is: at the top.
const TOP: f64 = 270.0;
/// The part of a chord's colour its slice has in the flat look, as it is and chosen.
const FLAT_SLICE: f64 = 0.35;
const FLAT_CHOSEN: f64 = 0.65;
/// How far the slice under the mouse goes towards white.
const HOVER: f64 = 0.25;

/// How long the notes of a chord are held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChordLength {
    Step,
    #[default]
    Beat,
    TwoBeats,
    FourBeats,
}

impl ChordLength {
    pub const ALL: [Self; 4] = [Self::Step, Self::Beat, Self::TwoBeats, Self::FourBeats];

    /// Its name in the list, which is also its value there.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Step => "1 step",
            Self::Beat => "1 beat",
            Self::TwoBeats => "2 beats",
            Self::FourBeats => "4 beats",
        }
    }

    /// In steps of a track of `steps_per_beat` steps per beat.
    #[must_use]
    pub const fn steps(self, steps_per_beat: i32) -> i32 {
        match self {
            Self::Step => 1,
            Self::Beat => steps_per_beat,
            Self::TwoBeats => 2 * steps_per_beat,
            Self::FourBeats => 4 * steps_per_beat,
        }
    }
}

/// How far a chord can be moved from its own octave.
pub const CHORD_OCTAVES: (i32, i32) = (-3, 3);

/// How the chords of the wheel are made and written.
#[derive(Debug, Clone, PartialEq)]
pub struct ChordSettings {
    pub note_count: usize,
    /// Octaves above the one near middle C.
    pub octave: i32,
    pub length: ChordLength,
    /// The slice chosen: the chord the button and Enter add.
    pub chosen: usize,
}

impl Default for ChordSettings {
    fn default() -> Self {
        Self { note_count: 4, octave: 0, length: ChordLength::default(), chosen: 0 }
    }
}

/// `chord` as it is written on a track of `transpose` semitones: `octave`
/// octaves above its own, its notes `length_steps` long.
#[must_use]
pub fn voicing(chord: &WheelChord, octave: i32, transpose: f64, length_steps: i32) -> Voicing {
    let root = f64::from(chord.root + octave * OCTAVE) - MIDDLE_C - transpose;
    let pitches = chord.intervals.iter().map(|&interval| root + f64::from(interval)).collect();
    Voicing { name: chord.name.clone(), pitches, length_steps: f64::from(length_steps) }
}

/// The octave that puts the root of `chord` nearest to MIDI key `key`.
#[must_use]
pub fn octave_near(chord: &WheelChord, key: i32) -> i32 {
    let (lowest, highest) = CHORD_OCTAVES;
    (key - chord.root + OCTAVE / 2).div_euclid(OCTAVE).clamp(lowest, highest)
}

/// Where the wheel is.
#[derive(Debug, Clone, Copy)]
pub struct ChordWheel {
    center: (f64, f64),
    /// Half the wheel's room.
    radius: f64,
    scale: Scale,
}

/// What the wheel shows.
#[derive(Debug)]
pub struct WheelView<'a> {
    pub chords: &'a [WheelChord; DEGREE_COUNT],
    pub chosen: usize,
    pub hovered: Option<usize>,
    /// How high the DJ jumps, 0 to 1.
    pub jump: f64,
}

/// The angle of the middle of slice `i`, in degrees clockwise from the right.
fn slice_angle(i: usize) -> f64 {
    TOP + SLICE * i as f64
}

impl ChordWheel {
    /// The wheel in the middle of `area`.
    #[must_use]
    pub fn new(area: Rect, scale: Scale) -> Self {
        Self { center: area.exact_center(), radius: f64::from(area.w.min(area.h)) / 2.0, scale }
    }

    /// The slice at `(x, y)`.
    #[must_use]
    pub fn slice_at(&self, (x, y): (i32, i32)) -> Option<usize> {
        let (dx, dy) = (f64::from(x) + 0.5 - self.center.0, f64::from(y) + 0.5 - self.center.1);
        if !(HUB * self.radius..=CHOSEN_RIM * self.radius).contains(&dx.hypot(dy)) {
            return None;
        }
        let turned = (dy.atan2(dx).to_degrees() - TOP + SLICE / 2.0).rem_euclid(360.0);
        // Whole slices from the first: rounding down is meant.
        Some(((turned / SLICE) as usize).min(DEGREE_COUNT - 1))
    }

    /// The middle of slice `i`, where its name goes.
    #[must_use]
    pub fn slice_center(&self, i: usize) -> (i32, i32) {
        let (sin, cos) = slice_angle(i).to_radians().sin_cos();
        let radius = (HUB + RIM) / 2.0 * self.radius;
        ((self.center.0 + radius * cos) as i32, (self.center.1 + radius * sin) as i32)
    }

    /// Paint the wheel, the DJ made in `faces`.
    pub fn draw(&self, canvas: &mut Canvas, view: &WheelView, faces: &mut FaceCache) {
        let ground = theme::cartoon::ink();
        let ground = if theme::look() == Look::Cartoon { ground } else { hardware::screen_color() };
        canvas.fill_disc(self.center, RIM * self.radius, (ground, ground));
        for (i, chord) in view.chords.iter().enumerate() {
            self.draw_slice(canvas, chord, (i, view.chosen == i, view.hovered == Some(i)));
        }
        canvas.fill_disc(self.center, HUB * self.radius, (ground, ground));
        // Whole pixels: the face is resampled once per size.
        let size = (2.0 * HUB * DJ * self.radius) as i32;
        let up = view.jump * JUMP * HUB * self.radius;
        let (x, y) = (self.center.0 as i32 - size / 2, (self.center.1 - up) as i32 - size / 2);
        canvas.draw_resampled(x, y, &faces.face(Face::Bred(0), usize::try_from(size).unwrap_or(0)));
    }

    /// Slice `i` with `chord`: its name, and how it feels under it.
    fn draw_slice(&self, canvas: &mut Canvas, chord: &WheelChord, (i, is_chosen, is_hovered): (usize, bool, bool)) {
        let s = self.scale;
        let (color, ink) = slice_colors(chord, (i, is_chosen, is_hovered));
        let outer = if is_chosen { CHOSEN_RIM } else { RIM - 0.02 } * self.radius;
        let angles = (slice_angle(i) - (SLICE - GAP) / 2.0, SLICE - GAP);
        if is_chosen {
            let line = f64::from(2 * s);
            canvas.fill_arc(self.center, (HUB * self.radius, outer), angles, theme::cartoon::selection());
            let inset = (angles.0 + GAP / 2.0, angles.1 - GAP);
            canvas.fill_arc(self.center, (HUB * self.radius, outer - line), inset, color);
        } else {
            canvas.fill_arc(self.center, (HUB * self.radius, outer), angles, color);
        }
        // A slice is this wide where its name is.
        let width = ((HUB + RIM) / 2.0 * self.radius * SLICE.to_radians()) as i32 - 4 * s;
        let (x, y) = self.slice_center(i);
        for (text, top) in [(chord.name.as_str(), y - (font::SIZE + 1) * s), (chord.mood, y + 3 * s)] {
            let text = fit(text, width, s);
            canvas.text(x - text_width(&text, s) / 2, top, &text, s, ink);
        }
    }
}

/// The ground of slice `i`, and the text on it.
fn slice_colors(chord: &WheelChord, (i, is_chosen, is_hovered): (usize, bool, bool)) -> (Rgb, Rgb) {
    let (color, ink) = match theme::look() {
        Look::Cartoon => (theme::cartoon::pitch(chord.root), theme::cartoon::ink()),
        Look::Flat => {
            let share = if is_chosen { FLAT_CHOSEN } else { FLAT_SLICE };
            (theme::mix(hardware::screen_color(), theme::in_turn(i), share), LCD_TEXT)
        }
    };
    let lit = if theme::look() == Look::Cartoon { theme::WHITE } else { theme::in_turn(i) };
    (if is_hovered { theme::mix(color, lit, HOVER) } else { color }, ink)
}

/// The name of the chord dragged, by the pointer at `(x, y)`, in a window `width` wide.
pub fn draw_dragged(canvas: &mut Canvas, name: &str, (x, y): (i32, i32), s: Scale) {
    let (w, h) = (text_width(name, s) + 12 * s, (font::SIZE + 8) * s);
    let left = (x + 10 * s).min(canvas.width() - w).max(0);
    let top = (y - h - 4 * s).max(0);
    let (edge, ground) = (theme::cartoon::selection(), theme::cartoon::tooltip());
    canvas.fill_rounded_gradient(left, top, w, h, (edge, edge), h / 2);
    let line = s.px();
    canvas.fill_rounded_gradient(left + line, top + line, w - 2 * line, h - 2 * line, (ground, ground), h / 2 - line);
    canvas.text(left + 6 * s, top + 4 * s, name, s, theme::text());
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::scales::MAJOR;
    use ordrumbox_logic::chord_wheel::wheel_chords;

    const AREA: Rect = Rect::new(10, 20, 260, 240);

    #[test]
    fn each_slice_is_under_its_name_and_the_first_at_the_top() {
        let wheel = ChordWheel::new(AREA, Scale::ONE);
        for i in 0..DEGREE_COUNT {
            assert_eq!(wheel.slice_at(wheel.slice_center(i)), Some(i));
        }
        let (x, y) = AREA.center();
        assert!((wheel.slice_center(0).0 - x).abs() <= 1 && wheel.slice_center(0).1 < y);
        assert!(wheel.slice_center(1).0 > x, "clockwise");
        assert_eq!(wheel.slice_at((x, y)), None, "the middle");
        assert_eq!(wheel.slice_at((AREA.x, AREA.y)), None, "the corner");
    }

    #[test]
    fn a_chord_is_written_at_the_pitch_it_is_called_by() {
        let g = &wheel_chords(0, &MAJOR, 3)[4];
        assert_eq!((g.name.as_str(), g.root), ("G", 55));
        assert_eq!(voicing(g, 0, 0.0, 4).pitches, [-5.0, -1.0, 2.0]);
        assert_eq!(voicing(g, 1, 12.0, 4).pitches, [-5.0, -1.0, 2.0], "the track plays an octave up");
        assert_eq!(octave_near(g, 55), 0);
        assert_eq!([octave_near(g, 60), octave_near(g, 61)], [0, 1]);
        assert_eq!(octave_near(g, 12), CHORD_OCTAVES.0, "within reach");
    }
}
