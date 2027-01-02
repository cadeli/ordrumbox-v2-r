//! What the mouse holds on the song's scroll bars: a thumb, or an end of the
//! measures' thumb, which zooms.

use crate::edge::Edge;
use crate::panel::scroll_thumb::Axis;
use crate::song_view::SongLayout;

/// What the mouse holds on the song's scroll bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BarDrag {
    /// A bar's thumb, centred on the pointer.
    Scroll(Axis),
    /// An end of the measures' thumb.
    Zoom(ZoomDrag),
}

/// An end of the measures' thumb held: the other end stays on measure
/// `fixed`; the track spans `span` measures while it is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ZoomDrag {
    edge: Edge,
    fixed: u32,
    span: u32,
}

impl ZoomDrag {
    /// The end `edge` pressed: `shown` measures from `first`, of `total`.
    pub(crate) fn new(edge: Edge, first: u32, shown: u32, total: u32) -> Self {
        let fixed = match edge {
            Edge::Start => first + shown,
            Edge::End => first,
        };
        Self { edge, fixed, span: total.max(shown) }
    }

    /// The measures from the other end to `x`, which are to fill the view.
    pub(crate) fn measures_to(self, layout: &SongLayout, x: i32) -> f64 {
        let at = layout.track_measure(x, self.span).max(0.0);
        match self.edge {
            Edge::Start => f64::from(self.fixed) - at,
            Edge::End => at - f64::from(self.fixed),
        }
    }

    /// The first measure shown once `visible` of them fit.
    pub(crate) fn first_measure(self, visible: u32) -> u32 {
        match self.edge {
            Edge::Start => self.fixed.saturating_sub(visible),
            Edge::End => self.fixed,
        }
    }
}
