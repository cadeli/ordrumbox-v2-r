//! What sounds goes on as it was when a pass starts, a pass is built again
//! or the samples change.

use super::*;
use crate::strip_settings::StripLfo;
use ordrumbox_dsp::lfo::Wave;

/// A second-long pass `number` of a long note at its start, its volume or its
/// cutoff held by an LFO while the strip itself is at its default.
fn held_by_an_lfo(number: u64, lfo: StripLfo, lock: Option<StripLock>) -> Arc<Pass> {
    let events = vec![Event { lock, ..choke_note(0, 0, None) }];
    Arc::new(Pass { number, lfos: vec![lfo], ..second_pass(events, vec![StripSettings::default()]) })
}

fn quiet() -> StripLfo {
    StripLfo { volume: vec![0.1; TICK as usize], ..StripLfo::default() }
}

#[test]
fn a_level_held_by_an_lfo_does_not_jump_when_a_pass_starts() {
    let mut engine = long_sample_engine();
    engine.play(held_by_an_lfo(0, quiet(), None));
    engine.queue(held_by_an_lfo(1, quiet(), None));
    // The passes meet inside a quantum, whose LFO values were set before.
    let first = render(&mut engine, 1000);
    assert!(peak(&first) < 0.11, "from the first frame: {}", peak(&first));
    let rest = render(&mut engine, 48_000);
    assert!(peak(&rest) < 0.21, "two notes at most at the level held: {}", peak(&rest));
    // A rebuild of the pass playing.
    engine.replace(held_by_an_lfo(1, quiet(), None));
    assert!(peak(&render(&mut engine, 512)) < 0.21);
}

#[test]
fn a_note_that_locks_nothing_leaves_the_cutoff_where_its_lfo_has_it() {
    let lfo = StripLfo { cutoff: vec![300.0; TICK as usize], ..StripLfo::default() };
    let mut engine = long_sample_engine();
    engine.play(held_by_an_lfo(0, lfo, Some(StripLock::default())));
    render(&mut engine, 1);
    assert_eq!(engine.channels[0].current.cutoff, 300.0);
}

#[test]
fn a_pass_built_again_goes_on_from_the_same_place() {
    let build = |frames, ticks, offset_ticks| Pass { frames, ticks, offset_ticks, ..Pass::default() };
    let whole = build(48_000, 4 * TICK, 0);
    let going_on = |new: Pass, frame| new.frame_going_on(&whole, frame);
    assert_eq!(going_on(build(48_000, 4 * TICK, 0), 12_345), 12_345, "the same: the same frame");
    assert_eq!(going_on(build(48_000, 4 * TICK, 0), 48_000), 0, "its end is its start again");
    assert_eq!(going_on(build(96_000, 4 * TICK, 0), 12_000), 24_000, "at half the tempo");
    assert_eq!(going_on(build(60_000, 5 * TICK, 0), 12_345), 12_345, "a beat more");
    assert_eq!(going_on(build(24_000, 2 * TICK, 2 * TICK), 30_000), 6000, "a loop round it");
    assert_eq!(going_on(build(24_000, 2 * TICK, 2 * TICK), 6000), 6000, "a loop ahead: on the same half beat");
    assert_eq!(going_on(build(24_000, 2 * TICK, 0), 30_000), 6000, "a loop behind");
}

#[test]
fn a_voice_whose_sample_changes_fades_out_from_its_own() {
    let sample = |level: f32| crate::kit::BankSample {
        buffer: SampleBuffer::mono(vec![level; 48_000], 48_000).into(),
        ..bank().samples()[0].clone()
    };
    let (kept, changed) = (sample(0.5), sample(0.25));
    let old = Arc::new(SampleBank::from_samples(vec![changed, kept.clone()]));
    let note = |index: usize| {
        let mut event = choke_note(0, index, None);
        if let Sound::Sample(voice) = &mut event.sound {
            voice.sample = index;
        }
        event
    };
    // Its sample gone, the other one takes its place; the voice of the second has none.
    for (index, bank_after, is_cut) in
        [(0, vec![kept.clone()], true), (1, vec![sample(1.0), kept.clone()], false), (1, vec![kept.clone()], true)]
    {
        let mut engine = engine();
        engine.bank = old.clone();
        engine.play(Arc::new(second_pass(vec![note(index)], vec![StripSettings::default(); 2])));
        let level = peak(&render(&mut engine, 4800));
        engine.set_bank(Arc::new(SampleBank::from_samples(bank_after)));
        // Two quanta: the fade is 720 frames long.
        let fading = render(&mut engine, 256);
        assert!(largest_step(&fading) < 0.02 && peak(&fading) <= level * 1.01, "no click, never louder");
        assert_eq!(engine.old_bank.is_some(), is_cut);
        render(&mut engine, 4800);
        assert_eq!(peak(&render(&mut engine, 256)) < 1e-3, is_cut);
        assert!(engine.old_bank.is_none(), "let go once nothing plays from it");
    }
}

#[test]
fn a_held_synth_note_keeps_its_random_wave_when_the_samples_change() {
    let sample = |level: f32| crate::kit::BankSample {
        buffer: SampleBuffer::mono(vec![level; 48_000], 48_000).into(),
        ..bank().samples()[0].clone()
    };
    let old = Arc::new(SampleBank::from_samples(vec![sample(0.5)]));
    let changed = Arc::new(SampleBank::from_samples(vec![sample(-0.25)]));
    let play = |banks: &[Arc<SampleBank>]| {
        let mut engine = engine();
        engine.bank = old.clone();
        let sound = Sound::Synth(SynthStart { track: 0, patch: 0, length_seconds: 1.0, sample: Some(0) });
        let patch = SynthPatch { osc_wave: [Wave::Random; 3], ..SynthPatch::default() };
        let events = vec![Event { sound, ..choke_note(0, 0, None) }];
        engine.play(Arc::new(Pass { patches: vec![patch], ..second_pass(events, vec![StripSettings::default()]) }));
        render(&mut engine, 4096);
        for bank in banks {
            engine.set_bank(bank.clone());
        }
        (render(&mut engine, 4096), engine.old_bank.is_some())
    };
    let (kept, _) = play(&[]);
    assert!(peak(&kept) > 0.0);
    assert_eq!(play(std::slice::from_ref(&changed)), (kept, true), "from the bank it started in");
    let (without, is_old_held) = play(&[changed, old.clone()]);
    assert!(peak(&without) > 0.0 && !is_old_held, "two changes: it goes on without its sample");
}

#[test]
fn the_samples_before_go_while_a_synth_note_plays_on() {
    let mut engine = long_sample_engine();
    let patches = vec![SynthPatch::default()];
    let events = vec![choke_note(0, 1, None), synth_event(0, 1.0)];
    engine.play(Arc::new(Pass { patches, ..second_pass(events, vec![StripSettings::default(); 2]) }));
    render(&mut engine, 1000);
    engine.set_bank(bank());
    assert!(engine.old_bank.is_some(), "the sample fades out from its own");
    render(&mut engine, 4800);
    assert!(engine.synths.iter().any(SynthVoice::is_active));
    assert!(engine.old_bank.is_none(), "let go, the synth reads nothing from it");
}
