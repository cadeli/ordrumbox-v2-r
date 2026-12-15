//! Editing patterns and the song settings: add, move, rename, tempo, length,
//! tags, groove.

use ordrumbox_core::steps::MAX_BEATS;

use super::{Editor, UndoStep};
use crate::history::Change;
use ordrumbox_core::groove::PICKED_GROOVE_AMOUNT;
use ordrumbox_core::ids::{slugify, unique_id};
use ordrumbox_core::pattern::{DEFAULT_BEAT_COUNT, GROOVE_AMOUNT_RANGE};
use ordrumbox_core::song::{DEFAULT_BPM, clamp_bpm};
use ordrumbox_core::{Groove, Pattern, num};
use std::collections::HashSet;

impl Editor {
    /// The groove of pattern `p` set to `groove`, which its tracks without
    /// one of their own play, at [`PICKED_GROOVE_AMOUNT`] when it played
    /// none; whether it changed (one undo step).
    pub fn set_pattern_groove(&mut self, p: usize, groove: Groove) -> bool {
        let name = groove.preset_name().unwrap_or("custom");
        self.edit_changes(
            p,
            |_| format!("Set groove → {name}"),
            |pattern| {
                if pattern.groove_amount == 0.0 && !groove.is_straight() {
                    pattern.groove_amount = PICKED_GROOVE_AMOUNT;
                }
                pattern.groove = groove;
            },
        )
    }

    /// The amount of the groove of pattern `p` set to `amount`, kept within
    /// its range; a drag is one undo step. Whether it changed.
    pub fn set_pattern_groove_amount(&mut self, p: usize, amount: f64) -> bool {
        if !amount.is_finite() {
            return false;
        }
        let (min, max) = GROOVE_AMOUNT_RANGE;
        let amount = amount.clamp(min, max);
        let revision = self.revision;
        let coalesce = Some(format!("pattern:{p}:grooveAmount"));
        self.edit(
            p,
            |_| format!("Set groove amount → {}", num::text(amount)),
            coalesce,
            |pattern| pattern.groove_amount = amount,
        );
        self.revision != revision
    }

