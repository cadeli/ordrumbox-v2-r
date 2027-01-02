//! Where the synth editor's matrix list is scrolled to, and what the wheel
//! and its scroll bar do to it.

use crate::synth_matrix::MatrixList;

/// Where the matrix list is scrolled to, and whether its bar is held.
#[derive(Debug, Default)]
pub(crate) struct MatrixScroll {
    first: usize,
    is_bar_held: bool,
}

impl MatrixScroll {
    /// The first line of the list shown.
    pub(crate) const fn first(&self) -> usize {
        self.first
    }

    /// The scroll bar is held by the mouse.
    pub(crate) const fn is_bar_held(&self) -> bool {
        self.is_bar_held
    }

    /// The bar of `list` pressed at `y`: the thumb goes there, held until released.
    pub(crate) fn press_bar(&mut self, list: &MatrixList, y: i32) {
        self.is_bar_held = true;
        self.first = list.first_at(y);
    }

    /// The held bar of `list` moved to `y`; whether it scrolled.
    pub(crate) fn move_bar(&mut self, list: &MatrixList, y: i32) -> bool {
        self.first = list.first_at(y);
        self.first != list.first()
    }

    /// The mouse let go of the bar.
    pub(crate) const fn release_bar(&mut self) {
        self.is_bar_held = false;
    }

    /// The wheel `lines` notches over `list`, held at its ends: turned up
    /// (`lines > 0`), it goes back up the list.
    pub(crate) fn wheel(&mut self, list: &MatrixList, lines: isize) {
        self.first = if lines > 0 {
            list.first().saturating_sub(lines.unsigned_abs())
        } else {
            list.first().saturating_add(lines.unsigned_abs()).min(list.last_first())
        };
    }
}
