//! The family of a synth preset, in the place of the synth editor's cards:
//! the preset in the middle, its eight children round it, each a face on its
//! record, and over them how far they go from their parent and who the
//! other parent is.

use crate::canvas::{Canvas, fit, text_width};
use crate::control::Spec;
use crate::editors::Choice;
use crate::font;
use crate::image::{self, CrewCache};
use crate::panel::hardware::{self, LCD_TEXT};
use crate::panel::{Id, Item, Kind, Rect, Skin};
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

/// A control of the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BreedControl {
    /// The preset itself: heard.
    Parent,
    /// A child, by its place: heard under the mouse, the parent once clicked.
    Child(u8),
    /// How far the children go from their parent.
    Strangeness,
    /// The other parent.
    Other,
    /// No other parent.
    NoOther,
    /// Eight other children.
    Again,
    /// The preset kept under a name of its own.
    Save,
}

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
    /// The faces, at the sizes they are drawn at.
    pub crew: &'a CrewCache,
}

/// The size of a record, its parent's and a child's: a part of the height
/// the family has, and the most (at scale 1).
const PARENT: (f64, i32) = (0.16, 78);
const CHILD: (f64, i32) = (0.105, 50);
/// How far the children are from the middle, at most, in records of theirs.
const MOST_APART: f64 = 6.0;
/// The space round the family, the height of its title, of a name under a
/// face, and of the strip of the controls (at scale 1).
const PAD: i32 = 8;
const TITLE_H: i32 = 34;
const NAME_H: i32 = 14;
const STRIP_H: i32 = 34;
/// The height of a control in the strip, and the space between two (at scale 1).
const CONTROL_H: i32 = 16;
const GAP: i32 = 6;
/// The widths of the slider, of the list of presets and of the buttons (at scale 1).
const SLIDER_W: i32 = 130;
const LIST_W: i32 = 130;
const AGAIN_W: i32 = 100;
const SAVE_W: i32 = 108;
/// How high a face jumps when it is heard, in parts of its radius.
const JUMP: f64 = 0.18;
/// The thickness of a line of the family, and of the ring round who sounds (at scale 1).
const LINE: i32 = 1;
const RING: i32 = 3;

/// Where the family is: its ground, its controls, and the circle of each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FamilyLayout {
    scale: Scale,
    stage: Rect,
    strip: Rect,
    parent: Circle,
    children: [Circle; CHILD_COUNT],
}

/// The place of a record.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Circle {
    center: (i32, i32),
    radius: i32,
}

