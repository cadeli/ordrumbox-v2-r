//! What was done since the app started: the outcome of each action and each
//! undo step, shown newest first in a panel opened from the status line.

use std::cmp::Ordering;
use std::collections::VecDeque;

use crate::canvas::{Canvas, text_width};
use crate::panel;
use crate::panel::scroll_thumb::{self, MIN_THUMB};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;

/// Lines kept; the oldest go first.
const MAX_LINES: usize = 1000;

/// What the session shows at a frame, compared to the frame before.
#[derive(Debug, Clone, Copy)]
pub struct Seen<'a> {
    pub message: &'a str,
    /// The editor's revision.
    pub revision: u64,
    /// Undo steps done, those the history dropped included.
    pub step_count: usize,
    /// What undo would revert.
    pub undo: Option<&'a str>,
    /// A drag is going on: its outcomes are one line.
    pub is_dragging: bool,
}

/// What the last line of the log is, which says whether the next one replaces it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum LastLine {
    /// A message or an undo: the next line comes after it.
    #[default]
    Done,
    /// The open undo step, which later edits may extend.
    Step,
    /// The outcome of the drag going on.
    Drag,
}

/// The lines of the History panel: what was done, undone and redone, the
/// newest last, at most [`MAX_LINES`].
#[derive(Debug, Clone, Default)]
pub struct ActionLog {
    lines: VecDeque<String>,
    message: String,
    revision: u64,
    step_count: usize,
    last: LastLine,
}

impl ActionLog {
    /// Add what changed since the last call. Most actions set a message; an
    /// edit without one (a slider) is known by its undo step.
    pub fn note(&mut self, seen: Seen) {
        // The drag ended: the outcomes of the next one are another line.
        if !seen.is_dragging && self.last == LastLine::Drag {
            self.last = LastLine::Done;
        }
        if seen.message != self.message {
            self.message = seen.message.to_owned();
            if !seen.message.is_empty() {
                self.put(seen.message, seen.is_dragging && self.last == LastLine::Drag);
                self.last = if seen.is_dragging { LastLine::Drag } else { LastLine::Done };
            }
        } else if seen.revision != self.revision {
            match (seen.step_count.cmp(&self.step_count), seen.undo) {
                (Ordering::Greater, Some(undo)) => {
                    self.put(undo, false);
                    self.last = LastLine::Step;
                }
                // A coalesced edit: the same step, its description the newest one.
                (Ordering::Equal, Some(undo)) if self.last == LastLine::Step => self.put(undo, true),
                // A second undo with the same description: the message did not change.
                (Ordering::Less, _) => {
                    self.put(seen.message, false);
                    self.last = LastLine::Done;
                }
                _ => {}
            }
        }
        self.revision = seen.revision;
        self.step_count = seen.step_count;
    }

    fn put(&mut self, line: &str, replace_last: bool) {
        if replace_last && let Some(last) = self.lines.back_mut() {
            *last = line.to_owned();
            return;
        }
        if self.lines.len() == MAX_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(line.to_owned());
    }

    #[cfg(test)]
    pub(crate) fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// The rows of the panel, newest action first; a long line takes several.
    fn rows(&self, chars_per_row: usize) -> Vec<String> {
        let wrap = |line: &String| -> Vec<String> {
            let chars: Vec<char> = line.chars().collect();
            chars.chunks(chars_per_row.max(1)).map(|c| c.iter().collect()).collect()
        };
        self.lines.iter().rev().flat_map(wrap).collect()
    }
}

/// Where the panel and its rows are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogLayout {
    panel: Rect,
    list_top: i32,
    row_h: i32,
    row_count: usize,
    chars_per_row: usize,
    scale: Scale,
}

/// The space around the log's panel in the window (at scale 1).
const LOG_MARGIN: i32 = 40;
/// The smallest side of the panel (at scale 1).
const LOG_MIN_SIDE: i32 = 80;
/// The height of a line of the log (at scale 1).
const LOG_ROW: i32 = 12;
/// The title's band over the list, and the space under it (at scale 1).
const LOG_HEAD: i32 = 24;
const LOG_FOOT: i32 = 20;
/// The width the margins and the scroll bar take beside the text (at scale 1).
const LOG_SIDES: i32 = 32;
/// The text's left margin, the title's top and the hint's from the bottom (at scale 1).
const LOG_TEXT_X: i32 = 10;
const LOG_TITLE_Y: i32 = 8;
const LOG_HINT_Y: i32 = 14;
/// The scroll bar: its left from the panel's right, and its width (at scale 1).
const LOG_BAR_X: i32 = 8;
const LOG_BAR_W: i32 = 3;

impl LogLayout {
    /// The panel in a window `width` by `height`.
    #[must_use]
    pub fn new(width: i32, height: i32, scale: Scale) -> Self {
        let margin = LOG_MARGIN * scale;
        let min_side = LOG_MIN_SIDE * scale;
        let (w, h) = ((width - 2 * margin).max(min_side), (height - 2 * margin).max(min_side));
        let (x, y) = ((width - w) / 2, (height - h) / 2);
        let row = LOG_ROW * scale;
        let list_top = y + LOG_HEAD * scale;
        let rows = usize::try_from((y + h - LOG_FOOT * scale - list_top) / row).unwrap_or(0).max(1);
        let chars_per_row =
            usize::try_from((w - LOG_SIDES * scale) / text_width("W", scale).max(1)).unwrap_or(0).max(4);
        Self { panel: Rect { x, y, w, h }, list_top, row_h: row, row_count: rows, chars_per_row, scale }
    }

