//! A face on its record, its name under it: what the sounds to listen to are
//! shown as, those bred from a preset and those of the other kits.

use std::f64::consts::PI;
use std::time::Instant;

use crate::canvas::{Canvas, fit, text_width};
use crate::font;
use crate::image::{Face, FaceCache};
use crate::panel::hardware::{self, LCD_TEXT};
use crate::rect::Rect;
use crate::scale::Scale;

/// The height of the name under a record (at scale 1).
pub const NAME_H: i32 = 14;
/// The space over a name (at scale 1).
const NAME_GAP: i32 = 5;
/// The thickness of the ring round a record (at scale 1).
pub const RING: i32 = 3;
/// How high a face jumps when it is heard, in parts of its radius.
const JUMP: f64 = 0.18;
/// How long a face jumps when it is heard, and how many times.
const JUMP_SECONDS: f64 = 0.7;
const JUMP_COUNT: f64 = 3.0;

/// How far in its jumps the face of a sound heard `since` is `now` (0 to 1); `None` once it is still.
#[must_use]
pub fn jump_progress(since: Instant, now: Instant) -> Option<f64> {
    let at = now.saturating_duration_since(since).as_secs_f64() / JUMP_SECONDS;
    (at < 1.0).then_some(at)
}

/// How high the face of a sound heard `since` jumps `now` (0 to 1); `None` once it is still.
#[must_use]
pub fn jump_height(since: Instant, now: Instant) -> Option<f64> {
    jump_progress(since, now).map(|at| (PI * JUMP_COUNT * at).sin().abs() * (1.0 - at))
}

/// The place of a record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceRecord {
    pub center: (i32, i32),
    pub radius: i32,
}

/// Who is on a record.
#[derive(Debug, Clone, Copy)]
pub struct Member<'a> {
    pub face: Face,
    pub name: &'a str,
    /// The most its name takes across.
    pub name_w: i32,
    /// How high it jumps, 0 to 1.
    pub jump: f64,
    pub is_ringed: bool,
}

impl FaceRecord {
    /// The record and the name under it.
    #[must_use]
    pub fn rect(self, scale: Scale) -> Rect {
        let Rect { x, y, w, h } = self.disc();
        Rect::new(x, y, w, h + NAME_H * scale)
    }

    /// The square round the record.
    const fn disc(self) -> Rect {
        let side = 2 * self.radius;
        Rect::new(self.center.0 - self.radius, self.center.1 - self.radius, side, side)
    }

    /// `member` on the record, on the ground of a screen.
    pub fn draw(self, canvas: &mut Canvas, member: &Member, faces: &mut FaceCache, s: Scale) {
        let name = fit(member.name, member.name_w, s);
        let (x, y) = (self.center.0 - text_width(&name, s) / 2, self.center.1 + self.radius + NAME_GAP * s);
        // The name on the bare ground: no line behind crosses it.
        let bottom = y + (font::SIZE + 2) * s;
        canvas.fill_rect(x, self.center.1, text_width(&name, s), bottom - self.center.1, hardware::screen_color());
        let up = (member.jump * JUMP * f64::from(self.radius)) as i32;
        let disc = Self { center: (self.center.0, self.center.1 - up), ..self }.disc();
        if member.is_ringed {
            canvas.fill_disc(disc.exact_center(), f64::from(self.radius + RING * s), (LCD_TEXT, LCD_TEXT));
        }
        canvas.draw_resampled(disc.x, disc.y, &faces.face(member.face, usize::try_from(disc.h).unwrap_or(0)));
        canvas.text(x, y, &name, s, LCD_TEXT);
    }
}
