//! The family bred from the preset edited: what its children are drawn from,
//! whose face each has, and who is heard.

use std::time::Instant;

use ordrumbox_core::json::{Object, Value};
use ordrumbox_engine::synth_model as model;

use crate::breed_view::{DEFAULT_STRANGENESS, child_face};
use crate::face_record::{jump_height, jump_progress};
use crate::image;
use crate::panel::BreedControl;

/// The part of a face's jumps the musicians play for: at rest before its end,
/// as nothing is drawn again after it.
const PLAYED_PART: f64 = 0.85;

/// The family shown.
#[derive(Debug)]
pub(crate) struct Breed {
    seed: u64,
    /// 0 to 100.
    strangeness: f64,
    /// The key of the other parent.
    other: Option<String>,
    /// The preset before its first child took its place: its key, and itself.
    home: Option<(String, Value)>,
    /// The children picked, each with its face: whose the preset's is.
    lineage: Vec<(Object, usize)>,
    /// Who the mouse is on.
    hovered: Option<BreedControl>,
    /// Who was heard last, and when.
    heard: Option<(BreedControl, Instant)>,
}

impl Breed {
    /// A family whose children are drawn from `seed`.
    pub(crate) fn new(seed: u64) -> Self {
        Self {
            seed,
            strangeness: DEFAULT_STRANGENESS,
            other: None,
            home: None,
            lineage: Vec::new(),
            hovered: None,
            heard: None,
        }
    }

    /// The face of `preset`: that of the child it was, else the first.
    pub(crate) fn face(&self, preset: &Object) -> usize {
        self.lineage.iter().rfind(|(child, _)| child == preset).map_or(0, |(_, face)| *face)
    }

    /// Who jumps `now`, and how high (0 to 1).
    pub(crate) fn jump(&self, now: Instant) -> Option<(BreedControl, f64)> {
        let (who, since) = self.heard?;
        Some((who, jump_height(since, now)?))
    }

    /// The musicians' pose `now` while nothing plays: all of them once as a sound is heard, else at rest.
    pub(crate) fn pose(&self, now: Instant) -> usize {
        let progress = self.heard.and_then(|(_, since)| jump_progress(since, now));
        // Truncated: the pose begun.
        let pose = progress.map(|at| (at / PLAYED_PART * image::POSE_COUNT as f64) as usize);
        pose.filter(|pose| *pose < image::POSE_COUNT).unwrap_or(image::MUSICIAN_REST)
    }

    /// 0 to 100.
    pub(crate) fn strangeness(&self) -> f64 {
        self.strangeness
    }

    /// The same children, nearer or further (0 to 100); a value that is not a number changes nothing.
    pub(crate) fn set_strangeness(&mut self, value: f64) {
        if value.is_finite() {
            self.strangeness = value.clamp(0.0, 100.0);
        }
    }

    /// The key of the other parent, as chosen: there may be no such preset any more.
    pub(crate) fn other(&self) -> Option<&str> {
        self.other.as_deref()
    }

    /// The other parent is preset `key`; none when it is empty.
    pub(crate) fn set_other(&mut self, key: &str) {
        self.other = Some(key.to_owned()).filter(|key| !key.is_empty());
    }

    /// Other children, drawn from `seed`.
    pub(crate) fn reseed(&mut self, seed: u64) {
        self.seed = seed;
    }

    /// The child at place `i` of `parent` and of `other`, if there is one.
    pub(crate) fn child(&self, i: u8, parent: &Object, other: Option<&Object>) -> Object {
        let breeding = model::Breeding { parent, other, strangeness: self.strangeness / 100.0, seed: self.seed };
        breeding.child(usize::from(i))
    }

    /// The child at place `i` of `parent`, `child`, takes the place of
    /// preset `key`, which the library holds as `before`; its face.
    pub(crate) fn adopt(&mut self, i: u8, child: Object, parent: &Object, (key, before): (&str, Value)) -> usize {
        if self.home.as_ref().is_none_or(|(home, _)| home != key) {
            self.home = Some((key.to_owned(), before));
        }
        let face = child_face(usize::from(i), self.face(parent));
        self.lineage.push((child, face));
        self.heard = None;
        face
    }

    /// The preset before its first child took its place: its key, and itself.
    pub(crate) fn home(&self) -> Option<&(String, Value)> {
        self.home.as_ref()
    }

    /// Who the mouse is on.
    pub(crate) fn hovered(&self) -> Option<BreedControl> {
        self.hovered
    }

    /// The mouse now on `control`; whether that changed.
    pub(crate) fn hover(&mut self, control: Option<BreedControl>) -> bool {
        let changed = self.hovered != control;
        self.hovered = control;
        changed
    }

    /// `control`, a member of the family, heard from `now`.
    pub(crate) fn hear(&mut self, control: BreedControl, now: Instant) {
        self.heard = Some((control, now));
    }

    /// Who was heard last, and when.
    #[cfg(test)]
    pub(crate) fn heard(&self) -> Option<(BreedControl, Instant)> {
        self.heard
    }
}
