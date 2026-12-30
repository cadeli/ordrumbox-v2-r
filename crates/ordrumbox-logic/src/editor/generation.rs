//! Generating notes and importing MIDI (only when asked for).

use super::Editor;
use super::names::free_pattern_name_in;
use crate::UndoStep;
use crate::generate::{AutoGenerator, MelodicKind, Options};
use crate::{generate, midi};
use ordrumbox_core::Macro;
use ordrumbox_core::Rng;
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::ids::{TakenIds, slugify};
use ordrumbox_core::pattern_macros::{MACRO_MAX, MACRO_NEUTRAL};
use ordrumbox_core::scales::OCTAVE;
use ordrumbox_core::{Pattern, Scales, Styles, Track};

/// What to tell the user of a track generation may not change.
fn locked(track: &Track) -> String {
    format!("{} is locked: unlock it (composeLock) for new notes", track.name)
}

impl Editor {
    /// Shift+B: a new pattern made in a style (style `style`, else a drawn
    /// one): its tracks, meter and lines, the library at the style's tempo,
    /// one undo step; its index.
    pub fn generate_pattern(&mut self, scales: &Scales, styles: &Styles, style: Option<&str>, rng: &mut Rng) -> usize {
        let mut pattern = self.blank_pattern(None);
        let options = Options::in_style(style);
        let mut g = AutoGenerator::new(scales, styles, rng);
        generate::restyle_pattern(&mut g, &mut pattern, &options);
        let tempo = g.tempo();
        let description = format!("Generate pattern \"{}\"", pattern.display_name());
        let index = self.batch(&description, |e| {
            e.set_style_tempo(tempo);
            e.edit_patterns(description.clone(), |patterns| {
                patterns.push(pattern);
                patterns.len() - 1
            })
        });
        self.add_try(index);
        index
    }

    /// The library at the tempo a style drew, when it drew one.
    pub(super) fn set_style_tempo(&mut self, tempo: Option<f64>) {
        if let Some(bpm) = tempo {
            self.set_bpm(bpm, UndoStep::Own);
        }
    }

    /// ♫ (B): pattern `p` made again in style `style` (else its own, else a
    /// drawn one), locked tracks kept, the library at the style's tempo; one
    /// undo step.
    pub fn regenerate_pattern(
        &mut self,
        p: usize,
        scales: &Scales,
        styles: &Styles,
        style: Option<&str>,
        rng: &mut Rng,
    ) -> bool {
        let options = Options::in_style(style);
        let Some(pattern) = self.library.patterns.get(p) else { return false };
        let description = format!("Generate \"{}\"", pattern.display_name());
        self.trying(p, |e| {
            e.batch(&description, |e| {
                let mut g = AutoGenerator::new(scales, styles, rng);
                e.edit(
                    p,
                    |_| description.clone(),
                    None,
                    |pattern| generate::restyle_pattern(&mut g, pattern, &options),
                );
                let tempo = g.tempo();
                e.set_style_tempo(tempo);
            });
        });
        true
    }

    /// `setPatternMacro`: generation macro `m` of pattern `p` (0–100) set to `value`, its lines made again from its seed; a drag is
    /// one undo step.
    pub fn recompose_pattern_macro(
        &mut self,
        p: usize,
        m: Macro,
        value: f64,
        (scales, styles): (&Scales, &Styles),
        rng: &mut Rng,
    ) -> bool {
        self.edit_macro(p, m, value, |pattern| {
            generate::recompose(&mut AutoGenerator::new(scales, styles, rng), pattern);
        })
    }

    /// Generation macro `m` of pattern `p` (0–100) set to `value`, the notes as they are: the next generation follows it; a
    /// drag is one undo step.
    pub fn set_pattern_macro(&mut self, p: usize, m: Macro, value: f64) -> bool {
        self.edit_macro(p, m, value, |_| {})
    }

    /// A macro of pattern `p` written (whole, 0–100), then `then` on the
    /// pattern, in one undo step that a drag coalesces.
    fn edit_macro(&mut self, p: usize, m: Macro, value: f64, then: impl FnOnce(&mut Pattern)) -> bool {
        let value = if value.is_finite() { value.clamp(0.0, MACRO_MAX).round() } else { MACRO_NEUTRAL };
        let coalesce = Some(format!("pattern:{p}:{}", m.key()));
        let label = m.name();
        self.edit(
            p,
            |_| format!("Set {label} → {value}"),
            coalesce,
            |pattern| {
                pattern.macros.set(m, value);
                then(pattern);
            },
        )
        .is_some()
    }

