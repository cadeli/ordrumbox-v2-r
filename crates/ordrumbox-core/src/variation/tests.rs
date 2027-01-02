use super::*;
use crate::{Pattern, expand_hits};

#[test]
fn budget_buys_at_least_one_unit() {
    assert_eq!(budget_for(0.0), 0);
    assert_eq!(budget_for(1.0), 1);
    assert_eq!(budget_for(50.0), 8);
    assert_eq!(budget_for(100.0), 16);
}

#[test]
fn the_budget_is_shared_between_the_loops_of_a_pattern() {
    assert_eq!(loop_budget(8, 1), 8);
    assert_eq!(loop_budget(8, 4), 2);
    assert_eq!(loop_budget(5, 16), 1);
    assert_eq!(loop_budget(0, 4), 0);
}

#[test]
fn locked_pitch_stays_in_the_scale() {
    let track = Track {
        auto_mode: true,
        pitch_scale_lock: true,
        pitch_range: 24.0,
        scale_name: Some("dorian".into()),
        ..Track::default()
    };
    let (scales, _) = Scales::from_json(&crate::json::parse(r#"{"dorian":{"scaleSteps":[0,2,3,5,7,9,10]}}"#).unwrap());
    let mut rng = Rng::new(3);
    for _ in 0..500 {
        let pitch = pick_pitch(&track, &mut rng, &scales);
        assert!((-24.0..=24.0).contains(&pitch));
        assert!([0, 2, 3, 5, 7, 9, 10].contains(&(pitch as i32).rem_euclid(12)), "{pitch}");
    }
    // A degree past the range is not taken: 3 snaps to 0, not to 4.
    let (triad, _) = Scales::from_json(&crate::json::parse(r#"{"triad":{"scaleSteps":[0,4,7]}}"#).unwrap());
    let narrow = Track { pitch_range: 3.0, scale_name: Some("triad".into()), ..track };
    for _ in 0..500 {
        let pitch = pick_pitch(&narrow, &mut rng, &triad);
        assert_eq!(pitch, 0.0, "the root: the triad's only pitch within ±3");
    }
}

#[test]
fn a_step_gets_one_added_note_at_most() {
    let track = Track {
        auto_mode: true,
        auto_fill_chance: Chance::new(1.0),
        auto_ghost_chance: Chance::new(1.0),
        ..Track::default()
    };
    let hit = Hit { source: Some(0), ..Hit::default() };
    let mut flat = Hits::from([(0, vec![hit])]);
    let target = Target { tick: 12, beat: 0, beat_step: 1 };
    let ops = vec![HitOp::Anticipation((0, 0), target), HitOp::Double((0, 0), target), HitOp::Ghost((0, 0), target)];
    let line = Line { index: 0, track: &track, is_drum: false };
    run_ops(&mut flat, &line, ops, 16, &mut Rng::new(1), &Scales::default());
    assert_eq!(flat[&12].len(), 1, "one copy on the step, not three");
}

#[test]
fn note_probability_never_falls_below_the_floor() {
    let track = Track {
        auto_mode: true,
        auto_note_variation: Some(100.0),
        auto_retrigger_chance: Chance::new(0.0),
        auto_euclidean_chance: Chance::new(0.0),
        auto_note_probability_chance: Chance::new(1.0),
        auto_note_probability_range: 100.0,
        notes: vec![Note::default(); 4],
        ..Track::default()
    };
    let mut rng = Rng::new(2);
    let probs: Vec<f64> = (0..50)
        .flat_map(|_| {
            vary_notes(&track, &SpanResolver::new(&track), 1.0, &mut rng).into_values().map(|n| n.probability)
        })
        .collect();
    assert!(probs.iter().any(|&p| p < 0.5));
    assert!(probs.iter().all(|&p| (NOTE_PROBABILITY_FLOOR..=1.0).contains(&p)), "{probs:?}");
}

#[test]
fn no_amount_no_draw() {
    let track = Track { notes: vec![Note::default()], ..Track::default() };
    let mut rng = Rng::new(1);
    let before = rng.clone().next_u64();
    assert!(vary_notes(&track, &SpanResolver::new(&track), 1.0, &mut rng).is_empty());
    let mut flat = Hits::new();
    apply(&mut flat, 0, &track, (128, 128), 1.0, &mut rng, &Scales::default());
    assert_eq!(rng.next_u64(), before);
}

#[test]
fn a_note_off_the_grid_varies_as_one_on_it() {
    let hits = |shift_steps: f64| {
        let note = |step| Note { step, shift_steps, ..Note::default() };
        let mut track = Track::new("PERC", 1, 4);
        track.hit_variation = 100.0;
        track.notes = (0..4).map(note).collect();
        let pattern = Pattern { beat_count: 1, tracks: vec![track], ..Pattern::default() };
        let hits = expand_hits(&pattern, 0, &mut Rng::new(3), &Scales::default());
        let mut hits: Vec<_> = hits.into_values().flatten().map(|h| (h.grid_tick, h.velocity, h.pitch)).collect();
        hits.sort_by_key(|h| h.0);
        hits
    };
    let on_the_grid = hits(0.0);
    assert!(on_the_grid.iter().any(|&(_, velocity, _)| velocity != Note::default().velocity), "varied");
    assert_eq!(hits(0.1), on_the_grid, "late");
    assert_eq!(hits(-0.1), on_the_grid, "early");
}

/// Note variation at 100 on `track` in auto mode, with the retrigger and
/// Euclidean chances alone: what it does to its notes, over many draws.
fn repeats_drawn(track: &Track) -> Vec<Note> {
    let track = Track {
        auto_mode: true,
        auto_note_variation: Some(100.0),
        auto_retrigger_chance: Chance::new(1.0),
        auto_euclidean_chance: Chance::new(1.0),
        auto_note_probability_chance: Chance::new(0.0),
        ..track.clone()
    };
    let (spans, mut rng) = (SpanResolver::new(&track), Rng::new(4));
    (0..100).flat_map(|_| vary_notes(&track, &spans, 1.0, &mut rng).into_values()).collect()
}

#[test]
fn a_plain_note_is_only_varied_into_one_that_plays_otherwise() {
    let mut track = Track::new("PERC", 4, 4);
    track.notes = (0..4).map(|beat| Note { beat, ..Note::default() }).collect();
    let varied = repeats_drawn(&track);
    assert!(varied.iter().any(|n| n.retrigger_count > 1) && varied.iter().any(|n| n.euclidean_pulses == 2));
    assert!(varied.iter().all(|n| n.retrigger_count > 1 || n.euclidean_pulses > 1), "{varied:?}");
    // No free step before the next note: no fill.
    track.beat_count = 1;
    track.notes = (0..4).map(|step| Note { step, ..Note::default() }).collect();
    assert!(repeats_drawn(&track).iter().all(|n| n.retrigger_count > 1 && n.euclidean_pulses == 0));
    // A repeated note may still go back to a single hit.
    track.notes[0].retrigger_count = 3;
    assert!(repeats_drawn(&track).iter().any(|n| n.retrigger_count == 1));
}

#[test]
fn a_variation_macro_at_0_stops_the_auto_mode() {
    let track = Track { auto_mode: true, auto_hit_variation: Some(100.0), ..Track::default() };
    let written = Hits::from([(0, vec![Hit::default()])]);
    let varied = |macro_factor: f64| {
        let (mut flat, mut rng) = (written.clone(), Rng::new(1));
        for _ in 0..20 {
            apply(&mut flat, 0, &track, (128, 128), macro_factor, &mut rng, &Scales::default());
        }
        flat
    };
    assert_eq!(varied(0.0), written);
    assert_ne!(varied(1.0), written);
}

#[test]
fn a_varied_drum_is_softer_down_to_the_floor() {
    let track = Track::default();
    let line = Line { index: 0, track: &track, is_drum: true };
    let mut rng = Rng::new(1);
    for _ in 0..50 {
        let mut flat = Hits::from([(0, vec![Hit { velocity: 0.8, ..Hit::default() }])]);
        run_ops(&mut flat, &line, vec![HitOp::Velocity((0, 0))], 16, &mut rng, &Scales::default());
        let velocity = flat[&0][0].velocity;
        assert!((round2(0.8 * DRUM_VELOCITY_FLOOR)..=0.8).contains(&velocity), "{velocity}");
    }
}
