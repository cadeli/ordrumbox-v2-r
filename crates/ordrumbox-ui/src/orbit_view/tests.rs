use super::*;
use ordrumbox_core::Library;

const AREA: Rect = Rect::new(16, 100, 760, 560);

fn pattern(beats: i32, tracks: &str) -> Pattern {
    let json = format!(r#"{{"patterns":[{{"name":"p","beatCount":{beats},"tracks":[{tracks}]}}]}}"#);
    Library::parse(&json).unwrap().0.patterns.remove(0)
}

fn layout(pattern: &Pattern, first_beat: i32) -> OrbitLayout {
    let total_beats = pattern.beat_count();
    let turn = Turn { first_beat, beats: turn_beats(total_beats), total_beats };
    OrbitLayout::new(AREA, (pattern.tracks.len(), 0), turn, Scale::ONE)
}

fn cell(track: usize, beat: i32, step: i32) -> Option<Spot> {
    Some(Spot::Cell { track, beat, step })
}

#[test]
fn a_step_is_found_where_it_is_drawn() {
    let pattern = pattern(4, r#"{"name":"KICK"},{"name":"SNARE"},{"name":"CHH","stepsPerBeat":3}"#);
    let layout = layout(&pattern, 0);
    for (t, track) in pattern.tracks.iter().enumerate() {
        for step in 0..track.step_count() {
            let (x, y) = layout.note_place((t, track), step, (0, 1)).expect("on the turn").center;
            let per_beat = i64::from(track.steps_per_beat());
            let wanted = cell(t, (step / per_beat) as i32, (step % per_beat) as i32);
            assert_eq!(layout.spot_at(&pattern, x as i32, y as i32), wanted, "track {t}, step {step}");
        }
    }
    let (x, y) = layout.center;
    assert_eq!(layout.spot_at(&pattern, x as i32, y as i32), None, "the DJ");
    let (_, y) = layout.point(layout.rim() + 4.0, 0.0);
    assert_eq!(layout.spot_at(&pattern, x as i32, y as i32), None, "past the last ring");
    assert_eq!(
        layout.nearest_step(&pattern, x as i32, y as i32),
        Some(StepAt { track: 2, beat: 0, step: 0 }),
        "a note dragged past it stays on it"
    );
}

#[test]
fn a_repeat_of_a_short_loop_is_the_step_it_repeats() {
    let pattern = pattern(4, r#"{"name":"KICK","loopLength":6,"notes":[{"beat":3,"step":1}]}"#);
    let layout = layout(&pattern, 0);
    let at = |step: i64| {
        let (x, y) = layout.note_place((0, &pattern.tracks[0]), step, (0, 1)).expect("on the turn").center;
        layout.spot_at(&pattern, x as i32, y as i32)
    };
    assert_eq!(at(2), cell(0, 0, 2));
    assert_eq!(at(8), cell(0, 0, 2), "the loop's second turn");
    assert_eq!(at(13), cell(0, 3, 1), "a note written past the loop is its own");
}

#[test]
fn a_long_pattern_is_shown_a_turn_at_a_time() {
    let pattern = pattern(12, r#"{"name":"KICK","loopLength":48}"#);
    let track = &pattern.tracks[0];
    let second = layout(&pattern, 8);
    assert_eq!(second.note_place((0, track), 0, (0, 1)), None, "on the first turn");
    let (x, y) = second.note_place((0, track), 32, (0, 1)).expect("beat 9").center;
    assert_eq!(second.spot_at(&pattern, x as i32, y as i32), cell(0, 8, 0));
    let (x, y) = second.point(second.hub + second.ring / 2.0, 0.75);
    assert_eq!(second.spot_at(&pattern, x as i32, y as i32), None, "past the pattern's end");
}

#[test]
fn every_track_has_a_ring_or_is_scrolled_to() {
    let tracks: Vec<String> = (0..64).map(|i| format!(r#"{{"name":"T{i}"}}"#)).collect();
    let pattern = pattern(4, &tracks.join(","));
    let turn = Turn { first_beat: 0, beats: 4, total_beats: 4 };
    let layout = OrbitLayout::new(AREA, (64, 60), turn, Scale::ONE);
    assert_eq!(layout.tracks().end, 64, "the last ones");
    assert!(layout.rim() <= f64::from(AREA.h / 2));
    let last = layout.row(63).expect("a line");
    assert!(last.bottom() <= AREA.bottom());
    assert_eq!(layout.spot_at(&pattern, last.x + 40, last.y + 5), Some(Spot::Name(63)));
    let none = OrbitLayout::new(AREA, (0, 0), turn, Scale::ONE);
    assert_eq!(none.tracks(), 0..0, "no track, no panic");
}

#[test]
fn nothing_moves_whatever_the_switches_the_loop_and_the_turn() {
    let rects = |pattern: &Pattern, first: i32, on: bool| {
        let switches = [MuteSolo { mute: on, solo: on }];
        layout(pattern, first)
            .items(pattern, &switches)
            .into_iter()
            .filter(|i| i.id.is_some())
            .map(|i| i.rect)
            .collect::<Vec<_>>()
    };
    let whole = rects(&pattern(16, r#"{"name":"KICK"}"#), 0, false);
    let short = rects(&pattern(16, r#"{"name":"KICK","loopLength":3}"#), 8, true);
    assert_eq!(whole, short);
}
