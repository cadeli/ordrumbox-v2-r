//! The song panel's widgets: in the header, the song's own buttons (new,
//! rename, delete) under its list and the arrangement's (loop, zoom to fit)
//! in the place of the live card; under the song, the project's strip (name,
//! date, description, Save, Open, Export, Import).

use super::Session;
use super::session_panel::PanelLayout;
use crate::canvas::fit;
use crate::panel::{self, Id, Item, Kind, Rect, Skin};
use crate::scale::Scale;
use crate::theme;
use crate::view::HeaderControls;

/// The song card's buttons: id and label.
const SONG_BUTTONS: [(&str, &str); 3] = [("new", "NEW"), ("rename", "REN"), ("delete", "DEL")];
/// The project strip's buttons: id and label.
const PROJECT_BUTTONS: [(&str, &str); 5] =
    [("save", "Save"), ("saveas", "Save as"), ("load", "Open"), ("export", "Export"), ("import", "Import")];

/// The project strip, in px per scale unit: the width of its labels, its
/// name and date fields, a button, and the gap between two things.
const LABEL_W: i32 = 60;
const NAME_W: i32 = 168;
const DATE_W: i32 = 88;
const BUTTON_W: i32 = 70;
const GAP: i32 = 4;

impl Session {
    /// The song's buttons in the header, in song mode's cards.
    pub(super) fn song_card_items(&self, layout: &mut PanelLayout, c: &HeaderControls) {
        for ((id, label), rect) in SONG_BUTTONS.into_iter().zip(c.pattern_buttons) {
            layout.items.push(button(id, label, false, rect).skinned(Skin::Card));
        }
        let [looped, zoom_fit, ..] = c.triggers[0];
        let is_looping = self.song_loop_region().is_some();
        layout.items.push(button("loop", "LOOP", is_looping, looped).skinned(Skin::Card));
        layout.items.push(button("fit", "FIT", false, zoom_fit).skinned(Skin::Card));
    }

    /// The project's strip under the song: its name, date and description,
    /// then its file buttons.
    pub(super) fn song_items(&self, layout: &mut PanelLayout, width: i32, height: i32, s: Scale) {
        let area = self.song_layout((width, height, s)).strip;
        if area.w <= 0 {
            return;
        }
        let (mut x, y) = (area.x, area.y);
        for (label, id, text, color, field_w) in [
            ("Project", Some(Id::ProjectName), self.project_name(), theme::text(), NAME_W),
            ("Date", None, self.info("date"), panel::dim(), DATE_W),
        ] {
            layout.items.push(Item::text(x, y + 2 * s, label, panel::dim(), s));
            let field = Rect::new(x + LABEL_W * s, y, field_w * s, 12 * s);
            let text = fit(&text, field.w, s);
            layout.items.push(Item::new(id, field, Kind::Text { text, color }));
            x = field.x + field.w + 3 * GAP * s;
        }
        // The description takes the rest of the line; a click edits it.
        let rect = Rect::new(x, y, (area.x + area.w - x).max(0), 12 * s);
        let description = self.info("description").replace('\n', " ");
        let (text, color) = if description.is_empty() {
            ("(description)".to_owned(), panel::dim())
        } else {
            (description, theme::text())
        };
        let text = fit(&text, rect.w, s);
        layout.items.push(Item::new(Some(Id::ProjectDescription), rect, Kind::Text { text, color }));
        for (i, (id, label)) in PROJECT_BUTTONS.into_iter().enumerate() {
            let x = area.x + i as i32 * (BUTTON_W + GAP) * s;
            layout.items.push(button(id, label, false, Rect::new(x, y + 16 * s, BUTTON_W * s, 14 * s)));
        }
    }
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
        let ids = ["new", "rename", "delete", "loop", "fit", "save"];
        let before = ids.map(|id| rect(&s, id));
        assert!(before.iter().all(Option::is_some));
        s.song_button("delete");
        assert_eq!(ids.map(|id| rect(&s, id)), before);
    }
}
