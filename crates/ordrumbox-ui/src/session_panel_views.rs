//! What the editors' widgets show, built at every frame from the library,
//! the kits and the player: the track editor's tabs, the sound a track
//! plays, the note editor's note, the kit editor's controls.

use ordrumbox_core::arp::ArpDirection;
use ordrumbox_core::drum_taxonomy::instrument_family;
use ordrumbox_core::instruments::catalog;
use ordrumbox_core::{Note, Track};
use ordrumbox_engine::analysis::{self, Analysis};
use ordrumbox_engine::assign::{assign_track, substitute_for};
use ordrumbox_engine::kit::KitSample;
use ordrumbox_engine::kit::edit::find_path;
use ordrumbox_engine::{SampleBank, SynthPresets, TrackSound};
use ordrumbox_logic::{compose, generate};

use super::Session;
use super::session_edit::DEFAULT_TRACK_NAME;
use super::session_panel::NoteTarget;
use super::session_selection::NoteFocus;
use crate::control::to_fixed_text;
use crate::editors::{
    self, Choice, ComposeView, FrontPanelView, KitControls, LFO_TARGETS, NoteView, SampleBar, TrackView,
};
use crate::sample_overlay::{Overlay, Shape};
use crate::view::SoundLabel;

/// What a track plays, before it is worded for the grid or a tooltip.
#[derive(Debug)]
enum Sounding {
    /// The sample at `path` (`kit/file.wav`), standing in for the `wanted`
    /// instrument when the track's own is not in the kit.
    Sample {
        path: String,
        wanted: Option<String>,
    },
    /// A synth preset, by its key when it has one.
    Synth(Option<String>),
    Nothing,
}

impl Session {
    /// What track `t` plays: what the player assigned it, else its first
    /// pick (from no sample before the kits are loaded).
    pub(super) fn track_sound(&self, t: usize) -> TrackSound {
        self.track_sound_in(self.pattern_index, t)
    }

    /// What track `t` of pattern `p` plays, as [`Session::track_sound`].
    fn track_sound_in(&self, p: usize, t: usize) -> TrackSound {
        let Some(track) = self.track_in(p, t) else { return TrackSound::None };
        if let Some(c) = self.playback.controller() {
            return c.track_sound(self.editor.library(), p, t);
        }
        let no_samples = SampleBank::default();
        let bank = self.render.as_ref().map_or(&no_samples, |render| &*render.bank);
        let kit = self.kit().map_or("", |k| k.name.as_str());
        assign_track(track, bank, kit, &self.synths.presets, &mut |_| 0)
    }

    /// The bank the tracks play from: the playback's, else the render's.
    pub(super) fn shown_bank(&self) -> Option<&SampleBank> {
        self.playback.controller().map(|c| &**c.bank()).or_else(|| self.render.as_ref().map(|r| &*r.bank))
    }

    /// Track `t` of pattern `p`.
    fn track_in(&self, p: usize, t: usize) -> Option<&Track> {
        self.editor.library().patterns.get(p)?.tracks.get(t)
    }

    /// What track `t` of pattern `p` plays, before it is worded; `None` when
    /// that is not known (no such track, a sample the bank does not hold).
    fn track_sounding(&self, p: usize, t: usize) -> Option<Sounding> {
        let track = self.track_in(p, t)?;
        Some(match self.track_sound_in(p, t) {
            TrackSound::Sample(i) => {
                let sample = &self.shown_bank()?.get(i)?.sample;
                // A sample picked for want of the track's own instrument says so.
                let wanted = substitute_for(&track.name, sample.key.as_deref()).filter(|_| track.auto_assign);
                Sounding::Sample { path: sample.path.clone(), wanted }
            }
            TrackSound::Synth { key, .. } => Sounding::Synth(Some(key)),
            TrackSound::None if track.use_synth => Sounding::Synth(track.synth_preset.clone()),
            TrackSound::None => match &track.sample_path {
                Some(path) if !track.auto_assign => Sounding::Sample { path: path.clone(), wanted: None },
                _ => Sounding::Nothing,
            },
        })
    }

