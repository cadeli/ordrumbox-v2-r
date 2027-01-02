use super::*;
use ordrumbox_core::Library;

fn library() -> Library {
    Library::parse(
            r#"{"songs":[{"name":"s","clips":[{"pattern":"b","startMeasure":0,"measureCount":2},
                {"pattern":"a","startMeasure":2,"measureCount":0.75},{"pattern":"b","startMeasure":4,"measureCount":1}]}],
                "patterns":[{"name":"a"},{"name":"b"},{"name":"c"}]}"#,
        )
        .unwrap()
        .0
}

#[test]
fn rows_are_the_patterns_used_then_the_missing_ones() {
    let mut library = library();
    let ids: Vec<_> = rows(&library.songs[0], &library.patterns).into_iter().map(|r| r.id).collect();
    assert_eq!(ids, ["a", "b"]);
    library.patterns.remove(0);
    let rows = rows(&library.songs[0], &library.patterns);
    assert_eq!(rows[1], Row { id: "a".into(), name: "a".into(), orphan: true, repeat_measures: 1.0 });
}

#[test]
fn spots_match_the_drawing() {
    let library = library();
    let rows = rows(&library.songs[0], &library.patterns);
    let view = SongView {
        song: library.songs.first(),
        rows: &rows,
        patterns: &library.patterns,
        cursor: 1.5,
        playing: false,
        scroll: (0, 0),
        dragged_clips: vec![],
        resized_clip: None,
        pulled_hill: None,
        row_drop: None,
        room: 0,
        loop_region: None,
        is_loop_on: false,
        taken_back: vec![],
        selected_clips: vec![],
        hovered: None,
        current_pattern: None,
        lasso: None,
    };
    let layout = SongLayout::new(1100, 680, Scale::ONE, 0, MeasureZoom::default());
    let (mw, rh) = (layout.measure_width(), layout.row_height());
    let in_row = |row: usize| layout.body_top() + row as i32 * rh + rh / 2;
    let at_measure = |m: i32| layout.body_left() + m * mw + mw / 2;
    assert_eq!(layout.spot_at(&view, at_measure(3), layout.ruler_top() + 2), Some(SongSpot::Ruler(3)));
    assert_eq!(layout.spot_at(&view, at_measure(5), layout.ruler_top() + 2), None); // past the end
    assert_eq!(layout.spot_at(&view, layout.grid.x + 2, in_row(1)), Some(SongSpot::RowName(1)));
    assert_eq!(layout.spot_at(&view, at_measure(1), in_row(1)), Some(SongSpot::Clip(0)));
    assert_eq!(layout.spot_at(&view, at_measure(4), in_row(1)), Some(SongSpot::Clip(2)));
    // A 0.75-measure clip: its last quarter is bare grid.
    assert_eq!(layout.spot_at(&view, layout.body_left() + 2 * mw + 4, in_row(0)), Some(SongSpot::Clip(1)));
    assert_eq!(
        layout.spot_at(&view, layout.body_left() + 3 * mw - 2, in_row(0)),
        Some(SongSpot::Cell { row: 0, measure: 2 })
    );
    assert_eq!(layout.spot_at(&view, at_measure(1), in_row(2)), None);
    // Scrolled by 2 measures and a row.
    let scrolled = SongView { scroll: (2, 1), ..view };
    assert_eq!(layout.spot_at(&scrolled, at_measure(2), in_row(0)), Some(SongSpot::Clip(2)));
    assert_eq!(layout.spot_at(&scrolled, at_measure(0), layout.ruler_top() + 2), Some(SongSpot::Ruler(2)));
    // The measure under the pointer stays on the page.
    assert_eq!(layout.measure_at(at_measure(3), 2), 5);
    assert_eq!(layout.measure_at(0, 2), 2);
    assert_eq!(layout.measure_at(i32::MAX / 2, 0), layout.visible_measures() - 1);
}

#[test]
fn draws_without_panicking_at_any_size() {
    let library = library();
    let rows = rows(&library.songs[0], &library.patterns);
    let empty = Library::parse(r#"{"songs":[{"name":"e"}]}"#).unwrap().0;
    let zooms = [MeasureZoom::MIN, MeasureZoom::STEPS, MeasureZoom::MAX].map(MeasureZoom::new);
    for ((w, h), zoom) in [(1, 1), (40, 30), (1100, 680)].into_iter().flat_map(|size| zooms.map(|z| (size, z))) {
        let mut pixels = vec![0; w * h];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        let layout = SongLayout::new(w as i32, h as i32, Scale::ONE, 1, zoom);
        for (song, playing) in [(library.songs.first(), true), (empty.songs.first(), false), (None, false)] {
            let view = SongView {
                song,
                rows: &rows,
                patterns: &library.patterns,
                cursor: 3.2,
                playing,
                scroll: (1, 0),
                dragged_clips: song.filter(|s| !s.clips.is_empty()).map(|_| (0, 3)).into_iter().collect(),
                resized_clip: Some((0, 5.0)),
                pulled_hill: Some((1, -70.0)),
                row_drop: Some((0, 2)),
                room: 8,
                loop_region: Some((20, 45)),
                is_loop_on: playing,
                taken_back: vec![true; 4],
                selected_clips: vec![0, 1],
                hovered: None,
                current_pattern: Some("a"),
                lasso: Some(((0, 1), (3, 40))),
            };
            let region = Rect::new(0, 0, w as i32, h as i32);
            draw_cached(&mut canvas, &view, &layout, region, &mut GroundCache::default());
        }
    }
}
