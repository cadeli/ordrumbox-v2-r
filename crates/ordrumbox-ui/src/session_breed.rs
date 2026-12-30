//! Breeding a synth preset (`breed_view.rs`): its children take the place of
//! the synth editor's cards. One is heard under the mouse, and clicked it
//! becomes the preset edited, an undo step; the preset is then as it came
//! again once the sound is saved under a name of its own.

use std::time::Instant;

use ordrumbox_core::SoundChoice;
use ordrumbox_core::json::{Object, Value};
use ordrumbox_engine::synth_model as model;
use ordrumbox_logic::UndoStep;

use super::Session;
use super::session_draw::pose_at;
use super::session_synth_presets::place_synths;
use crate::breed_view::{DEFAULT_STRANGENESS, FACES, Family, FamilyLayout, child_face};
use crate::canvas::Canvas;
use crate::face_record::{jump_height, jump_progress};
use crate::image;
use crate::panel::{BreedControl, Id, Item};
use crate::rect::Rect;
use crate::scale::Scale;

/// The part of a face's jumps the musicians play for: at rest before its end,
/// as nothing is drawn again after it.
const PLAYED_PART: f64 = 0.85;

/// The family shown.
#[derive(Debug)]
pub(super) struct Breed {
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
    fn new(seed: u64) -> Self {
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
    fn face(&self, preset: &Object) -> usize {
        self.lineage.iter().rfind(|(child, _)| child == preset).map_or(0, |(_, face)| *face)
    }

    /// Who jumps `now`, and how high (0 to 1).
    fn jump(&self, now: Instant) -> Option<(BreedControl, f64)> {
        let (who, since) = self.heard?;
        Some((who, jump_height(since, now)?))
    }

    /// The musicians' pose `now` while nothing plays: all of them once as a sound is heard, else at rest.
    fn pose(&self, now: Instant) -> usize {
        let progress = self.heard.and_then(|(_, since)| jump_progress(since, now));
        // Truncated: the pose begun.
        let pose = progress.map(|at| (at / PLAYED_PART * image::POSE_COUNT as f64) as usize);
        pose.filter(|pose| *pose < image::POSE_COUNT).unwrap_or(image::MUSICIAN_REST)
    }
}

impl Session {
    /// The Breed button: the family in the place of the cards, or back.
    pub(super) fn toggle_breed(&mut self) {
        let seed = self.generators.rng.next_u64();
        let editor = &mut self.synth_editor;
        editor.breed = if editor.breed.is_none() { Some(Breed::new(seed)) } else { None };
        self.chrome.widgets.focus = None;
    }

    /// Escape in the synth editor: the family closed first, then the editor.
    pub fn leave_synth(&mut self) {
        if self.synth_editor.breed.is_some() { self.toggle_breed() } else { self.toggle_synth() }
    }

    /// What the family shows, while it is open on a preset.
    fn family(&self) -> Option<Family<'_>> {
        let (breed, (name, draft)) = (self.synth_editor.breed.as_ref()?, self.synth_editor.draft()?);
        let now = Instant::now();
        Some(Family {
            name,
            face: breed.face(draft),
            strangeness: breed.strangeness,
            other: self.other_parent(),
            can_save: self.home_of_bred().is_some(),
            heard: breed.jump(now),
            pose: self.playback.tick().map_or_else(|| breed.pose(now), pose_at),
            crew: &self.crew,
        })
    }

    /// The preset edited as it came, when a child took its place.
    fn home_of_bred(&self) -> Option<&(String, Value)> {
        let home = self.synth_editor.breed.as_ref()?.home.as_ref()?;
        let is_bred = self.synth_editor.edits(&home.0) && self.synths.presets.get(&home.0) != Some(&home.1);
        is_bred.then_some(home)
    }

    /// The family's controls in `area`, in the place of the cards.
    pub(super) fn breed_items(&self, area: Rect, scale: Scale) -> Vec<Item> {
        let Some(family) = self.family() else { return Vec::new() };
        FamilyLayout::new(area, scale).items(&family, self.synth_keys())
    }

    /// The family painted in `area`, under its controls.
    pub(super) fn draw_breed(&self, canvas: &mut Canvas, area: Rect, scale: Scale) {
        if let Some(family) = self.family() {
            FamilyLayout::new(area, scale).draw(canvas, &family);
        }
    }

