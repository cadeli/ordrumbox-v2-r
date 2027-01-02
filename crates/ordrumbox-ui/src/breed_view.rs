//! The family of a synth preset, in the place of the synth editor's cards:
//! the preset in the middle, its eight children round it, each a face on its
//! record, over them how far they go from their parent and who the other
//! parent is, and on each side a musician who plays along.

use crate::canvas::{Canvas, text_width};
use crate::control::Spec;
use crate::editors::Choice;
use crate::face_record::{FaceRecord, Member, NAME_H};
use crate::font;
use crate::image::{self, Face, FaceCache, Musician};
use crate::panel::hardware::{self, LCD_TEXT};
use crate::panel::{BreedControl, Id, Item, Kind, Skin};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;

/// How many children a preset is shown with.
pub const CHILD_COUNT: usize = 8;
/// The names of the faces, in the order of [`image::crew`]; the first is the
/// one of a preset not yet bred.
pub const FACES: [&str; image::CREW_COUNT] =
    ["Beanie", "Rubber", "Duck", "Zapper", "Honey", "Croak", "Glass", "Fuzzball", "Moon"];
/// What the list of the other parent shows when there is none.
pub const NO_OTHER: &str = "nobody";

/// What the family shows.
#[derive(Debug)]
pub struct Family<'a> {
    /// The preset's name, and its face in [`FACES`].
    pub name: &'a str,
    pub face: usize,
    /// 0 to 100.
    pub strangeness: f64,
    pub other: Option<&'a str>,
    /// Whether there is a sound to save: not the preset as it came.
    pub can_save: bool,
    /// Who sounds, and how high it jumps now (0 to 1).
    pub heard: Option<(BreedControl, f64)>,
    /// The pose of the musicians ([`Musician::image`]).
    pub pose: usize,
}

/// The size of a record, its parent's and a child's: a part of the height
/// the family has, and the most (at scale 1).
const PARENT: (f64, i32) = (0.16, 78);
const CHILD: (f64, i32) = (0.105, 50);
/// How far the children are from the middle, at most, in records of theirs.
const MOST_APART: f64 = 6.0;
/// The space round the family, the height of its title, and of the strip of the controls (at scale 1).
const PAD: i32 = 8;
const TITLE_H: i32 = 34;
const STRIP_H: i32 = 34;
/// The height of a control in the strip, and the space between two (at scale 1).
const CONTROL_H: i32 = 16;
const GAP: i32 = 6;
/// The widths of the slider, of the list of presets and of the buttons (at scale 1).
const SLIDER_W: i32 = 130;
const LIST_W: i32 = 130;
const AGAIN_W: i32 = 100;
const SAVE_W: i32 = 108;
/// The height of a musician: the least, under which there is none, and the most (at scale 1).
const MUSICIAN_H: (i32, i32) = (64, 240);
/// The thickness of a line of the family (at scale 1).
const LINE: i32 = 1;

/// Where the family is: its ground, its controls, and the circle of each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FamilyLayout {
    scale: Scale,
    stage: Rect,
    strip: Rect,
    parent: FaceRecord,
    children: [FaceRecord; CHILD_COUNT],
    /// The drummer on the left, the guitarist on the right, where the stage has room.
    musicians: Option<[(Musician, Rect); 2]>,
}

impl FamilyLayout {
    /// The family in `area`, the place of the cards.
    #[must_use]
    pub fn new(area: Rect, scale: Scale) -> Self {
        let s = scale;
        // Over the family: a toast, which comes at the bottom, hides no control.
        let strip = Rect::new(area.x, area.y, area.w, STRIP_H * s);
        let top = strip.bottom() + PAD * s;
        let stage = Rect::new(area.x, top, area.w, (area.bottom() - top).max(0));
        let name_h = NAME_H * s;
        let ring = Rect::new(stage.x, stage.y + TITLE_H * s, stage.w, (stage.h - (TITLE_H + PAD) * s).max(0));
        let radius = |(part, most): (f64, i32)| ((f64::from(ring.h) * part) as i32).min(most * s);
        let (parent, child) = (radius(PARENT), radius(CHILD));
        // The names hang under the records: the middle is that of both.
        let center = (ring.x + ring.w / 2, ring.y + (ring.h - name_h) / 2);
        let down = f64::from((ring.h - name_h) / 2 - child);
        let across = f64::from(ring.w / 2 - child - PAD * s).min(MOST_APART * f64::from(child));
        let children = std::array::from_fn(|i| {
            let (sin, cos) = (std::f64::consts::TAU * i as f64 / CHILD_COUNT as f64).sin_cos();
            FaceRecord { center: (center.0 + (across * sin) as i32, center.1 - (down * cos) as i32), radius: child }
        });
        // Under the child furthest to the left, beside the one after it: the right side is alike.
        let [.., beside, under, _]: [Rect; CHILD_COUNT] = children.map(|circle: FaceRecord| circle.rect(s));
        let corner = Rect::new(stage.x, under.bottom(), beside.x - stage.x, stage.bottom() - under.bottom());
        let musicians = place_musicians(stage, corner, s);
        Self { scale, stage, strip, parent: FaceRecord { center, radius: parent }, children, musicians }
    }

