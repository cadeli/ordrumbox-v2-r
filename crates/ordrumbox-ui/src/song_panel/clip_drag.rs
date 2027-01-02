//! A press on a clip, a row or the bare grid of the song, which a drag turns
//! into clips moved, a clip's end or its hill pulled, a row moved or a lasso:
//! what it would do with the pointer where it is. Nothing is edited before the
//! release, so a drag is one undo step and playback hears only the result.

use ordrumbox_core::song::measures_for_pattern;
use ordrumbox_core::{Library, Song};

use crate::gesture::is_drag_start;
use crate::song_view::SongLayout;

/// The measures a long song keeps empty after its end.
pub(crate) const TAIL_MEASURES: u32 = 4;

/// What a drag on the song panel carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DragSource {
    /// A clip, held `grab` measures after its start.
    Clip { clip: usize, grab: u32 },
    /// A clip's right edge.
    ClipEnd(usize),
    /// The hill of a clip, over the ruler: pulled, it sets the clip's energy.
    Hill(usize),
    /// A row of the song, held by its name.
    Row(usize),
    /// A rectangle drawn from the bare grid, on this row and measure: it
    /// selects the clips it touches.
    Lasso { row: usize, measure: u32 },
}

/// What a drag was pressed on: the library's revision and the song selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PressedSong {
    pub(crate) revision: u64,
    pub(crate) song_index: usize,
}

/// A press on the song panel that may become a drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SongDrag {
    source: DragSource,
    press: (i32, i32),
    /// Where the pointer is.
    pointer: (i32, i32),
    /// The pointer has really moved: this is no longer a click.
    is_started: bool,
    /// Shift is held: a clip's end moves by beats.
    is_fine: bool,
    pressed_on: PressedSong,
}

impl SongDrag {
    /// `source` pressed at `press`.
    pub(crate) const fn new(source: DragSource, press: (i32, i32), pressed_on: PressedSong) -> Self {
        Self { source, press, pointer: press, is_started: false, is_fine: false, pressed_on }
    }

    pub(crate) const fn source(&self) -> DragSource {
        self.source
    }

    /// The pointer has really moved: this is no longer a click.
    pub(crate) const fn is_started(&self) -> bool {
        self.is_started
    }

    /// It is under way on what it was pressed on: another edit or song cancels it.
    pub(crate) fn is_live(&self, shown: PressedSong) -> bool {
        self.is_started && self.pressed_on == shown
    }

    /// The pointer now at `(x, y)` (`is_fine`: Shift held); whether it is a drag.
    pub(crate) fn follow(&mut self, (x, y): (i32, i32), is_fine: bool) -> bool {
        (self.pointer, self.is_fine) = ((x, y), is_fine);
        self.is_started |= is_drag_start(self.press, x, y);
        self.is_started
    }

    /// A clip or its end is held: it may go past the end of the song.
    pub(crate) const fn is_on_clip(&self) -> bool {
        matches!(self.source, DragSource::Clip { .. } | DragSource::ClipEnd(_))
    }

    /// The clip moved and by how many measures, `first` the first one shown.
    pub(crate) fn clip_shift(&self, song: &Song, layout: &SongLayout, first: u32) -> Option<(usize, i64)> {
        let DragSource::Clip { clip, grab } = self.source else { return None };
        let from = song.clips.get(clip)?.start_measure;
        let under = layout.measure_at(self.pointer.0, first);
        Some((clip, i64::from(under.saturating_sub(grab)) - i64::from(from)))
    }

    /// The clip whose right edge is dragged and the length it would take:
    /// whole repeats of its pattern, with Shift whole beats, one at least,
    /// the nearest to the pointer.
    pub(crate) fn resized_clip(
        &self,
        song: &Song,
        library: &Library,
        layout: &SongLayout,
        first: u32,
    ) -> Option<(usize, f64)> {
        let DragSource::ClipEnd(index) = self.source else { return None };
        let clip = song.clips.get(index)?;
        let unit = if self.is_fine {
            measures_for_pattern(1)
        } else {
            library.pattern(&clip.pattern_id).map_or(1.0, |p| measures_for_pattern(p.beat_count()))
        };
        let under = layout.measure_under(self.pointer.0, first) - f64::from(clip.start_measure);
        Some((index, (under / unit).round().max(1.0) * unit))
    }

    /// The clip whose hill is held and the energy it would take.
    pub(crate) fn pulled_hill(&self, song: &Song, library: &Library, layout: &SongLayout) -> Option<(usize, f64)> {
        let DragSource::Hill(clip) = self.source else { return None };
        let up = self.press.1 - self.pointer.1;
        let energy = layout.pulled_energy(&library.patterns, song.clips.get(clip)?, up)?;
        Some((clip, energy))
    }

    /// The row dragged and the one it would take among the first
    /// `movable_count`, `first_row` the first one shown.
    pub(crate) fn row_drop(
        &self,
        layout: &SongLayout,
        first_row: usize,
        movable_count: usize,
    ) -> Option<(usize, usize)> {
        let DragSource::Row(from) = self.source else { return None };
        Some((from, layout.drop_row(self.pointer.1, first_row).min(movable_count.saturating_sub(1))))
    }

    /// The lasso: the row and measure it was pressed on and those the pointer
    /// is on, in a song of `row_count` rows scrolled to `scroll` (first
    /// measure, first row).
    pub(crate) fn lasso(&self, layout: &SongLayout, scroll: (u32, usize), row_count: usize) -> Option<LassoArea> {
        let DragSource::Lasso { row, measure } = self.source else { return None };
        let last_row = row_count.checked_sub(1)?;
        let to = (layout.drop_row(self.pointer.1, scroll.1).min(last_row), layout.measure_at(self.pointer.0, scroll.0));
        Some(((row, measure), to))
    }
}

/// Two corners of a lasso, each a row and a measure.
pub(crate) type LassoArea = ((usize, u32), (usize, u32));

/// Empty measures shown past the end of a song of `length` measures, to add
/// clips on, `visible` of them fitting: the rest of the page of a short song,
/// [`TAIL_MEASURES`] after a long one, a whole page while a clip is held.
pub(crate) fn room_after(length: u32, visible: u32, is_clip_held: bool) -> u32 {
    if is_clip_held { visible.max(TAIL_MEASURES) } else { TAIL_MEASURES.max(visible.saturating_sub(length)) }
}
