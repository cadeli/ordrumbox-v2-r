//! The song panel's widgets: in the header, the song's own buttons (new,
//! duplicate, rename, delete) under its list and the arrangement's (loop,
//! view, exports, measures) in the place of the live card; under the song,
//! the strip of its description.

use super::Session;
use super::session_panel::PanelLayout;
use crate::canvas::fit;
use crate::control::Style;
use crate::panel::{self, Id, Item, Kind, Rect, Skin};
use crate::scale::Scale;
use crate::theme;
use crate::view::HeaderControls;

/// The song card's buttons: id and label.
const SONG_BUTTONS: [(&str, &str); 4] = [("new", "NEW"), ("dup", "DUP"), ("rename", "REN"), ("delete", "DEL")];
/// The arrangement card's buttons, row by row: id and label.
const ARRANGE_BUTTONS: [[(&str, &str); 4]; 3] = [
    [("loop", "LOOP"), ("clearloop", "CLEAR"), ("rewind", "REWIND"), ("follow", "FOLLOW")],
    [("zoomout", "ZOOM -"), ("zoomin", "ZOOM +"), ("fit", "FIT"), ("reauto", "RE-AUTO")],
    [("songwav", "WAV"), ("songstems", "STEMS"), ("insert", "+ MEAS"), ("delete-measure", "- MEAS")],
];

/// The strip under the song, in px per scale unit: its padding, the width of
/// its label and the gap between two buttons.
const STRIP_PAD: i32 = 4;
const LABEL_W: i32 = 96;
const BUTTON_GAP: i32 = 4;

impl Session {
    /// The song's buttons and the arrangement's in the header, in song mode's cards.
    pub(super) fn song_card_items(&self, layout: &mut PanelLayout, c: &HeaderControls) {
        let [first, .., last] = c.pattern_buttons;
        let row = Rect::new(first.x, first.y, last.x + last.w - first.x, first.h);
        for ((id, label), rect) in SONG_BUTTONS.into_iter().zip(columns(row, first.x - row.x, c)) {
            layout.items.push(button(id, label, false, rect).skinned(Skin::Card));
        }
        // Across the whole card: the room the live card gives the variation knob too.
        let (left, [.., end]) = (c.macros[2].x, c.triggers[0]);
        for (buttons, triggers) in ARRANGE_BUTTONS.into_iter().zip(c.triggers) {
            let row = Rect::new(left, triggers[0].y, end.x + end.w - left, triggers[0].h);
            for ((id, label), rect) in buttons.into_iter().zip(columns(row, 0, c)) {
                layout.items.push(self.arrange_item(id, label, rect).skinned(Skin::Card));
            }
        }
    }

    /// The button `id` of the arrangement card: lit when what it switches is
    /// on, greyed out when there is nothing for it to do.
    fn arrange_item(&self, id: &'static str, label: &str, rect: Rect) -> Item {
        let is_on = match id {
            "loop" => self.song_loop_region().is_some(),
            "follow" => !self.song_panel.is_scroll_free,
            _ => false,
        };
        let has_nothing = match id {
            "clearloop" => self.song_loop_marks().is_none(),
            "reauto" => self.overridden_lanes().is_empty(),
            _ => false,
        };
        if has_nothing {
            let kind = Kind::Disabled { label: label.into(), style: Style::Stepper };
            return Item::new(Some(Id::SongButton(id)), rect, kind);
        }
        button(id, label, is_on, rect)
    }

    /// The strip under the song: the description of the song shown, a click
    /// edits it.
    pub(super) fn song_items(&self, layout: &mut PanelLayout, width: i32, height: i32, s: Scale) {
        let area = self.song_layout((width, height, s)).strip;
        if area.w <= 0 {
            return;
        }
        layout.items.push(Item::new(None, area, Kind::Card).skinned(Skin::Card));
        let y = area.y + (area.h - 8 * s) / 2;
        layout.items.push(Item::text(area.x + STRIP_PAD * s, y, "Description", theme::text(), s));
        let left = area.x + LABEL_W * s;
        let rect = Rect::new(left, y, (area.x + area.w - STRIP_PAD * s - left).max(0), 12 * s);
        let description = self.song().map(|song| song.description.replace('\n', " "));
        let (text, color) = match description {
            Some(description) if !description.is_empty() => (description, theme::text()),
            Some(_) => ("(click to describe the song)".to_owned(), panel::dim()),
            None => (String::new(), panel::dim()),
        };
        let text = fit(&text, rect.w, s);
        let id = self.song().map(|_| Id::SongDescription);
        layout.items.push(Item::new(id, rect, Kind::Text { text, color }));
    }
}

/// Four buttons of equal width across `row`, from `inset` past its left.
fn columns(row: Rect, inset: i32, c: &HeaderControls) -> [Rect; 4] {
    // The gap is a scale unit's multiple: the cards' controls are laid out in them.
    let gap = BUTTON_GAP * (c.play.h / 20).max(1);
    let w = (row.w - inset - 3 * gap) / 4;
    std::array::from_fn(|i| Rect::new(row.x + inset + i as i32 * (w + gap), row.y, w, row.h))
}

/// A button of the song panel, `id` its name for [`Session::song_button`].
fn button(id: &'static str, label: &str, on: bool, rect: Rect) -> Item {
    Item::new(Some(Id::SongButton(id)), rect, Kind::Button { label: label.into(), on })
}

#[cfg(test)]
mod tests {
    use super::super::session_song::tests::{SIZE, session, type_entry};
    use crate::panel::{self, Id};
    use crate::scale::Scale;

    #[test]
    fn the_song_card_renames_and_the_arrange_card_fits_the_song() {
        let mut s = session();
        s.song_button("rename");
        type_entry(&mut s, "Tune");
        assert_eq!(s.song().unwrap().name, "Tune");
        let before = s.song_panel.zoom;
        s.set_size(SIZE);
        s.song_button("fit");
        assert_ne!(s.song_panel.zoom, before);
        let layout = s.song_layout(SIZE);
        assert!(layout.visible_measures() >= 2);
        assert_eq!(s.song_panel.scroll.0, 0);
    }

    #[test]
    fn the_song_buttons_stay_put_without_a_clip() {
        let mut s = session();
        let rect = |s: &super::Session, id| {
            panel::find(&s.panel_layout(SIZE.0, SIZE.1, Scale::ONE).items, Id::SongButton(id)).map(|i| i.rect)
        };
        let ids = ["new", "dup", "rename", "delete", "loop", "clearloop", "reauto", "fit", "delete-measure"];
        let before = ids.map(|id| rect(&s, id));
        assert!(before.iter().all(Option::is_some));
        s.song_button("loop");
        s.song_button("delete");
        assert_eq!(ids.map(|id| rect(&s, id)), before);
    }
}
