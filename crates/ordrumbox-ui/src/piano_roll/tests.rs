use super::*;
use ordrumbox_core::Library;

fn library() -> Library {
    Library::parse(
        r#"{"patterns":[{"beatCount":6,"tracks":[{"name":"BASS","pitch":-12,"beatCount":6,"loopLength":20,
                "notes":[{"beat":0,"pitch":0},{"beat":1,"step":2,"pitch":7,"velocity":0.3,"prob":0.5},
                         {"beat":4,"pitch":0,"retriggerCount":3,"rate":4}]}]}]}"#,
    )
    .unwrap()
    .0
}

fn view(track: &Track, first_beat: i32, top_row: i32) -> RollView<'_> {
    RollView {
        track,
        color: theme::TrackColor::of(&track.name).color(),
        beat_count: 6,
        first_beat,
        shown_beats: 4,
        top_row,
        selected: Some(1),
        cursor: Some((3, 40)),
        playhead: Some(16),
        played_tick: 4 * ordrumbox_core::steps::TICK,
        ruler_marks: RulerMarks::default(),
        subs: vec![Vec::new(); 3],
        zone: Some(RollSpan { start_step: 2, end_step: 20, low_row: 30, high_row: 44 }),
        lane: 0,
        lane_lfo: None,
    }
}

#[test]
fn spots_match_the_drawing() {
    let library = library();
    let track = &library.patterns[0].tracks[0];
    let layout = RollLayout::new(1100, 680, Scale::ONE, 0, (4, 4), None);
    // Track BASS is an octave down: its C is MIDI 48, row 36.
    let row = note_row(&track.notes[0], track);
    assert_eq!(row, 36);
    let top = layout.centered_top(row);
    let v = view(track, 0, top);
    assert_eq!(v.page_steps(), (0, 16));
    let r = layout.note_rect(&v, 0).unwrap();
    assert_eq!(layout.spot_at(&v, r.x + 2, r.y + 2), Some(RollSpot::Cell { step: 0, row: 36 }));
    let r = layout.note_rect(&v, 1).unwrap();
    assert_eq!(layout.spot_at(&v, r.x + 2, r.y + 2), Some(RollSpot::Cell { step: 6, row: 43 }));
    assert_eq!(layout.spot_at(&v, layout.keys.x + 2, r.y + 2), Some(RollSpot::Key(row_midi(43))));
    // Note 2 (beat 4) is on page 2.
    assert!(layout.note_rect(&v, 2).is_none());
    let v2 = view(track, 4, top);
    assert_eq!(v2.page_steps(), (16, 24));
    let r = layout.note_rect(&v2, 2).unwrap();
    assert_eq!(layout.spot_at(&v2, r.x + 2, r.y + 2), Some(RollSpot::Cell { step: 16, row: 36 }));
    // A drag past the grid stops at the page's last step and the lowest row shown.
    let lowest = layout.first_row(&v2);
    assert_eq!(layout.nearest_cell(&v2, 5000, 5000), Some((23, lowest)));
    assert_eq!(layout.nearest_cell(&v2, 0, 0), Some((16, top)));
    // Past the last step of a short page: nothing.
    assert_eq!(layout.spot_at(&v2, layout.grid.x + 8 * layout.cell + 2, r.y + 2), None);
    // The bar: the thumb under the last beats, its ends the handles.
    let (start, len) = layout.bar_thumb(&v2);
    let y = layout.bar.y + 2;
    assert_eq!(layout.spot_at(&v2, start + len / 2, y), Some(RollSpot::ScrollBar(None)));
    assert_eq!(layout.spot_at(&v2, start + len - 1, y), Some(RollSpot::ScrollBar(Some(Edge::End))));
    assert!(start + len <= layout.bar.right());
}

#[test]
fn scroll_stays_on_the_keyboard() {
    let layout = RollLayout::new(1100, 680, Scale::ONE, 0, (4, 4), None);
    let rows = layout.visible_rows();
    assert!(rows < ROLL_KEY_COUNT);
    assert_eq!(layout.centered_top(0), rows - 1);
    assert_eq!(layout.centered_top(96), 96);
    assert_eq!(layout.centered_top(48), 48 + rows / 2);
}

#[test]
fn sounding_notes_follow_the_loop() {
    let library = library();
    let track = &library.patterns[0].tracks[0];
    let v = view(track, 0, 60);
    // Loop at step 20 of a 24-step pass: step 20 plays step 0 again; note 2
    // (step 16) once, its next loop (36) past the pass.
    assert!(v.is_sounding(0, 20) && v.is_sounding(2, 16) && !v.is_sounding(2, 36) && !v.is_sounding(1, 20));
}

/// The steps where the roll lights `track`'s first note in a pass of `beat_count` beats.
fn lit_steps(track: &Track, beat_count: i32) -> Vec<i64> {
    let v = RollView { beat_count, subs: vec![Vec::new(); track.notes.len()], ..view(track, 0, 60) };
    (0..v.total_steps()).filter(|&step| v.is_sounding(0, step)).collect()
}

#[test]
fn the_lit_notes_are_the_played_ones() {
    let note = |beat| Note { beat, ..Note::default() };
    // A track of 3 beats in a pattern of 4, no loop point: it starts over at step 12.
    let short = Track { beat_count: 3, steps_per_beat: 4, notes: vec![note(0)], ..Track::default() };
    assert_eq!(lit_steps(&short, 4), [0, 12]);
    // A loop length of 0 plays the whole track, once in a pass as long.
    let unset = Track { loop_steps: Some(0), ..short.clone() };
    assert_eq!(lit_steps(&Track { beat_count: 4, ..unset }, 4), [0]);
    // A loop of 2 beats in a pattern of 4: twice.
    let two = Track { beat_count: 4, loop_steps: Some(8), ..short.clone() };
    assert_eq!(lit_steps(&two, 4), [0, 8]);
    // A note past the loop point plays once, and is lit once.
    let past = Track { notes: vec![note(3)], ..two };
    assert_eq!(lit_steps(&past, 4), [12]);
}

#[test]
fn draws_without_panicking_at_any_size() {
    let library = library();
    let track = &library.patterns[0].tracks[0];
    for (w, h) in [(1, 1), (40, 30), (1100, 680)] {
        let mut pixels = vec![0; w * h];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        let layout = RollLayout::new(w as i32, h as i32, Scale::ONE, 1, (4, 4), None);
        for first_beat in [0, 4] {
            draw(&mut canvas, &view(track, first_beat, layout.centered_top(40)), &layout);
        }
    }
}