    /// What track `t` plays, in full (its name's tooltip): its sample
    /// (`kit/file`, after `for CONGAS:` when it stands in for the track's
    /// instrument), its synth preset, or that it has none.
    pub(super) fn track_sound_label(&self, t: usize) -> String {
        match self.track_sounding(self.pattern_index, t) {
            None => String::new(),
            Some(Sounding::Sample { path, wanted: Some(wanted) }) => format!("for {wanted}: {path}"),
            Some(Sounding::Sample { path, wanted: None }) => path,
            Some(Sounding::Synth(Some(key))) => format!("synth {key}"),
            Some(Sounding::Synth(None)) => "synth".to_owned(),
            Some(Sounding::Nothing) => "no sound".to_owned(),
        }
    }

    /// Track `t` of pattern `p` in the track editor's list: its name, then
    /// what it plays, `KICK - matt/KICK` or `BASS - synth sub`.
    pub(super) fn track_with_sound(&self, p: usize, t: usize) -> String {
        let name = self.track_in(p, t).map_or("", |track| track.name.as_str());
        let sound = match self.track_sounding(p, t) {
            None => return name.to_owned(),
            Some(Sounding::Sample { path, .. }) => {
                let SoundLabel { source, name } = SoundLabel::sample(&path);
                format!("{source}/{name}")
            }
            Some(Sounding::Synth(key)) => format!("synth {}", key.unwrap_or_default()),
            Some(Sounding::Nothing) => "no sound".to_owned(),
        };
        format!("{name} - {sound}")
    }

    /// What the grid shows under track `t`'s name: where its sound comes
    /// from (its kit, `synth`) above the sound's own name (the sample's file
    /// without its extension, the preset).
    pub(super) fn track_sound_lines(&self, t: usize) -> SoundLabel {
        match self.track_sounding(self.pattern_index, t) {
            None => SoundLabel::default(),
            Some(Sounding::Sample { path, wanted }) => {
                let sample = SoundLabel::sample(&path);
                match wanted {
                    Some(wanted) => SoundLabel { source: format!("for {wanted}: {}", sample.source), ..sample },
                    None => sample,
                }
            }
            Some(Sounding::Synth(key)) => SoundLabel { source: "synth".to_owned(), name: key.unwrap_or_default() },
            Some(Sounding::Nothing) => SoundLabel { source: String::new(), name: "no sound".to_owned() },
        }
    }

    /// The path of the sample track `t` plays (none for a synth track).
    pub(super) fn track_sample_path(&self, t: usize) -> Option<String> {
        let track = self.track(t)?;
        if track.use_synth {
            return None;
        }
        match self.track_sound(t) {
            TrackSound::Sample(i) => self.shown_bank()?.get(i).map(|s| s.sample.path.clone()),
            _ => track.sample_path.clone().filter(|_| !track.auto_assign),
        }
    }

    /// Where the sample track `t` plays is in the kits: kit and index.
    pub(super) fn track_kit_sample(&self, t: usize) -> Option<(usize, usize)> {
        find_path(self.kits.kits(), &self.track_sample_path(t)?)
    }

    fn analysis_of(&self, path: &str) -> Option<Analysis> {
        if let Some(a) = self.track_analysis.borrow().get(path) {
            return Some(a.clone());
        }
        let analysis = analysis::analyze(self.kits.buffer(path)?);
        self.track_analysis.borrow_mut().insert(path.to_owned(), analysis.clone());
        Some(analysis)
    }

    /// The other tracks of the pattern, which can key `track`, `none` first.
    fn sidechain_choice(&self, track: &Track) -> Choice {
        let source = track.sidechain_source.as_str();
        let mut sidechain_values = vec![String::new()];
        let tracks = self.pattern().map_or(&[][..], |p| p.tracks.as_slice());
        sidechain_values.extend(tracks.iter().map(|other| other.name.clone()).filter(|name| *name != track.name));
        if !source.is_empty() && !sidechain_values.iter().any(|name| name == source) {
            // A key the pattern lacks (a song's other pattern has it): kept, shown.
            sidechain_values.push(source.to_owned());
        }
        let sidechain_labels = sidechain_values.iter().map(|n| if n.is_empty() { "none".into() } else { n.clone() });
        let labels = sidechain_labels.collect();
        Choice::labelled(sidechain_values, labels, source)
    }

