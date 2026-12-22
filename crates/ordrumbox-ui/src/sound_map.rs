//! The map of the sounds a track could play, in the place of the kit editor's
//! table: a face per sample, that of its kit, from soft to hard across and
//! from short to long down, the one the track plays ringed.

use ordrumbox_engine::analysis::SoundTraits;

use crate::canvas::{Canvas, fit, text_width};
use crate::control::Style;
use crate::face_record::{FaceRecord, Member, NAME_H, RING};
use crate::font;
use crate::image::{Face, FaceCache};
use crate::panel::hardware::{self, LCD_DIM, LCD_TEXT};
use crate::panel::{Id, Item, Kind, Rect, Skin};
use crate::scale::Scale;
use crate::theme;

/// The columns of the map, and the most sounds in one.
const COLUMN_COUNT: usize = 8;
const ROW_COUNT: usize = 3;
/// How many sounds are shown at once.
pub const PAGE: usize = COLUMN_COUNT * ROW_COUNT;

/// A control of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapControl {
    /// The map in the place of the kit's table, or back.
    Toggle,
    PreviousTrack,
    NextTrack,
    /// The sounds after those shown.
    More,
    /// A sound, by its place on the page: heard under the mouse, the track's once clicked.
    Sound(u8),
}

/// A sound of the map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapSound {
    /// The sample, by its index in the bank.
    pub sample: usize,
    pub path: String,
    pub kit: String,
    pub traits: SoundTraits,
}

/// What the map shows.
#[derive(Debug)]
pub struct SoundMap<'a> {
    /// The track's name, and what it plays.
    pub track: &'a str,
    pub plays: String,
    /// The sounds of the page, at most [`PAGE`].
    pub sounds: Vec<MapSound>,
    /// The page, from 0, and how many there are.
    pub page: usize,
    pub page_count: usize,
    /// The place of the sound the track plays, when it is on the page.
    pub chosen: Option<usize>,
    /// The place of the sound under the mouse.
    pub hovered: Option<usize>,
    /// Who was heard last, and how high it jumps now (0 to 1).
    pub heard: Option<(usize, f64)>,
    pub faces: &'a FaceCache,
}

/// The heights of the strip of controls, and of the lines that name the top
/// and the bottom of the map (at scale 1).
const STRIP_H: i32 = 24;
const HEAD_H: i32 = 16;
const FOOT_H: i32 = 14;
const PAD: i32 = 8;
/// The height of a control, the space between two, and the widths of the
/// arrows, of the track's name and of the button at the right (at scale 1).
const CONTROL_H: i32 = 16;
const GAP: i32 = 6;
const ARROW_W: i32 = 20;
const TRACK_W: i32 = 100;
const MORE_W: i32 = 120;
/// The room kept for a name across: most kits' whole (at scale 1).
const NAME_ROOM: i32 = 74;
/// The most a record measures from its middle to its edge (at scale 1).
const MOST_RADIUS: i32 = 40;
/// The thickness of the two axes (at scale 1).
const AXIS: i32 = 1;

/// The ends of the two axes, and what to do.
const SOFT: &str = "Soft";
const HARD: &str = "Hard";
const SHORT: &str = "Short";
const LONG: &str = "Long";
const HINT: &str = "Hover to listen. Click: the track plays it.";
/// What the map says when no kit has a sound for the track, or there is no track.
const NOTHING: &str = "No kit has a sound for this track";

/// Where the map is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapLayout {
    scale: Scale,
    strip: Rect,
    stage: Rect,
    /// Where the records and their names go.
    field: Rect,
    radius: i32,
}

impl MapLayout {
    /// The map in `area`, the place of the kit's table, sample and waveform.
    #[must_use]
    pub fn new(area: Rect, scale: Scale) -> Self {
        let s = scale;
        let strip = Rect::new(area.x, area.y, area.w, STRIP_H * s);
        let top = strip.bottom() + GAP * s;
        let stage = Rect::new(area.x, top, area.w, (area.bottom() - top).max(0));
        let side = PAD * s + text_width(SOFT, s).max(text_width(HARD, s)) + GAP * s;
        let field = Rect::new(
            stage.x + side,
            stage.y + HEAD_H * s,
            (stage.w - 2 * side).max(0),
            (stage.h - (HEAD_H + FOOT_H) * s).max(0),
        );
        let (across, down) = (field.w / COLUMN_COUNT as i32, field.h / ROW_COUNT as i32);
        // Room for the ring of the one the track plays, over and between the names.
        let radius = (across / 2 - RING * s).min((down - (RING + NAME_H) * s) / 2).clamp(0, MOST_RADIUS * s);
        Self { scale, strip, stage, field, radius }
    }

