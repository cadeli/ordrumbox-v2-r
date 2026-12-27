//! The strips of a song pass: each instrument's settings and LFOs, its
//! volume, pan, filter, sends and effect amounts set by the song's
//! automation lanes (silent where its pattern's mute and solo, or the
//! lanes, say so; at a volume lane's level, in decibels). A value that changes inside the pass is set tick by
//! tick (as its LFO), so a mute cuts the sound at its step, tails included,
//! and a drawn level glides. A clip calmer than written darkens what it plays.

use ordrumbox_core::automation::{AutomationTarget, is_silent, lanes_value_at_position, volume_gain};
use ordrumbox_core::song::energy::ENERGY_MAX;
use ordrumbox_core::{Pattern, Song, Track};
use ordrumbox_dsp::StripSettings;

use super::strip_levels::{set_levels, set_per_tick};
use crate::strip_settings::{StripLfo, strip_lfo, strip_settings, unmuted_volume};

/// What the calmest clip adds to the high shelf of its tracks' equalizers, dB.
const CALM_HIGH_DB: f64 = -10.0;

/// The ticks a pass spans, and its tempo.
#[derive(Debug, Clone, Copy)]
pub(super) struct Span {
    pub(super) first_tick: u64,
    pub(super) ticks: u32,
    pub(super) bpm: f64,
}

/// The settings and the LFOs of `strips` (a pattern and a track each) over
/// `span` of `song`.
pub(super) fn settings_and_lfos(
    song: &Song,
    patterns: &[Pattern],
    strips: &[(usize, usize)],
    span: Span,
) -> (Vec<StripSettings>, Vec<StripLfo>) {
    // Without lanes nothing changes inside a pass: the pattern's mute and
    // solo hold, read on its first tick.
    let tick_count = if song.automations.is_empty() { 1 } else { span.ticks };
    let positions: Vec<f64> =
        (0..tick_count).map(|tick| song.automation_position_at(span.first_tick + u64::from(tick))).collect();
    let energies = pattern_energies(song, patterns, span);
    let mut settings = Vec::with_capacity(strips.len());
    let mut lfos = Vec::new();
    for (i, &(p, t)) in strips.iter().enumerate() {
        let tracks = &patterns[p].tracks;
        let track = &tracks[t];
        let volumes = volumes(song, tracks, t, &positions);
        let mut strip = strip_settings(track, span.bpm);
        // The track's mute is `volume_at`'s: a lane can switch it off.
        if track.mute && track.volume_lfo.is_none() {
            strip.volume = unmuted_volume(track);
        }
        let mut lfo =
            strip_lfo(i, track, span.first_tick, span.ticks).unwrap_or(StripLfo { track: i, ..StripLfo::default() });
        set_per_tick(&mut strip.volume, &mut lfo.volume, &volumes);
        if !song.automations.is_empty() {
            set_lanes(song, &track.name, &positions, &mut strip, &mut lfo);
        }
        strip.eq_high_db = (strip.eq_high_db + calm_high_db(&energies, patterns, &track.name))
            .clamp(StripSettings::MIN.eq_high_db, StripSettings::MAX.eq_high_db);
        settings.push(strip);
        if !lfo.is_empty() {
            lfos.push(lfo);
        }
    }
    (settings, lfos)
}

/// The patterns `song` plays at the start and at the end of `span`, each
/// with the energy of its clip.
fn pattern_energies(song: &Song, patterns: &[Pattern], span: Span) -> Vec<(usize, f64)> {
    let last_tick = span.first_tick + u64::from(span.ticks.saturating_sub(1));
    let clips = [span.first_tick, last_tick].into_iter().flat_map(|tick| song.active_clips_at(patterns, tick));
    clips.map(|clip| (clip.pattern_index, song.clips[clip.clip_index].energy)).collect()
}

/// What the clips that play a track named `instrument` take off its highs,
/// dB: the most intense of them decides, so a calm clip never darkens what
/// one over it plays as written.
fn calm_high_db(energies: &[(usize, f64)], patterns: &[Pattern], instrument: &str) -> f32 {
    let plays = |&&(p, _): &&(usize, f64)| patterns[p].tracks.iter().any(|track| track.name == instrument);
    let energy = energies.iter().filter(plays).map(|&(_, energy)| energy).max_by(f64::total_cmp);
    (CALM_HIGH_DB * (-energy.unwrap_or(0.0) / ENERGY_MAX).clamp(0.0, 1.0)) as f32
}