    /// A new empty pattern named `name` (a name taken gets a number:
    /// `Verse 2`; none: [`Editor::new_pattern_name`]), with an id no pattern
    /// of the library has.
    pub(super) fn blank_pattern(&self, name: Option<&str>) -> Pattern {
        let name = match name.map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => self.free_pattern_name_from(name),
            None => self.new_pattern_name(),
        };
        let mut taken: HashSet<String> = self.library.patterns.iter().map(|p| p.id.clone()).collect();
        Pattern {
            id: unique_id(&slugify(&name), Pattern::ID_FALLBACK, &mut taken),
            name: Some(name),
            beat_count: DEFAULT_BEAT_COUNT,
            ..Pattern::default()
        }
    }

    /// Append an empty pattern ([`Editor::blank_pattern`]); its index.
    pub fn add_pattern(&mut self, name: Option<&str>) -> usize {
        let pattern = self.blank_pattern(name);
        let desc = format!("Add pattern \"{}\"", pattern.display_name());
        self.edit_patterns(desc, |patterns| {
            patterns.push(pattern);
            patterns.len() - 1
        })
    }

    /// Append a copy of pattern `p` named "`<name>` copy" (then "copy 2"…),
    /// with an id made from that name; its index.
    pub fn duplicate_pattern(&mut self, p: usize) -> Option<usize> {
        let source = self.library.patterns.get(p)?;
        let name = self.free_pattern_name_from(&format!("{} copy", source.display_name()));
        let mut taken: HashSet<String> = self.library.patterns.iter().map(|p| p.id.clone()).collect();
        let copy = Pattern {
            id: unique_id(&slugify(&name), Pattern::ID_FALLBACK, &mut taken),
            name: Some(name.clone()),
            ..source.clone()
        };
        Some(self.edit_patterns(format!("Duplicate pattern → \"{name}\""), |patterns| {
            patterns.push(copy);
            patterns.len() - 1
        }))
    }

    /// Remove pattern `index`, unless it is the last one.
    pub fn remove_pattern(&mut self, index: usize) -> bool {
        if self.library.patterns.len() <= 1 || index >= self.library.patterns.len() {
            return false;
        }
        let name = self.library.patterns[index].display_name().to_owned();
        self.edit_patterns(format!("Remove pattern \"{name}\""), |patterns| patterns.remove(index));
        true
    }

    /// Move pattern `from` so that it ends at index `to` (clamped), the others
    /// keeping their order; whether it moved. Songs name patterns by id, so
    /// only the order of the list and of the song rows changes.
    pub fn move_pattern(&mut self, from: usize, to: usize) -> bool {
        let Some(pattern) = self.library.patterns.get(from) else { return false };
        let to = to.min(self.library.patterns.len() - 1);
        if to == from {
            return false;
        }
        let desc = format!("Move pattern \"{}\"", pattern.display_name());
        self.edit_patterns(desc, |patterns| {
            let pattern = patterns.remove(from);
            patterns.insert(to, pattern);
        });
        true
    }

    /// Rename pattern `p`, the name trimmed, refused when empty or another
    /// pattern's ([`Editor::free_pattern_name`]); whether it changed. The id stays.
    pub fn rename_pattern(&mut self, p: usize, name: &str) -> Result<bool, String> {
        let name = self.free_pattern_name(name, Some(p))?;
        let pattern = self.library.patterns.get(p).ok_or("No such pattern")?;
        if pattern.name.as_deref() == Some(name) {
            return Ok(false);
        }
        let renamed = self.edit(
            p,
            |pattern| format!("Rename pattern → \"{}\"", pattern.display_name()),
            None,
            |pattern| pattern.name = Some(name.to_owned()),
        );
        Ok(renamed.is_some())
    }

    /// The library's tempo, every pattern's (inside the tempo bounds; 0 or
    /// not a number sets the default 120). Joined (`undo`), a run of changes
    /// is one step. Whether it changed.
    pub fn set_bpm(&mut self, bpm: f64, undo: UndoStep) -> bool {
        let bpm = if bpm.is_finite() && bpm != 0.0 { clamp_bpm(bpm) } else { DEFAULT_BPM };
        let before = self.library.bpm;
        if bpm == before {
            return false;
        }
        self.library.bpm = bpm;
        let coalesce = undo.join_key(|| "bpm".to_owned());
        self.record(format!("Set BPM → {bpm}"), Change::Tempo { before, after: bpm }, coalesce);
        self.revision += 1;
        true
    }

    /// The library's kit, by name, one undo step. Whether it changed.
    pub fn set_kit(&mut self, name: &str) -> bool {
        let before = self.library.kit.clone();
        if before.as_deref() == Some(name) {
            return false;
        }
        self.library.kit = Some(name.to_owned());
        self.record(format!("Kit → {name}"), Change::Kit { before, after: self.library.kit.clone() }, None);
        self.revision += 1;
        true
    }

    /// Length in beats, 1 to [`MAX_BEATS`] (else refused); every track
    /// follows and its loop point stays inside. Whether it changed.
    pub fn set_pattern_beat_count(&mut self, p: usize, beats: i32) -> Result<bool, String> {
        if !(1..=MAX_BEATS).contains(&beats) {
            return Err(format!("a pattern has 1 to {MAX_BEATS} beats, not {beats}"));
        }
        let applied = beats;
        if self.library.patterns.get(p).is_none() {
            return Err("No such pattern".to_owned());
        }
        let changed = self.edit_changes(
            p,
            |_| format!("Set pattern length → {applied} beats"),
            |pattern| {
                for track in &mut pattern.tracks {
                    let max_steps = applied * track.steps_per_beat();
                    if track.loop_steps.is_some_and(|l| l > max_steps) {
                        track.loop_steps = Some(max_steps);
                    }
                    track.beat_count = applied;
                }
                pattern.beat_count = applied;
            },
        );
        Ok(changed)
    }

    /// Tags, as they are kept ([`ordrumbox_core::tags::normalize`]); whether they changed.
    pub fn set_pattern_tags(&mut self, p: usize, tags: &[String]) -> bool {
        let tags = ordrumbox_core::tags::normalize(tags);
        self.edit_changes(
            p,
            |pattern| format!("Set tags on \"{}\"", pattern.display_name()),
            |pattern| {
                pattern.tags = tags;
            },
        )
    }

    /// The pattern's description; whether it changed.
    pub fn set_pattern_description(&mut self, p: usize, description: &str) -> bool {
        self.edit_changes(
            p,
            |pattern| format!("Set description on \"{}\"", pattern.display_name()),
            |pattern| {
                pattern.description = description.to_owned();
            },
        )
    }
}
