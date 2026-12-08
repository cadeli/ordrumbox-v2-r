//! A pattern's tags in the window: their line on the song screen, edited as
//! `funk, bass` (the style first), and the PATTERN menus of the header and of
//! the song's + NEW PATTERN button, opened as styles, each opening its
//! patterns.

use super::Session;
use crate::menu_action::{PatternAction, SongAction};
use crate::panel::{Dropdown, Id, Rect, SUBMENU_MARK};
use ordrumbox_core::tags;

/// What the patterns without a style are listed under.
const NO_STYLE: &str = "other";

/// What picking a pattern of a style does: show it, or add it to the song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PatternPick {
    Show,
    Add,
}

impl PatternPick {
    /// The action of the style group of this index.
    const fn style_action(self, group: usize) -> PatternAction {
        match self {
            Self::Show => PatternAction::Style(group),
            Self::Add => PatternAction::AddStyle(group),
        }
    }

    /// The action of the pattern of this index.
    const fn action(self, index: usize) -> PatternAction {
        match self {
            Self::Show => PatternAction::Pattern(index),
            Self::Add => PatternAction::Add(index),
        }
    }
}

impl Session {
    /// The tags entry of the selected pattern, its tags as `funk, bass`.
    pub(super) fn pattern_tags_entry(&mut self) {
        let Some(pattern) = self.pattern() else { return };
        let text = tags::to_text(&pattern.tags);
        self.show_entry(Id::PatternTags, None, "Pattern tags (style first, then features):".into(), text);
    }

    /// The tags entry confirmed with `text`: the selected pattern's tags, one
    /// undo step when they change.
    pub(super) fn commit_pattern_tags(&mut self, text: &str) {
        let wanted = tags::parse(text);
        let Some(pattern) = self.pattern() else { return };
        if pattern.tags == wanted {
            return;
        }
        if self.editor.set_pattern_tags(self.pattern_index, &wanted) {
            self.edited();
            let style = self.pattern().and_then(|p| p.style_tag()).unwrap_or(NO_STYLE);
            self.message = format!("tags set: listed under {style}");
        }
    }

    /// The header's PATTERN list under `rect`: the styles, each with how
    /// many patterns it has, the selected pattern's highlighted.
    pub(super) fn pattern_style_menu(&mut self, rect: Rect) {
        self.open_pattern_styles(rect, PatternPick::Show);
    }

    /// The song's + NEW PATTERN button under `rect`: the same styles, their
    /// patterns added to the song at the playhead.
    pub(super) fn pattern_add_menu(&mut self, rect: Rect) {
        self.open_pattern_styles(rect, PatternPick::Add);
    }

    /// The styles under `rect`, each with how many patterns it has: picking
    /// one shows its patterns, or adds one of them to the song.
    fn open_pattern_styles(&mut self, rect: Rect, pick: PatternPick) {
        let groups = tags::by_style(&self.editor.library().patterns);
        let at = match pick {
            PatternPick::Show => {
                groups.iter().position(|(_, indices)| indices.contains(&self.pattern_index)).unwrap_or(0)
            }
            PatternPick::Add => 0,
        };
        let lines = groups.iter().enumerate().map(|(i, (style, indices))| {
            let label = format!("{} ({}){SUBMENU_MARK}", style.unwrap_or(NO_STYLE), indices.len());
            (pick.style_action(i), label)
        });
        self.chrome.widgets.open_dropdown(Dropdown::from_actions(Id::PatternMenu, rect, lines, at));
    }

    /// A line of the PATTERN menus picked in `menu`: a style opens its
    /// patterns beside it, a pattern is shown or added to the song.
    pub(super) fn pattern_menu_pick(&mut self, action: PatternAction, menu: Dropdown) {
        match action {
            PatternAction::Pattern(index) => self.show_pattern(index),
            PatternAction::Add(index) => self.add_pattern_at_playhead(index),
            PatternAction::Style(group) => self.open_pattern_group(group, menu, PatternPick::Show),
            PatternAction::AddStyle(group) => self.open_pattern_group(group, menu, PatternPick::Add),
        }
    }

