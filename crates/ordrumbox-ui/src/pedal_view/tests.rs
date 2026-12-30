use super::*;
use crate::frame::MIN_STATUS_LINES;
use crate::view::{Body, Shown, min_window_size};

/// The pedals of `track_count` tracks in the smallest window of `scale`.
fn smallest(scale: Scale, track_count: usize) -> (PedalLayout, Rect) {
    let (w, h) = min_window_size(scale, Shown { track_editor: false, grid: false, note_editor: false });
    let body = Body::new(w, h, scale, 0, MIN_STATUS_LINES, false);
    let (left, top) = (crate::frame::margin(scale), crate::frame::body_top(scale));
    let area = Rect::new(left, top, w - 2 * left, body.main_bottom - top);
    (PedalLayout::new(area, track_count, scale), area)
}

fn is_in(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x && inner.y >= outer.y && inner.right() <= outer.right() && inner.bottom() <= outer.bottom()
}

#[test]
fn everything_has_its_room_in_the_smallest_window() {
    for scale in [Scale::ONE, Scale::from_quarters(5), Scale::from_quarters(8)] {
        for track_count in [0, 1, 10, 40] {
            let (layout, area) = smallest(scale, track_count);
            assert!(layout.tracks.iter().all(|&r| is_in(r, area) && r.w > 0), "{track_count} tracks");
            assert!(is_in(layout.board, layout.floor) && is_in(layout.speaker, layout.floor));
            assert!(layout.tanks.iter().all(|tank| tank.plate.bottom() < layout.board.y));
            for pedal in &layout.pedals {
                assert!(is_in(pedal.body, layout.board));
                assert!(pedal.knobs.bottom() <= pedal.face.y && pedal.face.h >= 40 * scale, "{pedal:?}");
                assert!(pedal.screen.bottom() <= pedal.switch.y && is_in(pedal.switch, pedal.body));
            }
            let is_apart = |pair: &[Pedal]| pair[0].body.right() < pair[1].body.x;
            assert!(layout.pedals.windows(2).all(is_apart));
            assert!(layout.speaker.x > layout.board.right() && layout.plate.right() < layout.board.x);
            assert!(layout.plate.bottom() < layout.solo.y && is_in(layout.solo, layout.floor));
        }
    }
}
