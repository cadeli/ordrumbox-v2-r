//! The controls of the track editor, the note editor and the kit editor, as
//! [`panel`] items: what each shows, with its ranges, defaults and formats.
//! What the widgets do is in the session.

mod chord_tab;
mod front_panel;
mod generation_tab;
mod kit;
mod layout;
mod lfo;
mod note;
mod pedal;
mod tables;
mod tabs;
#[cfg(test)]
mod tests;
mod values;

pub use chord_tab::ChordsView;
pub use front_panel::{FRONT_WAVE, FrontPanelView, front_control};
pub use kit::*;
pub use layout::*;
pub use lfo::*;
pub use note::*;
pub use pedal::{pedal_controls, speaker_controls};
pub use tables::*;
pub use values::*;

use ordrumbox_core::{Note, Track};
use ordrumbox_logic::compose::TrackCompose;

use crate::panel::{Kind, Step};
use crate::sample_overlay::{Overlay, Shape};

// ─── Views ───────────────────────────────────────────────────────────────────

/// What the sample bar shows.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleBar {
    pub info: String,
    pub envelope: Vec<f64>,
    /// The sample's playback drawn over its waveform.
    pub overlay: Option<Overlay>,
}

/// A select's options and the one shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    pub values: Vec<String>,
    pub labels: Vec<String>,
    pub selected: usize,
}

impl Choice {
    /// `values`, each shown as it is, `current` selected (the first when
    /// none is it).
    #[must_use]
    pub fn select(values: Vec<String>, current: &str) -> Self {
        Self::labelled(values, Vec::new(), current)
    }

    /// `values`, shown by `labels`, `current` selected (the first when none
    /// is it).
    #[must_use]
    pub fn labelled(values: Vec<String>, labels: Vec<String>, current: &str) -> Self {
        Self { selected: index_of(&values, current), values, labels }
    }

    /// The choice as a select, its labels shown (the values where it has none).
    #[must_use]
    pub fn kind(&self) -> Kind {
        Kind::Select { values: self.values.clone(), labels: self.shown_labels(), selected: self.selected }
    }

    /// The same choice as a two-state button (a select unless it has two options).
    pub fn two_state(&self) -> Kind {
        Kind::two_state(self.values.clone(), self.shown_labels(), self.selected)
    }

    /// The same choice on a one-line screen, lit or dimmed.
    pub fn screen(&self, lit: bool) -> Kind {
        Kind::Screen { values: self.values.clone(), labels: self.shown_labels(), selected: self.selected, lit }
    }

    /// The value an arrow steps to from the one shown (`None` when empty).
    #[must_use]
    pub fn stepped(&self, step: Step) -> Option<&str> {
        let at = step.target_index(self.selected, self.values.len())?;
        self.values.get(at).map(String::as_str)
    }

    /// The same choice on a spin, its ▲ and ▼ beside it.
    pub fn spin(&self) -> Kind {
        Kind::spin(self.values.clone(), self.shown_labels(), self.selected)
    }

    /// The labels shown: the values when there are none.
    fn shown_labels(&self) -> Vec<String> {
        if self.labels.is_empty() { self.values.clone() } else { self.labels.clone() }
    }
}

/// What the track editor shows of a track, beyond its settings.
#[derive(Debug, Clone)]
pub struct TrackView<'a> {
    pub track: &'a Track,
    /// The tracks to edit instead, each with its sound, this one selected.
    pub tracks: Choice,
    pub sample: Option<SampleBar>,
    /// The sample's decay (0 without one).
    pub decay: f64,
    /// How the sample is read and shaped (its length 0 without a sample).
    pub shape: Shape,
    pub instruments: Choice,
    /// The tracks of the pattern that can key this one (a sidechain), `none` first.
    pub sidechains: Choice,
    pub samples: Choice,
    pub synths: Choice,
    /// The transport's tick, while it plays.
    pub tick: Option<u64>,
    /// LFO values while playing, by setting.
    pub lfo: Vec<(&'static str, f64)>,
    /// Tempo the track plays at (the delay's beats may not fit at it).
    pub bpm: f64,
    /// The amount of the pattern's groove, which the track plays without a groove of its own.
    pub pattern_groove_amount: f64,
    /// A drum track: how it plays its pattern's style.
    pub compose: Option<ComposeView>,
    /// The Sound tab's front panel.
    pub front_panel: FrontPanelView,
    /// The Chords tab's chords, while it is shown.
    pub chords: Option<ChordsView>,
}

/// What the Compose sub-tab shows of a drum track.
#[derive(Debug, Clone, PartialEq)]
pub struct ComposeView {
    /// The pattern's style.
    pub style: String,
    /// The part the track plays in it, its settings with and without the
    /// pattern's macros, the hits a measure can hold.
    pub shown: TrackCompose,
}

/// What the note editor shows.
#[derive(Debug, Clone)]
pub struct NoteView {
    /// `NAME [beat b step s]`, `— no note` when the step has none.
    pub title: String,
    /// The note (a default one when the track has none).
    pub note: Option<Note>,
    pub scales: Choice,
    pub arp_direction: Choice,
    pub arp_range: usize,
    pub arp_octaves: usize,
}

impl NoteView {
    /// No note to show, `title` in its place.
    #[must_use]
    pub fn none(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            note: None,
            scales: Choice::default(),
            arp_direction: Choice::default(),
            arp_range: 0,
            arp_octaves: 1,
        }
    }
}

/// What the kit editor's controls show.
#[derive(Debug, Clone)]
pub struct KitControls {
    /// The kit to move the sample to (the kit it is in, selected).
    pub kits: Choice,
    pub gain: f64,
    pub transpose: f64,
    pub decay: f64,
    pub shape: Shape,
}
