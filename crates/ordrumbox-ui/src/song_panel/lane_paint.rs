//! An automation lane held by the mouse: a zone painted on its steps, its
//! bottom edge pulled, or the right button pressed on it and not dragged yet.

use ordrumbox_core::automation::{AutomationKind, AutomationLane, AutomationStroke, switch_value};

use crate::gesture::is_drag_start;
use crate::song_view::{SongLayout, level_at_y};
use crate::ui_input::Button;

/// An automation lane's bottom edge held: the lane, and the undo key of the
/// whole drag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LaneResize {
    pub(crate) lane: usize,
    pub(crate) undo_key: String,
}

/// A level lane pressed with the right button, not dragged yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LanePress {
    pub(crate) lane: usize,
    pub(crate) step: u32,
    pub(crate) at: (i32, i32),
}

impl LanePress {
    /// The pointer at `(x, y)` makes it a drag.
    pub(crate) fn is_dragged_to(&self, (x, y): (i32, i32)) -> bool {
        is_drag_start(self.at, x, y)
    }
}

/// Where a lane is pressed: its band `(top, height)` on screen, the layout it
/// is drawn with, and the steps of its song.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LaneGround<'a> {
    pub(crate) layout: &'a SongLayout,
    pub(crate) band: (i32, i32),
    pub(crate) step_count: u32,
}

/// A press on a lane's step, which a drag turns into a painted zone.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LanePaint {
    lane: usize,
    /// The step pressed and the one the pointer is on.
    from: u32,
    to: u32,
    /// The steps the zone is made of at the zoom pressed (a measure's, a
    /// beat's or one), and whether Shift makes them one.
    snap: u32,
    is_fine: bool,
    /// What the zone is painted with.
    brush: Brush,
    /// The lane as pressed: each move paints it anew.
    base: AutomationLane,
    /// The undo key of this press's edits.
    undo_key: String,
}

/// What a press on a lane paints.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Brush {
    /// One value: a switch's (off when the pressed step was on, else on), or
    /// `None` (erased) with the right button.
    Fill(Option<f64>),
    /// A level's lane: a line from the level pressed to the pointer's, over
    /// the lane's band `(top, height)`.
    Line { band: (i32, i32), from: f64, to: f64 },
    /// A level's segment grabbed on its line: steps `zone`, at `level` when
    /// pressed at `grab_y`, moved up or down as one with the pointer at `y`.
    Segment { band: (i32, i32), zone: (u32, u32), level: f64, grab_y: i32, y: i32 },
}

impl Brush {
    /// What `button` paints, pressed on `step` of `base` at `y`.
    fn pressed(base: &AutomationLane, (step, y): (u32, i32), button: Button, ground: LaneGround) -> Self {
        let LaneGround { layout, band, step_count } = ground;
        match (button, base.target().kind()) {
            (Button::Right, _) => Self::Fill(None),
            (_, AutomationKind::Switch) => Self::Fill(Some(switch_value(base.is_on_at(step) != Some(true)))),
            (_, AutomationKind::Level) => match base.value_at(step) {
                Some(level) if layout.is_on_level_line(band, level, y) => {
                    Self::Segment { band, zone: base.segment_at(step, step_count), level, grab_y: y, y }
                }
                _ => {
                    let level = level_at_y(band, y);
                    Self::Line { band, from: level, to: level }
                }
            },
        }
    }

    /// The same with the pointer at `y`.
    fn moved_to(self, y: i32) -> Self {
        match self {
            Self::Line { band, from, .. } => Self::Line { band, from, to: level_at_y(band, y) },
            Self::Segment { band, zone, level, grab_y, .. } => Self::Segment { band, zone, level, grab_y, y },
            Self::Fill(_) => self,
        }
    }
}

impl LanePaint {
    /// Lane `lane`, `base` as it is now, pressed with `button` on `step` at
    /// `y`; its edits are one undo step under `undo_key`.
    pub(crate) fn new(
        (lane, base): (usize, AutomationLane),
        (step, y): (u32, i32),
        (button, is_fine): (Button, bool),
        ground: LaneGround,
        undo_key: String,
    ) -> Self {
        let brush = Brush::pressed(&base, (step, y), button, ground);
        Self { lane, from: step, to: step, snap: ground.layout.snap_steps(), is_fine, brush, base, undo_key }
    }

    /// The pointer now on `step`, at `y` (`is_fine`: Shift held); whether that
    /// changes what is painted.
    pub(crate) fn follow(&mut self, (step, y): (u32, i32), is_fine: bool) -> bool {
        let brush = self.brush.moved_to(y);
        if (step, is_fine, brush) == (self.to, self.is_fine, self.brush) {
            return false;
        }
        (self.to, self.is_fine, self.brush) = (step, is_fine, brush);
        true
    }

    /// The lane painted: its index, and as it was when pressed.
    pub(crate) const fn lane(&self) -> (usize, &AutomationLane) {
        (self.lane, &self.base)
    }

    pub(crate) fn undo_key(&self) -> &str {
        &self.undo_key
    }

    /// The steps painted, the first and the last, widened to whole snaps in a
    /// song of `step_count` steps.
    pub(crate) fn zone(&self, step_count: u32) -> (u32, u32) {
        if let Brush::Segment { zone, .. } = self.brush {
            return zone;
        }
        let snap = if self.is_fine { 1 } else { self.snap.max(1) };
        let (first, last) = (self.from.min(self.to), self.from.max(self.to));
        (first / snap * snap, (last / snap * snap + snap - 1).min(step_count - 1))
    }

    /// The stroke it paints now.
    pub(crate) fn stroke(&self) -> AutomationStroke {
        match self.brush {
            Brush::Fill(value) => AutomationStroke::Fill(value),
            Brush::Line { from, to, .. } => AutomationStroke::Line((self.from, from), (self.to, to)),
            Brush::Segment { band: (_, height), level, grab_y, y, .. } => {
                AutomationStroke::Fill(Some(level + f64::from(grab_y - y) / f64::from(height.max(1))))
            }
        }
    }

    /// The step under the pointer, and the value painted there.
    pub(crate) fn painted_value(&self) -> (u32, Option<f64>) {
        (self.to, self.stroke().value_at(self.to))
    }
}