impl Circle {
    /// The record and the name under it.
    const fn rect(self, name_h: i32) -> Rect {
        let (x, y) = (self.center.0 - self.radius, self.center.1 - self.radius);
        Rect::new(x, y, 2 * self.radius, 2 * self.radius + name_h)
    }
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
            Circle { center: (center.0 + (across * sin) as i32, center.1 - (down * cos) as i32), radius: child }
        });
        Self { scale, stage, strip, parent: Circle { center, radius: parent }, children }
    }

    /// The controls of `family`; `presets` are those the other parent is of.
    #[must_use]
    pub fn items(&self, family: &Family, presets: Vec<String>) -> Vec<Item> {
        let name_h = NAME_H * self.scale;
        let record = |control, circle: Circle| (control, circle.rect(name_h), Kind::Drawn);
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
        items.push(control(x, CONTROL_H * s, BreedControl::NoOther, button("x", family.other.is_some())));
        // The buttons at the right end.
        let save_x = self.strip.right() - (PAD + SAVE_W) * s;
        items.push(control(
            save_x - gap - AGAIN_W * s,
            AGAIN_W * s,
            BreedControl::Again,
            button("Eight new ones", true),
        ));
        items.push(control(save_x, SAVE_W * s, BreedControl::Save, button("Save this sound", family.can_save)));
    }

    /// Paint the family under its controls.
    pub fn draw(&self, canvas: &mut Canvas, family: &Family) {
        let s = self.scale;
        hardware::draw_card(canvas, self.strip, None, false, s);
        hardware::draw_screen(canvas, self.stage, s);
        let (x, y) = (self.stage.x + PAD * s, self.stage.y + PAD * s);
        canvas.text(x, y, "Breed a sound", s.title(), LCD_TEXT);
        canvas.text(x, y + TITLE_LINE * s.title(), HINT, s, LCD_TEXT);
        let middle = as_f64(self.parent.center);
        for child in self.children {
            canvas.fill_capsule(middle, as_f64(child.center), f64::from(LINE * s), theme::CHANCE);
        }
        self.draw_member(canvas, (BreedControl::Parent, self.parent), (family.face, family.name), family);
        for (i, circle) in (0u8..).zip(self.children) {
            let face = child_face(usize::from(i), family.face);
            self.draw_member(canvas, (BreedControl::Child(i), circle), (face, FACES[face]), family);
        }
    }

    /// The face `face` in `circle`, `name` under it, jumping when it is the one heard in `family`.
    fn draw_member(
        &self,
        canvas: &mut Canvas,
        (control, circle): (BreedControl, Circle),
        (face, name): (usize, &str),
        family: &Family,
    ) {
        let s = self.scale;
        let jump = family.heard.filter(|(who, _)| *who == control).map(|(_, height)| height);
        let up = (jump.unwrap_or(0.0) * JUMP * f64::from(circle.radius)) as i32;
        let at = Circle { center: (circle.center.0, circle.center.1 - up), ..circle };
        // The parent's name may be wider than its record, up to its neighbours'.
        let most = 2 * circle.radius + if control == BreedControl::Parent { 4 * PAD * s } else { 0 };
        let name = fit(name, most, s);
        let (x, y) = (circle.center.0 - text_width(&name, s) / 2, circle.center.1 + circle.radius + NAME_GAP * s);
        // The name on the bare ground: no line of the family crosses it.
        let bottom = y + (font::SIZE + 2) * s;
        canvas.fill_rect(x, circle.center.1, text_width(&name, s), bottom - circle.center.1, hardware::screen_color());
        if jump.is_some() {
            canvas.fill_disc(as_f64(at.center), f64::from(at.radius + RING * s), (LCD_TEXT, LCD_TEXT));
        }
        let rect = at.rect(0);
        canvas.draw_resampled(rect.x, rect.y, &family.crew.face(face, usize::try_from(rect.h).unwrap_or(0)));
        canvas.text(x, y, &name, s, LCD_TEXT);
    }
}

/// How strange the children are at first.
pub const DEFAULT_STRANGENESS: f64 = 35.0;
/// The two ends of the slider, the label of the list, and what to do.
const NEAR: &str = "Close cousins";
const FAR: &str = "Total strangers";
const MIX: &str = "Mix with";
const HINT: &str = "Hover to listen. Click a child: it becomes the parent.";
/// The height of the title's line, and the space over a name (at scale 1).
const TITLE_LINE: i32 = font::SIZE + 3;
const NAME_GAP: i32 = 5;

/// The face of the child at place `i`, whose parent has `parent_face`: each
/// place keeps its own, but the parent's, which the first face takes.
#[must_use]
pub const fn child_face(i: usize, parent_face: usize) -> usize {
    let face = i + 1;
    if face == parent_face { 0 } else { face }
}

/// A button named `label`, greyed out unless `is_on_offer`.
fn button(label: &str, is_on_offer: bool) -> Kind {
    if is_on_offer {
        Kind::Button { label: label.to_owned(), on: false }
    } else {
        Kind::Disabled { label: label.to_owned(), style: crate::control::Style::Stepper }
    }
}

fn as_f64((x, y): (i32, i32)) -> (f64, f64) {
    (f64::from(x), f64::from(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_is_nine_faces() {
        for parent in 0..FACES.len() {
            let mut faces: Vec<usize> = (0..CHILD_COUNT).map(|i| child_face(i, parent)).chain([parent]).collect();
            faces.sort_unstable();
            assert_eq!(faces, (0..FACES.len()).collect::<Vec<_>>(), "parent {parent}");
        }
    }
}
