//! The filter of an open list: the text typed keeps the lines whose label
//! holds it, whatever the case; a menu of submenus searches its every leaf,
//! flat, instead of its own lines.

use super::*;
use crate::canvas::fit_end;

impl Dropdown {
    /// The same, searching `lines` (a menu's every leaf, flat), line
    /// `marked` marked as playing, while a filter is typed.
    #[must_use]
    pub fn with_search(
        self,
        lines: impl IntoIterator<Item = (impl Into<MenuAction>, String)>,
        marked: Option<usize>,
    ) -> Self {
        let (actions, labels) = lines.into_iter().map(|(action, label)| (action.into(), label)).unzip();
        let lines = Lines { choices: Choices::Actions(actions), labels, shortcuts: Vec::new(), marked, at: 0 };
        Self { other: Some(Box::new(lines)), ..self }
    }

    /// The text typed to filter the lines.
    #[cfg(test)]
    #[must_use]
    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// `c` typed: added to the filter, the first line that holds it highlighted.
    pub fn type_char(&mut self, c: char) {
        if self.filter.is_empty() {
            self.swap_lines();
        }
        self.filter.push(c);
        self.refilter();
    }

    /// Backspace: the filter's last character taken off; whether it had one.
    pub fn erase(&mut self) -> bool {
        if self.filter.pop().is_none() {
            return false;
        }
        if self.filter.is_empty() {
            self.swap_lines();
            self.show_all();
        } else {
            self.refilter();
        }
        true
    }

    /// Escape: the filter cleared, every line shown again; whether it had one.
    pub fn clear_filter(&mut self) -> bool {
        if self.filter.is_empty() {
            return false;
        }
        self.filter.clear();
        self.swap_lines();
        self.show_all();
        true
    }

    /// Every line shown, the highlighted one in view.
    pub(super) fn show_all(&mut self) {
        self.matches = (0..self.lines.labels.len()).collect();
        self.first = 0;
        self.show_at();
    }

    /// The lines that hold the filter shown, the first of them highlighted.
    fn refilter(&mut self) {
        let needle = self.filter.to_lowercase();
        self.matches =
            (0..self.lines.labels.len()).filter(|&i| self.lines.labels[i].to_lowercase().contains(&needle)).collect();
        self.first = 0;
        if let Some(&first) = self.matches.first() {
            self.lines.at = first;
        }
    }

    /// The search lines in the place of the list's own, or back.
    fn swap_lines(&mut self) {
        let Some(other) = self.other.as_deref_mut() else { return };
        std::mem::swap(&mut self.lines, other);
    }

    /// The filter typed, over the select that opened the list (`anchor`),
    /// else over the title; `top` is where the lines start in `list`. Under
    /// it, "no match" when it keeps no line.
    pub(super) fn draw_filter(&self, canvas: &mut Canvas, (list, top): (Rect, i32), scale: Scale) {
        let row = super::menu_row_height(scale);
        let field = if self.anchor.w > 0 && self.anchor.h > 0 {
            Some(self.anchor)
        } else {
            self.title.as_ref().map(|_| Rect::new(list.x + scale.px(), list.y + scale.px(), list.w - 2 * scale, row))
        };
        if let Some(field) = field {
            canvas.fill_rect(field.x, field.y, field.w, field.h, theme::line());
            let inner = field.inset(scale.px());
            canvas.fill_rect(inner.x, inner.y, inner.w, inner.h, theme::panel());
            let text = format!("{}_", self.filter);
            let text = fit_end(&text, inner.w - 2 * FIELD_INSET * scale, scale);
            canvas.text(inner.x + FIELD_INSET * scale, field.text_top(scale), &text, scale, theme::on_ground(TITLE));
        }
        if self.matches.is_empty() {
            canvas.text(
                list.x + super::TEXT_INSET * scale,
                font::line_top(top, row, scale),
                NO_MATCH,
                scale,
                theme::muted(),
            );
        }
    }
}