    /// The key of pattern `p` set to `offset` semitones (0–11), the notes as
    /// they are: the next generation is in it; one undo step.
    pub fn set_pattern_key(&mut self, p: usize, offset: i32) -> bool {
        let offset = offset.rem_euclid(OCTAVE);
        self.edit(p, |_| format!("Set key → +{offset}"), None, |pattern| generate::set_key(pattern, f64::from(offset)))
            .is_some()
    }

    /// The scale of pattern `p` set to `scale`, the notes as they are: the
    /// next generation is in it; one undo step.
    pub fn set_pattern_scale(&mut self, p: usize, scale: &str) -> bool {
        self.edit(p, |_| format!("Set scale → {scale}"), None, |pattern| generate::set_scale(pattern, scale)).is_some()
    }

    /// The style of pattern `p` set to `style` (`None`: a drawn one at the
    /// next generation), the notes as they are; one undo step.
    pub fn set_pattern_style(&mut self, p: usize, style: Option<&str>) -> bool {
        let description = |_: &Pattern| format!("Set style → {}", style.unwrap_or("random"));
        self.edit(p, description, None, |pattern| generate::set_style(pattern, style)).is_some()
    }

    /// EVOLVE: every unlocked track of pattern `p` in auto mode, or all out of
    /// it, with those linked to them in the song mode; whether auto mode is
    /// now on. `None` without such a track.
    pub fn toggle_pattern_auto(&mut self, p: usize) -> Option<bool> {
        let mut made = self.library.patterns.get(p)?.clone();
        let is_on = generate::toggle_auto(&mut made)?;
        self.put_auto_mode(p, made, if is_on { "Auto on" } else { "Auto off" }.to_owned(), |_| true);
        Some(is_on)
    }

    /// Perform mode on pattern `p` on or off; whether it is now on.
    pub fn toggle_pattern_perform(&mut self, p: usize) -> Option<bool> {
        let description = |on: &bool| if *on { "Perform on" } else { "Perform off" }.to_owned();
        self.edit_named_by_result(p, description, generate::toggle_perform)
    }

    /// Pattern `p` as `write` makes it, a line asked for, one undo step; the
    /// pattern before and after are among its tries. Whether it changed;
    /// refused, the pattern as it was, when `write` is.
    fn write_line(
        &mut self,
        p: usize,
        description: String,
        write: impl FnOnce(&mut Pattern) -> Result<(), String>,
    ) -> Result<bool, String> {
        let revision = self.revision;
        let before = self.library.patterns.get(p).cloned().ok_or("no such pattern")?;
        let mut made = before.clone();
        write(&mut made)?;
        self.edit(p, |_| description, None, |pattern| *pattern = made);
        self.tries.add(&before, self.library.bpm);
        self.add_try(p);
        Ok(self.revision != revision)
    }

    /// A part of pattern `p`, the tracks of the families `is_in_part` takes, in
    /// or out of auto mode, with those linked to them in the song mode; the
    /// lines written as it goes in are among the pattern's tries. Whether it is
    /// now in.
    fn toggle_part(
        &mut self,
        p: usize,
        [on, off]: [&str; 2],
        is_in_part: impl Fn(InstrumentFamily) -> bool,
        toggle: impl FnOnce(&mut Pattern) -> bool,
    ) -> Result<bool, String> {
        let before = self.library.patterns.get(p).cloned().ok_or("no such pattern")?;
        let mut made = before.clone();
        let is_on = toggle(&mut made);
        self.put_auto_mode(p, made, if is_on { on } else { off }.to_owned(), is_in_part);
        if is_on {
            self.tries.add(&before, self.library.bpm);
            self.add_try(p);
        }
        Ok(is_on)
    }

    /// `Ok` when generation may write the part of pattern `p` that the
    /// families `is_wanted` takes play: whether it has a track for it. Refused
    /// when there is no such pattern, or every track of the part is locked.
    fn check_part(&self, p: usize, is_wanted: impl Fn(InstrumentFamily) -> bool) -> Result<bool, String> {
        let pattern = self.library.patterns.get(p).ok_or("no such pattern")?;
        let mut part = pattern.tracks.iter().filter(|t| is_wanted(instrument_family(&t.name))).peekable();
        let Some(first) = part.peek().copied() else { return Ok(false) };
        if part.all(|t| t.compose_lock) { Err(locked(first)) } else { Ok(true) }
    }

