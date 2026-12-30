//! The window's fixed bands, shared by every view: the margin, the header
//! under the menu bar, where the body starts, the live bar and where the
//! footer starts.

use crate::menu;
use crate::scale::Scale;
use crate::shown_part::Bands;

/// Height of a line of the footer, at scale 1.
pub const LINE_HEIGHT: i32 = 10;

/// The footer status lines the smallest window leaves room for.
pub const MIN_STATUS_LINES: usize = 1;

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

/// The strip of metal between two blocks of the frame (the header and the
/// body, the panels and the footer), at scale 1.
const SEAM: i32 = 4;

/// Top of what is under the header (the grid, the kit editor, the song panel).
#[must_use]
pub fn body_top(scale: Scale) -> i32 {
    content_top(scale) + HEADER_CONTROLS_HEIGHT * scale + SEAM * scale + margin(scale) / 2
}

/// Top of the footer's single line (the message or the help, and the song), always at the window's bottom.
#[must_use]
pub fn info_line(height: i32, scale: Scale) -> i32 {
    height - margin(scale) - LINE_HEIGHT * scale
}

/// What stays in place as the middle of a layout `height` high scrolls: the
/// header, and the footer, or its line alone when it `is_line_alone` (JAM's
/// pads take the live bar's place, and more).
#[must_use]
pub fn fixed_bands(height: i32, scale: Scale, status_count: usize, is_line_alone: bool) -> Bands {
    let foot_top = if is_line_alone {
        info_line(height, scale) - margin(scale) / 4
    } else {
        panels_bottom(height, scale, status_count)
    };
    Bands { head: body_top(scale) - margin(scale) / 2, foot: height - foot_top }
}

/// `y` is on the footer's line, in a window `height` high.
#[must_use]
pub fn on_info_line(y: i32, height: i32, scale: Scale) -> bool {
    (info_line(height, scale)..info_line(height, scale) + LINE_HEIGHT * scale).contains(&y)
}

/// Height of the live bar at scale 1: its metal strip and its cards, as
/// high as the header's (`view/live_bar.rs`).
pub const LIVE_BAR_HEIGHT: i32 = HEADER_CONTROLS_HEIGHT;

/// Top of the live bar: right above the info line, at the same place
/// whatever the problems shown above it.
#[must_use]
pub fn live_bar_top(height: i32, scale: Scale) -> i32 {
    info_line(height, scale) - LIVE_BAR_HEIGHT * scale
}

/// The top of the problems' bands, right over the info line: JAM has no live bar.
#[must_use]
pub fn jam_bands_top(height: i32, scale: Scale, status_count: usize) -> i32 {
    let count = i32::try_from(status_count).unwrap_or(i32::MAX);
    info_line(height, scale) - count.saturating_mul(LINE_HEIGHT * scale)
}

/// Top of the footer: the problems at start, each a band, then the live
/// bar, then the info line.
#[must_use]
pub fn footer_top(height: i32, scale: Scale, status_count: usize) -> i32 {
    let bands = i32::try_from(status_count).unwrap_or(i32::MAX).saturating_mul(LINE_HEIGHT * scale);
    live_bar_top(height, scale) - bands - SEAM * scale
}

/// Bottom of the panels' metal: down to the footer's first line (a band or
/// the live bar's metal), with no dark band between them.
#[must_use]
pub fn panels_bottom(height: i32, scale: Scale, status_count: usize) -> i32 {
    footer_top(height, scale, status_count) + SEAM * scale - scale.px()
}
