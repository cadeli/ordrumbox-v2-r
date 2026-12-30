//! The frame of a list drawn over the window (the action log, the file
//! picker): its panel in the middle of the window, and the rows it holds
//! between the title over them and the hint under them.

use crate::canvas::Canvas;
use crate::panel;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;

/// The space round the panel in the window (at scale 1).
const MARGIN: i32 = 40;
/// The smallest side of the panel (at scale 1).
const MIN_SIDE: i32 = 80;
/// The height of a row (at scale 1).
const ROW: i32 = 12;
/// The room under the rows, for the hint (at scale 1).
const FOOT: i32 = 20;
/// The text's left margin, the title's top, and the hint's from the bottom (at scale 1).
pub const TEXT_X: i32 = 10;
const TITLE_Y: i32 = 8;
const HINT_Y: i32 = 14;

/// Where the panel and its rows are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupList {
    pub panel: Rect,
    /// The top of the first row.
    pub top: i32,
    pub row_h: i32,
    /// The rows that fit, one at least.
    pub row_count: usize,
    pub scale: Scale,
}

impl PopupList {
    /// The panel in a window `width` by `height`, its rows `head` (at scale
    /// 1) under its top.
    #[must_use]
    pub fn new((width, height): (i32, i32), head: i32, scale: Scale) -> Self {
        let side = |length: i32| (length - 2 * (MARGIN * scale)).max(MIN_SIDE * scale);
        let (w, h) = (side(width), side(height));
        let panel = Rect::new((width - w) / 2, (height - h) / 2, w, h);
        let (top, row_h) = (panel.y + head * scale, ROW * scale);
        let row_count = usize::try_from((panel.bottom() - FOOT * scale - top) / row_h).unwrap_or(0).max(1);
        Self { panel, top, row_h, row_count, scale }
    }

    /// The left of its texts.
    #[must_use]
    pub fn text_x(&self) -> i32 {
        self.panel.x + TEXT_X * self.scale
    }

    /// The panel, with its `title` and its `hint`.
    pub fn draw(&self, canvas: &mut Canvas, title: &str, hint: &str) {
        let s = self.scale;
        panel::draw_popup_frame(canvas, self.panel, s);
        canvas.text(self.text_x(), self.panel.y + TITLE_Y * s, title, s, theme::on_ground(theme::ACCENT));
        canvas.text(self.text_x(), self.panel.bottom() - HINT_Y * s, hint, s, theme::muted());
    }
}
