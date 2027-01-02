use super::*;

/// The region in the smallest window.
const AREA: Rect = Rect::new(8, 40, 760, crate::view::TRACK_EDITOR_HEIGHT);

#[test]
fn the_strips_sit_side_by_side_and_inside_the_region() {
    let layout = MixerLayout::new(AREA, 20, 0, Scale::ONE);
    assert!(layout.fits >= 4, "{}", layout.fits);
    assert_eq!(layout.tracks.len(), layout.fits);
    let backs: Vec<Rect> = layout
        .tracks
        .iter()
        .map(|t| t.back)
        .chain(layout.returns.iter().map(|r| r.back))
        .chain([layout.master.area])
        .collect();
    assert!(backs.windows(2).all(|w| w[0].x + w[0].w <= w[1].x), "no strip over another");
    assert!(backs.iter().all(|b| b.x >= AREA.x && b.right() <= AREA.right() && b.bottom() <= AREA.bottom()));
    // Every fader starts at the same height, and is as tall as the master's.
    let faders: Vec<i32> =
        layout.tracks.iter().map(|t| t.fader.y).chain(layout.returns.iter().map(|r| r.fader.y)).collect();
    assert!(faders.iter().all(|&y| y == faders[0]));
    let heights: Vec<i32> = layout
        .tracks
        .iter()
        .map(|t| t.fader.h)
        .chain(layout.returns.iter().map(|r| r.fader.h))
        .chain([layout.master.fader.h])
        .collect();
    assert!(heights.iter().all(|&h| h == heights[0]), "one height for every fader: {heights:?}");
    // No room left under any fader, the master's in line with the others.
    for area in [AREA, Rect::new(8, 40, 900, 720), Rect::new(8, 40, 900, 721)] {
        let layout = MixerLayout::new(area, 20, 0, Scale::ONE);
        let strip = layout.tracks[0];
        assert_eq!(strip.back.bottom() - value_line(strip.fader, Scale::ONE).bottom(), 4, "{area:?}");
        assert_eq!((layout.master.fader.y, layout.master.fader.h), (strip.fader.y, strip.fader.h));
    }
    assert_eq!(layout.tracks[0].knobs[0].y, layout.returns[0].knobs[0].y);
    for strip in &layout.tracks {
        let [first, .., last] = strip.fx;
        assert!(strip.fx.windows(2).all(|w| w[0].x + w[0].w <= w[1].x && w[0].y == w[1].y), "a row of LEDs");
        assert!(first.x >= strip.back.x && last.right() <= strip.back.right(), "{strip:?}");
        assert!(strip.knobs.iter().all(|k| k.bottom() <= strip.mute.y), "the buttons under the knobs");
        assert!(first.y >= strip.mute.bottom() && first.bottom() < strip.fader.y, "{strip:?}");
    }
    assert_eq!(layout.returns[0].knobs.len(), 4, "time, feedback, tone, to reverb");
    assert_eq!(layout.returns[1].knobs.len(), 3, "size, damping, spring");
    let m = &layout.master;
    let spectrum = layout.spectrum;
    assert!(spectrum.h > 60, "{spectrum:?}");
    assert!(m.fader.h > spectrum.h, "the height is the faders': {m:?}");
    // The graph, inset on all four sides, under every strip and the scroll row.
    let margin = SPECTRUM_MARGIN;
    assert_eq!(spectrum.x, AREA.x + EDGE_MARGIN + margin, "a margin at the left");
    assert_eq!(spectrum.right(), AREA.right() - EDGE_MARGIN - margin, "and at the right");
    assert_eq!(spectrum.bottom(), AREA.bottom() - margin);
    let bar = layout.scroll_bar;
    assert!(backs.iter().all(|b| b.bottom() <= bar.y) && bar.bottom() <= spectrum.y);
    assert_eq!(
        (bar.x, bar.right()),
        (AREA.x + EDGE_MARGIN, layout.returns[0].back.x - SECTION_GAP),
        "under the track strips"
    );
    assert!(m.meter.right() <= m.back.right() && m.fader.y > m.name.bottom(), "{m:?}");
    assert!(backs.iter().all(|b| b.y == AREA.y + EDGE_MARGIN), "a margin over the strips");
    assert_eq!(m.back.right(), AREA.right() - EDGE_MARGIN);
    let cards: Vec<Rect> = m.stages.iter().map(|stage| stage.back).chain([m.back]).collect();
    for (i, card) in cards.iter().enumerate() {
        assert!(card.x >= m.area.x && card.right() <= m.area.right() && card.bottom() <= m.area.bottom(), "{m:?}");
        let is_apart = |other: &Rect| {
            card.right() <= other.x || other.right() <= card.x || card.bottom() <= other.y || other.bottom() <= card.y
        };
        assert!(cards[i + 1..].iter().all(is_apart), "no card over another: {m:?}");
    }
    for (stage, place) in STAGES.iter().zip(&m.stages) {
        assert_eq!(place.knobs.len(), stage.params.len());
        let is_inside = |k: &Rect| {
            k.y >= place.power.bottom() && k.bottom() <= place.back.bottom() && k.right() <= place.back.right()
        };
        assert!(place.knobs.iter().all(is_inside), "{}: {place:?}", stage.title);
        assert!(crate::canvas::text_width(stage.title, Scale::ONE) <= place.name.w, "{} fits", stage.title);
    }
}

