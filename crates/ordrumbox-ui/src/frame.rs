//! The window's fixed bands, shared by every view: the margin, the header
//! under the menu bar, where the body starts, and where the footer starts.

use crate::menu;
use crate::scale::Scale;

/// Height of a line of the footer, at scale 1.
const LINE_HEIGHT: i32 = 10;

/// The window's outer margin.
#[must_use]
pub fn margin(scale: Scale) -> i32 {
    16 * scale
}

/// Top of the header: under the menu bar.
#[must_use]
pub fn content_top(scale: Scale) -> i32 {
    menu::bar_height(scale) + margin(scale) / 2
}

/// Height of the header's controls at scale 1: the metal strip and its
/// cards (`view/header.rs`).
pub const HEADER_CONTROLS_HEIGHT: i32 = 80;

/// Height of the header's controls.
#[must_use]
fn controls_height(scale: Scale) -> i32 {
    HEADER_CONTROLS_HEIGHT * scale
}

/// Top of what is under the header (the grid, the kit editor, the song panel).
#[must_use]
pub fn body_top(scale: Scale) -> i32 {
    content_top(scale) + controls_height(scale) + 4 * scale + margin(scale) / 2
}

/// Top of the footer's single line (the message or the help, and the song), always at the window's bottom.
#[must_use]
pub fn info_line(height: i32, scale: Scale) -> i32 {
    height - margin(scale) - LINE_HEIGHT * scale
}

/// `y` is on the footer's line, in a window `height` high.
#[must_use]
pub fn on_info_line(y: i32, height: i32, scale: Scale) -> bool {
    (info_line(height, scale)..info_line(height, scale) + LINE_HEIGHT * scale).contains(&y)
}

/// Top of the footer: the problems at start, each a band, then the info line.
#[must_use]
pub fn footer_top(height: i32, scale: Scale, status_lines: usize) -> i32 {
    let bands = i32::try_from(status_lines).unwrap_or(i32::MAX).saturating_mul(LINE_HEIGHT * scale);
    info_line(height, scale) - bands - 4 * scale
}

/// Bottom of the panels' metal: down to the footer's first line, with no
/// dark band between them.
#[must_use]
pub fn panels_bottom(height: i32, scale: Scale, status_lines: usize) -> i32 {
    footer_top(height, scale, status_lines) + 4 * scale - scale.px()
}
