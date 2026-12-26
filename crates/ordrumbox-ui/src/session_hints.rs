//! The help line at the bottom of the window, as the pointer moves: what a
//! click, a drag and a right-click do on what is under it (a clip, a step,
//! a lane, a knob…); elsewhere, the keys of the view open.

use super::Session;
use crate::panel::scroll_thumb::BarSpot;
use crate::panel::{self, ChordControl, Id, Kind};
use crate::piano_roll::RollSpot;
use crate::scale::Scale;
use crate::song_view::SongSpot;
use crate::view::Spot;

/// What the mouse does on a beat scroll bar (the grid's, the piano roll's): its handles, the rest.
const ZOOM_HINT: &str = "ZOOM   drag: show more or fewer beats   Ctrl+wheel: zoom around the pointer";
const BEATS_HINT: &str = "BEATS   drag: scroll   Shift+wheel: scroll   drag an end of the thumb: zoom";
/// What the mouse does on the bars of the lane under the grid or the piano roll.
const LANE_HINT: &str = "LANE   click or drag: set the note's setting (its height)   right-click: reset, height";
const LANE_EDGE_HINT: &str = "LANE   drag: taller or shorter   right-click a bar: reset, height";

/// What the mouse and the keys do on the wheel of chords.
const WHEEL_HINT: &str =
    "CHORDS   click, arrows: hear one   drag: onto a step   double-click, Enter: add at the cursor";

/// What the mouse does on `spot`, in the song panel.
const fn song_hint(spot: SongSpot) -> &'static str {
    match spot {
        SongSpot::Ruler(_) => {
            "RULER   click: cursor   drag: loop   Shift+click: loop from the cursor   right-click: loop, measures"
        }
        SongSpot::Hill(_) => {
            "HILL   drag: up plays its clip wilder, down calmer   click: select the clip   right-click: energies, as written"
        }
        SongSpot::LoopEnd(_) => {
            "LOOP   drag: move this end   right-click: on or off, remove, repeat or delete its measures"
        }
        SongSpot::Clip(_) => {
            "CLIP   click: select (Shift: more)   double-click: its pattern   drag, Alt+arrows: move   right-click: menu"
        }
        SongSpot::RowSwitch(..) => "M / S   click: mute or solo this row of the song",
        SongSpot::RowName(_) => "ROW   click: show its pattern   drag: move the row   right-click: add, move, delete",
        SongSpot::Cell { .. } => {
            "SONG   double-click: add the row's pattern   drag: select clips (Shift: more)   right-click: menu"
        }
        SongSpot::ClipEnd(_) => "CLIP END   drag: repeat the pattern for longer or shorter   Shift: by beats",
        SongSpot::ScrollBar(_) => "SCROLL   click or drag: the thumb centred on the pointer",
        SongSpot::ZoomHandle(_) => "ZOOM   drag: show more or fewer measures   Ctrl+wheel: zoom around the pointer",
        SongSpot::AddPattern => "click: add a pattern to the song (a style, then its pattern)",
        SongSpot::AddAutomation => "click: add an automation lane (an instrument, then its control)",
        SongSpot::LaneName(_) => "LANE   click or right-click: bypass, move up or down, taller, shorter, clear, delete",
        SongSpot::LaneBadge(_) => "OFF   click: play this lane again (a control took it back)",
        SongSpot::LaneEdge(_) => "LANE   drag: one to four rows tall   right-click: lane menu",
        SongSpot::LaneStep { .. } => {
            "LANE   drag: draw (height: level)   right-click: type a value   right-drag: erase   Shift: steps"
        }
    }
}

/// What the badge of a lane bypassed (not taken back) does.
const BYPASSED_HINT: &str = "BYP   click: play this lane again (it was bypassed)";

/// What the mouse does on `spot`, in the grid.
const fn grid_hint(spot: Spot) -> &'static str {
    match spot {
        Spot::Mute(_) => "MUTE   click: mute the track   M: the cursor's track   right-click: track menu",
        Spot::Solo(_) => "SOLO   click: solo the track   S: the cursor's track   right-click: track menu",
        Spot::Auto(_) => "EVOLVE   click: the track in Evolve (a new line every loop)   right-click: track menu",
        Spot::Lock(_) => "LOCK   click: lock the track (nothing changes its notes)   right-click: track menu",
        Spot::Name(_) => {
            "TRACK   click: edit it   double-click: piano roll   drag: move the row   right-click: rename, copy, delete..."
        }
        Spot::Row(_) => "TRACK   click: select the track   right-click: rename, copy, delete...",
        Spot::Cell { .. } => {
            "STEP   click: add / select   double-click: delete   drag: move the note, or draw a zone   right-click: menu"
        }
        Spot::AddTrack => "click: add a track (a category, then its instrument)",
    }
}

