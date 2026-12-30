use super::link::Snapshot;
use super::*;
use crate::ClockMessage;
use crate::engine::HostTransport;
use ordrumbox_core::Library;
use ordrumbox_core::steps::TICK;
use ordrumbox_dsp::SampleBuffer;

fn bank() -> Arc<SampleBank> {
    let instrument = crate::kit::KitSample {
        key: Some("KICK".into()),
        display_name: "k".into(),
        path: "k".into(),
        decay_ms: Some(100.0),
        ..Default::default()
    };
    let buffer = SampleBuffer::mono(vec![0.5; 400], 8000);
    Arc::new(SampleBank::from_samples(vec![crate::kit::BankSample {
        kit: "x".into(),
        sample: instrument,
        buffer: buffer.into(),
    }]))
}

/// A controller at 8000 Hz playing [`bank`], and its audio side.
fn controller() -> (Controller, AudioSide) {
    Controller::new(8000.0, bank(), Scales::default(), SynthPresets::default())
}

/// The left and right buffers of an audio callback of 256 frames.
fn buffers() -> (Vec<f32>, Vec<f32>) {
    (vec![0.0; 256], vec![0.0; 256])
}

#[test]
fn under_a_host_midi_keys_play_the_tracks_and_the_notes_go_out() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{"beat":1}]},{"name":"SNARE"}]}]}"#,
    )
    .unwrap();
    let (mut controller, mut audio) = controller();
    let (mut l, mut r) = buffers();
    let stopped = HostTransport { playing: false, bpm: 120.0, beat: 0.0 };
    audio.render_synced(&mut l, &mut r, stopped);
    controller.update(&library);
    assert_eq!(controller.keymaps.len(), 1, "a keymap once a host is seen");
    controller.update(&library);
    assert_eq!(controller.keymaps.len(), 1, "posted again only when it changes");

    // Key 36 (Bass Drum 1) plays the KICK track, stopped or not.
    audio.trigger(ordrumbox_core::midi_keys::DRUM_CHANNEL, 36, 1.0, 0);
    audio.render_synced(&mut l, &mut r, stopped);
    assert!(l.iter().any(|&s| s != 0.0));

    // Playing: KICK's note on beat 1 (frame 4000 at 120 bpm) goes out on key 36.
    let mut sent = Vec::new();
    for block in 0..24_u32 {
        let beat = f64::from(block * 256) / 4000.0;
        controller.update(&library);
        audio.render_synced(&mut l, &mut r, HostTransport { playing: true, bpm: 120.0, beat });
        audio.take_notes(|n| sent.push((block * 256 + n.frame, n.note.channel, n.note.key, n.velocity.is_some())));
    }
    assert_eq!(sent, [(4000, 9, 36, true), (5000, 9, 36, false)], "on channel 10, a 16th long");
}

/// The notes `audio` sends over `blocks` blocks of 256 frames from host
/// beat `from` at 120 bpm (8000 Hz), with no controller update between:
/// (frame from the first block, key, note on).
fn host_notes(audio: &mut AudioSide, from: f64, blocks: u32) -> Vec<(u32, u8, bool)> {
    let (mut l, mut r) = buffers();
    let mut sent = Vec::new();
    for block in 0..blocks {
        let beat = from + f64::from(block * 256) / 4000.0;
        audio.render_synced(&mut l, &mut r, HostTransport { playing: true, bpm: 120.0, beat });
        audio.take_notes(|n| sent.push((block * 256 + n.frame, n.note.key, n.velocity.is_some())));
    }
    sent
}

