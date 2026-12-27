//! The UI a window drives: the [`Session`] with the input state around it
//! (modifiers, pointer, size). The window translates its events into
//! [`crate::ui_input`] and calls these; each says whether the window must be
//! redrawn.

use crate::scale::Scale;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::canvas::Canvas;
use crate::frame;
use crate::menu;
use crate::overlay_key::OverlayKey;
use crate::scroll::{Scroll, Viewport};
use crate::session::{Session, WavDrop, WheelMode};
use crate::ui_input::{Button, Modifiers, PointerShape, ScrollDelta, WheelRemainder};
use crate::view;

/// The time between two frames while the view moves (the playhead), on a
/// display whose refresh rate is not known: 60 Hz.
const FRAME_INTERVAL: Duration = Duration::from_micros(16_667);
/// The refresh rates, in millihertz, taken as a display's: another one is a
/// fault of the system, and the frames keep to [`FRAME_INTERVAL`].
const REFRESH_MILLIHERTZ: std::ops::RangeInclusive<u32> = 24_000..=500_000;
/// Lines one line of wheel scrolls in the file picker.
const WHEEL_ROWS: isize = 3;
/// A point off the UI, where nothing is hovered.
const NOWHERE: (i32, i32) = (-1, -1);

/// What the window does after an idle pass ([`Ui::idle`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Idle {
    /// Something changed: redraw.
    pub redraw: bool,
    /// When to call again at the latest; `None`: on the next event.
    pub wake_at: Option<Instant>,
}

/// The session and the input state of the window showing it.
#[derive(Debug)]
pub struct Ui {
    pub session: Session,
    modifiers: Modifiers,
    /// The pointer, in physical pixels.
    pointer: (f64, f64),
    /// The window's size in physical pixels.
    window: (i32, i32),
    /// The display's scale, which the scrollbars are drawn at.
    display: Scale,
    /// The part of the UI the window shows when it cannot show it all.
    scroll: Scroll,
    /// Alt is down and no other key, click or wheel turn came since.
    alt_alone: bool,
    /// A button pressed over the UI is held: what it drags follows the pointer everywhere.
    is_button_down: bool,
    /// The part of a line the wheel or touchpad scrolled and nothing took yet.
    wheel_remainder: WheelRemainder,
    /// When the next frame of an animation is due: one per `frame_interval`,
    /// on a grid that a frame asked for late does not shift.
    next_frame: Option<Instant>,
    /// The display's refresh period.
    frame_interval: Duration,
}

impl Ui {
    pub fn new(session: Session) -> Self {
        Self {
            session,
            modifiers: Modifiers::default(),
            pointer: (0.0, 0.0),
            window: (0, 0),
            display: Scale::ONE,
            scroll: Scroll::default(),
            alt_alone: false,
            is_button_down: false,
            wheel_remainder: WheelRemainder::default(),
            next_frame: None,
            frame_interval: FRAME_INTERVAL,
        }
    }

    /// The refresh rate of the display the window is on, in millihertz, if
    /// the system tells it: an animation draws one frame per refresh. A rate
    /// no display has (`REFRESH_MILLIHERTZ`) is taken as 60 Hz.
    pub fn set_refresh_rate(&mut self, millihertz: Option<u32>) {
        self.frame_interval = millihertz
            .filter(|mhz| REFRESH_MILLIHERTZ.contains(mhz))
            .map_or(FRAME_INTERVAL, |mhz| Duration::from_secs_f64(1000.0 / f64::from(mhz)));
    }

    /// The smallest window, in physical pixels, that shows the whole UI at
    /// its zoom with what it shows now; a smaller one scrolls.
    #[must_use]
    pub fn needed_size(&self) -> (i32, i32) {
        view::min_window_size(self.session.wanted_scale(), self.session.shown())
    }

