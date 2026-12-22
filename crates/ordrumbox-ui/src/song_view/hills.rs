//! The hills over the song's ruler, one per clip, as wide as it: the higher,
//! the more intense the clip plays. A clip as written stands as high as its
//! pattern is busy and loud; pulling its hill sets its energy.

use ordrumbox_core::song::energy::{ENERGY_MAX, written_energy};

use super::draw::Page;
use super::*;
use crate::character::{Mood, draw_eyes};
use crate::theme::Look;

/// Height of the room the hills stand in, between the title line and the ruler.
pub(super) const HILLS_HEIGHT: i32 = 38;
/// What the tallest hill leaves over it.
const HEADROOM: i32 = 3;
/// How low and how high (shares of the room) a hill as written stands: room
/// is left to pull it either way.
const WRITTEN: (f64, f64) = (0.25, 0.85);
/// The lowest hill, as a share of the room: still there to take.
const LOWEST: f64 = 0.1;
/// The height a hill can be taken from, however low: a share of the room.
const GRAB: f64 = 0.25;
/// The energies this close to 0 are 0: a hill pulled back stands as written.
const SNAP: f64 = 4.0;
/// The points of a hill's outline.
const OUTLINE_POINTS: i32 = 48;
/// The radius of a hill's eyes, and the lowest hill that has room for them.
const EYE_RADIUS: i32 = 4;
const EYES_HEIGHT: i32 = 13;
/// What a hill that does not play keeps of its colour.
const SILENT_DIM: f64 = 0.35;

/// The energy of a clip as it is shown: `as written`, `+30`, `-45`.
#[must_use]
pub fn energy_label(energy: f64) -> String {
    if energy == 0.0 { "as written".to_owned() } else { format!("{energy:+.0}") }
}

/// The height (a share of the room) of the hill of a pattern that stands at
/// `written` when it plays as written, at `energy`.
fn height_share(written: f64, energy: f64) -> f64 {
    let end = if energy < 0.0 { LOWEST } else { 1.0 };
    written + (end - written) * (energy.abs() / ENERGY_MAX).min(1.0)
}

/// The energy that gives a hill the height `share` ([`height_share`]'s
/// inverse), in whole numbers.
fn energy_at(written: f64, share: f64) -> f64 {
    let end = if share < written { LOWEST } else { 1.0 };
    let energy = ((share - written) / (end - written).abs() * ENERGY_MAX).round();
    if energy.abs() <= SNAP { 0.0 } else { energy.clamp(-ENERGY_MAX, ENERGY_MAX) }
}

/// The height, as written, of the hill of `clip`: a share of the room; `None`
/// when `patterns` lacks its pattern.
fn written_share(patterns: &[Pattern], clip: &SongClip) -> Option<f64> {
    let pattern = patterns.iter().find(|pattern| pattern.id == clip.pattern_id)?;
    let (low, high) = WRITTEN;
    Some(low + (high - low) * written_energy(pattern))
}

/// A hill where it is drawn: half an ellipse on the ruler.
#[derive(Debug, Clone, Copy)]
struct Hill {
    clip: usize,
    /// The middle of its foot.
    center: f64,
    half_width: f64,
    foot: f64,
    height: f64,
    /// The height it can be taken from all along its foot.
    grab: f64,
    /// What of its width is on the page.
    shown: (f64, f64),
}

impl Hill {
    /// How high it is at `x`; 0 past its sides.
    fn height_at(&self, x: f64) -> f64 {
        let across = (x - self.center) / self.half_width;
        self.height * (1.0 - across * across).max(0.0).sqrt()
    }

    fn contains(&self, x: i32, y: i32) -> bool {
        let x = f64::from(x) + 0.5;
        (self.shown.0..self.shown.1).contains(&x) && self.foot - f64::from(y) <= self.height_at(x).max(self.grab)
    }