#[test]
fn a_stopped_host_is_given_a_cue_that_plays_from_its_first_block() {
    let parse = |json: &str| Library::parse(json).unwrap().0;
    let library = parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]}]}]}"#);
    let (mut controller, mut audio) = controller();
    let (mut l, mut r) = buffers();
    let stopped = |beat| HostTransport { playing: false, bpm: 120.0, beat };
    audio.render_synced(&mut l, &mut r, stopped(0.0));
    controller.update(&library);
    let cue = lock(&controller.link.inbox).cue.clone().expect("a cue for the stopped host");
    controller.update(&library);
    assert!(Arc::ptr_eq(&cue, lock(&controller.link.inbox).cue.as_ref().unwrap()), "built once");
    drop(cue);

    // The host starts: the downbeat sounds on its first frame, with no update between.
    assert_eq!(host_notes(&mut audio, 0.0, 1), [(0, 36, true)]);
    controller.update(&library);
    assert!(controller.is_playing(), "the controller follows the engine");
    assert!(lock(&controller.link.inbox).command.is_none(), "no Play posted over the cue");

    // Stopped at beat 5 (the second pass of 4 beats), after an edit: the
    // cue is that pass, with the edit.
    audio.render_synced(&mut l, &mut r, stopped(5.0));
    audio.take_notes(|_| {});
    controller.update(&library);
    assert!(!controller.is_playing());
    let edited = parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{"beat":2}]}]}]}"#);
    controller.refresh(&edited);
    controller.update(&edited);
    assert_eq!(lock(&controller.link.inbox).cue.as_ref().map(|c| c.number), Some(1));
    // From beat 5, beat 6 (the second pass's beat 2) is 4000 frames on.
    assert_eq!(host_notes(&mut audio, 5.0, 16), [(4000, 36, true)]);
}

#[test]
fn plays_pass_after_pass_like_an_audio_callback() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK","notes":[{},{"beat":2}]}]}]}"#)
            .unwrap();
    let (mut controller, mut audio) = controller();
    controller.play(&library, Mode::Pattern(0));
    let (mut l, mut r) = buffers();
    let mut seen_passes = Vec::new();
    // 4 beats at 120 bpm = 2 s = 16000 frames per pass: run 3 passes.
    for _ in 0..(3 * 16_000 / 256) {
        controller.update(&library);
        audio.render(&mut l, &mut r);
        let pass = controller.position().expect("playing").pass;
        if seen_passes.last() != Some(&pass) {
            seen_passes.push(pass);
        }
    }
    assert_eq!(seen_passes, [0, 1, 2]);
    // The engine's pass and the queued one, at most, plus the newest.
    assert!(controller.sent.len() <= 3);
    controller.stop();
    audio.render(&mut l, &mut r);
    assert_eq!(controller.position(), None);
}

#[test]
fn an_edit_before_the_engine_takes_a_play_is_heard_in_the_first_pass() {
    let parse = |text: &str| Library::parse(text).unwrap().0;
    let library = parse(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK","notes":[{}]}]}]}"#);
    let silent = parse(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK","notes":[]}]}]}"#);
    let (mut controller, mut audio) = controller();
    controller.play(&library, Mode::Pattern(0));
    // The note is taken out before the first callback.
    controller.refresh(&silent);
    let (mut l, mut r) = buffers();
    controller.update(&silent);
    audio.render(&mut l, &mut r);
    assert_eq!(controller.position().map(|p| p.pass), Some(0));
    assert!(l.iter().all(|s| *s == 0.0), "the first pass is the edited one");
}

#[test]
fn a_pattern_selected_while_playing_waits_for_the_end_of_the_pass() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"a","bpm":120,"tracks":[{"name":"KICK","notes":[{}]}]},
                        {"name":"b","bpm":120,"tracks":[{"name":"KICK","notes":[{"beat":1}]}]}]}"#,
    )
    .unwrap();
    let (mut controller, mut audio) = controller();
    controller.play(&library, Mode::Pattern(0));
    let (mut l, mut r) = buffers();
    let mut callback = |controller: &mut Controller| {
        controller.update(&library);
        audio.render(&mut l, &mut r);
        let at = controller.position().expect("playing").pass;
        (at, controller.playing_pattern())
    };
    // A quarter of the first pass (16000 frames): the next one is posted by then.
    for _ in 0..16 {
        callback(&mut controller);
    }
    assert!(controller.sent.iter().any(|p| p.number == 1), "the next pass is posted ahead");
    controller.select_pattern(1);
    // An edit meanwhile rebuilds the pass playing from its own pattern.
    controller.refresh(&library);
    let mut seen = Vec::new();
    for _ in 0..(2 * 16_000 / 256) {
        let met = callback(&mut controller);
        if seen.last() != Some(&met) {
            seen.push(met);
        }
    }
    assert_eq!(seen, [(0, Some(0)), (1, Some(1)), (2, Some(1))]);
}