    /// The record of each of `sounds`, in their order: those of a column are
    /// about as hard, and each is as far down as it is long among them all,
    /// moved just enough to cover none.
    #[must_use]
    pub fn records(&self, sounds: &[MapSound]) -> Vec<FaceRecord> {
        let count = sounds.len().min(PAGE);
        let by_hardness = ranked(count, |i| sounds[i].traits.brightness_hz);
        let by_length = ranked(count, |i| sounds[i].traits.heard_seconds);
        let mut length_rank = vec![0; count];
        for (rank, &i) in by_length.iter().enumerate() {
            length_rank[i] = rank;
        }
        // Fewer sounds than columns: spread over the width.
        let columns = count.clamp(1, COLUMN_COUNT);
        let across = self.field.w / columns as i32;
        let (record_w, record_h) = self.room();
        let travel = self.field.h - record_h;
        let mut records = vec![FaceRecord { center: (0, 0), radius: self.radius }; count];
        for column in 0..columns {
            let (first, end) = (column * count / columns, (column + 1) * count / columns);
            let mut members: Vec<(usize, usize)> = by_hardness[first..end].iter().copied().enumerate().collect();
            members.sort_by_key(|&(_, i)| length_rank[i]);
            let wanted = members.iter().map(|&(_, i)| travel * length_rank[i] as i32 / (count - 1).max(1) as i32);
            let tops = spaced(wanted.collect(), record_h, travel);
            // Within its column too, the harder is further right.
            let slack = (across - record_w).max(0) / (end - first).max(1) as i32;
            for ((place, i), top) in members.into_iter().zip(tops) {
                let aside = slack * (2 * place as i32 + 1 - (end - first) as i32) / 2;
                let x = self.field.x + across * column as i32 + across / 2 + aside;
                records[i].center = (x, self.field.y + top + RING * self.scale + self.radius);
            }
        }
        records
    }

    /// The room a record takes with its ring and its name, across and down.
    fn room(&self) -> (i32, i32) {
        let s = self.scale;
        let disc = 2 * (self.radius + RING * s);
        (disc.max(NAME_ROOM * s), disc - RING * s + NAME_H * s)
    }

    /// The controls of `map`.
    #[must_use]
    pub fn items(&self, map: &SoundMap, track_count: usize) -> Vec<Item> {
        let s = self.scale;
        let records = (0u8..).zip(self.records(&map.sounds));
        let mut items: Vec<Item> = records
            .map(|(i, record)| Item::new(Some(Id::SoundMap(MapControl::Sound(i))), record.rect(s), Kind::Drawn))
            .collect();
        let y = self.strip.y + (self.strip.h - CONTROL_H * s) / 2;
        let text_y = Rect::new(0, y, 0, CONTROL_H * s).text_top(s);
        let button = |x: i32, w: i32, control, label: &str, is_on_offer: bool| {
            let label = label.to_owned();
            let kind = if is_on_offer {
                Kind::Button { label, on: false }
            } else {
                Kind::Disabled { label, style: Style::Stepper }
            };
            Item::new(Some(Id::SoundMap(control)), Rect::new(x, y, w, CONTROL_H * s), kind).skinned(Skin::Card)
        };
        let label =
            |x: i32, w: i32, text: &str, color| Item::text(x, text_y, fit(text, w, s), color, s).skinned(Skin::Card);
        let is_step = track_count > 1;
        let mut x = self.strip.x + PAD * s;
        items.push(button(x, ARROW_W * s, MapControl::PreviousTrack, font::PREVIOUS, is_step));
        x += (ARROW_W + GAP) * s;
        items.push(label(x, TRACK_W * s, map.track, theme::text()));
        x += (TRACK_W + GAP) * s;
        items.push(button(x, ARROW_W * s, MapControl::NextTrack, font::NEXT, is_step));
        x += (ARROW_W + 2 * GAP) * s;
        let more_x = self.strip.right() - (PAD + MORE_W) * s;
        items.push(label(x, more_x - GAP * s - x, &format!("plays {}", map.plays), theme::muted()));
        let more = format!("More sounds {}/{}", map.page + 1, map.page_count);
        items.push(button(more_x, MORE_W * s, MapControl::More, &more, map.page_count > 1));
        items
    }