    /// Its outline over what is shown of it, `grown` pixels larger, foot aside.
    fn outline(&self, grown: f64) -> Vec<(f64, f64)> {
        let grown_hill = Self { half_width: self.half_width + grown, height: self.height + grown, ..*self };
        // Evenly spread in angle: more points where the sides are steep.
        let at = |i: i32| {
            let angle = std::f64::consts::PI * f64::from(i) / f64::from(OUTLINE_POINTS);
            let x = self.center - grown_hill.half_width * angle.cos();
            let x = x.clamp(self.shown.0 - grown, self.shown.1 + grown);
            (x, self.foot - grown_hill.height_at(x))
        };
        let mut points: Vec<(f64, f64)> = (0..=OUTLINE_POINTS).map(at).collect();
        points.extend([(self.shown.1 + grown, self.foot), (self.shown.0 - grown, self.foot)]);
        points
    }
}

impl SongLayout {
    /// Top of the hills' room, under the title line.
    fn hills_top(&self) -> i32 {
        self.ruler_top() - HILLS_HEIGHT * self.scale
    }

    /// The height the hills have: what a share of 1 stands for.
    fn hills_room(&self) -> f64 {
        f64::from((HILLS_HEIGHT - HEADROOM) * self.scale)
    }

    /// The hill of clip `index`; `None` off the page, or for a pattern the library lacks.
    fn hill(&self, view: &SongView, index: usize) -> Option<Hill> {
        let clip = view.song?.clips.get(index)?;
        let written = written_share(view.patterns, clip)?;
        let (start, length) = view.shown_span(index, clip);
        let x = |measure: f64| f64::from(self.measure_x(measure, view.scroll.0));
        let (left, right) = (x(f64::from(start)), x(f64::from(start) + length));
        let page = f64::from(self.body_left());
        let end = page + f64::from(self.visible_measures() as i32 * self.measure_width());
        let shown = (left.max(page), right.min(end));
        (shown.0 < shown.1).then(|| Hill {
            clip: index,
            center: (left + right) / 2.0,
            half_width: (right - left) / 2.0,
            foot: f64::from(self.ruler_top()),
            height: height_share(written, view.shown_energy(index, clip)) * self.hills_room(),
            grab: GRAB * self.hills_room(),
            shown,
        })
    }

    /// The hills on the page, the tallest first: the lower ones are drawn over them.
    fn hills(&self, view: &SongView) -> Vec<Hill> {
        let count = view.song.map_or(0, |song| song.clips.len());
        let mut hills: Vec<Hill> = (0..count).filter_map(|i| self.hill(view, i)).collect();
        hills.sort_by(|a, b| b.height.total_cmp(&a.height));
        hills
    }

    /// The clip whose hill is at `(x, y)`, the one drawn on top.
    pub(super) fn hill_at(&self, view: &SongView, x: i32, y: i32) -> Option<SongSpot> {
        let is_in_room = (self.hills_top()..self.ruler_top()).contains(&y);
        let hills = if is_in_room { self.hills(view) } else { Vec::new() };
        hills.iter().rev().find(|hill| hill.contains(x, y)).map(|hill| SongSpot::Hill(hill.clip))
    }

    /// The energy of `clip`, its hill pulled `up` pixels from where it stands;
    /// `None` when `patterns` lacks its pattern.
    #[must_use]
    pub fn pulled_energy(&self, patterns: &[Pattern], clip: &SongClip, up: i32) -> Option<f64> {
        let written = written_share(patterns, clip)?;
        let share = height_share(written, clip.energy) + f64::from(up) / self.hills_room();
        Some(energy_at(written, share))
    }
}

/// The hills of `page`, with their name in the frozen column.
pub(super) fn draw(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, page: &Page) {
    draw_label(canvas, view, layout);
    for hill in layout.hills(view) {
        draw_hill(canvas, view, layout, &hill, page);
    }
}

/// "Energy", and under it the energy of the hill held or under the pointer.
fn draw_label(canvas: &mut Canvas, view: &SongView, layout: &SongLayout) {
    let s = layout.scale;
    let pointed = match (view.pulled_hill, view.hovered) {
        (Some((clip, _)), _) | (None, Some(SongSpot::Hill(clip))) => Some(clip),
        _ => None,
    };
    let clip = pointed.and_then(|index| Some((index, view.song?.clips.get(index)?)));
    let (text, color) = match clip {
        Some((index, clip)) => (energy_label(view.shown_energy(index, clip)), theme::text()),
        None => ("Pull the hills".to_owned(), theme::muted()),
    };
    let line = crate::font::READING_LINE * s;
    let y = layout.ruler_top() - 2 * line - 2 * s;
    canvas.text(layout.grid.x, y, "Energy", s, theme::text());
    canvas.text(layout.grid.x, y + line, &fit(&text, layout.label_width() - 4 * s, s), s, color);
}