#[test]
fn removing_a_pattern_moves_the_later_ones_down_and_stops_on_the_one_playing() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"a","tracks":[]},{"name":"b","tracks":[]},{"name":"c","tracks":[]}]}"#)
            .unwrap();
    let (mut controller, _audio) = controller();
    controller.play(&library, Mode::Pattern(2));
    controller.remove_pattern(0);
    assert_eq!(controller.mode(), Mode::Pattern(1));
    assert_eq!(controller.pattern_of(0), Some(1));
    controller.remove_pattern(1);
    assert!(!controller.is_playing());
}

#[test]
fn a_moved_pattern_keeps_playing_and_a_removed_song_moves_the_later_ones_down() {
    let (library, _) = Library::parse(
        r#"{"songs":[{"name":"s"},{"name":"t"},{"name":"u"}],
            "patterns":[{"name":"a","tracks":[]},{"name":"b","tracks":[]},{"name":"c","tracks":[]}]}"#,
    )
    .unwrap();
    let (mut controller, _audio) = controller();
    controller.play(&library, Mode::Pattern(2));
    controller.move_pattern(2, 0);
    assert_eq!(controller.mode(), Mode::Pattern(0));
    assert_eq!(controller.pattern_of(0), Some(0));
    controller.move_pattern(1, 2);
    assert_eq!(controller.mode(), Mode::Pattern(0), "another pattern moved past it");
    controller.remove_song(0);
    assert_eq!(controller.mode(), Mode::Pattern(0), "a song removed is nothing to a pattern");

    controller.play(&library, Mode::Song(2));
    controller.remove_song(0);
    assert_eq!(controller.mode(), Mode::Song(1));
    assert!(controller.is_playing());
    controller.remove_song(1);
    assert!(!controller.is_playing());
}

#[test]
fn a_song_starts_at_a_measure_and_jumps() {
    let (library, _) = Library::parse(
        r#"{"songs":[{"name":"s","bpm":120,"clips":[{"pattern":"p","startMeasure":0,"measureCount":8}]}],
            "patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]}]}]}"#,
    )
    .unwrap();
    let (mut controller, mut audio) = controller();
    controller.play_from(&library, Mode::Song(0), 3);
    let mut seen = Vec::new();
    // One callback (with the UI's update first, or not); the passes met.
    let mut step = |controller: &mut Controller, update: bool, seen: &mut Vec<u64>| {
        let (mut l, mut r) = buffers();
        if update {
            controller.update(&library);
        }
        audio.render(&mut l, &mut r);
        let pass = controller.position().expect("playing").pass;
        if seen.last() != Some(&pass) {
            seen.push(pass);
        }
    };
    // A measure at 120 bpm = 2 s = 16000 frames per pass.
    for _ in 0..20_000 / 256 {
        step(&mut controller, true, &mut seen);
    }
    assert_eq!(seen, [3, 4]);
    assert_eq!(controller.tick().map(|t| t / (u64::from(TICK) * 4)), Some(4));
    // Into measure 5 without the UI: the engine now asks for measure 6.
    while seen.last() == Some(&4) {
        step(&mut controller, false, &mut seen);
    }
    assert_eq!(controller.pending_pass(), Some(6));
    // Back to measure 1 before that request is served: it must not be.
    controller.jump(&library, 1);
    assert_eq!(controller.pending_pass(), None);
    for _ in 0..34_000 / 256 {
        step(&mut controller, true, &mut seen);
    }
    assert_eq!(seen, [3, 4, 5, 1, 2, 3]);
}