    /// Whether a face jumps: keep redrawing.
    pub(super) fn is_breed_jumping(&self) -> bool {
        self.synth_editor.breed.as_ref().is_some_and(|breed| breed.jump(Instant::now()).is_some())
    }

    /// The child at place `i` of the preset edited.
    fn breed_child(&self, i: u8) -> Option<Object> {
        let (breed, (_, parent)) = (self.synth_editor.breed.as_ref()?, self.synth_editor.draft()?);
        let other = self.other_parent().and_then(|key| self.synths.presets.get(key)?.as_object());
        let breeding = model::Breeding { parent, other, strangeness: breed.strangeness / 100.0, seed: breed.seed };
        Some(breeding.child(usize::from(i)))
    }

    /// The sound the keyboard plays while the family is open: the child
    /// under the mouse, if it is on one.
    pub(super) fn hovered_child(&self) -> Option<Object> {
        match self.synth_editor.breed.as_ref()?.hovered? {
            BreedControl::Child(i) => self.breed_child(i),
            _ => None,
        }
    }

    /// The mouse on control `id`, or the keyboard's focus: a child is heard,
    /// once. Whether something changed.
    pub(super) fn breed_hover(&mut self, id: Option<Id>) -> bool {
        let hovered = id.and_then(|id| if let Id::Breed(control) = id { Some(control) } else { None });
        let Some(breed) = &mut self.synth_editor.breed else { return false };
        if breed.hovered == hovered {
            return false;
        }
        breed.hovered = hovered;
        if let Some(control @ BreedControl::Child(_)) = hovered {
            self.hear_member(control);
        }
        true
    }

    /// A member of the family heard: a child, or its parent.
    fn hear_member(&mut self, control: BreedControl) {
        if let Some(breed) = &mut self.synth_editor.breed {
            breed.heard = Some((control, Instant::now()));
        }
        self.synth_audition(0.0);
    }

    /// The strangeness set (0 to 100): the same children, nearer or further.
    pub(super) fn set_strangeness(&mut self, value: f64) {
        if let Some(breed) = self.synth_editor.breed.as_mut().filter(|_| value.is_finite()) {
            breed.strangeness = value.clamp(0.0, 100.0);
        }
    }

    /// The other parent is preset `key`.
    pub(super) fn set_other_parent(&mut self, key: &str) {
        if let Some(breed) = &mut self.synth_editor.breed {
            breed.other = Some(key.to_owned()).filter(|key| !key.is_empty());
        }
    }

    /// The key of the other parent, while there is such a preset.
    pub(super) fn other_parent(&self) -> Option<&str> {
        let key = self.synth_editor.breed.as_ref()?.other.as_deref()?;
        self.synths.presets.get(key).map(|_| key)
    }

    /// Control `control` of the family pressed.
    pub(super) fn breed_activate(&mut self, control: BreedControl) {
        match control {
            BreedControl::Parent => self.hear_member(control),
            BreedControl::Child(i) => self.adopt_child(i),
            BreedControl::NoOther => self.set_other_parent(""),
            BreedControl::Again => {
                let seed = self.generators.rng.next_u64();
                if let Some(breed) = &mut self.synth_editor.breed {
                    breed.seed = seed;
                }
            }
            BreedControl::Save => self.save_bred(),
            BreedControl::Strangeness | BreedControl::Other => {}
        }
    }

    /// The child at place `i` takes the place of the preset edited: an undo step.
    fn adopt_child(&mut self, i: u8) {
        let Some(child) = self.breed_child(i) else { return };
        let Some((key, parent)) = self.synth_editor.draft().map(|(key, draft)| (key.to_owned(), draft.clone())) else {
            return;
        };
        let Some(before) = self.synths.presets.get(&key).cloned() else { return };
        let Some(breed) = &mut self.synth_editor.breed else { return };
        if breed.home.as_ref().is_none_or(|(home, _)| *home != key) {
            breed.home = Some((key.clone(), before));
        }
        let face = child_face(usize::from(i), breed.face(&parent));
        breed.lineage.push((child.clone(), face));
        breed.heard = None;
        self.synth_editor.set_draft(child.clone());
        let description = format!("{} takes the place of \"{key}\"", FACES[face]);
        self.put_synths(&[(&key, Some(Value::Object(child)))], description, None);
    }