    /// The samples of the instrument `current_id`, the current kit's first;
    /// `current_path` is the one the track plays.
    fn sample_choice(&self, track: &Track, current_id: &str, current_path: &str) -> Choice {
        let found = self.samples_for(current_id);
        if found.is_empty() && !track.use_synth {
            return Choice { values: vec![String::new()], labels: vec!["— no samples —".into()], selected: 0 };
        }
        let mut values: Vec<String> = found.iter().map(|(_, path, _)| path.clone()).collect();
        let mut labels: Vec<String> = found.iter().map(|(kit, _, name)| format!("{kit}/{name}")).collect();
        if track.use_synth {
            // A synth track plays no sample: `none` first, shown (its empty
            // value is ignored when picked; a sample turns the synth off).
            values.insert(0, String::new());
            labels.insert(0, "none".into());
            return Choice { selected: 0, values, labels };
        }
        Choice::labelled(values, labels, current_path)
    }

    pub(super) fn track_view(&self, t: usize) -> Option<TrackView<'_>> {
        let track = self.track(t)?;
        let path = self.track_sample_path(t);
        let place = path.as_deref().and_then(|p| find_path(self.kits.kits(), p));
        let kit_sample = place.and_then(|(k, i)| self.kits.sample(k, i));
        let (decay, shape, sample) = self.sample_bar(track, path.as_deref(), kit_sample);
        let (instruments, current_id) = self.instrument_choice(track, kit_sample);

        let sidechains = self.sidechain_choice(track);

        // Samples of that instrument: the current kit's first.
        let current_path = path.or_else(|| track.sample_path.clone()).unwrap_or_default();
        let samples = self.sample_choice(track, &current_id, &current_path);

        let synths = self.synth_choice(t);
        let front_panel = self.front_panel_view(t, &current_id);

