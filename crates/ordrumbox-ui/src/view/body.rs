//! How the window is split between the main editor, the note editor and the
//! track editor, and the smallest window that holds them.

use super::layout::compact_grid_height;
use crate::editors;
use crate::frame::{body_top, footer_top, margin};
use crate::panel::Rect;
use crate::scale::Scale;

/// The room between the main editor and the note editor under it, per scale unit.
pub(crate) const NOTE_GAP: i32 = 14;

/// The width of the track editor, at scale 1 (half the window at most): the
/// label column and four knob slots, the FX and LFO strips' widest row.
pub const TRACK_EDITOR_WIDTH: i32 = 310;

/// The height the track editor takes at most, at scale 1: the Sound tab (its
/// voice, its sample, the synth cartridge and the front panel's two rows of knobs), under the sample bar (kept
/// even without a sample), with the title bands of its two cards. The note editor is under the grid and the piano roll, not
/// here. A test checks that every tab fits in it.
pub const TRACK_EDITOR_HEIGHT: i32 = 614;

/// The pixels the track editor's rows add up to beyond `TRACK_EDITOR_HEIGHT *
/// scale` at a scale of an odd number of quarters (×1.25, ×1.75…): each row
/// is rounded to the pixel on its own. A test checks every scale up to
/// [`Scale::MAX`].
pub(super) const TRACK_EDITOR_ROUNDING: i32 = 9;

/// The width (at scale 1) the editors under the header are laid out for: the
/// synth editor's cards in five rows, the track editor's tabs. The smallest
/// window is this wide even where the header and the live bar are narrower.
const EDITORS_WIDTH: i32 = 1280;

/// The footer status lines the smallest window leaves room for.
pub(super) const MIN_STATUS_LINES: usize = 1;

/// What the window shows that sets the room the layout needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    /// The track editor down the right edge.
    pub track_editor: bool,
    /// The main editor is the grid (another one keeps the track editor's height).
    pub grid: bool,
    /// The note editor under the grid.
    pub note_editor: bool,
}

impl Shown {
    /// Everything, the tallest state.
    #[must_use]
    pub const fn all() -> Self {
        Self { track_editor: true, grid: true, note_editor: true }
    }

    /// The compact view: the grid alone.
    #[must_use]
    pub const fn grid_alone() -> Self {
        Self { track_editor: false, grid: true, note_editor: false }
    }
}

/// The smallest window, in physical pixels, that the layout fits at `scale`
/// with what `shown` shows: the header's controls across; down, the header,
/// the tallest track editor or the synth editor with every card (or, the
/// grid without the track editor, the grid and its note editor) and a footer
/// of one status line.
pub fn min_window_size(scale: Scale, shown: Shown) -> (i32, i32) {
    let header = super::header::header_controls(0, scale).width(scale);
    let width = header.max(super::live_bar::live_bar(0, 0, scale).width(scale)).max(EDITORS_WIDTH * scale);
    // `Body::new` places the editors' bottom at a fixed distance above the
    // window's bottom edge: at a height of 0 it is minus that distance.
    let below = -Body::new(0, 0, scale, 0, MIN_STATUS_LINES, false).main_bottom;
    let main = if shown.track_editor || !shown.grid {
        let rounding = if scale.quarters() % 2 == 1 { TRACK_EDITOR_ROUNDING } else { 0 };
        (TRACK_EDITOR_HEIGHT * scale + rounding).max(crate::synth_view::MIN_HEIGHT * scale)
    } else {
        let note = if shown.note_editor { editors::note_strip_height(scale) + NOTE_GAP * scale } else { 0 };
        compact_grid_height(scale) + note
    };
    (width, body_top(scale) + main + below)
}

/// How the window is split: one main editor (grid, piano roll, song, synth,
/// mixer or the kit editor) in the top-left, under the grid and the piano
/// roll the note editor, the track editor down the right edge (shown or hidden).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Body {
    /// The main editor's width (the window minus the track editor).
    pub main_w: i32,
    /// The height to hand the main-editor layouts (grid, roll, song, synth,
    /// kit). They place their bottom edge at `footer_top(height, …)`, so this
    /// is the height whose `footer_top` lands just above the editors' bottom
    /// — `height - margin/2` — not the region's literal height.
    pub editor_h: i32,
    /// The real bottom edge (y) shared by the main editor (its note editor
    /// included) and the track editor.
    pub main_bottom: i32,
    /// The note editor, under the main editor and as wide (0 high: none).
    pub note: Rect,
    /// Where the panels' metal ends, on the footer ([`frame::panels_bottom`]).
    pub panels_bottom: i32,
}

impl Body {
    /// The split of a `width` × `height` window at `scale`, `right` pixels
    /// wide on the right for the track editor, with `status_count` footer
    /// lines; `note`: with the note editor under the main editor (the
    /// grid's, the piano roll's).
    pub fn new(width: i32, height: i32, scale: Scale, right: i32, status_count: usize, note: bool) -> Self {
        let margin = margin(scale);
        let main_bottom = footer_top(height, scale, status_count) - margin;
        let main_w = (width - right).max(1);
        // The note editor's card reaches a few pixels around it, as the
        // track editor's do: the room above it keeps them apart.
        let note_h = if note { editors::note_strip_height(scale) } else { 0 };
        let above_note = if note { NOTE_GAP * scale } else { 0 };
        let note_top = main_bottom - note_h;
        Self {
            main_w,
            editor_h: height - margin / 2 - note_h - above_note,
            main_bottom,
            note: Rect::new(margin, note_top, (main_w - 2 * margin).max(1), note_h),
            panels_bottom: crate::frame::panels_bottom(height, scale, status_count),
        }
    }
}
