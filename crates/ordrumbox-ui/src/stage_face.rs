//! The switch between the two faces of the stage: the tracks over the pads,
//! and the pedals. It is at the same place on both, and drawn as none of
//! their buttons is, since it changes the view: two tabs in one capsule, the
//! one shown filled with the colour of the header's STAGE.

use crate::canvas::{Canvas, text_width};
use crate::panel::{StageFace, fill_framed, fill_rounded};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme::{self, Look, WHITE, cartoon};

/// The size of a tab, and the edge of the capsule round them (at scale 1).
const TAB_W: i32 = 60;
const TAB_H: i32 = 16;
const EDGE: i32 = 2;
/// The size of the switch (at scale 1).
pub const SWITCH_W: i32 = 2 * (TAB_W + EDGE);
pub const SWITCH_H: i32 = TAB_H + 2 * EDGE;

/// The tabs, in the order of [`StageFace::ALL`], at the top left of `area`.
#[must_use]
pub fn tabs(area: Rect, s: Scale) -> [Rect; 2] {
    [0, 1].map(|i| Rect::new(area.x + (EDGE + i * TAB_W) * s, area.y + EDGE * s, TAB_W * s, TAB_H * s))
}

/// Paint the switch on its `tabs`, `shown` being the face shown.
pub fn draw(canvas: &mut Canvas, tabs: [Rect; 2], shown: StageFace, s: Scale) {
    let [first, last] = tabs;
    let capsule = Rect::new(first.x, first.y, last.right() - first.x, first.h).inset(-EDGE * s);
    let (ground, edge, lit, lit_text) = match theme::look() {
        Look::Flat => (theme::panel(), theme::muted(), theme::ACCENT, theme::on_accent(theme::bg())),
        Look::Cartoon => (WHITE, theme::ink(), cartoon::PURPLE, theme::ink()),
    };
    let radius = capsule.h / 2;
    fill_framed(canvas, (capsule, edge, radius), s.px(), (ground, radius - s.px()));
    for (face, tab) in StageFace::ALL.into_iter().zip(tabs) {
        let is_shown = face == shown;
        if is_shown {
            fill_rounded(canvas, tab, lit, tab.h / 2);
        }
        let (label, color) = (face.label(), if is_shown { lit_text } else { theme::muted() });
        canvas.text(tab.x + (tab.w - text_width(label, s)) / 2, tab.text_top(s), label, s, color);
    }
}
