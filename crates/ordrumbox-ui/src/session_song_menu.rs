//! The song panel's menus (a clip, a row name, the bare grid) and the song
//! edits they lead to.

use ordrumbox_core::SongClip;
use ordrumbox_core::song::shown_measure;
use ordrumbox_core::wording::{count_label, measures_label};

use super::Session;
use crate::menu_action::SongAction;
use crate::panel::{Dropdown, Id};
use crate::song_view::Row;

impl Session {
    /// A clip: repeat it after itself, remove it, or split it at `measure`
    /// when that is inside it.
    pub(super) fn clip_menu(&mut self, c: usize, measure: u32, x: i32, y: i32) {
        let Some(clip) = self.song().and_then(|s| s.clips.get(c)).cloned() else { return };
        let title = clip_label(&self.pattern_label(&clip.pattern_id), &clip);
        let mut lines =
            vec![(SongAction::RepeatClip(c), "Repeat".to_owned()), (SongAction::RemoveClip(c), "Delete".to_owned())];
        if clip.is_split_at(measure) {
            let split = SongAction::SplitClip { clip: c, measure };
            lines.push((split, format!("Split at measure {}", shown_measure(measure))));
        }
        let shortcuts = crate::menu::shown_shortcuts(&["Ctrl+D", "Delete", ""][..lines.len()]);
        let menu = Dropdown::menu(Id::SongMenu, x, y, title, lines);
        self.chrome.widgets.open_dropdown(menu.with_shortcuts(shortcuts));
    }

    /// Row `r`'s name: add its pattern at the playhead, move the row up or
    /// down, or remove every clip of it.
    pub(super) fn row_menu(&mut self, rows: &[Row], r: usize, x: i32, y: i32) {
        let row = &rows[r];
        let count = self.song().map_or(0, |s| s.clips.iter().filter(|c| c.pattern_id == row.id).count());
        let measure = self.playhead_measure();
        let title = format!("{} - {}", row.name, count_label(count, "clip"));
        let add = SongAction::Add { measure, pattern_id: row.id.clone() };
        let mut lines = vec![(add, format!("Add at measure {}", shown_measure(measure)))];
        if !row.orphan && r > 0 {
            lines.push((SongAction::MoveRowUp(r), "Move up".to_owned()));
        }
        if rows.get(r + 1).is_some_and(|next| !next.orphan) && !row.orphan {
            lines.push((SongAction::MoveRowDown(r), "Move down".to_owned()));
        }
        lines.push((SongAction::RemoveRow(row.id.clone()), "Delete row".to_owned()));
        self.chrome.widgets.open_dropdown(Dropdown::menu(Id::SongMenu, x, y, title, lines));
    }

    /// A bare cell of the grid, row `row` at `measure`: add its pattern there,
    /// play from there, paste the clips copied.
    pub(super) fn cell_menu(&mut self, row: &Row, measure: u32, x: i32, y: i32) {
        let title = format!("{} - measure {}", row.name, shown_measure(measure));
        let add = SongAction::Add { measure, pattern_id: row.id.clone() };
        let mut lines =
            vec![(add, format!("Add \"{}\"", row.name)), (SongAction::PlayFrom(measure), "Play from here".to_owned())];
        if !self.song_panel.clips().copied().is_empty() {
            lines.push((SongAction::PasteClips(measure), "Paste the clips here".to_owned()));
        }
        self.chrome.widgets.open_dropdown(Dropdown::menu(Id::SongMenu, x, y, title, lines));
    }

    /// The name a clip's pattern is shown by (its id when it is gone).
    pub(super) fn pattern_label(&self, id: &str) -> String {
        self.editor.library().pattern(id).map_or_else(|| id.to_owned(), |p| p.display_name().to_owned())
    }

    /// An action of a song panel menu (see the menus above).
    pub(super) fn song_menu_pick(&mut self, action: SongAction) {
        match action {
            SongAction::Add { measure, pattern_id } => {
                let label = self.pattern_label(&pattern_id);
                let result = self
                    .editor
                    .add_pattern_at_measure(&pattern_id, measure, None, None)
                    .map(|_| format!("\"{label}\" added at measure {}", shown_measure(measure)));
                self.song_edit_result(result);
            }
            SongAction::PlayFrom(measure) => self.play_song_from(measure),
            SongAction::PasteClips(measure) => self.paste_clips_at(measure),
            // On one of several clips selected, they all go with it.
            SongAction::RepeatClip(c) if self.is_in_selected_group(c) => {
                self.repeat_selected_clips();
            }
            SongAction::RemoveClip(c) if self.is_in_selected_group(c) => {
                self.remove_selected_clips();
            }
            SongAction::RepeatClip(c) => self.repeat_clip(c),
            SongAction::RemoveClip(c) => {
                self.undoable(|s| s.remove_clip(c));
            }
            SongAction::MoveRowUp(r) => self.move_row(r, r.saturating_sub(1)),
            SongAction::MoveRowDown(r) => self.move_row(r, r + 1),
            SongAction::RemoveRow(id) => self.undoable(|s| s.remove_row(&id)),
            SongAction::ClipEnergy { clip, energy } => self.set_clip_energy(clip, energy),
            SongAction::SplitClip { clip: c, measure } => self.split_clip(c, measure),
        }
    }