    /// The window's size in physical pixels and the display's scale factor
    /// (≥ 1), which the zoom starts from (`session_zoom.rs`).
    pub fn set_size(&mut self, width: i32, height: i32, scale: Scale) {
        self.window = (width, height);
        self.display = scale;
        self.session.set_display_scale(scale);
        self.session.set_window_size(width, height);
    }

    /// How a window of `window` pixels shows the UI at its zoom: whole, or
    /// a part with scrollbars.
    fn viewport(&self, window: (i32, i32)) -> Viewport {
        Viewport::new(window, self.needed_size(), self.display)
    }

    /// The UI's size in physical pixels (the window's, or the layout's when
    /// it scrolls) and the scale it shows at: the zoomed one, whatever the
    /// window's size.
    fn size(&self) -> (i32, i32, Scale) {
        let (width, height) = self.viewport(self.window).content();
        (width, height, self.session.wanted_scale())
    }

    /// The pointer in the window's pixels.
    fn window_pointer(&self) -> (i32, i32) {
        window_pixels(self.pointer.0, self.pointer.1)
    }

    /// The pointer in the UI's pixels.
    fn at(&self) -> (i32, i32) {
        self.scroll.to_content(self.window_pointer())
    }

    /// What the pointer hovers, in the UI's pixels: nothing over the window's
    /// scrollbars, which hide what is under them. A drag goes on there.
    fn hovered_at(&self) -> (i32, i32) {
        if self.is_button_down || !self.is_off_view() { self.at() } else { NOWHERE }
    }