    /// The patterns of style group `group`, opened beside `menu`: picking one
    /// shows it, or adds it to the song.
    fn open_pattern_group(&mut self, group: usize, menu: Dropdown, pick: PatternPick) {
        let patterns = &self.editor.library().patterns;
        let groups = tags::by_style(patterns);
        let Some((style, indices)) = groups.get(group) else { return };
        let title = style.unwrap_or(NO_STYLE).to_owned();
        let lines = indices.iter().map(|&i| (pick.action(i), patterns[i].display_name().to_owned()));
        let at = match pick {
            PatternPick::Show => indices.iter().position(|&i| i == self.pattern_index),
            PatternPick::Add => None,
        };
        let mut submenu = Dropdown::submenu(menu, self.chrome.panel_size, Id::PatternMenu, title, lines);
        if let Some(at) = at {
            submenu.highlight(at);
        }
        self.chrome.widgets.open_dropdown(submenu);
    }

    /// Pattern `index` of the library added to the song at the playhead.
    fn add_pattern_at_playhead(&mut self, index: usize) {
        let Some(id) = self.editor.library().patterns.get(index).map(|pattern| pattern.id.clone()) else { return };
        let measure = self.playhead_measure();
        self.song_menu_pick(SongAction::Add { measure, pattern_id: id });
    }
}

#[cfg(test)]
mod tests {
    use super::super::session_song::tests::{SIZE, choose, clips, find_spot, menu};
    use super::*;
    use crate::kits::KitSet;
    use crate::panel;
    use crate::song_view::SongSpot;
    use crate::ui_input::Button;
    use ordrumbox_core::Library;

    /// Three patterns: `a` rock, `b` with a bass only, `c` funk.
    fn session() -> Session {
        let (library, _) = Library::parse(
            r#"{"patterns":[{"name":"a","tags":["rock"]},{"name":"b","tags":["bass"]},{"name":"c","tags":["funk","bass"]}]}"#,
        )
        .unwrap();
        Session::new(library, KitSet::empty(), Vec::new())
    }

    #[test]
    fn the_pattern_list_opens_by_style() {
        let mut s = session();
        s.show_pattern(2);
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        let list = panel::find(&layout.items, Id::PatternList).expect("the header's list").rect;
        s.mouse_down(SIZE, list.x + 2, list.y + 2, Button::Left, false);
        let open = s.chrome.widgets.dropdown().expect("the styles");
        assert_eq!(open.labels, ["funk (1) >", "rock (1) >", "other (1) >"]);
        assert_eq!(open.at(), 0, "the style of the pattern shown");
        // rock, then its pattern: `a` shown.
        choose(&mut s, 1);
        assert_eq!(menu(&s), [PatternAction::Pattern(0).into()]);
        choose(&mut s, 0);
        assert_eq!(s.pattern_index, 0);
    }

    #[test]
    fn the_add_pattern_button_lists_the_styles_and_adds_at_the_playhead() {
        let (library, _) = Library::parse(
            r#"{"songs":[{"name":"s","clips":[{"pattern":"b","startMeasure":0,"measureCount":4}]}],
                "patterns":[{"name":"a","tags":["rock"]},{"name":"b","tags":["funk"]},{"name":"c","tags":["funk"]}]}"#,
        )
        .unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
        s.toggle_song_view();
        s.transport.song_cursor = 2;
        let (x, y) = find_spot(&s, |spot| spot == SongSpot::AddPattern);
        assert!(s.song_click(SIZE, x, y, Button::Left));
        assert_eq!(menu(&s), [PatternAction::AddStyle(0).into(), PatternAction::AddStyle(1).into()]);
        assert_eq!(s.chrome.widgets.dropdown().unwrap().labels, ["funk (2) >", "rock (1) >"]);
        choose(&mut s, 0);
        assert_eq!(menu(&s), [PatternAction::Add(1).into(), PatternAction::Add(2).into()]);
        choose(&mut s, 1);
        assert_eq!(clips(&s), [("b".into(), 0, 4.0), ("c".into(), 2, 1.0)]);
        assert_eq!(s.message, "\"c\" added at measure 3");
    }

    #[test]
    fn the_add_pattern_button_shows_on_a_song_without_clips() {
        let (library, _) =
            Library::parse(r#"{"songs":[{"name":"s"}],"patterns":[{"name":"a","tags":["rock"]}]}"#).unwrap();
        let mut s = Session::new(library, KitSet::empty(), Vec::new());
        s.toggle_song_view();
        let (x, y) = find_spot(&s, |spot| spot == SongSpot::AddPattern);
        assert!(s.song_click(SIZE, x, y, Button::Left));
        choose(&mut s, 0);
        choose(&mut s, 0);
        assert_eq!(clips(&s), [("a".into(), 0, 1.0)], "the first clip of the song");
    }
}