    /// Paint the map under its controls.
    pub fn draw(&self, canvas: &mut Canvas, map: &SoundMap) {
        let s = self.scale;
        hardware::draw_card(canvas, self.strip, None, false, s);
        hardware::draw_screen(canvas, self.stage, s);
        // The sound heard, or what to do; up to the middle, where the axis has its name.
        let hint = map.hovered.and_then(|i| map.sounds.get(i)).map_or(HINT, |sound| &sound.path);
        let room = self.stage.w / 2 - text_width(SHORT, s) - PAD * s;
        canvas.text(self.stage.x + PAD * s, self.top_text_y(), &fit(hint, room, s), s, LCD_TEXT);
        if map.sounds.is_empty() {
            let (cx, cy) = self.field.center();
            canvas.text(cx - text_width(NOTHING, s) / 2, cy, NOTHING, s, LCD_DIM);
            return;
        }
        self.draw_axes(canvas);
        for (i, (record, sound)) in self.records(&map.sounds).into_iter().zip(&map.sounds).enumerate() {
            let jump = map.heard.filter(|(who, _)| *who == i).map_or(0.0, |(_, height)| height);
            let member = Member {
                face: Face::of_kit(&sound.kit),
                name: &sound.kit,
                name_w: (self.field.w / COLUMN_COUNT as i32 - GAP * s / 2).min(NAME_ROOM * s),
                jump,
                is_ringed: map.chosen == Some(i),
            };
            record.draw(canvas, &member, map.faces, s);
        }
    }

    /// The top of the line over the records.
    fn top_text_y(&self) -> i32 {
        self.stage.y + (HEAD_H - font::SIZE) / 2 * self.scale
    }

    /// The two axes, behind the records, and the names of their ends.
    fn draw_axes(&self, canvas: &mut Canvas) {
        let (s, field) = (self.scale, self.field);
        let (cx, cy) = field.center();
        canvas.fill_rect(field.x, cy, field.w, AXIS * s, theme::CHANCE);
        canvas.fill_rect(cx, field.y, AXIS * s, field.h, theme::CHANCE);
        let text_y = cy - font::SIZE * s / 2;
        canvas.text(self.stage.x + PAD * s, text_y, SOFT, s, LCD_TEXT);
        canvas.text(self.stage.right() - PAD * s - text_width(HARD, s), text_y, HARD, s, LCD_TEXT);
        canvas.text(cx - text_width(SHORT, s) / 2, self.top_text_y(), SHORT, s, LCD_TEXT);
        canvas.text(cx - text_width(LONG, s) / 2, field.bottom() + 2 * s, LONG, s, LCD_TEXT);
    }
}

/// The places 0 to `count`, from the lowest `value` to the highest.
fn ranked(count: usize, value: impl Fn(usize) -> f64) -> Vec<usize> {
    let mut places: Vec<usize> = (0..count).collect();
    places.sort_by(|&a, &b| value(a).total_cmp(&value(b)));
    places
}

/// `wanted`, going up, at least `apart` from one another and at most `last`:
/// each moved as little as it takes from the top, then from the bottom.
fn spaced(mut wanted: Vec<i32>, apart: i32, last: i32) -> Vec<i32> {
    let mut least = 0;
    for top in &mut wanted {
        *top = (*top).max(least);
        least = *top + apart;
    }
    let mut most = last;
    for top in wanted.iter_mut().rev() {
        *top = (*top).min(most);
        most = *top - apart;
    }
    wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(brightness_hz: f64, heard_seconds: f64) -> MapSound {
        let traits = SoundTraits { brightness_hz, heard_seconds };
        MapSound { sample: 0, path: String::new(), kit: String::new(), traits }
    }

    #[test]
    fn harder_is_further_right_and_longer_further_down() {
        let layout = MapLayout::new(Rect::new(10, 20, 900, 400), Scale::ONE);
        let records = layout.records(&[sound(900.0, 0.1), sound(200.0, 0.9), sound(400.0, 0.4)]);
        let [hard, soft, middle] = records[..] else { panic!("three records") };
        assert!(soft.center.0 < middle.center.0 && middle.center.0 < hard.center.0);
        assert!(hard.center.1 < middle.center.1 && middle.center.1 < soft.center.1);
    }

    #[test]
    fn a_full_page_covers_nothing_even_when_every_sound_is_the_same() {
        let layout = MapLayout::new(Rect::new(0, 0, 640, 300), Scale::ONE);
        for count in 1..=PAGE {
            let same = vec![sound(100.0, 1.0); count];
            let varied: Vec<_> = (0..count).map(|i| sound((i * 7 % 5) as f64, (i * 11 % 13) as f64)).collect();
            for sounds in [same, varied] {
                let rects: Vec<_> = layout.records(&sounds).into_iter().map(|record| record.rect(Scale::ONE)).collect();
                assert_eq!(rects.len(), count);
                for (i, one) in rects.iter().enumerate() {
                    assert!(layout.field.contains_rect(*one), "{one:?} leaves {:?}", layout.field);
                    assert!(!rects[i + 1..].iter().any(|other| one.overlaps(*other)), "{i} of {count} is covered");
                }
            }
        }
    }
}