    /// [`Self::check_part`] for a melodic part, whose track is added when
    /// there is none: refused too when there is no room for it.
    fn check_melodic(&self, p: usize, kind: MelodicKind) -> Result<(), String> {
        if self.check_part(p, |family| family == kind.family())? { Ok(()) } else { self.room_for_tracks(p, 1) }
    }

    /// ♫ Drum on pattern `p` (in style `style`, else the pattern's): whether
    /// drum generation is now on. Refused when every drum track is locked.
    pub fn toggle_drums(
        &mut self,
        p: usize,
        scales: &Scales,
        styles: &Styles,
        style: Option<&str>,
        rng: &mut Rng,
    ) -> Result<bool, String> {
        self.check_part(p, InstrumentFamily::is_drum)?;
        let options = Options::in_style(style);
        self.toggle_part(p, ["Generate drums", "Drums auto off"], InstrumentFamily::is_drum, |pattern| {
            generate::toggle_drums(&mut AutoGenerator::new(scales, styles, rng), pattern, &options)
        })
    }

    /// DRUMS on pattern `p` (in style `style`, else the pattern's): new drum
    /// lines, once, one undo step, the melodic tracks as they are; whether it
    /// changed. Refused when every drum track is locked.
    pub fn write_drums(
        &mut self,
        p: usize,
        scales: &Scales,
        styles: &Styles,
        style: Option<&str>,
        rng: &mut Rng,
    ) -> Result<bool, String> {
        self.check_part(p, InstrumentFamily::is_drum)?;
        self.write_line(p, "Generate drums".to_owned(), |pattern| {
            let mut g = AutoGenerator::new(scales, styles, rng);
            generate::write_drums(&mut g, pattern, &Options::in_style(style));
            Ok(())
        })
    }

    /// BASS / CHORDS on pattern `p`: a new line, once, one undo step;
    /// whether it changed. Refused when the track is locked, or there is no
    /// room to add it.
    pub fn write_melodic(
        &mut self,
        p: usize,
        kind: MelodicKind,
        scales: &Scales,
        styles: &Styles,
        rng: &mut Rng,
    ) -> Result<bool, String> {
        self.check_melodic(p, kind)?;
        self.write_line(p, format!("Generate {}", kind.name()), |pattern| {
            generate::write_melodic(&mut AutoGenerator::new(scales, styles, rng), pattern, kind)
        })
    }

    /// ♫ on track `t` of pattern `p`: a new line in the pattern's style, one
    /// undo step, of pattern `p` alone. Whether it changed; refused on a locked
    /// track, and on a drum track the style has no part for.
    pub fn regenerate_track(
        &mut self,
        p: usize,
        t: usize,
        scales: &Scales,
        styles: &Styles,
        rng: &mut Rng,
    ) -> Result<bool, String> {
        let name = self.unlocked_track(p, t)?;
        // Not `edit_track`: the settings drawn (swing, variation, seed) go with
        // the line, which is the pattern's own in the song mode too.
        self.write_line(p, format!("Generate {name}"), |pattern| {
            generate::regenerate_track(&mut AutoGenerator::new(scales, styles, rng), pattern, t)
        })
    }

    /// The name of track `t` of pattern `p`, which generation may change;
    /// refused when there is no such track, or it is locked (`composeLock`).
    fn unlocked_track(&self, p: usize, t: usize) -> Result<String, String> {
        let track = self.library.patterns.get(p).and_then(|pattern| pattern.tracks.get(t)).ok_or("no such track")?;
        if track.compose_lock {
            return Err(locked(track));
        }
        Ok(track.name.clone())
    }

    /// ♫ Bass / ♫ Chords on pattern `p`: whether that generation is now on.
    /// Refused as [`Self::write_melodic`] is.
    pub fn toggle_melodic(
        &mut self,
        p: usize,
        kind: MelodicKind,
        scales: &Scales,
        styles: &Styles,
        rng: &mut Rng,
    ) -> Result<bool, String> {
        self.check_melodic(p, kind)?;
        let descriptions = match kind {
            MelodicKind::Bass => ["Generate bass", "Bass auto off"],
            MelodicKind::Chords => ["Generate chords", "Chords auto off"],
        };
        self.toggle_part(
            p,
            descriptions,
            |family| family == kind.family(),
            |pattern| generate::toggle_melodic(&mut AutoGenerator::new(scales, styles, rng), pattern, kind),
        )
    }

