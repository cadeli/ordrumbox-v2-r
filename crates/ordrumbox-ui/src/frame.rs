//! The window's fixed bands, shared by every view: the margin, the header
//! under the menu bar, where the body starts, and where the footer starts.

use crate::menu;
use crate::scale::Scale;

/// The window's outer margin.
pub fn margin(scale: Scale) -> i32 {
    16 * scale
}

/// Top of the header: under the menu bar.
pub fn content_top(scale: Scale) -> i32 {
    menu::bar_height(scale) + margin(scale) / 2
}

/// Height of the header's controls at scale 1: the metal strip and its
/// cards (`view/header.rs`).
pub const HEADER_CONTROLS_HEIGHT: i32 = 80;

/// Height of the header's controls.
fn controls_height(scale: Scale) -> i32 {
    HEADER_CONTROLS_HEIGHT * scale
}

/// Top of what is under the header (the grid, the kit editor, the song panel).
pub fn body_top(scale: Scale) -> i32 {
    content_top(scale) + controls_height(scale) + 4 * scale + margin(scale) / 2
}

/// Top of the footer's single line (the message or the help, and the song), always at the window's bottom.
pub fn info_line(height: i32, scale: Scale) -> i32 {
    height - margin(scale) - 10 * scale
}

/// `y` is on the footer's line, in a window `height` high.
pub fn on_info_line(y: i32, height: i32, scale: Scale) -> bool {
    (info_line(height, scale)..info_line(height, scale) + 10 * scale).contains(&y)
}

/// Top of the footer: the problems at start, each a band, then the info line.
pub fn footer_top(height: i32, scale: Scale, status_lines: usize) -> i32 {
    height - margin(scale) - 10 * scale - status_lines as i32 * 10 * scale - 4 * scale
}