    /// Inside the panel.
    #[must_use]
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.panel.contains(x, y)
    }

    /// The largest scroll: the last rows at the bottom of the panel.
    #[must_use]
    pub fn max_scroll(&self, log: &ActionLog) -> usize {
        self.max_scroll_of(log.rows(self.chars_per_row).len())
    }

    /// The largest scroll for `row_count` rows.
    fn max_scroll_of(&self, row_count: usize) -> usize {
        row_count.saturating_sub(self.row_count)
    }
}

/// The panel, its rows from `scroll` down, with a scroll bar when they do not all fit.
pub fn draw(canvas: &mut Canvas, log: &ActionLog, scroll: usize, layout: &LogLayout) {
    let s = layout.scale;
    let Rect { x, y, w, h } = layout.panel;
    panel::draw_popup_frame(canvas, layout.panel, s);
    let text_x = x + LOG_TEXT_X * s;
    canvas.text(text_x, y + LOG_TITLE_Y * s, "History", s, theme::on_ground(theme::ACCENT));
    let rows = log.rows(layout.chars_per_row);
    if rows.is_empty() {
        canvas.text(text_x, layout.list_top, "(nothing done yet)", s, theme::muted());
    }
    let max_scroll = layout.max_scroll_of(rows.len());
    let scroll = scroll.min(max_scroll);
    for (i, row) in (0..).zip(rows.iter().skip(scroll).take(layout.row_count)) {
        canvas.text(text_x, layout.list_top + i * layout.row_h, row, s, theme::text());
    }
    if rows.len() > layout.row_count {
        let track = (layout.list_top, i32::try_from(layout.row_count).unwrap_or(0) * layout.row_h);
        let (top, thumb) = scroll_thumb::thumb(track, scroll, layout.row_count, rows.len(), MIN_THUMB * s);
        let bar_x = x + w - LOG_BAR_X * s;
        canvas.fill_rect(bar_x, track.0, LOG_BAR_W * s, track.1, theme::line());
        canvas.fill_rect(bar_x, top, LOG_BAR_W * s, thumb, theme::ACCENT);
    }
    let hint = "wheel, Arrows, PageUp/PageDown, Home/End: scroll   Esc or click outside: close";
    canvas.text(text_x, y + h - LOG_HINT_Y * s, hint, s, theme::muted());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen<'a>(message: &'a str, revision: u64, steps: usize, undo: Option<&'a str>) -> Seen<'a> {
        Seen { message, revision, step_count: steps, undo, is_dragging: false }
    }

    #[test]
    fn logs_messages_and_steps_without_message() {
        let mut log = ActionLog::default();
        log.note(seen("", 0, 0, None));
        assert!(log.lines.is_empty());
        log.note(seen("saved", 0, 0, None));
        log.note(seen("saved", 0, 0, None)); // the next frame
        assert_eq!(log.lines, ["saved"]);
        // A slider: no message; its drag is one step, whose description follows.
        log.note(seen("saved", 1, 1, Some("BPM 120")));
        log.note(seen("saved", 2, 1, Some("BPM 121")));
        assert_eq!(log.lines, ["saved", "BPM 121"]);
        // An edit with a message is one line, not two.
        log.note(seen("Added note", 3, 2, Some("Add note")));
        assert_eq!(log.lines, ["saved", "BPM 121", "Added note"]);
        // Two undos with the same description.
        log.note(seen("Undo: x", 4, 1, Some("BPM 121")));
        log.note(seen("Undo: x", 5, 0, None));
        assert!(log.lines.range(3..).eq(["Undo: x", "Undo: x"]));
    }

    #[test]
    fn a_drag_is_one_line() {
        let mut log = ActionLog::default();
        for message in ["pitch 1", "pitch 2", "pitch 3"] {
            log.note(Seen { is_dragging: true, ..seen(message, 0, 0, None) });
        }
        assert_eq!(log.lines, ["pitch 3"]);
        log.note(seen("pitch 4", 0, 0, None));
        assert_eq!(log.lines, ["pitch 3", "pitch 4"]);
    }

    #[test]
    fn keeps_the_newest_lines() {
        let mut log = ActionLog::default();
        for i in 0..MAX_LINES + 2 {
            log.note(seen(&i.to_string(), 0, 0, None));
        }
        assert_eq!(log.lines.len(), MAX_LINES);
        assert_eq!(log.lines[0], "2");
    }

    #[test]
    fn newest_first_wrapped_and_scrollable() {
        let mut log = ActionLog::default();
        log.note(seen("old", 0, 0, None));
        log.note(seen("abcdefgh", 0, 0, None));
        assert_eq!(log.rows(3), ["abc", "def", "gh", "old"]);

        let layout = LogLayout::new(800, 600, Scale::ONE);
        assert_eq!(layout.max_scroll(&log), 0);
        for i in 0..200 {
            log.note(seen(&i.to_string(), 0, 0, None));
        }
        assert_eq!(layout.max_scroll(&log), 202 - layout.row_count);
        assert!(layout.contains(400, 300));
        assert!(!layout.contains(1, 1));
        let mut pixels = vec![0; 800 * 600];
        draw(&mut Canvas::new(&mut pixels, 800, 600), &log, 10_000, &layout);
    }

    #[test]
    fn two_drags_are_two_lines() {
        let mut log = ActionLog::default();
        for message in ["gain 1", "gain 2", "tune 1", "tune 2"] {
            if message == "tune 1" {
                log.note(seen("gain 2", 0, 0, None)); // let go
            }
            log.note(Seen { is_dragging: true, ..seen(message, 0, 0, None) });
        }
        assert_eq!(log.lines, ["gain 2", "tune 2"]);
    }
}