    /// The sound bred kept as a preset of its own, the one it was bred from
    /// as it came again; the track edited goes on playing it. One undo step.
    fn save_bred(&mut self) {
        let Some((home, came)) = self.home_of_bred().cloned() else { return };
        let Some((_, draft)) = self.synth_editor.draft() else { return };
        let face = self.synth_editor.breed.as_ref().map_or(0, |breed| breed.face(draft));
        let sound = Value::Object(draft.clone());
        let wanted = format!("{home}_{}", FACES[face].to_uppercase());
        let name = model::free_preset_name(&wanted, &self.synths.presets.keys());
        let plays_home = |t: &usize| {
            self.track(*t).is_some_and(|track| SoundChoice::of(track) == SoundChoice::Synth(Some(home.clone())))
        };
        let track = self.editor_track().filter(plays_home);
        let (pattern, assets) = (self.pattern_index, &self.synths.assets);
        let description = format!("Save the sound bred as \"{name}\"");
        self.editor.batch(&description, |editor| {
            let presets = [(name.as_str(), Some(sound)), (home.as_str(), Some(came))];
            editor.edit_synths(description.clone(), None, |own| place_synths(own, &presets, assets));
            if let Some(t) = track {
                let updates = SoundChoice::Synth(Some(name.clone())).updates();
                editor.update_track(pattern, t, &updates, None, UndoStep::Own);
            }
        });
        self.edited();
        self.load_synth(&name);
        let plays = track.map(|t| format!(", {} plays it", self.track_name(t))).unwrap_or_default();
        self.message = format!("saved as \"{name}\"{plays}; \"{home}\" is as it was");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breed_view::CHILD_COUNT;
    use crate::panel::SynthButton;
    use crate::test_support::{SIZE, click, factory_synths};
    use crate::view;
    use ordrumbox_core::Library;
    use std::time::Duration;

    const PRESET: &str = "BASS_ACID";

    /// The family of the preset that the track, a bass, plays.
    fn session() -> Session {
        let json = format!(
            r#"{{"patterns":[{{"name":"p","tracks":[{{"name":"BASS","useSynth":true,"synthPreset":"{PRESET}"}}]}}]}}"#
        );
        let mut s = Session::for_tests(Library::parse(&json).unwrap().0);
        s.set_asset_synths(factory_synths());
        s.set_size(SIZE);
        s.toggle_synth();
        s.synth_button(SynthButton::Breed);
        s
    }

    fn rect(s: &Session, control: BreedControl) -> Rect {
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        items.iter().find(|item| item.id == Some(Id::Breed(control))).expect("the control").rect
    }

    fn click_on(s: &mut Session, control: BreedControl) {
        let (x, y) = rect(s, control).center();
        click(s, x, y);
    }

    fn preset(s: &Session, key: &str) -> Value {
        s.synths.presets.get(key).expect("the preset").clone()
    }

    #[test]
    fn a_child_clicked_is_the_parent_and_an_undo_brings_the_family_back() {
        let mut s = session();
        let (came, child, sister) = (preset(&s, PRESET), s.breed_child(2), s.breed_child(3));
        click_on(&mut s, BreedControl::Child(2));
        assert_eq!(preset(&s, PRESET).as_object(), child.as_ref());
        assert_eq!(s.family().map(|family| FACES[family.face]), Some("Zapper"));
        assert_ne!(s.breed_child(3), sister, "children of its own");
        s.undo();
        s.refresh_synths();
        assert_eq!(preset(&s, PRESET), came);
        assert_eq!(s.breed_child(3), sister);
        assert_eq!(s.family().map(|family| (family.face, family.can_save)), Some((0, false)));
    }

    #[test]
    fn a_sound_saved_has_its_name_and_gives_its_place_back_in_one_step() {
        let mut s = session();
        let came = preset(&s, PRESET);
        let (x, y) = rect(&s, BreedControl::Save).center();
        click(&mut s, x, y);
        assert_eq!(s.synth_editor.key(), Some(PRESET), "nothing to save yet");
        click_on(&mut s, BreedControl::Child(0));
        let bred = preset(&s, PRESET);
        click_on(&mut s, BreedControl::Save);
        let name = format!("{PRESET}_RUBBER");
        assert_eq!((preset(&s, &name), preset(&s, PRESET)), (bred.clone(), came));
        assert_eq!(s.synth_editor.key(), Some(name.as_str()));
        assert_eq!(s.track(0).and_then(|track| track.synth_preset.as_deref()), Some(name.as_str()));
        s.undo();
        s.refresh_synths();
        assert_eq!(preset(&s, PRESET), bred, "one step");
        assert_eq!(s.track(0).and_then(|track| track.synth_preset.as_deref()), Some(PRESET));
    }

    #[test]
    fn leaving_by_another_view_closes_the_family() {
        let mut s = session();
        click_on(&mut s, BreedControl::Child(0));
        s.toggle_song_view();
        s.toggle_synth();
        assert_eq!(s.synth_editor.key(), Some(PRESET));
        assert!(s.family().is_none(), "the cards are shown, not the family left there");
    }

    #[test]
    fn a_child_is_heard_once_under_the_mouse() {
        let mut s = session();
        let (x, y) = rect(&s, BreedControl::Child(5)).center();
        assert!(s.control_hover(SIZE, x, y));
        let heard = |s: &Session| s.synth_editor.breed.as_ref().and_then(|breed| breed.heard);
        let first = heard(&s);
        assert_eq!(first.map(|(who, _)| who), Some(BreedControl::Child(5)));
        assert!(!s.control_hover(SIZE, x + 1, y), "still on it");
        assert_eq!(heard(&s), first);
        assert_eq!(s.hovered_child(), s.breed_child(5), "the keyboard plays it");
        s.control_hover(SIZE, 0, 0);
        assert_eq!(s.hovered_child(), None);
    }

    #[test]
    fn the_musicians_play_the_sound_heard_then_rest() {
        let mut s = session();
        assert_eq!(s.family().map(|family| family.pose), Some(image::MUSICIAN_REST));
        s.hear_member(BreedControl::Child(1));
        let breed = s.synth_editor.breed.as_ref().expect("the family");
        let (_, since) = breed.heard.expect("a child heard");
        let poses: Vec<_> = (0..590).map(|ms| breed.pose(since + Duration::from_millis(ms))).collect();
        assert!((0..image::POSE_COUNT).all(|pose| poses.contains(&pose)) && poses.is_sorted(), "{poses:?}");
        let last_drawn = since + Duration::from_millis(650);
        assert!(breed.jump(last_drawn).is_some(), "still drawn");
        assert_eq!(breed.pose(last_drawn), image::MUSICIAN_REST);
        assert_eq!(breed.pose(since + Duration::from_secs(1)), image::MUSICIAN_REST);
    }

    #[test]
    fn a_second_parent_and_the_strangeness_make_other_children() {
        let mut s = session();
        let alone = s.breed_child(0);
        s.set_other_parent("CHIP_LEAD");
        let mixed = s.breed_child(0);
        assert_ne!(mixed, alone);
        s.set_strangeness(100.0);
        assert_ne!(s.breed_child(0), mixed);
        click_on(&mut s, BreedControl::NoOther);
        s.set_strangeness(DEFAULT_STRANGENESS);
        assert_eq!(s.breed_child(0), alone);
        click_on(&mut s, BreedControl::Again);
        assert_ne!(s.breed_child(0), alone);
    }

    #[test]
    fn escape_closes_the_family_then_the_editor() {
        let mut s = session();
        s.leave_synth();
        assert!(s.synth_open() && s.synth_built(SIZE).is_some(), "the cards again");
        s.leave_synth();
        assert!(!s.synth_open());
    }

    #[test]
    fn the_family_fits_the_smallest_window_and_stays_put() {
        let mut s = session();
        for quarters in 4..=Scale::MAX.quarters() {
            let scale = Scale::from_quarters(quarters);
            let (w, h) = view::min_window_size(scale, view::Shown::all());
            let area = s.synth_area((w, h, scale));
            let rects = |s: &Session| {
                let items = s.breed_items(area, scale);
                items.into_iter().filter(|item| item.id.is_some()).map(|item| item.rect).collect::<Vec<_>>()
            };
            s.set_other_parent("");
            let placed = rects(&s);
            assert_eq!(placed.len(), 1 + CHILD_COUNT + 5);
            for (i, one) in placed.iter().enumerate() {
                assert!(area.contains_rect(*one), "{scale}: {i} at {one:?} leaves {area:?}");
                assert!(!placed[i + 1..].iter().any(|other| one.overlaps(*other)), "{scale}: {i} is covered");
            }
            s.set_other_parent("CHIP_LEAD");
            assert_eq!(rects(&s), placed, "{scale}");
        }
    }
}