/// What the mouse does on a panel control of `kind`, if it says more than the view's keys.
const fn control_hint(kind: &Kind) -> Option<&'static str> {
    match kind {
        Kind::Value { .. } => Some(
            "drag or wheel: change (Shift: finely)   double-click: default   right-click: type a value, copy, paste",
        ),
        Kind::Select { .. } | Kind::Screen { .. } => Some("click: open the list   wheel or arrows: the next one"),
        Kind::Spin { .. } => Some(
            "click the arrows, wheel or arrow keys: the next one   drag the screen: step (Shift: finely)   click it: open the list",
        ),
        Kind::TwoState { .. } => Some("click: pick a side   wheel, arrows or Enter: the other one"),
        _ => None,
    }
}

impl Session {
    /// What the help line says for the pointer at `(x, y)`; `None`: the view's keys.
    fn hint_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<&'static str> {
        if self.overlay_open() || self.chrome.widgets.dropdown().is_some() || self.chrome.menu.is_some() {
            return None;
        }
        let layout = self.panel_layout(size.0, size.1, size.2);
        if let Some(item) = panel::item_at(&layout.items, x, y) {
            let is_wheel = item.id == Some(Id::Chord(ChordControl::Wheel));
            return if is_wheel { Some(WHEEL_HINT) } else { control_hint(&item.kind) };
        }
        if self.is_song_view_open() {
            let spot = self.song_spot_at(size, x, y)?;
            return Some(match spot {
                SongSpot::LaneBadge(lane) if !self.taken_back_lanes().get(lane).is_some_and(|&taken| taken) => {
                    BYPASSED_HINT
                }
                _ => song_hint(spot),
            });
        }
        if self.piano_roll_open() {
            let layout = self.roll_layout(size);
            return match layout.spot_at(&self.roll_view(&layout)?, x, y)? {
                RollSpot::ScrollBar(Some(_)) => Some(ZOOM_HINT),
                RollSpot::ScrollBar(None) => Some(BEATS_HINT),
                RollSpot::LaneEdge => Some(LANE_EDGE_HINT),
                RollSpot::Lane(_) => Some(LANE_HINT),
                _ => None,
            };
        }
        if self.is_stage_open() {
            return self.stage_hint_at(size, x, y);
        }
        if self.is_jam_open() {
            return self.jam_hint_at(size, x, y);
        }
        if let Some(spot) = self.grid_layout(size).and_then(|layout| layout.bar_at(x, y)) {
            return Some(match spot {
                BarSpot::Zoom(_) => ZOOM_HINT,
                BarSpot::Scroll => BEATS_HINT,
            });
        }
        self.grid_spot_at(size, x, y).map(grid_hint)
    }

    /// The pointer at `(x, y)`: the help line follows it; whether it changed.
    pub fn hint_hover(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let hint = self.hint_at(size, x, y);
        let changed = hint != self.chrome.hint;
        self.chrome.hint = hint;
        changed
    }

    /// What the help line says now; `None`: the view's keys.
    pub(super) fn hint(&self) -> Option<&'static str> {
        self.chrome.hint
    }
}

#[cfg(test)]
mod tests {
    use super::super::session_song::tests::{find_spot, session};
    use crate::song_view::SongSpot;
    use crate::test_support::SIZE;

    #[test]
    fn the_help_line_follows_the_pointer() {
        let mut s = session();
        let (x, y) = find_spot(&s, |spot| matches!(spot, SongSpot::Clip(_)));
        assert!(s.hint_hover(SIZE, x, y));
        assert!(s.hint().is_some_and(|hint| hint.starts_with("CLIP")), "{:?}", s.hint());
        assert!(!s.hint_hover(SIZE, x, y), "the same: nothing to redraw");
        let (x, y) = find_spot(&s, |spot| matches!(spot, SongSpot::Ruler(_)));
        s.hint_hover(SIZE, x, y);
        assert!(s.hint().is_some_and(|hint| hint.starts_with("RULER")));
        // A click on the bar centres the thumb there (`song_bar_to`), not a page.
        let (x, y) = find_spot(&s, |spot| matches!(spot, SongSpot::ScrollBar(_)));
        s.hint_hover(SIZE, x, y);
        assert!(s.hint().is_some_and(|hint| hint.contains("centred on the pointer")), "{:?}", s.hint());
        // Off everything: the view's keys again.
        assert!(s.hint_hover(SIZE, 0, SIZE.1 - 1));
        assert_eq!(s.hint(), None);
    }
}
