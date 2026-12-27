//! The toasts that pop up over the window, the one channel of a message;
//! the footer takes the message only while they are off (View > Toasts).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::Session;
use crate::frame;
use crate::panel::Rect;
use crate::scale::Scale;
use crate::view;

/// How long a new message is shown as a toast.
pub(super) const FLASH: Duration = Duration::from_secs(2);

/// How long the footer keeps a new message, toasts off, before the help comes back.
pub(super) const MESSAGE_SHOWN: Duration = Duration::from_secs(4);

/// How many toasts are on screen at most; a new one beyond pushes out the oldest.
pub(super) const TOAST_LIMIT: usize = 5;

/// The words of a toast for `text` shown `repeat_count` times in a row: the
/// count follows them from the second time on.
#[must_use]
pub(super) fn toast_text(text: &str, repeat_count: u32) -> String {
    if repeat_count > 1 { format!("{text} (×{repeat_count})") } else { text.to_owned() }
}

/// `text` with each run of digits (and a decimal part or a sign) taken for one
/// number: two messages with the same shape differ only by a value.
#[must_use]
fn numberless(text: &str) -> String {
    let mut shape = String::with_capacity(text.len());
    let mut in_number = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let sign = matches!(c, '+' | '-') && !in_number && chars.peek().is_some_and(char::is_ascii_digit);
        let digit = c.is_ascii_digit() || sign || (in_number && c == '.');
        if digit && !in_number {
            shape.push('#');
        }
        if !digit {
            shape.push(c);
        }
        in_number = digit;
    }
    shape
}

/// A message shown as a toast, until a time.
#[derive(Debug, Clone)]
pub(super) struct Toast {
    /// What it shows: the message, with its repeat count.
    pub(super) text: String,
    /// The message as sent, without the count.
    message: String,
    pub(super) until: Instant,
}

/// The message last shown on the status line, how many times in a row, and
/// the toasts still on screen, the oldest first.
#[derive(Debug, Clone, Default)]
pub(super) struct Flash {
    pub(super) text: String,
    repeat_count: u32,
    pub(super) toasts: VecDeque<Toast>,
    /// No toast is shown (View > Toasts unchecked); messages go on the status line instead.
    pub(super) is_hidden: bool,
    /// When the footer stops showing the message, and the help comes back;
    /// `None` while toasts are on: the footer is then the help's alone.
    message_until: Option<Instant>,
}

impl Flash {
    /// Toasts hidden (the footer takes the messages), or shown again.
    fn toggle(&mut self) {
        self.is_hidden = !self.is_hidden;
        if self.is_hidden {
            self.toasts.clear();
        } else {
            self.message_until = None;
        }
    }

    /// `text` is shown at `now`: it stands out for [`FLASH`] in a toast of
    /// its own, under the ones still there, or not at all when empty. The same
    /// words again get a toast of their own too, which counts the repeats.
    /// A toast that differs from `text` by a number only goes at once.
    /// Toasts off, the footer shows `text` for [`MESSAGE_SHOWN`] instead.
    pub(super) fn show(&mut self, text: &str, now: Instant) {
        self.repeat_count = if text == self.text { self.repeat_count.saturating_add(1) } else { 1 };
        self.text = text.to_owned();
        self.message_until = (self.is_hidden && !text.is_empty()).then(|| now + MESSAGE_SHOWN);
        if text.is_empty() || self.is_hidden {
            return;
        }
        let shape = numberless(text);
        self.toasts.retain(|toast| toast.message == text || numberless(&toast.message) != shape);
        if self.toasts.len() == TOAST_LIMIT {
            self.toasts.pop_front();
        }
        let message = text.to_owned();
        let text = toast_text(text, self.repeat_count);
        self.toasts.push_back(Toast { text, message, until: now + FLASH });
    }