    /// The controls of `family`; `presets` are those the other parent is of.
    #[must_use]
    pub fn items(&self, family: &Family, presets: Vec<String>) -> Vec<Item> {
        let record = |control, circle: FaceRecord| (control, circle.rect(self.scale), Kind::Drawn);
        let children = (0u8..).zip(self.children).map(|(i, circle)| record(BreedControl::Child(i), circle));
        let records = std::iter::once(record(BreedControl::Parent, self.parent)).chain(children);
        let mut items: Vec<Item> =
            records.map(|(control, rect, kind)| Item::new(Some(Id::Breed(control)), rect, kind)).collect();
        self.push_strip(&mut items, family, presets);
        items
    }

    /// The strip of controls over the records.
    fn push_strip(&self, items: &mut Vec<Item>, family: &Family, presets: Vec<String>) {
        let s = self.scale;
        let (mut x, y) = (self.strip.x + PAD * s, self.strip.y + (self.strip.h - CONTROL_H * s) / 2);
        let text_y = Rect::new(0, y, 0, CONTROL_H * s).text_top(s);
        let label = |x: i32, text: &str| Item::text(x, text_y, text, theme::muted(), s).skinned(Skin::Card);
        let control = |x: i32, w: i32, id: BreedControl, kind: Kind| {
            Item::new(Some(Id::Breed(id)), Rect::new(x, y, w, CONTROL_H * s), kind).skinned(Skin::Card)
        };
        let gap = GAP * s;
        let slider = Kind::Value {
            spec: Spec::slider(0.0, 100.0, 1.0, DEFAULT_STRANGENESS),
            value: family.strangeness,
            label: None,
            text: String::new(),
            lfo: false,
        };
        for item in [
            label(x, NEAR),
            control(x + text_width(NEAR, s) + gap, SLIDER_W * s, BreedControl::Strangeness, slider),
            label(x + text_width(NEAR, s) + SLIDER_W * s + 2 * gap, FAR),
        ] {
            items.push(item);
        }
        x += text_width(NEAR, s) + text_width(FAR, s) + SLIDER_W * s + 5 * gap;
        items.push(label(x, MIX));
        x += text_width(MIX, s) + gap;
        let list = Choice::labelled(presets, Vec::new(), family.other.unwrap_or_default()).kind();
        let list = match (family.other, list) {
            (None, Kind::Select { values, .. }) => Kind::Select {
                values: std::iter::once(String::new()).chain(values).collect(),
                labels: vec![NO_OTHER.to_owned()],
                selected: 0,
            },
            (_, list) => list,
        };
        items.push(control(x, LIST_W * s, BreedControl::Other, list));
        x += LIST_W * s + gap / 2;
        items.push(control(
            x,
            CONTROL_H * s,
            BreedControl::NoOther,
            Kind::button_on_offer("x", family.other.is_some()),
        ));
        // The buttons at the right end.
        let save_x = self.strip.right() - (PAD + SAVE_W) * s;
        items.push(control(
            save_x - gap - AGAIN_W * s,
            AGAIN_W * s,
            BreedControl::Again,
            Kind::button_on_offer("EIGHT NEW ONES", true),
        ));
        items.push(control(
            save_x,
            SAVE_W * s,
            BreedControl::Save,
            Kind::button_on_offer("SAVE THIS SOUND", family.can_save),
        ));
    }