#[test]
fn the_returns_and_the_master_keep_their_place_whatever_is_scrolled() {
    let few = MixerLayout::new(AREA, 2, 0, Scale::ONE);
    let many = MixerLayout::new(AREA, 40, 7, Scale::ONE);
    assert_eq!(few.returns, many.returns);
    assert_eq!(few.master, many.master);
    assert_eq!(few.scroll_bar, many.scroll_bar);
    assert!(!few.scrolls() && many.scrolls());
    assert_eq!(many.tracks[0].track, 7);
    assert_eq!(many.tracks[0].back, few.tracks[0].back, "the first strip shown is where the first is");
    // Scrolled past the end: the last strips fill the row.
    let end = MixerLayout::new(AREA, 10, 9, Scale::ONE);
    assert_eq!(end.tracks.last().map(|t| t.track), Some(9));
    assert_eq!(end.tracks.len(), end.fits.min(10));
}

#[test]
fn strips_a_little_narrower_hold_one_track_more() {
    // The mixer of the smallest window with the track editor folded: ten tracks need it.
    let area = Rect { w: 942, ..AREA };
    let nine = MixerLayout::new(area, 9, 0, Scale::ONE);
    let ten = MixerLayout::new(area, 10, 0, Scale::ONE);
    assert_eq!((nine.scrolls(), ten.scrolls()), (false, false));
    assert!(ten.tracks[0].back.w < nine.tracks[0].back.w);
    assert_eq!((nine.returns, nine.master), (ten.returns, ten.master));
    assert!(MixerLayout::new(area, 20, 0, Scale::ONE).scrolls());
}

#[test]
fn a_meter_shows_its_level_on_a_db_scale() {
    assert_eq!(meter_fraction(0.0), 0.0);
    assert_eq!(meter_fraction(1.0), 1.0);
    assert_eq!(meter_fraction(2.0), 1.0);
    assert!((meter_fraction(10f64.powf(-24.0 / 20.0)) - 0.5).abs() < 1e-9);
    assert_eq!(meter_fraction(1e-4), 0.0, "under the floor");
}

#[test]
fn draws_at_any_size() {
    for (w, h) in [(1, 1), (60, 40), (900, 520)] {
        let mut pixels = vec![0; w * h];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        let layout = MixerLayout::new(Rect::new(0, 0, w as i32, h as i32), 12, 3, Scale::ONE);
        let master = MasterView { settings: MasterSettings::default(), level: 0.9, spectrum: &[128; 256] };
        let view = MixerView { colors: &[theme::LIVE; 12], levels: &[0.5; 12], edited: Some(4), master };
        draw(&mut canvas, &view, &layout, Rect::new(0, 0, w as i32, h as i32));
    }
}