/// The volume the song sets track `t` of `tracks` to at each of
/// `positions`: 0 where silent, a lane's level, `None` where it leaves the
/// track's own. Silence only changes from step to step: it is read once a step.
fn volumes(song: &Song, tracks: &[Track], t: usize, positions: &[f64]) -> Vec<Option<f32>> {
    let name = &tracks[t].name;
    let mut silence: Option<(u32, bool)> = None;
    let mut volumes = Vec::with_capacity(positions.len());
    for &position in positions {
        let step = position.floor() as u32;
        let is_silent = match silence {
            Some((at, is_silent)) if at == step => is_silent,
            _ => {
                let silent_now = is_silent(tracks, t, &song.automations, step);
                silence = Some((step, silent_now));
                silent_now
            }
        };
        volumes.push(if is_silent {
            Some(0.0)
        } else {
            lanes_value_at_position(&song.automations, name, AutomationTarget::Volume, position)
                .map(|level| volume_gain(level) as f32)
        });
    }
    volumes
}

/// `strip` and `lfo` with the lanes of `instrument` other than its volume,
/// mute and solo set over them, at each of `positions`.
fn set_lanes(song: &Song, instrument: &str, positions: &[f64], strip: &mut StripSettings, lfo: &mut StripLfo) {
    set_levels(strip, lfo, |target| lane_values(song, instrument, target, positions));
}

