//! Generating notes and importing MIDI (only when asked for).

use super::Editor;
use crate::generate::{AutoGenerator, MelodicKind, Options};
use crate::{generate, midi};
use ordrumbox_core::Rng;
use ordrumbox_core::drum_taxonomy::instrument_family;
use ordrumbox_core::ids::{slugify, unique_id};
use ordrumbox_core::json::Value;
use ordrumbox_core::style::{MACRO_MAX, MACRO_NEUTRAL, macro_name};
use ordrumbox_core::{Pattern, Scales, Styles, Track};
use std::collections::HashSet;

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
        let desc = format!("Generate pattern \"{}\"", pattern.display_name());
        self.batch(&desc.clone(), |e| {
            e.set_style_tempo(tempo);
            e.edit_patterns(desc, |patterns| {
                patterns.push(pattern);
                patterns.len() - 1
            })
        })
    }

    /// The library at the tempo a style drew, when it drew one.
    pub(super) fn set_style_tempo(&mut self, tempo: Option<f64>) {
        if let Some(bpm) = tempo {
            self.set_bpm(bpm, false);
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
        let desc = format!("Generate \"{}\"", pattern.display_name());
        self.batch(&desc, |e| {
            let mut g = AutoGenerator::new(scales, styles, rng);
            e.edit(
                p,
                |pattern| format!("Generate \"{}\"", pattern.display_name()),
                None,
                |pattern| {
                    generate::restyle_pattern(&mut g, pattern, &options);
                },
            );
            let tempo = g.tempo();
            e.set_style_tempo(tempo);
        });
        true
    }

    /// `setPatternMacro`: a generation macro of pattern `p` (`composeEnergy`…,
    /// 0–100) set to `value`, its lines made again from its seed; a drag is
    /// one undo step.
    pub fn recompose_pattern_macro(
        &mut self,
        p: usize,
        key: &'static str,
        value: f64,
        (scales, styles): (&Scales, &Styles),
        rng: &mut Rng,
    ) -> bool {
        self.edit_macro(p, key, value, |pattern| {
            generate::recompose(&mut AutoGenerator::new(scales, styles, rng), pattern);
        })
    }

    /// A generation macro of pattern `p` (`composeEnergy`…, 0–100) set to
    /// `value`, the notes as they are: the next generation follows it; a
    /// drag is one undo step.
    pub fn set_pattern_macro(&mut self, p: usize, key: &'static str, value: f64) -> bool {
        self.edit_macro(p, key, value, |_| {})
    }

    /// A macro of pattern `p` written (whole, 0–100), then `then` on the
    /// pattern, in one undo step that a drag coalesces.
    fn edit_macro(&mut self, p: usize, key: &'static str, value: f64, then: impl FnOnce(&mut Pattern)) -> bool {
        let value = if value.is_finite() { value.clamp(0.0, MACRO_MAX).round() } else { MACRO_NEUTRAL };
        let coalesce = Some(format!("pattern:{p}:{key}"));
        let label = macro_name(key).unwrap_or(key);
        self.edit(
            p,
            |_| format!("Set {label} → {value}"),
            coalesce,
            |pattern| {
                pattern.extra.insert(key, Value::Number(value));
                then(pattern);
            },
        )
        .is_some()
    }

    /// The key of pattern `p` set to `offset` semitones (0–11), the notes as
    /// they are: the next generation is in it; one undo step.
    pub fn set_pattern_key(&mut self, p: usize, offset: i32) -> bool {
        let offset = offset.rem_euclid(ordrumbox_core::scales::OCTAVE);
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
        let desc = |_: &Pattern| format!("Set style → {}", style.unwrap_or("random"));
        self.edit(p, desc, None, |pattern| generate::set_style(pattern, style)).is_some()
    }

    /// EVOLVE: every unlocked track of pattern `p` in auto mode, or all out of
    /// it; whether auto mode is now on.
    pub fn toggle_pattern_auto(&mut self, p: usize) -> Option<bool> {
        let desc = |pattern: &Pattern| {
            let on = pattern.tracks.iter().any(|t| t.auto_mode);
            if on { "Auto on" } else { "Auto off" }.to_owned()
        };
        self.edit(p, desc, None, generate::toggle_auto)
    }

    /// Perform mode on pattern `p` on or off; whether it is now on.
    pub fn toggle_pattern_perform(&mut self, p: usize) -> Option<bool> {
        let desc =
            |pattern: &Pattern| if generate::plays_perform(pattern) { "Perform on" } else { "Perform off" }.to_owned();
        self.edit(p, desc, None, generate::toggle_perform)
    }

    /// ♫ Drum on pattern `p` (in style `style`, else the pattern's): whether
    /// drum generation is now on.
    pub fn toggle_drums(
        &mut self,
        p: usize,
        scales: &Scales,
        styles: &Styles,
        style: Option<&str>,
        rng: &mut Rng,
    ) -> Option<bool> {
        let desc = |pattern: &Pattern| {
            let on = pattern.tracks.iter().any(|t| instrument_family(&t.name).is_drum() && t.auto_mode);
            if on { "Generate drums" } else { "Drums auto off" }.to_owned()
        };
        let options = Options::in_style(style);
        self.edit(p, desc, None, |pattern| {
            generate::toggle_drums(&mut AutoGenerator::new(scales, styles, rng), pattern, &options)
        })
    }

    /// DRUMS on pattern `p` (in style `style`, else the pattern's): new drum
    /// lines, once, one undo step; whether it changed.
    pub fn write_drums(
        &mut self,
        p: usize,
        scales: &Scales,
        styles: &Styles,
        style: Option<&str>,
        rng: &mut Rng,
    ) -> bool {
        let options = Options::in_style(style);
        self.edit(
            p,
            |_| "Generate drums".to_owned(),
            None,
            |pattern| {
                generate::write_drums(&mut AutoGenerator::new(scales, styles, rng), pattern, &options);
            },
        )
        .is_some()
    }

    /// BASS / CHORDS on pattern `p`: a new line, once, one undo step;
    /// whether it changed.
    pub fn write_melodic(
        &mut self,
        p: usize,
        kind: MelodicKind,
        scales: &Scales,
        styles: &Styles,
        rng: &mut Rng,
    ) -> bool {
        let part = kind.name();
        self.edit(
            p,
            |_| format!("Generate {part}"),
            None,
            |pattern| {
                generate::write_melodic(&mut AutoGenerator::new(scales, styles, rng), pattern, kind);
            },
        )
        .is_some()
    }

    /// ♫ on track `t` of pattern `p`: a new line in the pattern's style, one
    /// undo step. Whether it changed; a locked track is refused.
    pub fn regenerate_track(
        &mut self,
        p: usize,
        t: usize,
        scales: &Scales,
        styles: &Styles,
        rng: &mut Rng,
    ) -> Result<bool, String> {
        let name = self.unlocked_track(p, t)?;
        let changed = self
            .edit(
                p,
                |_| format!("Generate {name}"),
                None,
                |pattern| generate::regenerate_track(&mut AutoGenerator::new(scales, styles, rng), pattern, t),
            )
            .is_some();
        Ok(changed)
    }

    /// The name of track `t` of pattern `p`, which generation may change;
    /// refused when there is no such track, or it is locked (`composeLock`).
    fn unlocked_track(&self, p: usize, t: usize) -> Result<String, String> {
        let track = self.library.patterns.get(p).and_then(|pattern| pattern.tracks.get(t)).ok_or("no such track")?;
        if track.compose_lock {
            return Err(format!("{} is locked: unlock it (composeLock) for new notes", track.name));
        }
        Ok(track.name.clone())
    }

    /// ♫ Bass / ♫ Chords on pattern `p`: whether that
    /// generation is now on.
    pub fn toggle_melodic(
        &mut self,
        p: usize,
        kind: MelodicKind,
        scales: &Scales,
        styles: &Styles,
        rng: &mut Rng,
    ) -> Option<bool> {
        let (part, wanted) = (kind.name(), kind.track_type());
        let desc = |pattern: &Pattern| {
            let on = pattern.tracks.iter().any(|t| instrument_family(&t.name) == wanted && t.auto_mode);
            if on { format!("Generate {part}") } else { format!("{part} auto off") }
        };
        self.edit(p, desc, None, |pattern| {
            generate::toggle_melodic(&mut AutoGenerator::new(scales, styles, rng), pattern, kind)
        })
    }

    /// Patterns from the MIDI file `bytes` named `file_name`
    /// (`MidiImportService.importFile`), one undo step; `roots` are the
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
            let mut taken: HashSet<String> = patterns.iter().map(|p| p.id.clone()).collect();
            for mut pattern in imported.patterns {
                pattern.id = unique_id(&slugify(pattern.display_name()), Pattern::ID_FALLBACK, &mut taken);
                patterns.push(pattern);
            }
            patterns.len() - 1
        });
        Ok((index, imported.message))
    }

    /// Random notes on track `t`; whether it changed. A locked track is refused.
    pub fn randomize_track(&mut self, p: usize, t: usize, rng: &mut Rng) -> Result<bool, String> {
        self.unlocked_track(p, t)?;
        let changed = self
            .edit_track(
                p,
                t,
                |track| format!("Randomize {}", track.name),
                None,
                |track| {
                    generate::random_track(track, rng);
                },
            )
            .is_some();
        Ok(changed)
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