#[test]
fn a_midi_key_finds_the_track_that_plays_it_and_its_pitch() {
    let (mut controller, _audio) = controller();
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"SNARE"}]}]}"#).unwrap();
    assert_eq!(controller.midi_track(&library, 9, 36), Some((0, 0.0)), "GM kick");
    assert_eq!(controller.midi_track(&library, 9, 38), Some((1, 0.0)), "GM snare");
    assert_eq!(controller.midi_track(&library, 9, 100), None);
    // A song plays no pattern: no live notes to write.
    controller.mode = Mode::Song(0);
    assert_eq!(controller.midi_track(&library, 9, 36), None);
}

#[test]
fn the_scope_keeps_the_last_samples_in_order() {
    let (controller, mut audio) = controller();
    let mut out = [1.0; SCOPE_SAMPLE_COUNT];
    controller.scope(&mut out);
    assert!(out.iter().all(|&s| s == 0.0));
    // Silence goes in; then the ring is read oldest first.
    let (mut l, mut r) = (vec![0.0; 3000], vec![0.0; 3000]);
    audio.render(&mut l, &mut r);
    audio.render(&mut l, &mut r);
    {
        let mut scope = lock(&controller.link.scope);
        let at = scope.at;
        scope.samples[at] = 7.0; // the oldest
        scope.samples[(at + SCOPE_SAMPLE_COUNT - 1) % SCOPE_SAMPLE_COUNT] = 9.0; // the newest
    }
    controller.scope(&mut out);
    assert_eq!((out[0], out[SCOPE_SAMPLE_COUNT - 1]), (7.0, 9.0));
}

#[test]
fn passes_are_released_only_from_their_last_holder() {
    let held = Arc::new(Pass::default()); // the engine's
    let mut sent: VecDeque<Arc<Pass>> = [held.clone(), Arc::new(Pass::default()), Arc::new(Pass::default())].into();
    release_but_newest(&mut sent);
    assert_eq!(sent.len(), 2);
    assert!(Arc::ptr_eq(&sent[0], &held));
    drop(held);
    release(&mut sent);
    assert!(sent.is_empty());
}

#[test]
fn the_position_is_read_as_written() {
    let published = Published::default();
    let stopped = Snapshot { position: None, wants: None, host: None, lost: false };
    assert_eq!(published.read(), stopped);
    let host = HostTransport { playing: true, bpm: 97.5, beat: 12.25 };
    let playing = Snapshot {
        position: Some(Position { pass: 3, frame: 10, frames: 100 }),
        wants: Some(3),
        host: Some(host),
        lost: true,
    };
    published.write(playing);
    assert_eq!(published.read(), playing);
    published.write(stopped);
    assert_eq!(published.read(), stopped);
}

#[test]
fn preview_sounds_while_stopped() {
    let (library, _) = Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[]}]}]}"#).unwrap();
    let (mut controller, mut audio) = controller();
    controller.preview(&library, 0, 0, None);
    controller.preview(&library, 0, 5, None); // no such track: nothing
    let (mut l, mut r) = buffers();
    audio.render(&mut l, &mut r);
    assert!(l.iter().any(|s| s.abs() > 0.01));
    assert_eq!(controller.position(), None);
}

#[test]
fn a_muted_track_is_heard_when_auditioned_stopped_or_playing() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","mute":true,"notes":[{}]}]}]}"#).unwrap();
    for is_playing in [false, true] {
        let (mut controller, mut audio) = controller();
        let (mut l, mut r) = buffers();
        if is_playing {
            controller.play(&library, Mode::Pattern(0));
        }
        audio.render(&mut l, &mut r);
        assert!(l.iter().all(|&s| s == 0.0), "muted: {is_playing}");
        controller.preview(&library, 0, 0, None);
        audio.render(&mut l, &mut r);
        assert!(l.iter().any(|s| s.abs() > 0.01), "auditioned: {is_playing}");
    }
}

