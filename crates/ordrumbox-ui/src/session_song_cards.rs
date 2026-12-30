//! The song panel's widgets: in the header, the song's own buttons (new,
//! duplicate, rename, delete) under its list; the arrangement's (loop, view,
//! exports, measures), which the live bar holds in the song view
//! (`session_live_bar.rs`); under the song, the strip of its description.

use super::Session;
use super::session_panel::PanelLayout;
use crate::canvas::fit;
use crate::control::Style;
use crate::panel::{Id, Item, Kind, Skin};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::song_button::SongButton;
use crate::theme;
use crate::view::HeaderControls;

/// The strip under the song, in px per scale unit: its padding, the width of
/// its label and the gap between two buttons.
const STRIP_PAD: i32 = 4;
const LABEL_W: i32 = 96;
const BUTTON_GAP: i32 = 4;
/// The description's line, in px per scale unit.
const DESCRIPTION_H: i32 = 12;
/// The pixels of the Play button's height that make one unit of the gap
/// between the song's buttons: a whole number at any scale.
const PLAY_H_PER_GAP_UNIT: i32 = 20;

/// The song's buttons in the header, under its list.
pub(super) fn song_card_items(layout: &mut PanelLayout, c: &HeaderControls) {
    let [first, .., last] = c.pattern_buttons;
    let row = Rect::new(first.x, first.y, last.right() - first.x, first.h);
    for (id, rect) in SongButton::SONG.into_iter().zip(columns(row, c)) {
        layout.items.push(button(id, false, rect).skinned(Skin::Card));
    }
}

impl Session {
    /// The arrangement's button `id`: lit when what it switches is on,
    /// greyed out when there is nothing for it to do.
    pub(super) fn arrange_item(&self, id: SongButton, rect: Rect) -> Item {
        let is_on = match id {
            SongButton::Loop => self.song_loop_region().is_some(),
            SongButton::Follow => !self.song_panel.is_scroll_free(),
            _ => false,
        };
        let has_nothing = match id {
            SongButton::ClearLoop => self.song_loop_marks().is_none(),
            SongButton::ResumeAutomation => self.overridden_lanes().is_empty(),
            _ => false,
        };
        if has_nothing {
            let kind = Kind::Disabled { label: id.label().into(), style: Style::Stepper };
            return Item::new(Some(Id::SongButton(id)), rect, kind);
        }
        button(id, is_on, rect)
    }

    /// The strip under the song: the description of the song shown, a click
    /// edits it.
    pub(super) fn song_items(&self, layout: &mut PanelLayout, width: i32, height: i32, s: Scale) {
        let area = self.song_layout((width, height, s)).strip;
        if area.w <= 0 {
            return;
        }
        layout.items.push(Item::new(None, area, Kind::Card).skinned(Skin::Card));
        let y = area.text_top(s);
        layout.items.push(Item::text(area.x + STRIP_PAD * s, y, "Description", theme::text(), s));
        let left = area.x + LABEL_W * s;
        let rect = Rect::new(left, y, (area.right() - STRIP_PAD * s - left).max(0), DESCRIPTION_H * s);
        let description = self.song().map(|song| song.description.replace('\n', " "));
        let (text, color) = match description {
            Some(description) if !description.is_empty() => (description, theme::text()),
            Some(_) => ("(click to describe the song)".to_owned(), theme::muted()),
            None => (String::new(), theme::muted()),
        };
        let text = fit(&text, rect.w, s);
        let id = self.song().map(|_| Id::SongDescription);
        layout.items.push(Item::new(id, rect, Kind::Text { text, color }));
    }
}

/// Four buttons of equal width across `row`.
fn columns(row: Rect, c: &HeaderControls) -> [Rect; 4] {
    // The gap is a whole number of units, read off the Play button as the
    // cards' controls are laid out.
    let gap = BUTTON_GAP * (c.play.h / PLAY_H_PER_GAP_UNIT).max(1);
    let w = (row.w - 3 * gap) / 4;
    let mut x = row.x;
    [(); 4].map(|()| {
        let rect = Rect::new(x, row.y, w, row.h);
        x += w + gap;
        rect
    })
}

/// A button of the song panel.
fn button(id: SongButton, on: bool, rect: Rect) -> Item {
    Item::new(Some(Id::SongButton(id)), rect, Kind::Button { label: id.label().into(), on })
}

#[cfg(test)]
mod tests {
    use super::super::session_song::tests::{session, type_entry};
    use crate::panel::{self, Id};
    use crate::scale::Scale;
    use crate::song_button::SongButton;
    use crate::test_support::SIZE;

    #[test]
    fn the_song_card_renames_and_the_arrange_card_fits_the_song() {
        let mut s = session();
        s.song_button(SongButton::Rename);
        type_entry(&mut s, "Tune");
        assert_eq!(s.song().unwrap().name, "Tune");
        let before = s.song_panel.zoom();
        s.set_size(SIZE);
        s.song_button(SongButton::Fit);
        assert_ne!(s.song_panel.zoom(), before);
        let layout = s.song_layout(SIZE);
        assert!(layout.visible_measures() >= 2);
        assert_eq!(s.song_panel.scroll().0, 0);
    }

    #[test]
    fn the_song_buttons_stay_put_without_a_clip() {
        let mut s = session();
        let rect = |s: &super::Session, id| {
            panel::find(&s.panel_layout(SIZE.0, SIZE.1, Scale::ONE).items, Id::SongButton(id)).map(|i| i.rect)
        };
        let ids = [
            SongButton::New,
            SongButton::Duplicate,
            SongButton::Rename,
            SongButton::Delete,
            SongButton::Loop,
            SongButton::ClearLoop,
            SongButton::ResumeAutomation,
            SongButton::Fit,
            SongButton::DeleteMeasure,
        ];
        let before = ids.map(|id| rect(&s, id));
        assert!(before.iter().all(Option::is_some));
        s.song_button(SongButton::Loop);
        s.song_button(SongButton::Delete);
        assert_eq!(ids.map(|id| rect(&s, id)), before);
    }
}