fn draw_hill(canvas: &mut Canvas, view: &SongView, layout: &SongLayout, hill: &Hill, page: &Page) {
    let s = layout.scale;
    let Some((song, clip)) = view.song.and_then(|song| Some((song, song.clips.get(hill.clip)?))) else { return };
    let row = view.rows.iter().position(|row| row.id == clip.pattern_id).unwrap_or(0);
    let is_pointed = view.hovered == Some(SongSpot::Hill(hill.clip));
    let is_silent = song.is_row_silent(&clip.pattern_id);
    let color = theme::track(row);
    let color = if is_pointed { theme::mix(color, theme::WHITE, 0.25) } else { color };
    let color = if is_silent { theme::mix(theme::panel(), color, SILENT_DIM) } else { color };
    // A line of the ground, so that two hills side by side stay two; of ink for one selected.
    let edge = if view.selected_clips.contains(&hill.clip) { theme::text() } else { theme::bg() };
    canvas.fill_polygon(&hill.outline(f64::from(s.px())), 0.0, edge);
    canvas.fill_polygon(&hill.outline(0.0), 0.0, color);
    if theme::look() == Look::Cartoon {
        let (start, length) = view.shown_span(hill.clip, clip);
        let is_playing = view.playing && (f64::from(start)..f64::from(start) + length).contains(&page.cursor_measure);
        let mood = match (is_silent, is_playing) {
            (true, _) => Mood::Asleep,
            (false, true) => Mood::Playing,
            (false, false) => Mood::Idle,
        };
        draw_hill_eyes(canvas, hill, color, mood, s);
    }
}

/// The eyes of `hill`, near its top, in the middle of what is shown of it;
/// none where it is too low or too narrow for them.
fn draw_hill_eyes(canvas: &mut Canvas, hill: &Hill, color: Rgb, mood: Mood, s: Scale) {
    let radius = f64::from(EYE_RADIUS * s);
    let x = hill.center.clamp(hill.shown.0, hill.shown.1);
    let x = if hill.height_at(x) < hill.height * 0.9 { (hill.shown.0 + hill.shown.1) / 2.0 } else { x };
    let height = hill.height_at(x);
    let has_room = x - 3.0 * radius >= hill.shown.0 && x + 3.0 * radius <= hill.shown.1;
    if has_room && height >= f64::from(EYES_HEIGHT * s) {
        draw_eyes(canvas, (x, hill.foot - height + 2.0 * radius), radius, color, mood);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_height_and_its_energy_are_each_other_s_inverse() {
        for written in [WRITTEN.0, 0.5, WRITTEN.1] {
            assert_eq!(height_share(written, 0.0), written);
            for energy in [-ENERGY_MAX, -60.0, 0.0, 35.0, ENERGY_MAX] {
                assert_eq!(energy_at(written, height_share(written, energy)), energy);
            }
            assert_eq!((energy_at(written, -3.0), energy_at(written, 9.0)), (-ENERGY_MAX, ENERGY_MAX));
            assert_eq!(energy_at(written, height_share(written, 3.0)), 0.0, "close to as written: as written");
        }
        assert_eq!([0.0, 30.0, -45.0].map(energy_label), ["as written", "+30", "-45"]);
    }

    #[test]
    fn a_flat_hill_can_still_be_taken() {
        let flat =
            Hill { clip: 0, center: 50.0, half_width: 50.0, foot: 40.0, height: 3.0, grab: 9.0, shown: (0.0, 100.0) };
        assert!(flat.contains(50, 32) && flat.contains(0, 32));
        assert!(!flat.contains(50, 30) && !flat.contains(100, 39));
    }
}