    /// Move row `from` of the song to the place of row `to`, in one undo
    /// step: the order is the song's own.
    pub(super) fn move_row(&mut self, from: usize, to: usize) {
        let rows = self.song_rows();
        let mut ids: Vec<String> = rows.into_iter().filter(|row| !row.orphan).map(|row| row.id).collect();
        if from >= ids.len() || to >= ids.len() || from == to {
            return;
        }
        let id = ids.remove(from);
        let label = self.pattern_label(&id);
        ids.insert(to, id);
        if self.editor.set_song_row_order(None, ids) {
            self.song_edit_result(Ok(format!("moved the row \"{label}\"")));
        }
    }

    /// Remove clip `c` of the song.
    pub(super) fn remove_clip(&mut self, c: usize) {
        let Some(clip) = self.song().and_then(|song| song.clips.get(c).cloned()) else { return };
        let label = self.pattern_label(&clip.pattern_id);
        self.editor.remove_song_clips(None, &[c]);
        self.song_edit_result(Ok(format!("deleted \"{label}\" at measure {}", shown_measure(clip.start_measure))));
    }

    /// Remove every clip of pattern `id` from the song.
    pub(super) fn remove_row(&mut self, id: &str) {
        let label = self.pattern_label(id);
        let result = self.editor.remove_pattern_clips(id, None).map(|_| format!("deleted the row of \"{label}\""));
        self.song_edit_result(result);
    }

    /// What a song edit gave: its message, and the edit taken into account.
    pub(super) fn song_edit_result(&mut self, result: Result<String, String>) {
        match result {
            Ok(message) => {
                self.edited();
                self.message = message;
            }
            Err(message) => self.message = message,
        }
    }
}