    /// Patterns from the MIDI file `bytes` named `file_name`, one undo step; `roots` are the
    /// samples' root notes. The index of the last new pattern and the
    /// message, or why nothing was imported.
    pub fn import_midi(
        &mut self,
        file_name: &str,
        bytes: &[u8],
        roots: &[(String, f64)],
    ) -> Result<(usize, String), String> {
        let imported = midi::import(file_name, bytes, roots)?;
        let index = self.edit_patterns("Import MIDI file".to_owned(), |patterns| {
            let mut taken: TakenIds = patterns.iter().map(|p| p.id.clone()).collect();
            for mut pattern in imported.patterns {
                pattern.name = Some(free_pattern_name_in(patterns, pattern.display_name()));
                pattern.id = taken.unique_id(&slugify(pattern.display_name()), Pattern::ID_FALLBACK);
                patterns.push(pattern);
            }
            patterns.len() - 1
        });
        Ok((index, imported.message))
    }

    /// Random notes on track `t`; whether it changed. A locked track is refused.
    pub fn randomize_track(&mut self, p: usize, t: usize, rng: &mut Rng) -> Result<bool, String> {
        self.unlocked_track(p, t)?;
        let write = |track: &mut Track| {
            generate::random_track(track, rng);
        };
        let revision = self.revision;
        self.trying(p, |e| e.edit_track(p, t, |track| format!("Random notes on {}", track.name), None, write));
        Ok(self.revision != revision)
    }

    /// The loop start of pattern `p` (loop `index` of the playback): its
    /// tracks in auto mode get new lines. Not an undo step — the lines change
    /// every loop — but a change to save.
    pub fn auto_loop(&mut self, p: usize, index: u64, scales: &Scales, styles: &Styles, rng: &mut Rng) -> bool {
        let Some(pattern) = self.library.patterns.get_mut(p) else { return false };
        if !generate::plays_auto(pattern) {
            return false;
        }
        let changed = generate::run_loop(&mut AutoGenerator::new(scales, styles, rng), pattern, index);
        if changed {
            self.revision += 1;
        }
        changed
    }