    /// The pointer is on the window's scrollbars, or in the corner between them.
    fn is_off_view(&self) -> bool {
        self.viewport(self.window).off_view(self.window_pointer())
    }

    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
    }

    /// Show the view `ORDRUMBOX_VIEW` names, once the window has its size:
    /// a popup opens beside its control.
    pub fn show_start_view(&mut self) {
        let (width, height) = self.viewport(self.window).content();
        self.session.set_size((width, height, self.session.wanted_scale()));
        self.session.show_start_view();
    }

    /// Draw the window, `pixels` holding `width × height` `0x00RRGGBB` pixels.
    pub fn draw(&mut self, pixels: &mut [u32], width: usize, height: usize) {
        let scale = self.session.wanted_scale();
        // A window's size: well within `i32`.
        let viewport = self.viewport((width as i32, height as i32));
        self.scroll.fit(&viewport);
        let (content_w, content_h) = viewport.content();
        self.session.set_size((content_w, content_h, scale));
        let now = Instant::now();
        self.session.update_view((content_w, content_h, scale), now);
        if !viewport.scrolls() {
            self.session.draw(&mut Canvas::new(pixels, width, height), scale);
            return;
        }
        let content = self.scroll.content_buffer(&viewport);
        let (w, h) = (usize::try_from(content_w).unwrap_or(0), usize::try_from(content_h).unwrap_or(0));
        self.session.draw(&mut Canvas::new(content, w, h), scale);
        self.scroll.show(&viewport, pixels, width, height);
    }

    /// Between events: MCP calls, autosave, audio errors, update checks,
    /// the playhead and the end of a new message's band.
    pub fn idle(&mut self) -> Idle {
        // MCP calls first: the autosave below counts their edits.
        let called = self.session.poll_mcp();
        let save_at = self.session.autosave();
        let mut redraw = called || self.session.check_audio() || self.session.poll_updates();
        redraw |= self.session.poll_openings();
        let playing = self.session.is_playing();
        self.session.follow_sound_map();
        // Following a MIDI clock, the engine is fed even while stopped: the
        // pass it starts in is posted before the other machine starts.
        if playing || self.session.follows_clock() {
            self.session.update();
        }
        // While playing (the playhead), while the other machine plays, while
        // an LFO moves the synth editor, or while the song's spectrum falls.
        let animating = playing
            || self.session.clock_running()
            || self.session.synth_animating()
            || self.session.is_sound_map_jumping()
            || self.session.is_chord_heard()
            || self.session.spectrum_moving();
        self.session.note_message();
        let now = Instant::now();
        let is_frame_due = animating && self.plan_frame(now);
        // A toast goes when its time is over, playing or not: checked first,
        // so `animating` cannot skip it.
        redraw |= self.session.end_flash(now) || is_frame_due;
        let wake_at = if animating {
            self.next_frame
        } else {
            [save_at, self.session.flash_until(), self.session.message_until()].into_iter().flatten().min()
        };
        Idle { redraw, wake_at }
    }

    /// Whether a frame of an animation is due at `now`; the frame after it
    /// is then planned. One per refresh of the display, however late the
    /// window wakes for each (a timer of the system, never on time); after a
    /// pause of more than a frame, the grid starts again from `now`.
    fn plan_frame(&mut self, now: Instant) -> bool {
        let due = self.next_frame.filter(|&due| now < due + self.frame_interval).unwrap_or(now);
        let is_due = now >= due;
        self.next_frame = Some(if is_due { due + self.frame_interval } else { due });
        is_due
    }

    /// A button pressed at the pointer.
    pub fn pointer_pressed(&mut self, button: Button) -> bool {
        self.input(|ui| ui.pressed(button))
    }

    fn pressed(&mut self, button: Button) -> bool {
        // Alt+click or Alt+drag: releasing Alt then leaves the menus closed.
        self.alt_alone = false;
        let window = self.window_pointer();
        if button == Button::Left && self.scroll.press(&self.viewport(self.window), window) {
            return true;
        }
        if self.is_off_view() {
            return false;
        }
        self.is_button_down = true;
        let size = self.size();
        let (width, height, scale) = size;
        let (x, y) = self.at();
        let shift = self.modifiers.shift;
        let s = &mut self.session;
        // The toast is over everything but the overlays: a click on it hides it.
        if !s.overlay_open() && s.toast_click(size, x, y) {
            return true;
        }
        // An open list or number entry takes the click; the right button is the widgets'.
        if s.popup_open() || button == Button::Right {
            let menus_open = s.open_menu().is_some() || s.overlay_open();
            // A second click on a clip: its pattern, not what its menu would do.
            // A right click no menu takes opens the menu of what is under it.
            let opens_menu = button == Button::Right && !menus_open;
            return (button == Button::Left && s.song_double_click(size, x, y))
                || s.mouse_down(size, x, y, button, shift)
                || (opens_menu && s.is_song_view_open() && s.song_click(size, x, y, button))
                || (opens_menu && s.piano_roll_open() && s.roll_click(size, x, y, button))
                || (opens_menu && s.pattern_ruler_menu(size, x, y))
                || (opens_menu && s.grid_lane_menu(size, x, y))
                || (opens_menu && s.grid_menu(size, x, y))
                || (opens_menu && s.orbit_menu(size, x, y))
                || (opens_menu && s.stage_menu(size, x, y));
        }
        let menus = s.menus();
        // The menu bar first: it is over everything.
        match menu::spot_at(&menus, s.open_menu(), scale, x, y) {
            Some(menu::Spot::Title(i)) => {
                let same = s.open_menu().is_some_and(|o| o.menu == i);
                s.close_overlay();
                s.set_menu((!same).then(|| menu::Open::new(i)));
            }
            Some(menu::Spot::Search) => {
                s.close_overlay();
                s.run(crate::command::Command::SearchMenus);
            }
            Some(menu::Spot::Item(i)) => {
                if let Some(command) = s.open_menu().and_then(|o| menu::Open { item: Some(i), ..o }.command(&menus)) {
                    s.run(command);
                }
            }
            Some(menu::Spot::Panel) => {}
            Some(menu::Spot::Bar) => s.set_menu(None),
            None if s.open_menu().is_some() => s.set_menu(None),
            None if s.overlay_open() => s.overlay_click(width, height, scale, x, y),
            // Before the panel's: with the track editor open, its side claims the whole column.
            None if frame::on_info_line(y, height, scale) => s.open_history(),
            None if s.mouse_down(size, x, y, Button::Left, shift) => {}
            None => return self.click_content(x, y),
        }
        true
    }

    /// A click on the grid, the song panel or the kit editor (Shift on a
    /// grid cell: select its note rather than switch the step, and a drag
    /// from it draws a zone).
    fn click_content(&mut self, x: i32, y: i32) -> bool {
        let (shift, control) = (self.modifiers.shift, self.modifiers.command());
        let size = self.size();
        let s = &mut self.session;
        if s.is_song_view_open() {
            return if shift { s.song_shift_click(size, x, y) } else { s.song_click(size, x, y, Button::Left) };
        }
        if s.piano_roll_open() {
            return if shift { s.roll_shift_press(size, x, y) } else { s.roll_click(size, x, y, Button::Left) };
        }
        if s.orbit_press(size, (x, y), shift) || s.stage_press(size, (x, y)) || s.surface_press(size, (x, y)) {
            return true;
        }
        if s.mixer_bar_press(size, x, y) || s.synth_matrix_bar_press(size, x, y) {
            return true;
        }
        if let Some((_, count)) = s.kit_list() {
            if s.is_sound_map_open() {
                return false;
            }
            if s.kit_bar_press(size, x, y) {
                return true;
            }
            let layout = s.kit_layout(size);
            let Some(sample) = layout.sample_at(s.kit_first(&layout), count, x, y) else { return false };
            s.kit_click(sample);
            return true;
        }
        // A zone's grips reach past the steps: before what is around them.
        if !shift && !control && s.grid_grip_at(size, x, y).is_some() {
            return s.grid_press(size, x, y);
        }
        if s.grid_rows_press(size, x, y)
            || s.grid_lane_resize_press(size, x, y)
            || s.lane_press(size, x, y)
            || s.grid_bar_press(size, x, y)
            || s.press_pattern_ruler(size, x, y)
        {
            return true;
        }
        let Some(spot) = s.grid_spot_at(size, x, y) else { return false };
        match spot {
            view::Spot::Cell { .. } if shift => return s.grid_shift_press(size, x, y),
            // Ctrl+click: the zone grows to take the step in.
            view::Spot::Cell { track, beat, step } if control => s.extend_zone_to(track, beat, step),
            view::Spot::Cell { .. } => return s.grid_press(size, x, y),
            _ => s.click(spot),
        }
        if let view::Spot::Name(t) = spot {
            s.press_track_name(t, x, y);
        }
        true
    }

    /// A button released.
    pub fn pointer_released(&mut self, button: Button) -> bool {
        self.input(|ui| ui.released(button))
    }

    fn released(&mut self, button: Button) -> bool {
        self.is_button_down = false;
        if button != Button::Left {
            // A lane erased with the right button.
            return button == Button::Right && self.session.lane_paint_release();
        }
        if self.scroll.release() {
            return true;
        }
        let size = self.size();
        let redraw = self.session.song_release(size)
            | self.session.track_release(size)
            | self.session.pattern_loop_release(size);
        self.session.mouse_up();
        redraw
    }

    /// The pointer moved to `(x, y)`, in physical pixels.
    pub fn pointer_moved(&mut self, x: f64, y: f64) -> bool {
        self.pointer = (x, y);
        if self.scroll.is_dragging() {
            return self.scroll.drag_to(&self.viewport(self.window), window_pixels(x, y));
        }
        let hovered_menu = self.hover();
        let size = self.size();
        let (x, y) = self.hovered_at();
        let moved = self.session.mouse_move(size, x, y, self.modifiers.shift);
        let hovered = self.session.grid_hover(size, x, y)
            | self.session.control_hover(size, x, y)
            | self.session.song_hover(size, x, y)
            | self.session.roll_hover(size, x, y)
            | self.session.hint_hover(size, x, y);
        hovered_menu || hovered || moved
    }

    /// The pointer's shape where it is, for the window's cursor: the
    /// window's scrollbars first, then the views under them.
    #[must_use]
    pub fn pointer_shape(&self) -> PointerShape {
        let window = self.window_pointer();
        if let Some(shape) = self.scroll.pointer_shape(&self.viewport(self.window), window) {
            return shape;
        }
        let (x, y) = self.at();
        self.session.pointer_shape(self.size(), x, y)
    }

    /// The pointer moved: an open menu follows it.
    fn hover(&mut self) -> bool {
        let scale = self.size().2;
        let (x, y) = self.hovered_at();
        let s = &mut self.session;
        let Some(open) = s.open_menu() else { return false };
        let menus = s.menus();
        let next = match menu::spot_at(&menus, Some(open), scale, x, y) {
            Some(menu::Spot::Title(i)) if i != open.menu => menu::Open::new(i),
            Some(menu::Spot::Item(i)) => menu::Open { item: Some(i), ..open },
            Some(menu::Spot::Title(_)) => open,
            _ => menu::Open { item: None, ..open },
        };
        if next == open {
            return false;
        }
        s.set_menu(Some(next));
        true
    }

    /// The wheel turned over the pointer.
    pub fn wheel(&mut self, delta: ScrollDelta) -> bool {
        self.alt_alone = false;
        let (columns, lines) = self.wheel_remainder.take(delta);
        if self.is_off_view() {
            return self.scroll.wheel(&self.viewport(self.window), (columns, lines));
        }
        if self.session.overlay_open() {
            if lines == 0 {
                return false;
            }
            self.session.overlay_key(OverlayKey::Move(-lines * WHEEL_ROWS));
            return true;
        }
        let size = self.size();
        let (x, y) = self.at();
        let m = self.modifiers;
        let (fine, coarse) = (m.shift || m.alt, m.command());
        let wheel_mode = if m.command() {
            WheelMode::Zoom
        } else if m.shift {
            WheelMode::Scroll
        } else {
            WheelMode::Plain
        };
        // What the pointer is over first; the view scrolls with what is left.
        self.session.kit_wheel(size, x, y, lines)
            || self.session.wheel(size, x, y, lines, fine, coarse)
            || (m.command() && self.session.song_zoom_wheel(size, x, y, lines))
            || self.session.orbit_wheel(size, (x, y), lines, wheel_mode)
            || self.session.stage_wheel(size, (x, y), lines, wheel_mode)
            || self.session.grid_wheel(size, (x, y), (columns, lines), wheel_mode)
            || self.session.song_wheel(size, x, y, (columns, lines), m.shift)
            || self.session.roll_wheel(size, (x, y), lines, wheel_mode)
            || self.scroll.wheel(&self.viewport(self.window), (columns, lines))
    }

    /// A file or folder dropped on the window.
    pub fn drop_path(&mut self, path: &Path) -> bool {
        self.input(|ui| {
            ui.session.close_overlay();
            let wav = if ui.modifiers.shift { WavDrop::Replace } else { WavDrop::Add };
            ui.session.drop_path(path, wav);
            true
        })
    }

    /// What the help line says where the pointer rests: a key or a click may
    /// have changed what is under it. Whether that changed.
    fn refresh_hint(&mut self) -> bool {
        let (x, y) = self.hovered_at();
        self.session.hint_hover(self.size(), x, y)
    }

    /// Run `handle`, an input: a message it gives stands out, even the one
    /// already shown said again (a refusal repeated).
    fn input(&mut self, handle: impl FnOnce(&mut Self) -> bool) -> bool {
        let before = self.session.input_starts();
        let redraw = handle(self) | self.refresh_hint();
        let said = !self.session.message().is_empty();
        self.session.input_done(before);
        redraw || said
    }
}

mod key_input;
mod keys;
mod piano;

/// A point the window gives in fractional pixels, in whole ones: the pixel
/// it falls in (saturating far outside the window).
fn window_pixels(x: f64, y: f64) -> (i32, i32) {
    (x as i32, y as i32)
}

#[cfg(test)]
mod tests;