/// A clip's description (its `title`): `PATTERN - measure N, M measures`.
pub(super) fn clip_label(label: &str, clip: &SongClip) -> String {
    format!("{label} - measure {}, {}", shown_measure(clip.start_measure), measures_label(clip.length_measures))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_action::MenuAction;
    use crate::session::session_song::tests::{clips, menu, session};
    use crate::song_view;
    use crate::test_support::SIZE;
    use crate::test_support::choose;
    use crate::ui_input::Button;

    /// The lines of a song menu.
    fn song(actions: impl IntoIterator<Item = SongAction>) -> Vec<MenuAction> {
        actions.into_iter().map(MenuAction::from).collect()
    }

    /// Adding pattern `id` at `measure`.
    fn add(measure: u32, id: &str) -> SongAction {
        SongAction::Add { measure, pattern_id: id.into() }
    }

    #[test]
    fn clip_labels() {
        let clip = SongClip {
            pattern_id: "rock".into(),
            start_measure: 2,
            length_measures: 0.75,
            offset_measures: 0.0,
            energy: 0.0,
        };
        assert_eq!(clip_label("Rock", &clip), "Rock - measure 3, 0.75 measures");
    }

    #[test]
    fn the_mouse_places_repeats_and_removes_clips() {
        let mut s = session();
        // Measures 24 px wide, whatever the zoom the panel opens at.
        s.song_panel.set_zoom(song_view::MeasureZoom::new(24));
        let l = s.song_layout(SIZE);
        // The ruler aims the cursor; a row's pattern is added there.
        let ruler_y = l.body_top() - 14;
        let measure_x = |m: i32| l.grid.x + song_view::LABEL_WIDTH + m * 24 + 12;
        assert!(s.song_click(SIZE, measure_x(1), ruler_y, Button::Left));
        assert!(s.song_release(SIZE), "a click on the ruler: on its release");
        assert_eq!(s.transport.song_cursor, 1);
        s.song_menu_pick(add(1, "a"));
        assert_eq!(s.message, "\"a\" added at measure 2");
        assert_eq!(clips(&s), [("b".into(), 0, 2.0), ("a".into(), 1, 0.75)]);
        // Rows: a, b (library order). The clip of a: repeat it.
        let row_y = |r: i32| l.body_top() + r * 22 + 11;
        assert!(right_click(&mut s, measure_x(1) - 4, row_y(0)));
        assert_eq!(menu(&s), song([SongAction::RepeatClip(1), SongAction::RemoveClip(1)]));
        choose(&mut s, 0);
        assert_eq!(s.message, "\"a\" repeated at measure 3", "on the next measure, not on itself");
        assert_eq!(clips(&s)[2], ("a".into(), 2, 0.75));
        // The bare grid of row a, measure 0: a double-click adds a there,
        // selected; a right-click offers it in a menu.
        assert!(right_click(&mut s, measure_x(0), row_y(0)));
        assert_eq!(menu(&s), song([add(0, "a"), SongAction::PlayFrom(0)]));
        s.chrome.widgets.close_dropdown();
        assert!(click_and_release(&mut s, measure_x(0), row_y(0)));
        assert!(menu(&s).is_empty() && clips(&s).len() == 3, "one click adds nothing");
        assert!(click_and_release(&mut s, measure_x(0), row_y(0)));
        assert_eq!(clips(&s)[3], ("a".into(), 0, 0.75));
        assert_eq!(s.selected_clips(), [3]);
        // The ruler stops with the song's 2.75 measures; the room past them
        // takes clips.
        assert!(!click_and_release(&mut s, measure_x(3), ruler_y));
        assert!(right_click(&mut s, measure_x(3), row_y(1)));
        assert_eq!(menu(&s), song([add(3, "b"), SongAction::PlayFrom(3)]));
        s.chrome.widgets.close_dropdown();
        // Row a's name: delete the row.
        assert!(right_click(&mut s, l.grid.x + 2, row_y(0)));
        assert_eq!(menu(&s), song([add(1, "a"), SongAction::MoveRowDown(0), SongAction::RemoveRow("a".into())]));
        choose(&mut s, 2);
        assert_eq!(s.message, format!("deleted the row of \"a\" ({}+Z: undo)", crate::menu::command_label()));
        assert_eq!(clips(&s), [("b".into(), 0, 2.0)]);
        s.undo();
        assert_eq!(clips(&s).len(), 4);
    }

    /// A right-click, which opens the menu of what is under it.
    fn right_click(s: &mut Session, x: i32, y: i32) -> bool {
        s.song_click(SIZE, x, y, Button::Right)
    }

    /// A left click without a drag (press and release), which acts on what is under it.
    fn click_and_release(s: &mut Session, x: i32, y: i32) -> bool {
        let handled = s.song_click(SIZE, x, y, Button::Left);
        s.song_release(SIZE);
        handled
    }

    #[test]
    fn rows_move_by_their_menu_and_by_a_drag() {
        let mut s = session();
        s.song_menu_pick(add(4, "a"));
        let names = |s: &Session| s.song_rows().iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&s), ["a", "b"]);
        let l = s.song_layout(SIZE);
        let name_x = l.grid.x + 4;
        let row_y = |r: i32| l.body_top() + r * 22 + 11;

        // The first row moves down only, the last one up only.
        assert!(right_click(&mut s, name_x, row_y(0)));
        let is_up = |a: &MenuAction| matches!(a, MenuAction::Song(SongAction::MoveRowUp(_)));
        let is_down = |a: &MenuAction| matches!(a, MenuAction::Song(SongAction::MoveRowDown(_)));
        assert!(menu(&s).contains(&SongAction::MoveRowDown(0).into()) && !menu(&s).iter().any(is_up));
        s.chrome.widgets.close_dropdown();
        assert!(right_click(&mut s, name_x, row_y(1)));
        assert!(menu(&s).contains(&SongAction::MoveRowUp(1).into()) && !menu(&s).iter().any(is_down));
        s.chrome.widgets.close_dropdown();

        // The pattern shown follows its row, through the undo too.
        s.song_menu_pick(SongAction::MoveRowDown(0));
        assert_eq!(names(&s), ["b", "a"]);
        assert_eq!(s.message, "moved the row \"a\"");
        let library: Vec<_> = s.editor.library().patterns.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(library, ["a", "b"], "the library keeps its order");
        assert_eq!(s.pattern().unwrap().id, "a");
        s.undo();
        assert_eq!(names(&s), ["a", "b"]);
        assert_eq!(s.pattern().unwrap().id, "a");

        // A press that hardly moves is a click, which shows the row's pattern;
        // a drag moves the row on release, in one step.
        assert!(s.song_click(SIZE, name_x, row_y(1), Button::Left));
        s.mouse_move(SIZE, name_x, row_y(1) + 1, false);
        assert!(s.song_release(SIZE));
        assert!(s.chrome.widgets.dropdown().is_none());
        assert_eq!(s.pattern().unwrap().id, "b");
        assert_eq!(names(&s), ["a", "b"]);
        s.song_click(SIZE, name_x, row_y(1), Button::Left);
        s.mouse_move(SIZE, name_x, row_y(0), false);
        let rows = s.song_rows();
        assert_eq!(s.song_view_data(&rows, &l).row_drop, Some((1, 0)));
        assert_eq!(s.song_view_data(&rows, &l).room, s.song_room(&l), "no page more for a row dragged");
        assert!(s.song_release(SIZE));
        assert_eq!(names(&s), ["b", "a"]);
        s.undo();
        assert_eq!(names(&s), ["a", "b"]);
    }
}
