use super::*;
use crate::frame;
use crate::jam_view::JamLayout;
use crate::view::{Body, Shown, min_window_size};

const AREA: Rect = Rect::new(16, 100, 760, 560);
const GRIPS: [Grip; 3] = [Grip::Body, Grip::Halo, Grip::Ghost];

fn player(pan: f64, volume: f64) -> Player {
    Player { pan, volume, echo: 0.3, reverb: 0.6 }
}

fn layout(count: usize) -> StageLayout {
    let ground = StageGround { area: AREA, has_list: true, has_pads: false };
    StageLayout::new(ground, (count, 0), Scale::ONE)
}

fn whole((x, y): (f64, f64)) -> (i32, i32) {
    (x.round() as i32, y.round() as i32)
}

#[test]
fn a_grip_put_where_it_is_changes_nothing() {
    let layout = layout(8);
    for pan in [-1.0, -0.4, 0.0, 0.25, 1.0] {
        for volume in [0.0, 0.18, 0.5, 1.0] {
            let player = player(pan, volume);
            for grip in GRIPS {
                assert_eq!(layout.moved(player, grip, layout.grip(player, grip)), player, "{grip:?}");
            }
        }
    }
}

#[test]
fn a_player_goes_right_with_its_pan_and_nearer_with_its_volume() {
    let layout = layout(8);
    let at = |pan, volume| layout.place(player(pan, volume));
    assert!(at(0.5, 0.5).center.0 > at(-0.5, 0.5).center.0);
    assert!(at(0.0, 0.9).center.1 > at(0.0, 0.1).center.1);
    assert!(at(0.0, 0.9).radius > at(0.0, 0.1).radius, "bigger, nearer");
    let far = layout.moved(player(0.0, 0.5), Grip::Body, (-5000.0, 5000.0));
    assert_eq!((far.pan, far.volume), (-1.0, 1.0), "held on the stage");
    let shut = layout.moved(player(0.0, 0.5), Grip::Halo, (0.0, 5000.0));
    assert_eq!((shut.reverb, shut.echo), (0.0, 0.3), "a halo pushed in: no reverb, the echo as it was");
}

#[test]
fn a_player_and_all_it_has_stay_on_the_stage() {
    for count in [0, 1, 8, 40] {
        let layout = layout(count);
        let stage = layout.stage;
        for (pan, volume) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0), (0.0, 0.0), (0.0, 1.0)] {
            let player = Player { pan, volume, echo: 1.0, reverb: 1.0 };
            let (x, y) = layout.place(player).center;
            let halo = layout.halo(player);
            assert!(x - halo >= f64::from(stage.x) && x + halo <= f64::from(stage.right()), "{count} at {pan}");
            assert!(y - halo >= f64::from(stage.y) && y + halo <= f64::from(stage.bottom()), "{count} at {volume}");
            let ghost = layout.grip(player, Grip::Ghost).0;
            assert!((f64::from(stage.x)..f64::from(stage.right())).contains(&ghost), "{count}: {ghost}");
        }
    }
}

#[test]
fn the_focused_player_is_taken_before_those_it_stands_with() {
    let layout = layout(3);
    let players = [player(0.0, 0.5), player(0.0, 0.5), player(0.1, 0.6)];
    let at = whole(layout.place(players[0]).center);
    let body = |t| Some(StageSpot::Player(t, Grip::Body));
    assert_eq!(layout.spot_at(&players, Some(0), at), body(0));
    assert_eq!(layout.spot_at(&players, Some(1), at), body(1));
    let halo = whole(layout.grip(players[0], Grip::Halo));
    assert_eq!(layout.spot_at(&players, Some(0), halo), Some(StageSpot::Player(0, Grip::Halo)));
    assert_ne!(layout.spot_at(&players, None, halo), Some(StageSpot::Player(0, Grip::Halo)), "no grips shown");
    let dj = layout.musician();
    assert_eq!(layout.spot_at(&players, None, (dj.x + dj.w / 2, dj.y + dj.h / 4)), Some(StageSpot::Musician));
    let line = layout.list().unwrap().row(2).unwrap();
    assert_eq!(layout.spot_at(&players, None, (line.x + 4, line.y + 4)), Some(StageSpot::Line(2)));
}

#[test]
fn the_sends_of_the_list_stay_in_their_line() {
    let layout = layout(8);
    let players = vec![player(0.0, 0.5); 8];
    let items = layout.items(&players, &[]);
    assert_eq!(items.len(), 8 * 4, "two switches and two sends each");
    for (i, item) in items.iter().enumerate() {
        let row = layout.list().unwrap().row(i / 4).unwrap();
        assert!(row.contains(item.rect.x, item.rect.y) && item.rect.right() <= row.right(), "{:?}", item.id);
        assert!(items[i + 1..].iter().all(|other| !other.rect.contains(item.rect.x, item.rect.y)));
    }
}

/// The stage in the smallest window at `scale`: the editors folded, alone or over the pads.
fn smallest(scale: Scale, has_pads: bool, has_list: bool) -> StageLayout {
    let (width, height) = min_window_size(scale, Shown::grid_alone());
    let (left, top) = (frame::margin(scale), frame::body_top(scale));
    let body = Body::new(width, height, scale, 0, 1, false);
    let alone = Rect::new(left, top, body.main_w - 2 * left, body.main_bottom - top);
    let area = if has_pads { JamLayout::new((width, height), scale, 1).scene } else { alone };
    StageLayout::new(StageGround { area, has_list, has_pads }, (16, 0), scale)
}

#[test]
fn the_strip_overlaps_nothing_in_the_smallest_window() {
    for scale in (4..=Scale::MAX.quarters()).map(Scale::from_quarters) {
        for (has_pads, has_list) in [(false, false), (false, true), (true, false), (true, true)] {
            let layout = smallest(scale, has_pads, has_list);
            let strip = layout.strip;
            let mut rects = vec![strip.pads, strip.list, strip.binaural, strip.learn, layout.musician()];
            if let Some(live) = strip.live {
                rects.extend([live.places, live.evolve, live.variation_plate]);
                assert!(rects.iter().skip(5).all(|b| b.right() <= live.bubble.x || live.bubble.right() <= b.x));
            }
            for (i, a) in rects.iter().enumerate() {
                assert!(layout.stage.contains_rect(*a), "{i} {a:?} in {:?}", layout.stage);
                let is_apart =
                    |b: &Rect| a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                let clash = rects[i + 1..].iter().position(|b| !is_apart(b));
                assert_eq!(clash, None, "{i} at {scale:?}, pads {has_pads}, list {has_list}: {rects:?}");
            }
            for pan in [-1.0, 0.0, 1.0] {
                let quiet = layout.player_box(player(pan, 0.0));
                assert!(quiet.y >= strip.pads.bottom(), "the quietest stand under it");
                for volume in [0.0, 1.0] {
                    let plate = layout.plate(player(pan, volume), "A LONG INSTRUMENT NAME");
                    assert!(layout.stage.contains_rect(plate), "{plate:?} in {:?} at {scale:?}", layout.stage);
                }
            }
        }
    }
}