        let mut lfo = lfo_now(track, self.playback.tick());
        self.show_lanes_on_knobs(t, &mut lfo);
        let bpm = self.playing_bpm();
        let compose = self.compose_view(track);
        let pattern_groove_amount = self.pattern().map_or(0.0, |p| p.groove_amount);
        Some(TrackView {
            track,
            tracks: self.track_choice(t),
            sample,
            decay,
            shape,
            instruments,
            sidechains,
            samples,
            synths,
            lfo,
            bpm,
            pattern_groove_amount,
            compose,
            front_panel,
            chords: self.chords_view(),
        })
    }

    /// The sample bar of the sample at `path`: its decay end (0 without a
    /// decay), its shape, and its analysis worded with its envelope.
    fn sample_bar(
        &self,
        track: &Track,
        path: Option<&str>,
        kit_sample: Option<&KitSample>,
    ) -> (f64, Shape, Option<SampleBar>) {
        let decay = kit_sample.and_then(|s| s.decay_ms).unwrap_or(0.0);
        let analysis = path.filter(|_| !track.use_synth).and_then(|p| self.analysis_of(p));
        let duration_ms = analysis.as_ref().map_or(0.0, |a| a.duration_seconds * 1000.0);
        let shape = kit_sample.map_or_else(Shape::default, |s| Shape::of(s, duration_ms));
        let overlay = Overlay::new(&shape);
        let sample = analysis.map(|a| {
            let pitch = a.note.map_or_else(|| "—".to_owned(), |n| format!("{}{}", n.name, n.octave));
            let duration = format!("{} ms", to_fixed_text(a.duration_seconds * 1000.0, 0));
            let peak = format!("{} dB", to_fixed_text(a.peak_db, 1));
            SampleBar { info: format!("{pitch} · {duration} · {peak}"), envelope: a.envelope, overlay }
        });
        (decay, shape, sample)
    }

    /// The instruments that have samples, sorted, and the track's: its
    /// sample's, else its name's, else the first.
    fn instrument_choice(&self, track: &Track, kit_sample: Option<&KitSample>) -> (Choice, String) {
        let keys = self.sampled_instruments();
        let mut ids: Vec<String> =
            catalog().instruments.iter().map(|i| i.id.clone()).filter(|id| keys.contains(id.as_str())).collect();
        ids.sort();
        let current_id = match kit_sample.and_then(|s| s.key.as_deref()) {
            Some(key) if keys.contains(key) => key.to_owned(),
            _ if keys.contains(track.name.as_str()) => track.name.clone(),
            _ => ids.first().cloned().unwrap_or_else(|| DEFAULT_TRACK_NAME.into()),
        };
        (Choice::select(ids, &current_id), current_id)
    }

    /// How a drum track plays its pattern's style (the style the
    /// generation last learned, else the written one).
    fn compose_view(&self, track: &Track) -> Option<ComposeView> {
        if !instrument_family(&track.name).is_drum() {
            return None;
        }
        let name = generate::pattern_style_name(self.pattern()?)?;
        let style = self.generators.shown_styles().get(&name)?;
        let macros = self.pattern()?.macros;
        let shown = compose::track_settings(track, style, macros)?;
        Some(ComposeView { style: style.name.clone(), shown })
    }

    /// The instruments some kit has a sample of.
    pub(super) fn sampled_instruments(&self) -> std::collections::HashSet<String> {
        self.kits.kits().iter().flat_map(|k| k.samples.iter().filter_map(|s| s.key.clone())).collect()
    }

    /// Every sample of instrument `id`: (kit, path, name), the current kit's
    /// first, then by kit and name.
    pub(super) fn samples_for(&self, id: &str) -> Vec<(String, String, String)> {
        let current = self.kit().map_or("", |k| k.name.as_str());
        let mut found: Vec<(String, String, String)> = self
            .kits
            .kits()
            .iter()
            .flat_map(|kit| {
                kit.samples
                    .iter()
                    .filter(|s| s.key.as_deref() == Some(id))
                    .map(|s| (kit.name.clone(), s.path.clone(), s.shown_name().to_owned()))
            })
            .collect();
        found.sort_by(|a, b| {
            (a.0 != current)
                .cmp(&(b.0 != current))
                .then_with(|| editors::name_cmp(&a.0, &b.0))
                .then_with(|| editors::name_cmp(&a.2, &b.2))
        });
        found
    }

    pub(super) fn note_target(&self, t: usize) -> NoteTarget {
        let Some(track) = self.track(t) else { return NoteTarget::Detached };
        if let Some((_, n)) = self.selection.selected.filter(|&(st, n)| st == t && n < track.notes.len()) {
            return NoteTarget::Note(n);
        }
        match self.selection.note_focus {
            Some(NoteFocus::Step { track: ft, beat, step }) if ft == t => {
                match track.notes.iter().position(|n| n.is_at(beat, step)) {
                    Some(n) => NoteTarget::Note(n),
                    None => NoteTarget::Empty { beat, step },
                }
            }
            _ if track.notes.is_empty() => NoteTarget::Detached,
            _ => NoteTarget::Note(0),
        }
    }

    /// The note the note editor shows (its copy for a detached note).
    pub(super) fn shown_note(&self, t: usize) -> Option<Note> {
        match self.note_target(t) {
            NoteTarget::Note(n) => self.track(t)?.notes.get(n).cloned(),
            NoteTarget::Empty { .. } => None,
            NoteTarget::Detached => Some(
                self.selection
                    .detached
                    .as_ref()
                    .filter(|detached| detached.track == t)
                    .map_or_else(Note::default, |detached| detached.note.clone()),
            ),
        }
    }

    pub(super) fn note_view(&self, t: usize) -> NoteView {
        let name = self.track(t).map_or("", |tr| tr.name.as_str());
        let note = self.shown_note(t);
        let title = match (self.note_target(t), &note) {
            (NoteTarget::Empty { beat, step }, _) => {
                format!("Note: {name} [beat {} step {}] — no note", beat + 1, step + 1)
            }
            (_, Some(n)) => format!("Note: {name} [beat {} step {}]", n.beat + 1, n.step + 1),
            _ => format!("Note: {name}"),
        };
        let Some(n) = &note else {
            return NoteView {
                title,
                note: None,
                scales: Choice::default(),
                arp_direction: Choice::default(),
                arp_range: 0,
                arp_octaves: 1,
            };
        };
        let state = editors::arp_state(n, &self.generators.scales);
        let names: Vec<String> = self.generators.scales.names().map(str::to_owned).collect();
        let scale = n.arp_scale.clone().unwrap_or_else(|| state.scale.clone());
        let scales = Choice::select(names, &scale);
        let directions: Vec<String> = ArpDirection::ALL.iter().map(|d| d.name().to_owned()).collect();
        let direction = n.arp_direction.unwrap_or(state.direction);
        let arp_direction = Choice::select(directions, direction.name());
        NoteView { title, note, scales, arp_direction, arp_range: state.range, arp_octaves: state.octaves }
    }

    pub(super) fn kit_controls(&self) -> Option<KitControls> {
        let sample = self.kit_editor.sample?;
        let kit_sample = self.kits.sample(self.kit_index, sample)?;
        let names: Vec<String> = self.kits.kits().iter().map(|k| k.name.clone()).collect();
        let kits =
            Choice { selected: self.kit_index.min(names.len().saturating_sub(1)), values: names, labels: Vec::new() };
        let duration_ms = (self.kit_editor.analysis.as_ref())
            .filter(|(path, _)| *path == kit_sample.path)
            .map_or(0.0, |(_, a)| a.duration_seconds * 1000.0);
        Some(KitControls {
            kits,
            gain: kit_sample.gain_db,
            transpose: kit_sample.transpose,
            decay: kit_sample.decay_ms.unwrap_or(0.0),
            shape: Shape::of(kit_sample, duration_ms),
        })
    }
}