    /// Exchange the tracks of pattern `p` with `tracks`: the lines of a loop
    /// generated ahead going in or out. Not an undo step, like [`Self::auto_loop`].
    pub fn swap_tracks(&mut self, p: usize, tracks: &mut Vec<Track>) {
        if let Some(pattern) = self.library.patterns.get_mut(p) {
            std::mem::swap(&mut pattern.tracks, tracks);
            self.revision += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::track::MAX_TRACKS;
    use ordrumbox_core::{Library, json};

    fn editor(tracks: &str) -> Editor {
        let text = format!(r#"{{"patterns":[{{"name":"p","autoGenre":"reggae","tracks":[{tracks}]}}]}}"#);
        Editor::new(Library::parse(&text).unwrap().0)
    }

    fn styles() -> Styles {
        Styles::from_json(&json::parse(&ordrumbox_test_support::asset_text("styles.json")).unwrap()).0
    }

    fn track<'e>(e: &'e Editor, name: &str) -> &'e Track {
        e.library().patterns[0].tracks.iter().find(|t| t.name == name).unwrap()
    }

    fn try_count(e: &Editor) -> usize {
        e.tries().of(&e.library().patterns[0].id).iter().flatten().count()
    }

    #[test]
    fn drums_leave_the_melodic_tracks_as_they_are() {
        let mut e = editor(
            r#"{"name":"KICK","notes":[{}]},{"name":"BASS","notes":[{"step":1,"pitch":5}]},
               {"name":"PIANO","volume":0.3},{"name":"ORGAN","composeLock":true}"#,
        );
        let melodic = e.library().patterns[0].tracks[1..].to_vec();
        for seed in 0..10 {
            let written = e.write_drums(0, &Scales::default(), &styles(), Some("house"), &mut Rng::new(seed));
            assert!(written.is_ok());
            assert_eq!(e.library().patterns[0].tracks[1..], melodic, "seed {seed}");
        }
        assert!(track(&e, "KICK").notes.len() > 1);
    }

    #[test]
    fn a_new_line_is_refused_on_a_part_the_style_does_not_have() {
        let mut e = editor(r#"{"name":"KICK"},{"name":"COWBELL","notes":[{"step":3}]}"#);
        let before = e.library().clone();
        let refused = e.regenerate_track(0, 1, &Scales::default(), &styles(), &mut Rng::new(1));
        assert_eq!(refused, Err("the style reggae has no part for COWBELL".to_owned()));
        assert_eq!(e.library(), &before, "the line is kept");
        assert_eq!((e.history().undo_len(), try_count(&e)), (0, 0));
    }

    #[test]
    fn a_part_is_not_added_to_a_full_pattern() {
        let tracks = vec![r#"{"name":"KICK"}"#; MAX_TRACKS].join(",");
        let mut e = editor(&tracks);
        let (scales, styles, full) = (Scales::default(), styles(), Err("a pattern holds at most 64 tracks".to_owned()));
        for kind in [MelodicKind::Bass, MelodicKind::Chords] {
            assert_eq!(e.write_melodic(0, kind, &scales, &styles, &mut Rng::new(1)), full);
            assert_eq!(e.toggle_melodic(0, kind, &scales, &styles, &mut Rng::new(1)), full);
        }
        assert_eq!(e.library().patterns[0].tracks.len(), MAX_TRACKS);
    }

    #[test]
    fn a_locked_track_does_not_go_in_auto_mode() {
        let mut e = editor(r#"{"name":"KICK"},{"name":"SNARE","composeLock":true},{"name":"BASS","composeLock":true}"#);
        let (scales, styles) = (Scales::default(), styles());
        let refused = e.toggle_melodic(0, MelodicKind::Bass, &scales, &styles, &mut Rng::new(1));
        assert_eq!(refused, Err("BASS is locked: unlock it (composeLock) for new notes".to_owned()));
        assert_eq!(e.toggle_drums(0, &scales, &styles, None, &mut Rng::new(1)), Ok(true));
        assert!(track(&e, "KICK").auto_mode && !track(&e, "SNARE").auto_mode && !track(&e, "BASS").auto_mode);
    }

    #[test]
    fn the_lines_of_a_part_put_in_auto_mode_are_among_the_tries() {
        let mut e = editor(r#"{"name":"KICK","notes":[{"step":3}]}"#);
        let (scales, styles) = (Scales::default(), styles());
        assert_eq!(e.toggle_drums(0, &scales, &styles, None, &mut Rng::new(1)), Ok(true));
        assert_eq!(try_count(&e), 2, "before and after");
        assert_eq!(e.toggle_drums(0, &scales, &styles, None, &mut Rng::new(1)), Ok(false));
        assert_eq!(try_count(&e), 2, "off writes nothing");
    }

    #[test]
    fn a_melodic_line_ends_with_its_track() {
        for beat_count in [1, 2, 3] {
            let mut e = editor("");
            e.library.patterns[0].beat_count = beat_count;
            e.library.patterns[0].tracks = vec![Track::new("BASS", beat_count, 4), Track::new("PIANO", beat_count, 4)];
            for seed in 0..20 {
                for t in 0..2 {
                    e.regenerate_track(0, t, &Scales::default(), &styles(), &mut Rng::new(seed)).unwrap();
                    let track = &e.library().patterns[0].tracks[t];
                    assert!(
                        track.loop_steps.is_some_and(|steps| steps <= track.whole_loop_steps()),
                        "{beat_count} beats"
                    );
                    assert!(track.notes.iter().all(|n| n.beat < beat_count), "{beat_count} beats, seed {seed}");
                }
            }
        }
    }

    #[test]
    fn a_pattern_generated_brings_the_tempo_of_its_style_and_a_seed_of_its_own() {
        let styles = styles();
        let (low, high) = styles.get("house").unwrap().tempo;
        let mut seeds = Vec::new();
        for seed in 0..4 {
            let mut e = editor("");
            e.set_bpm(300.0, UndoStep::Own);
            let p = e.generate_pattern(&Scales::default(), &styles, Some("house"), &mut Rng::new(seed));
            let bpm = e.library().bpm;
            assert!((low..=high).contains(&bpm), "{bpm} for {low}-{high}");
            seeds.push(e.library().patterns[p].extra.get("composeSeed").and_then(json::Value::as_f64).unwrap());
        }
        seeds.dedup();
        assert_eq!(seeds.len(), 4, "{seeds:?}");
    }
}