/// What the lanes of `song` set `target` of `instrument` to at each of
/// `positions`, in the control's unit; empty when no lane is for it.
fn lane_values(song: &Song, instrument: &str, target: AutomationTarget, positions: &[f64]) -> Vec<Option<f32>> {
    if !song.automations.iter().any(|lane| lane.plays_for(instrument, target)) {
        return Vec::new();
    }
    let value_at = |&position: &f64| {
        lanes_value_at_position(&song.automations, instrument, target, position)
            .map(|value| target.to_control(value) as f32)
    };
    positions.iter().map(value_at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Library;
    use ordrumbox_core::automation::{AutomationLane, AutomationStroke, AutomationTarget};
    use ordrumbox_core::steps::TICK;

    #[test]
    fn a_mute_lane_cuts_its_strip_from_its_step() {
        let (mut library, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"a","tracks":[{"name":"KICK"},{"name":"HAT"}]}],
                "songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2}]}]}"#,
        )
        .unwrap();
        let mut lane = AutomationLane::new("KICK", AutomationTarget::Mute);
        lane.paint(8, u32::MAX, AutomationStroke::Fill(Some(1.0))); // from the middle of the first measure on
        library.songs[0].automations.push(lane);
        let (song, patterns) = (&library.songs[0], &library.patterns);
        let strips = [(0, 0), (0, 1)];
        let ticks = TICK * 4;
        let span = |measure: u64| Span { first_tick: measure * u64::from(ticks), ticks, bpm: 120.0 };

        let (settings, lfos) = settings_and_lfos(song, patterns, &strips, span(0));
        assert_eq!((settings[0].volume, settings[1].volume), (1.0, 1.0));
        assert_eq!(lfos.len(), 1, "only the strip that switches");
        let volume = &lfos[0].volume;
        assert_eq!((lfos[0].track, volume.len()), (0, ticks as usize));
        let half = (ticks / 2) as usize;
        assert!(volume[..half].iter().all(|&v| v == 1.0) && volume[half..].iter().all(|&v| v == 0.0));

        // Muted for the whole second measure: silent, as a muted track is.
        let (settings, lfos) = settings_and_lfos(song, patterns, &strips, span(1));
        assert_eq!((settings[0].volume, settings[1].volume), (0.0, 1.0));
        assert!(lfos.is_empty());
    }

    #[test]
    fn a_calm_clip_darkens_what_only_it_plays() {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"a","tracks":[{"name":"KICK","eqHighDb":-6},{"name":"HAT"}]},
                {"id":"b","name":"b","tracks":[{"name":"HAT"}]}],
                "songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2,"energy":-100},
                {"pattern":"b","startMeasure":1,"measureCount":2},{"pattern":"a","startMeasure":2,"energy":100}]}]}"#,
        )
        .unwrap();
        let ticks = TICK * 4;
        let highs = |measure: u64| {
            let span = Span { first_tick: measure * u64::from(ticks), ticks, bpm: 120.0 };
            let (settings, _) = settings_and_lfos(&library.songs[0], &library.patterns, &[(0, 0), (0, 1)], span);
            [settings[0].eq_high_db, settings[1].eq_high_db]
        };
        assert_eq!(highs(0), [-12.0, -10.0], "kept within the equalizer's range");
        assert_eq!(highs(1), [-12.0, 0.0], "the clip over it plays the hat as written");
        assert_eq!(highs(2), [-6.0, 0.0], "an intense clip leaves the timbre");
    }

    #[test]
    fn a_volume_lane_sets_its_strip_s_level() {
        let (mut library, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"a","tracks":[{"name":"KICK","volume":0.8},{"name":"SNARE","volume":0.6,"mute":true}]}],
                "songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2}]}]}"#,
        )
        .unwrap();
        let mut lane = AutomationLane::new("KICK", AutomationTarget::Volume);
        lane.paint(4, 7, AutomationStroke::Fill(Some(0.75))); // the second beat
        lane.paint(16, u32::MAX, AutomationStroke::Fill(Some(1.0)));
        lane.paint(10, 12, AutomationStroke::Line((10, 0.5), (12, 1.0))); // a line on the third beat
        library.songs[0].automations.push(lane);
        let mut unmute = AutomationLane::new("SNARE", AutomationTarget::Mute);
        unmute.paint(0, u32::MAX, AutomationStroke::Fill(Some(0.0)));
        library.songs[0].automations.push(unmute);
        let (song, patterns) = (&library.songs[0], &library.patterns);
        let ticks = TICK * 4;
        let span = |measure: u64| Span { first_tick: measure * u64::from(ticks), ticks, bpm: 120.0 };

        let (settings, lfos) = settings_and_lfos(song, patterns, &[(0, 0), (0, 1)], span(0));
        assert_eq!(settings[0].volume, 0.8, "the track's own at first");
        assert_eq!(settings[1].volume, 0.6, "muted in its pattern, switched back on by its lane");
        let volume = &lfos[0].volume;
        let (beat, step) = ((ticks / 4) as usize, (ticks / 16) as usize);
        let at = |level: f64| volume_gain(level) as f32;
        assert_eq!([volume[0], volume[beat], volume[2 * beat]], [0.8, at(0.75), 0.8], "the lane's, in dB, on its beat");
        let line = &volume[10 * step..12 * step];
        assert_eq!((line[0], line[step]), (at(0.5), at(0.75)), "each step of the line");
        assert!(line.windows(2).all(|pair| pair[0] < pair[1]), "gliding from tick to tick");

        let (settings, lfos) = settings_and_lfos(song, patterns, &[(0, 0)], span(1));
        assert_eq!(settings[0].volume, 1.0, "the whole pass at the lane's level");
        assert!(lfos.is_empty());
    }

    #[test]
    fn pan_cutoff_and_q_lanes_set_their_strip() {
        let (mut library, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"a","tracks":[{"name":"KICK","pan":0.2},{"name":"HAT","filterType":"highpass","filterQ":2}]}],
                "songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2}]}]}"#,
        )
        .unwrap();
        let lanes = [
            (AutomationTarget::Pan, "KICK", 8, AutomationStroke::Fill(Some(0.0))),
            (AutomationTarget::Cutoff, "KICK", 0, AutomationStroke::Fill(Some(0.5))),
            (AutomationTarget::Q, "HAT", 0, AutomationStroke::Line((0, 0.0), (16, 1.0))),
        ];
        for (target, instrument, from, stroke) in lanes {
            let mut lane = AutomationLane::new(instrument, target);
            lane.paint(from, u32::MAX, stroke);
            library.songs[0].automations.push(lane);
        }
        let (song, patterns) = (&library.songs[0], &library.patterns);
        let ticks = TICK * 4;
        let span = |measure: u64| Span { first_tick: measure * u64::from(ticks), ticks, bpm: 120.0 };

        let (settings, lfos) = settings_and_lfos(song, patterns, &[(0, 0), (0, 1)], span(0));
        let cutoff = AutomationTarget::Cutoff.to_control(0.5) as f32;
        assert_eq!((settings[0].filter_on, settings[0].cutoff), (1.0, cutoff), "its filter switched on by its lane");
        assert!(lfos[0].cutoff.is_empty() && lfos[0].volume.is_empty() && lfos[0].q.is_empty());
        let half = (ticks / 2) as usize;
        let pan = &lfos[0].pan;
        assert!(pan[..half].iter().all(|&v| v == 0.2) && pan[half..].iter().all(|&v| v == -1.0), "its own, then left");
        let q = &lfos[1].q;
        assert_eq!((q.len(), q[0]), (ticks as usize, 0.707));
        assert!(q.windows(2).all(|pair| pair[0] <= pair[1]) && q[ticks as usize - 1] > 17.0, "a line, rising");

        let (settings, lfos) = settings_and_lfos(song, patterns, &[(0, 0), (0, 1)], span(1));
        assert_eq!((settings[0].pan, settings[1].q), (-1.0, 18.707), "held for the whole pass");
        assert!(lfos.is_empty());
    }

    #[test]
    fn a_send_lane_takes_the_place_of_the_lfo_where_it_sets_a_level() {
        let (mut library, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"a","tracks":[{"name":"SNARE","echoSend":0.1,
                "echoSendLfo":{"sync":"1/1","min":0.6,"max":0.6}}]}],
                "songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2}]}]}"#,
        )
        .unwrap();
        let mut lane = AutomationLane::new("SNARE", AutomationTarget::EchoSend);
        lane.paint(8, u32::MAX, AutomationStroke::Fill(Some(1.0)));
        library.songs[0].automations.push(lane);
        let ticks = TICK * 4;
        let echo = |measure: u64| {
            let span = Span { first_tick: measure * u64::from(ticks), ticks, bpm: 120.0 };
            let (settings, lfos) = settings_and_lfos(&library.songs[0], &library.patterns, &[(0, 0)], span);
            (settings[0].echo_send, lfos.into_iter().flat_map(|lfo| lfo.controls).collect::<Vec<_>>())
        };
        let (_, controls) = echo(0);
        let [(AutomationTarget::EchoSend, line)] = &controls[..] else { panic!("one line for the send: {controls:?}") };
        let half = (ticks / 2) as usize;
        assert!(line[..half].iter().all(|&v| v == 0.6) && line[half..].iter().all(|&v| v == 1.0), "the LFO, the lane");
        assert_eq!(echo(1), (1.0, Vec::new()), "the lane alone for the whole pass");
    }

    #[test]
    fn send_and_effect_lanes_set_their_strip() {
        let (mut library, _) = Library::parse(
            r#"{"patterns":[{"id":"a","name":"a","tracks":[{"name":"SNARE","echoSend":0.1},{"name":"HAT","delayType":"slap"}]}],
                "songs":[{"name":"s","clips":[{"pattern":"a","startMeasure":0,"measureCount":2}]}]}"#,
        )
        .unwrap();
        let lanes = [
            (AutomationTarget::EchoSend, "SNARE", 12, AutomationStroke::Fill(Some(1.0))),
            (AutomationTarget::Saturation, "SNARE", 0, AutomationStroke::Fill(Some(0.5))),
            (AutomationTarget::DelayFeedback, "HAT", 0, AutomationStroke::Fill(Some(1.0))),
        ];
        for (target, instrument, from, stroke) in lanes {
            let mut lane = AutomationLane::new(instrument, target);
            lane.paint(from, u32::MAX, stroke);
            library.songs[0].automations.push(lane);
        }
        let (song, patterns) = (&library.songs[0], &library.patterns);
        let ticks = TICK * 4;
        let span = Span { first_tick: 0, ticks, bpm: 120.0 };

        let (settings, lfos) = settings_and_lfos(song, patterns, &[(0, 0), (0, 1)], span);
        let saturation = crate::strip_settings::saturation_amount(&settings[0]);
        assert!((saturation - 0.5).abs() < 1e-6, "held for the pass: {saturation}");
        assert_eq!(settings[1].delay_feedback, 0.0, "a slap stays one echo");
        assert_eq!(lfos.len(), 1, "only the send changes inside the pass");
        let [(target, echo)] = lfos[0].controls.as_slice() else { panic!("one control") };
        let last_beat = (3 * ticks / 4) as usize;
        assert_eq!(*target, AutomationTarget::EchoSend);
        assert!(echo[..last_beat].iter().all(|&v| v == 0.1) && echo[last_beat..].iter().all(|&v| v == 1.0));

        let mut strip = settings[0];
        lfos[0].apply(last_beat, &mut strip);
        assert_eq!(strip.echo_send, 1.0, "set on the strip on its tick");
    }
}