#[test]
fn a_chord_auditioned_sounds_all_its_notes_at_once() {
    let (library, _) = Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[]}]}]}"#).unwrap();
    let (mut controller, _audio) = controller();
    let notes = [0.0, 3.0, 7.0].map(|pitch| ordrumbox_core::Note { pitch, ..Default::default() });
    controller.preview_notes(&library, 0, 0, &notes);
    let frames = controller.previews.back().map(|pass| pass.events.iter().map(|e| e.frame).collect::<Vec<_>>());
    assert_eq!(frames, Some(vec![0, 0, 0]));
}

#[test]
fn a_pattern_loop_cuts_the_passes_and_a_seek_starts_inside_them() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[
            {"name":"KICK","notes":[{"beat":0},{"beat":1},{"beat":2}]}]}]}"#,
    )
    .unwrap();
    let (mut controller, _audio) = controller();
    let last = |c: &Controller| c.sent.back().map(|p| (p.offset_ticks, p.ticks, p.events.len())).expect("a pass");

    controller.play(&library, Mode::Pattern(0));
    assert_eq!(last(&controller), (0, 4 * TICK, 3), "the whole pattern");

    // Beats 2 and 3 only: the note of beat 1 is out, the pass starts at its beat.
    controller.set_pattern_loop(&library, PatternLoop::new(0, TICK, 3 * TICK));
    controller.play(&library, Mode::Pattern(0));
    assert_eq!(last(&controller), (TICK, 2 * TICK, 2));

    // A loop of another pattern is not this one's.
    controller.set_pattern_loop(&library, PatternLoop::new(1, TICK, 3 * TICK));
    controller.play(&library, Mode::Pattern(0));
    assert_eq!(last(&controller), (0, 4 * TICK, 3));

    // A seek inside the loop: from there to its end, then the loop.
    controller.set_pattern_loop(&library, PatternLoop::new(0, TICK, 3 * TICK));
    controller.seek_pattern(&library, 2 * TICK);
    assert_eq!(last(&controller), (2 * TICK, TICK, 1));
    controller.jump(&library, 0);
    assert_eq!(last(&controller), (TICK, 2 * TICK, 2), "a jump forgets the seek");
}

#[test]
fn a_pass_plays_with_the_variation_set_for_it_until_stop() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{"beat":0},{"beat":2}]}]}]}"#)
            .unwrap();
    let (mut controller, _audio) = controller();
    let events = |c: &Controller| c.sent.back().map(|p| p.events.len()).expect("a pass");
    let mut variation = LoopVariation::new();
    variation.push(ordrumbox_core::Move::mute(0, 0..2 * TICK));

    controller.set_variation(1, variation.clone());
    controller.play(&library, Mode::Pattern(0));
    assert_eq!(events(&controller), 2, "set for another pass");

    controller.set_variation(0, variation);
    controller.refresh(&library);
    assert_eq!(events(&controller), 1, "the note of beat 0 muted");

    controller.stop();
    controller.play(&library, Mode::Pattern(0));
    assert_eq!(events(&controller), 2, "forgotten on Stop");
}

