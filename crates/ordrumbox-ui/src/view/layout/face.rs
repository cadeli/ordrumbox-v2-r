//! Where the character of a row sits: over its volume slider, in the room
//! the slider leaves.

use super::Layout;
use crate::panel::Rect;

/// The room the slider's handle takes over its centre, per scale unit.
const HANDLE_REACH: i32 = 5;
/// The smallest and the tallest a face gets, per scale unit.
const MIN_FACE: i32 = 7;
const MAX_FACE: i32 = 24;

impl Layout {
    /// The square of the character of row `track`, centred over its volume
    /// slider; none in a row too short for it.
    #[must_use]
    pub fn face_rect(&self, track: usize) -> Option<Rect> {
        let s = self.scale;
        let slider = self.volume_rect(track);
        let top = self.row_top(track);
        let foot = slider.y + slider.h / 2 - HANDLE_REACH * s;
        let side = (foot - top).min(MAX_FACE * s);
        (side >= MIN_FACE * s).then(|| Rect::new(slider.x + (slider.w - side) / 2, foot - side, side, side))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::Scale;
    use crate::view::BeatWindow;
    use ordrumbox_core::{Pattern, Track};

    #[test]
    fn a_face_stays_in_its_row_over_the_slider_and_a_short_row_has_none() {
        let layout = |track_count: usize| {
            let tracks = (0..track_count).map(|_| Track::new("KICK", 4, 4)).collect();
            let pattern = Pattern { tracks, ..Pattern::default() };
            Layout::new(1100, 800, Scale::ONE, &pattern, 0, BeatWindow::default(), None)
        };
        let tall = layout(6);
        for track in 0..6 {
            let (face, slider) = (tall.face_rect(track).unwrap(), tall.volume_rect(track));
            assert!(face.y >= tall.row_top(track) && face.bottom() < slider.y + slider.h / 2);
            assert!(face.x >= slider.x && face.right() <= slider.right());
        }
        assert_eq!(layout(40).face_rect(0), None);
    }
}