/// The synth presets, `current` the one shown (the first when there is
/// none; whether the track plays it is the cartridge's LED). A current key
/// no preset has is listed after them.
fn synth_choice(presets: &SynthPresets, current: Option<&str>) -> Choice {
    let mut values: Vec<String> = presets.keys().into_iter().map(str::to_owned).collect();
    let Some(current) = current else { return Choice { selected: 0, values, labels: Vec::new() } };
    if !values.iter().any(|value| value == current) {
        values.push(current.to_owned());
    }
    Choice::select(values, current)
}

impl Session {
    /// The preset track `t`'s synth cartridge shows: for a synth track, the
    /// one it plays (the player's pick when it names none, or one that is
    /// gone); else its own; `None` for a sample track without one.
    pub(super) fn shown_preset(&self, t: usize) -> Option<String> {
        let track = self.track(t)?;
        match self.track_sound(t) {
            TrackSound::Synth { key, .. } if track.use_synth => Some(key),
            _ => track.synth_preset.clone(),
        }
    }

    /// The synth presets of track `t`'s cartridge, the one it shows selected.
    pub(super) fn synth_choice(&self, t: usize) -> Choice {
        synth_choice(&self.synths.presets, self.shown_preset(t).as_deref())
    }

    /// The front panel of track `t`, whose instrument is `instrument`: lit
    /// while it plays a synth preset.
    pub(super) fn front_panel_view(&self, t: usize, instrument: &str) -> FrontPanelView {
        let is_playing = self.track(t).is_some_and(|track| track.use_synth);
        FrontPanelView::of(&self.synths.presets, self.shown_preset(t).as_deref(), is_playing, instrument)
    }
}

/// The values of the track's LFOs at `tick`, the playback's (the LFO step
/// watch); none while stopped.
fn lfo_now(track: &Track, tick: Option<u64>) -> Vec<(&'static str, f64)> {
    match tick {
        Some(tick) => LFO_TARGETS
            .iter()
            .filter_map(|target| {
                let object = track.field(target.lfo_key)?;
                Some((target.prop.key, ordrumbox_core::lfo::value(object.as_object()?, tick as f64)))
            })
            .collect(),
        None => Vec::new(),
    }
}