/// What an open list shows when its filter keeps no line.
const NO_MATCH: &str = "no match";
/// From the filter field's edge to its text, in scale units.
const FIELD_INSET: i32 = 4;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu_action::{InstrumentAction, PatternAction};

    const SIZE: (i32, i32) = (800, 600);

    fn list(labels: &[&str], selected: usize) -> Dropdown {
        let labels: Vec<String> = labels.iter().map(|&l| l.to_owned()).collect();
        Dropdown::new(Id::KitList, Rect::new(10, 10, 100, 12), labels.clone(), labels, selected)
    }

    fn typed(d: &mut Dropdown, text: &str) {
        text.chars().for_each(|c| d.type_char(c));
    }

    #[test]
    fn typing_keeps_the_lines_that_hold_it_whatever_the_case() {
        let mut d = list(&["Rock 1", "funk", "Hard rock", "dub"], 3);
        let before = d.rect(SIZE.0, SIZE.1, Scale::ONE);
        typed(&mut d, "ROC");
        assert_eq!(d.filter(), "ROC");
        assert_eq!(d.matches, [0, 2]);
        assert_eq!(d.picked(), Some(0), "the first line that holds it");
        assert_eq!(d.rect(SIZE.0, SIZE.1, Scale::ONE), before, "the list keeps its place and size");
        // The second row shown is "Hard rock", line 2.
        let r = d.rect(SIZE.0, SIZE.1, Scale::ONE);
        assert_eq!(d.option_at(SIZE.0, SIZE.1, Scale::ONE, r.x + 5, r.y + 2 + 12 + 1), Some(2));
        assert_eq!(d.option_at(SIZE.0, SIZE.1, Scale::ONE, r.x + 5, r.y + 2 + 24 + 1), None, "no line under");
        d.step(1);
        assert_eq!(d.picked(), Some(2));
        d.step(1);
        assert_eq!(d.picked(), Some(2), "the last line shown");
        typed(&mut d, "x");
        assert_eq!(d.picked(), None, "no line holds it: Enter picks nothing");
        assert!(d.erase());
        assert_eq!(d.matches, [0, 2]);
        assert!(d.clear_filter());
        assert_eq!(d.matches, [0, 1, 2, 3]);
        assert!(!d.clear_filter() && !d.erase(), "nothing left to clear: Escape and Backspace go on");
    }

    #[test]
    fn a_line_opens_a_submenu_by_its_action_not_its_text() {
        let lines = [(PatternAction::Style(0), "rock".to_owned()), (PatternAction::Pattern(0), "mine >".to_owned())];
        let mut d = Dropdown::from_actions(Id::PatternMenu, Rect::new(10, 10, 100, 12), lines, 0);
        assert_eq!(d.labels(), ["rock >", "mine >"]);
        assert!(d.opens_submenu());
        d.step(1);
        assert!(!d.opens_submenu(), "a pattern's name may end like a submenu's line");
    }

    #[test]
    fn a_long_list_filtered_scrolls_among_its_matches() {
        let labels: Vec<String> = (0..40).map(|i| format!("item{i}")).collect();
        let mut d = Dropdown::new(Id::Sample, Rect::new(10, 10, 100, 12), labels.clone(), labels, 0);
        typed(&mut d, "1");
        // item1, item10…item19, item21, item31: 13 lines, fewer than the rows.
        assert_eq!(d.matches.len(), 13);
        assert_eq!(d.scroll_bar(SIZE.0, SIZE.1, Scale::ONE), None);
        d.step_to(crate::edge::Edge::End);
        assert_eq!(d.picked(), Some(31));
        d.clear_filter();
        assert!(d.scroll_bar(SIZE.0, SIZE.1, Scale::ONE).is_some());
        assert_eq!(d.picked(), Some(31), "the line highlighted stays, in view");
        assert!((d.first..d.first + LIST_ROWS).contains(&31));
    }

    #[test]
    fn a_menu_of_submenus_searches_its_every_leaf() {
        let styles = [(PatternAction::Style(0), "funk (2)".to_owned()), (PatternAction::Style(1), "rock (1)".into())];
        let patterns = ["Groove", "Slap", "Stadium"].map(|n| n.to_owned());
        let search = patterns.iter().enumerate().map(|(i, n)| (PatternAction::Pattern(i), n.clone()));
        let mut d = Dropdown::from_actions(Id::PatternMenu, Rect::new(10, 10, 100, 12), styles, 1)
            .with_marked(Some(1))
            .with_search(search, Some(2));
        typed(&mut d, "sta");
        assert_eq!(d.lines.labels, patterns, "the patterns, flat");
        assert_eq!(d.actions(), [0, 1, 2].map(PatternAction::Pattern).map(MenuAction::from));
        assert_eq!((d.picked(), d.lines.marked), (Some(2), Some(2)), "Stadium, playing");
        d.erase();
        d.erase();
        assert_eq!(d.lines.labels, patterns, "still searching");
        d.erase();
        assert_eq!(d.lines.labels, ["funk (2) >", "rock (1) >"], "the styles again");
        assert_eq!((d.picked(), d.lines.marked), (Some(1), Some(1)), "as they were");
        // A filter without search lines keeps to the menu's own.
        let lines = [(InstrumentAction::FreeName, "Free name...".to_owned())];
        let mut m = Dropdown::menu(Id::InstrumentMenu, 0, 0, "Instrument".into(), lines);
        typed(&mut m, "free");
        assert_eq!(m.picked(), Some(0));
    }

    #[test]
    fn a_list_keeps_its_place_whatever_is_typed() {
        // A long list whose bar goes, and a short menu that searches a long one.
        let labels: Vec<String> = (0..40).map(|i| format!("a rather long item {i}")).collect();
        let long = Dropdown::new(Id::Sample, Rect::new(10, 10, 20, 12), labels.clone(), labels.clone(), 0);
        let search = labels.iter().enumerate().map(|(i, label)| (PatternAction::Pattern(i), label.clone()));
        let styles = [(PatternAction::Style(0), "funk".to_owned()), (PatternAction::Style(1), "rock".into())];
        let short = Dropdown::from_actions(Id::PatternMenu, Rect::new(10, 10, 20, 12), styles, 1)
            .with_marked(Some(1))
            .with_search(search, None);
        for mut d in [long, short] {
            let before = d.rect(SIZE.0, SIZE.1, Scale::ONE);
            for c in "item 1x".chars() {
                d.type_char(c);
                assert_eq!(d.rect(SIZE.0, SIZE.1, Scale::ONE), before, "{:?}", d.filter());
            }
            d.erase();
            d.step_to(crate::edge::Edge::End);
            assert_eq!(d.picked(), Some(19), "reached by scrolling");
        }
    }
}
