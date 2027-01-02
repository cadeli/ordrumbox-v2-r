//! Where the kit editor's table of samples is scrolled to, and what the
//! wheel and its scroll bar do to it.

use crate::view::KitLayout;

/// Where the wheel or the bar left the kit table: the sample selected then,
/// and the first row shown then.
#[derive(Debug, Clone, Copy, Default)]
struct KitScroll {
    selected: usize,
    first: usize,
}

/// Where the kit table is scrolled to, and whether its bar is held.
#[derive(Debug, Default)]
pub(crate) struct SampleList {
    scroll: KitScroll,
    /// The scroll bar is held by the mouse.
    is_bar_held: bool,
}

impl SampleList {
    /// Whether the scroll bar is held by the mouse.
    pub(crate) const fn is_bar_held(&self) -> bool {
        self.is_bar_held
    }

    /// The mouse took the scroll bar.
    pub(crate) const fn hold_bar(&mut self) {
        self.is_bar_held = true;
    }

    /// The mouse let go of the scroll bar.
    pub(crate) const fn release_bar(&mut self) {
        self.is_bar_held = false;
    }

    /// The first row shown of `count`, sample `selected` selected: where the wheel or the
    /// bar left it, moved just enough to show a sample selected since.
    pub(super) fn first(&self, layout: &KitLayout, selected: usize, count: usize) -> usize {
        let KitScroll { selected: at, mut first } = self.scroll;
        if at != selected {
            first = first.clamp(selected.saturating_sub(layout.shown().saturating_sub(1)), selected);
        }
        first.min(layout.last_first(count))
    }

    /// The held bar moved to `y`; whether it scrolled.
    pub(super) fn move_bar(&mut self, layout: &KitLayout, selected: usize, count: usize, y: i32) -> bool {
        let first = layout.first_at(y, count);
        let changed = first != self.first(layout, selected, count);
        self.scroll = KitScroll { selected, first };
        changed
    }

    /// The wheel `lines` notches over the table (positive show what is before).
    pub(super) fn wheel(&mut self, layout: &KitLayout, selected: usize, count: usize, lines: isize) {
        let first = self.first(layout, selected, count).saturating_add_signed(lines.saturating_neg());
        self.scroll = KitScroll { selected, first: first.min(layout.last_first(count)) };
    }
}