#[test]
fn the_next_tick_is_ahead_of_the_lead_on_its_grid_and_inside_the_pass() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","bpm":120,"tracks":[{"name":"KICK","notes":[{}]}]}]}"#).unwrap();
    let (mut controller, mut audio) = controller();
    assert_eq!(controller.next_tick(0.1, TICK), None, "stopped");
    controller.play(&library, Mode::Pattern(0));
    let (mut l, mut r) = buffers();
    // A beat is 4000 frames: 16 blocks are just past beat 1.
    for _ in 0..16 {
        controller.update(&library);
        audio.render(&mut l, &mut r);
    }
    assert_eq!(controller.next_tick(0.0, TICK), Some(2 * TICK));
    assert_eq!(controller.next_tick(0.5, TICK), Some(3 * TICK), "beat 2 is closer than the lead");
    assert_eq!(controller.next_tick(0.0, TICK / 4), Some(TICK + TICK / 4), "a quarter beat on");
    assert_eq!(controller.next_tick(0.0, TICK / 2), Some(TICK + TICK / 2));
    // Past beat 3, the last: no beat left in the pass.
    for _ in 16..48 {
        controller.update(&library);
        audio.render(&mut l, &mut r);
    }
    assert_eq!(controller.next_tick(0.0, TICK), None);
}

#[test]
fn a_sample_tried_is_heard_on_its_track_until_it_is_let_go() {
    let sample = |path: &str, level: f32| crate::kit::BankSample {
        kit: "x".into(),
        sample: crate::kit::KitSample { key: Some("KICK".into()), path: path.into(), ..Default::default() },
        buffer: SampleBuffer::mono(vec![level; 4000], 8000).into(),
    };
    let bank = Arc::new(SampleBank::from_samples(vec![sample("quiet", 0.0), sample("loud", 0.5)]));
    let json = r#"{"patterns":[{"name":"p","id":"p","tracks":[{"name":"KICK","autoAssign":false,
        "samplePath":"quiet","notes":[{"beat":0},{"beat":0,"step":1},{"beat":0,"step":2},{"beat":0,"step":3}]}]}]}"#;
    let (library, _) = Library::parse(json).unwrap();
    let (mut controller, mut audio) = Controller::new(8000.0, bank, Scales::default(), SynthPresets::default());
    let (mut l, mut r) = buffers();
    controller.play(&library, Mode::Pattern(0));
    let mut is_heard = |controller: &mut Controller| {
        // Two steps: past the voices of what played before.
        let mut peak = 0.0f32;
        for block in 0..8 {
            controller.update(&library);
            audio.render(&mut l, &mut r);
            peak = if block < 5 { 0.0 } else { l.iter().fold(peak, |peak, s| peak.max(s.abs())) };
        }
        peak > 0.0
    };
    assert!(!is_heard(&mut controller));
    let id = library.patterns[0].id.clone();
    controller.try_sample(&library, Some(TriedSample { pattern_id: id.clone(), track: 0, sample: 1 }));
    assert!(is_heard(&mut controller), "the pattern plays it");
    assert_eq!(controller.track_sound(&library, 0, 0), TrackSound::Sample(0), "the track's own is as it was");
    controller.try_sample(&library, None);
    let sounds = controller.sounds(&library, 0);
    assert_eq!(sounds, [TrackSound::Sample(0)]);
}

#[test]
fn a_start_from_the_top_after_one_at_the_cursor_sends_start() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","notes":[{}]}]}]}"#).unwrap();
    let (mut controller, mut audio) = controller();
    audio.set_clock_out(true);
    let (mut l, mut r) = buffers();
    let mut first_messages = |controller: &mut Controller| {
        controller.update(&library);
        audio.render(&mut l, &mut r);
        let mut sent = Vec::new();
        audio.take_clock(|event| sent.push(event.message));
        sent.retain(|message| !matches!(message, ClockMessage::Pulse | ClockMessage::Stop));
        sent
    };
    controller.play(&library, Mode::Pattern(0));
    controller.seek_pattern(&library, 2 * TICK);
    assert_eq!(first_messages(&mut controller), [ClockMessage::Position(8), ClockMessage::Continue]);
    // Home, in the first round.
    controller.jump(&library, 0);
    assert_eq!(first_messages(&mut controller), [ClockMessage::Start]);
    assert!(controller.tick().is_some_and(|tick| tick < u64::from(TICK)), "the LFOs start again too");
}