    /// Paint the family under its controls, its faces made in `faces`.
    pub fn draw(&self, canvas: &mut Canvas, family: &Family, faces: &mut FaceCache) {
        let s = self.scale;
        hardware::draw_card(canvas, self.strip, None, false, s);
        hardware::draw_screen(canvas, self.stage, s);
        let (x, y) = (self.stage.x + PAD * s, self.stage.y + PAD * s);
        canvas.text(x, y, "Breed a sound", s.title(), LCD_TEXT);
        canvas.text(x, y + TITLE_LINE * s.title(), HINT, s, LCD_TEXT);
        for (musician, rect) in self.musicians.into_iter().flatten() {
            let face = Face::Playing(musician, family.pose);
            canvas.draw_resampled(rect.x, rect.y, &faces.face(face, usize::try_from(rect.w).unwrap_or(0)));
        }
        let middle = as_f64(self.parent.center);
        for child in self.children {
            canvas.fill_capsule(middle, as_f64(child.center), f64::from(LINE * s), theme::CHANCE);
        }
        self.draw_member((canvas, faces), (BreedControl::Parent, self.parent), (family.face, family.name), family);
        for (i, circle) in (0u8..).zip(self.children) {
            let face = child_face(usize::from(i), family.face);
            self.draw_member((canvas, faces), (BreedControl::Child(i), circle), (face, FACES[face]), family);
        }
    }

    /// The face `face` in `circle`, `name` under it, jumping when it is the one heard in `family`.
    fn draw_member(
        &self,
        (canvas, faces): (&mut Canvas, &mut FaceCache),
        (control, circle): (BreedControl, FaceRecord),
        (face, name): (usize, &str),
        family: &Family,
    ) {
        let jump = family.heard.filter(|(who, _)| *who == control).map(|(_, height)| height);
        // The parent's name may be wider than its record, up to its neighbours'.
        let name_w = 2 * circle.radius + if control == BreedControl::Parent { 4 * PAD * self.scale } else { 0 };
        let member =
            Member { face: Face::Bred(face), name, name_w, jump: jump.unwrap_or(0.0), is_ringed: jump.is_some() };
        circle.draw(canvas, &member, faces, self.scale);
    }
}

/// The musicians at the foot of `stage`, the first in `corner`, free
/// on the left of the family, the other across from it; `None` where they would be too small to see.
fn place_musicians(stage: Rect, corner: Rect, s: Scale) -> Option<[(Musician, Rect); 2]> {
    let (least, most) = MUSICIAN_H;
    let drawn = Musician::Drummer.image(image::MUSICIAN_REST);
    let (drawn_w, drawn_h) = drawn.size();
    let aspect = drawn_h as f64 / drawn_w as f64;
    let widest = f64::from(corner.w - 2 * PAD * s);
    let h = ((widest * aspect) as i32).min(corner.h - 2 * PAD * s).min(most * s);
    if h < least * s {
        return None;
    }
    let (w, y) = (drawn.width_for(h), stage.bottom() - PAD * s - h);
    let right = stage.right() - PAD * s - w;
    Some([(Musician::Drummer, Rect::new(stage.x + PAD * s, y, w, h)), (Musician::Guitarist, Rect::new(right, y, w, h))])
}

/// How strange the children are at first.
pub const DEFAULT_STRANGENESS: f64 = 35.0;
/// The two ends of the slider, the label of the list, and what to do.
const NEAR: &str = "Close cousins";
const FAR: &str = "Total strangers";
const MIX: &str = "Mix with";
const HINT: &str = "Hover to listen. Click a child: it becomes the parent.";
/// The height of the title's line (at scale 1).
const TITLE_LINE: i32 = font::SIZE + 3;

/// The face of the child at place `i`, whose parent has `parent_face`: each
/// place keeps its own, but the parent's, which the first face takes.
#[must_use]
pub const fn child_face(i: usize, parent_face: usize) -> usize {
    let face = i + 1;
    if face == parent_face { 0 } else { face }
}

fn as_f64((x, y): (i32, i32)) -> (f64, f64) {
    (f64::from(x), f64::from(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_musicians_cover_no_one_and_leave_a_narrow_stage() {
        let s = Scale::ONE;
        for (w, h) in [(300, 400), (500, 400), (900, 300), (1200, 600), (1900, 1000)] {
            let layout = FamilyLayout::new(Rect::new(10, 20, w, h), s);
            let family: Vec<Rect> = layout.children.iter().chain([&layout.parent]).map(|face| face.rect(s)).collect();
            for (musician, rect) in layout.musicians.into_iter().flatten() {
                assert!(layout.stage.contains_rect(rect), "{musician:?} leaves {w} x {h}");
                assert!(!family.iter().any(|face| face.overlaps(rect)), "{musician:?} covers a face at {w} x {h}");
            }
            assert_eq!(layout.musicians.is_some(), w > 300, "{w} x {h}");
        }
    }

    #[test]
    fn a_family_is_nine_faces() {
        for parent in 0..FACES.len() {
            let mut faces: Vec<usize> = (0..CHILD_COUNT).map(|i| child_face(i, parent)).chain([parent]).collect();
            faces.sort_unstable();
            assert_eq!(faces, (0..FACES.len()).collect::<Vec<_>>(), "parent {parent}");
        }
    }
}
