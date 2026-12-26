use super::*;
use crate::view::{Shown, min_window_size};

/// JAM in the smallest window at `scale`.
fn smallest(scale: Scale, track_count: usize) -> (JamLayout, (i32, i32)) {
    let size = min_window_size(scale, Shown::grid_alone());
    // From silence to full volume, one after the other.
    let volumes: Vec<f64> = (0..track_count).map(|t| (t % 5) as f64 / 4.0).collect();
    (JamLayout::new(size, scale, 1, &volumes), size)
}

fn rects(layout: &JamLayout) -> Vec<Rect> {
    let strip = layout.strip;
    let mut rects = vec![
        strip.switch,
        strip.places,
        strip.evolve,
        strip.variation_plate,
        strip.learn,
        layout.bubble,
        layout.stutter_label,
        layout.surface.area,
    ];
    rects.extend(layout.pads.iter().chain(&layout.stutters).chain(&layout.characters));
    rects
}

#[test]
fn nothing_overlaps_nor_leaves_the_smallest_window_at_any_scale() {
    for scale in (4..=Scale::MAX.quarters()).map(Scale::from_quarters) {
        for track_count in [0, 1, 7, 16, 24] {
            let (layout, (width, height)) = smallest(scale, track_count);
            let rects = rects(&layout);
            for (i, a) in rects.iter().enumerate() {
                assert!(a.x >= 0 && a.right() <= width && a.bottom() <= height && a.w > 0 && a.h > 0, "{i} {a:?}");
                for (j, b) in rects.iter().enumerate().skip(i + 1) {
                    let is_apart = a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                    assert!(is_apart, "{i} {a:?} on {j} {b:?} at {scale:?}, {track_count} tracks");
                }
            }
            assert!(layout.scene.y >= body_top(scale), "under the header");
        }
    }
}

#[test]
fn a_pad_per_trigger() {
    for trigger in Trigger::ALL {
        assert_eq!(PADS.iter().filter(|&&pad| pad == trigger).count(), 1, "{trigger:?}");
    }
}

#[test]
fn the_surface_gives_back_the_point_pressed_and_stops_at_its_edges() {
    let (layout, _) = smallest(Scale::ONE, 4);
    let surface = layout.surface;
    let (x, y) = surface.point((0.25, 0.75));
    let (filter, echo) = surface.value_at((x.round() as i32, y.round() as i32));
    assert!((filter - 0.25).abs() < 0.01 && (echo - 0.75).abs() < 0.02, "{filter} {echo}");
    assert_eq!(surface.value_at((-100, 10_000)), (0.0, 0.0));
    assert_eq!(surface.value_at((10_000, -100)), (1.0, 1.0));
}