    /// Each toast with its rectangle in a window `width` wide: the newest
    /// down to `bottom`, the older ones stacked above it.
    pub(super) fn rects(&self, width: i32, mut bottom: i32, scale: Scale) -> Vec<(Rect, &Toast)> {
        let mut rects: Vec<(Rect, &Toast)> = self
            .toasts
            .iter()
            .rev()
            .map(|toast| {
                let rect = view::toast_rect(width, &toast.text, bottom, scale);
                bottom = rect.y - view::toast_gap(scale);
                (rect, toast)
            })
            .collect();
        rects.reverse();
        rects
    }
}

impl Session {
    /// The lower edge of the toasts: above the live bar and the note editor,
    /// whose controls they never hide.
    pub(crate) fn toast_bottom(&self, size: (i32, i32, Scale)) -> i32 {
        let note = self.body(size).note;
        let top = if note.h > 0 { note.y } else { frame::live_bar_top(size.1, size.2) };
        top - frame::margin(size.2) / 2
    }

    /// View > Toasts: show or hide the messages that pop up over the window.
    pub fn toggle_toasts(&mut self) {
        self.flash.toggle();
        self.message = if self.flash.is_hidden { "toasts off".into() } else { "toasts on".into() };
    }

    /// Before an input: the message shown, taken away so that what the
    /// input says, even the same words again, is known as new
    /// ([`Self::input_done`]).
    pub(crate) fn input_starts(&mut self) -> String {
        std::mem::take(&mut self.message)
    }

    /// After an input: a message it gave stands out; without one, `before`
    /// (from [`Self::input_starts`]) stays as it was.
    pub(crate) fn input_done(&mut self, before: String) {
        if self.message.is_empty() {
            self.message = before;
        } else {
            self.flash.show(&self.message, Instant::now());
        }
    }

    /// A message that changed outside an input (an MCP call, a drag, an
    /// update check) stands out too.
    pub(crate) fn note_message(&mut self) {
        if self.message != self.flash.text {
            self.flash.show(&self.message, Instant::now());
        }
    }

    /// When the next toast goes; `None` when there is none.
    pub(crate) fn flash_until(&self) -> Option<Instant> {
        self.flash.toasts.iter().map(|toast| toast.until).min()
    }

    /// When the footer stops showing the message; `None` when it shows none.
    pub(crate) fn message_until(&self) -> Option<Instant> {
        self.flash.message_until
    }

    /// The message the footer shows now: toasts off, or in JAM, which draws
    /// none, the last one while it is news; else none, and the footer shows the help.
    pub(crate) fn message_shown(&self) -> &str {
        let is_toast_untold = self.is_jam_open() && !self.flash.toasts.is_empty();
        if self.flash.message_until.is_some() || is_toast_untold { &self.message } else { "" }
    }

    /// The toasts on screen, the oldest first.
    #[cfg(test)]
    pub(crate) fn toast_texts(&self) -> Vec<&str> {
        self.flash.toasts.iter().map(|toast| toast.text.as_str()).collect()
    }

    /// A press at `(x, y)` on a toast hides it at once; whether there was
    /// one there.
    pub(crate) fn toast_click(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        if self.is_jam_open() {
            return false;
        }
        let bottom = self.toast_bottom(size);
        let under = self.flash.rects(size.0, bottom, size.2).iter().position(|(rect, _)| rect.contains(x, y));
        if let Some(index) = under {
            self.flash.toasts.remove(index);
        }
        under.is_some()
    }

    /// The toasts whose time is over go; whether one did.
    pub(crate) fn end_flash(&mut self, now: Instant) -> bool {
        let count = self.flash.toasts.len();
        self.flash.toasts.retain(|toast| toast.until > now);
        let message_over = self.flash.message_until.is_some_and(|until| until <= now);
        if message_over {
            self.flash.message_until = None;
        }
        message_over || self.flash.toasts.len() != count
    }
}

#[cfg(test)]
mod tests {
    use super::numberless;

    #[test]
    fn a_number_and_its_sign_are_one_shape() {
        assert_eq!(numberless("Volume -3 dB"), numberless("Volume +2.5 dB"));
        assert_eq!(numberless("Volume -3 dB"), "Volume # dB");
        assert_eq!(numberless("Rock-2"), "Rock#");
        assert_ne!(numberless("BPM 120"), numberless("Swing 12"));
    }
}
