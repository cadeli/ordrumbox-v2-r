//! The thumb of a scroll bar: where it sits for the rows shown, which first
//! row a pointer puts it on, how it is drawn beside a list, and the pointer's
//! shape over any of the UI's bars.

use crate::canvas::Canvas;
use crate::edge::Edge;
use crate::panel::Rect;
use crate::scale::Scale;
use crate::theme;
use crate::ui_input::PointerShape;

/// One of the two directions the UI scrolls in, or an arrow points along:
/// across (a song's measures) or down (its rows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// The part of `(x, y)` along this axis.
    #[must_use]
    pub const fn along(self, (x, y): (i32, i32)) -> i32 {
        match self {
            Self::Horizontal => x,
            Self::Vertical => y,
        }
    }
}

/// The shortest thumb of a list's scroll bar, in scale units: the song
/// panel's, a drop-down list's, the grid's rows', the kit table's.
pub const MIN_THUMB: i32 = 12;

/// Width of a zoom handle at an end of a thumb, in scale units.
pub const ZOOM_HANDLE: i32 = 6;

/// The pointer's shape while a bar's thumb is held: the closed hand.
pub const HELD_SHAPE: PointerShape = PointerShape::Grabbing;

/// What of a scroll bar with zoom handles is under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarSpot {
    /// Its track or the middle of its thumb: a drag scrolls.
    Scroll,
    /// A zoom handle: a drag zooms.
    Zoom(Edge),
}

/// What of a scroll bar is at `x`, its thumb `thumb` with handles `handle` pixels wide ([`handle_at`]).
#[must_use]
pub fn bar_spot(x: i32, thumb: (i32, i32), handle: i32) -> BarSpot {
    handle_at(x, thumb, handle).map_or(BarSpot::Scroll, BarSpot::Zoom)
}

/// The zoom handle at `x` of the thumb `(start, len)`, `handle` pixels wide,
/// if any. A thumb too short for two handles and a middle keeps only its end handle.
#[must_use]
pub fn handle_at(x: i32, (start, len): (i32, i32), handle: i32) -> Option<Edge> {
    if !(start..start + len).contains(&x) {
        return None;
    }
    if x >= start + len - handle {
        Some(Edge::End)
    } else if x < start + handle && len >= 3 * handle {
        Some(Edge::Start)
    } else {
        None
    }
}

/// Where the handles of the thumb `(start, len)` are along it, and how wide
/// (`None`: the start's, left out), `handle` pixels at most.
#[must_use]
pub fn handle_spans((start, len): (i32, i32), handle: i32) -> (Option<(i32, i32)>, (i32, i32)) {
    let start_handle = (len >= 3 * handle).then_some((start, handle));
    (start_handle, (start + len - handle.min(len), handle.min(len)))
}

/// Paint the handles of the horizontal bar `bar`'s thumb `(start, len)`: each
/// a lighter end with a grip line.
pub fn draw_handles(canvas: &mut Canvas, bar: Rect, thumb: (i32, i32), scale: Scale) {
    let (start_handle, end_handle) = handle_spans(thumb, ZOOM_HANDLE * scale);
    for (x, w) in start_handle.into_iter().chain([end_handle]) {
        canvas.fill_rect(x, bar.y + scale.px(), w, bar.h - 2 * scale.px(), theme::text());
        canvas.fill_rect(x + w / 2 - scale.px() / 2, bar.y + 4 * scale, scale.px(), bar.h - 8 * scale, theme::muted());
    }
}

/// Start and length of the thumb on a track `(start, len)`: `shown` rows of
/// `total` from `first`, no shorter than `min_thumb`.
#[must_use]
pub fn thumb((start, len): (i32, i32), first: usize, shown: usize, total: usize, min_thumb: i32) -> (i32, i32) {
    let (shown, total) = (wide(shown), wide(total.max(shown).max(1)));
    let thumb = pixels(i64::from(len) * shown / total).max(min_thumb).min(len);
    let free = i64::from(len - thumb);
    let room = (total - shown).max(1);
    (start + pixels(free * wide(first) / room), thumb)
}

/// The first row that puts the thumb centred on `pos`, along a track `(start, len)`.
#[must_use]
pub fn first_at(track: (i32, i32), pos: i32, shown: usize, total: usize, min_thumb: i32) -> usize {
    let last = total.saturating_sub(shown);
    let (start, len) = track;
    let (_, thumb) = self::thumb(track, 0, shown, total, min_thumb);
    let free = i64::from((len - thumb).max(1));
    let along = i64::from((pos - start - thumb / 2).clamp(0, len - thumb));
    usize::try_from((along * wide(last) + free / 2) / free).map_or(last, |first| first.min(last))
}

/// A count of rows as a wide number, for the products above.
fn wide(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// A distance along a track, in pixels (the most there are past them).
fn pixels(distance: i64) -> i32 {
    i32::try_from(distance).unwrap_or(i32::MAX)
}

/// The pointer `along` a bar whose thumb is `(start, len)` along it: the
/// open hand on the thumb (a drag scrolls), else the arrow (a click jumps).
#[must_use]
pub fn hover_shape((start, len): (i32, i32), along: i32) -> PointerShape {
    if (start..start + len).contains(&along) { PointerShape::Grab } else { PointerShape::Arrow }
}

/// Paint the horizontal bar `bar` with its thumb `(start, len)` across it.
pub fn draw_across(canvas: &mut Canvas, bar: Rect, (start, len): (i32, i32), scale: Scale) {
    canvas.fill_rect(bar.x, bar.y, bar.w, bar.h, theme::cell());
    canvas.fill_rect(start, bar.y + scale.px(), len, bar.h - 2 * scale.px(), theme::muted());
}

/// Paint the vertical bar `bar` with its thumb `(start, len)` along it.
pub fn draw(canvas: &mut Canvas, bar: Rect, (start, len): (i32, i32), scale: Scale) {
    canvas.fill_rect(bar.x, bar.y, bar.w, bar.h, theme::cell());
    canvas.fill_rect(bar.x + scale.px(), start, bar.w - 2 * scale.px(), len, theme::muted());
}
