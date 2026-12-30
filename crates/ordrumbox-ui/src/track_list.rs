//! The list of the pattern's tracks beside Orbit and the stage: a line per
//! track, with its face, its name, its switches and room for the controls of
//! the view.

use std::ops::Range;

use ordrumbox_core::Switch;

use crate::canvas::{Canvas, fit};
use crate::character::{Character, Mood, outline_width};
use crate::panel::{Id, Item, Kind, Skin, hardware};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, Look, TrackColor};
use crate::track_switches::MuteSolo;

/// The width of the list, the space round what is in it, and the height of
/// the line over it (at scale 1).
const LIST_W: i32 = 240;
pub const PAD: i32 = 6;
const HEAD_H: i32 = 22;
/// The height of a line of the list: at least, and at most (at scale 1).
const MIN_ROW: i32 = 15;
const MAX_ROW: i32 = 30;
/// The height of a control, the width of a switch and of the view's own controls (at scale 1).
pub const CONTROL_H: i32 = 14;
pub const SWITCH_W: i32 = 16;
const CONTROLS_W: i32 = 100;
/// The level a track's face opens its eyes at.
const AWAKE_LEVEL: f32 = 0.05;

/// How many of `each` pixels go in `room`: one at least.
pub fn fitting(room: i32, each: i32) -> usize {
    usize::try_from(room / each.max(1)).unwrap_or(0).max(1)
}

/// What the face of a track shows: asleep when it `is_silent`, awake while it sounds.
pub fn mood(is_silent: bool, level: f32) -> Mood {
    match level {
        _ if is_silent => Mood::Asleep,
        level if level > AWAKE_LEVEL => Mood::Playing,
        _ => Mood::Idle,
    }
}

/// How a line of the list is shown.
#[derive(Debug, Clone, Copy)]
pub struct LineState {
    pub is_focused: bool,
    pub is_silent: bool,
    pub level: f32,
}

/// Where the lines of the list are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackList {
    scale: Scale,
    area: Rect,
    /// The tracks shown, a line each.
    tracks: Range<usize>,
    track_count: usize,
    row_h: i32,
}

impl TrackList {
    /// `area` cut in two: the list's place, and what is left at its right.
    #[must_use]
    pub fn split(area: Rect, s: Scale) -> (Rect, Rect) {
        let list_w = (LIST_W * s).min(area.w / 2);
        let rest = Rect::new(area.x + list_w + PAD * s, area.y, (area.w - list_w - PAD * s).max(1), area.h);
        (Rect::new(area.x, area.y, list_w, area.h), rest)
    }

    /// The list in `area`, on the tracks from `first_track` on, `most` of them at most.
    #[must_use]
    pub fn new(area: Rect, (track_count, first_track): (usize, usize), most: usize, scale: Scale) -> Self {
        let rows_h = area.h - HEAD_H * scale;
        let shown = track_count.min(fitting(rows_h, MIN_ROW * scale)).min(most);
        let first = first_track.min(track_count - shown);
        let row_h = (rows_h / shown.max(1) as i32).min(MAX_ROW * scale);
        Self { scale, area, tracks: first..first + shown, track_count, row_h }
    }

    /// The tracks shown, of [`Self::track_count`].
    #[must_use]
    pub fn tracks(&self) -> Range<usize> {
        self.tracks.clone()
    }

    #[must_use]
    pub const fn track_count(&self) -> usize {
        self.track_count
    }

    /// The line over the tracks.
    #[must_use]
    pub fn head(&self) -> Rect {
        Rect::new(self.area.x, self.area.y, self.area.w, HEAD_H * self.scale)
    }

    /// The line of track `t`, when it is shown.
    #[must_use]
    pub fn row(&self, t: usize) -> Option<Rect> {
        let line = i32::try_from(t.checked_sub(self.tracks.start)?).ok().filter(|_| self.tracks.contains(&t))?;
        let gap = 2 * self.scale;
        Some(Rect::new(self.area.x, self.head().bottom() + line * self.row_h, self.area.w, self.row_h - gap))
    }

    /// The track whose line is at `(x, y)`.
    #[must_use]
    pub fn track_at(&self, x: i32, y: i32) -> Option<usize> {
        self.tracks().find(|&t| self.row(t).is_some_and(|row| row.contains(x, y)))
    }

    #[must_use]
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.area.contains(x, y)
    }

    /// The room for the view's own controls at the right of the line `row`.
    #[must_use]
    pub fn controls(&self, row: Rect) -> Rect {
        let (s, h) = (self.scale, (CONTROL_H * self.scale).min(row.h));
        let w = CONTROLS_W * s;
        Rect::new(row.right() - w - PAD / 2 * s, row.y + (row.h - h) / 2, w, h)
    }

    /// The switches of track `t` in its line `row`, before the view's own controls.
    pub fn push_switches(&self, items: &mut Vec<Item>, (t, row): (usize, Rect), switches: MuteSolo) {
        let (s, controls) = (self.scale, self.controls(row));
        for (i, (switch, label, on)) in
            (0..).zip([(Switch::Solo, "S", switches.solo), (Switch::Mute, "M", switches.mute)])
        {
            let x = controls.x - (i + 1) * (SWITCH_W + 2) * s;
            let rect = Rect::new(x, controls.y, SWITCH_W * s, controls.h);
            let kind = Kind::Button { label: label.into(), on };
            items.push(Item::new(Some(Id::MixerToggle(t, switch)), rect, kind).skinned(Skin::Card));
        }
    }

    /// The line of track `t`, under its controls: its face, or a disc of
    /// `flat_color` in the flat look, and its name.
    pub fn draw_row(&self, canvas: &mut Canvas, (t, name): (usize, &str), state: LineState, flat_color: u32) {
        let Some(row) = self.row(t) else { return };
        let (s, is_cartoon) = (self.scale, theme::look() == Look::Cartoon);
        let unit = f64::from(s.px());
        let colors = TrackColor::of(name);
        if state.is_focused {
            let edge = theme::selection();
            crate::panel::fill_rounded(canvas, row, edge, 4 * s);
        }
        let inside = if state.is_focused { row.inset((2 * s).min(row.h / 4)) } else { row };
        hardware::draw_colored_card(canvas, inside, colors.color(), None, state.is_silent, s);
        let half = f64::from(row.h.min(MAX_ROW * s)) / 2.0 - 3.0 * unit;
        let center = (f64::from(row.x + (PAD + 10) * s), f64::from(row.y) + f64::from(row.h) / 2.0);
        if is_cartoon {
            let color = colors.face(theme::LIVE);
            let mood = mood(state.is_silent, state.level);
            Character::of(name).draw_face(canvas, center, half - outline_width(half), color, mood);
        } else {
            canvas.fill_disc(center, half.min(6.0 * unit), (colors.color(), flat_color));
        }
        let x = row.x + (PAD + 24) * s;
        let right = self.controls(row).x - (2 * (SWITCH_W + 2) + PAD / 2) * s;
        let color = if is_cartoon { theme::ink() } else { theme::text() };
        canvas.text(x, Rect::text_top(row, s), &fit(name, right - x, s), s, color);
    }
}
