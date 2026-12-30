//! The buttons of the window's frame in the cartoon look, each at its own
//! place and size: PLAY and REC with their symbols, the mode as a pill, the
//! views as icons over their names, the new lines in colour.

use super::{draw_key, fill_framed, fill_rounded, icons};
use crate::canvas::{Canvas, text_width};
use crate::command::Command;
use crate::font;
use crate::panel::shapes::draw_label_in;
use crate::panel::{Id, Item, Kind, ViewButton, transport_label};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::song_button::SongButton;
use crate::theme::cartoon::{CYAN, GREEN, ORANGE, PINK, PURPLE, RED, VIOLET, YELLOW};
use crate::theme::{self, Rgb, WHITE};

/// The side of a symbol, and the space between it and the label beside it (at scale 1).
const SYMBOL: i32 = 8;
const SYMBOL_GAP: i32 = 4;
/// The side of a view's icon, over its name (at scale 1).
const VIEW_ICON: i32 = 7;

/// Draw `item` when it is a button of the frame with a look of its own;
/// false for any other.
pub(in crate::panel) fn draw_item(canvas: &mut Canvas, item: &Item, s: Scale) -> bool {
    let r = item.rect;
    match (item.id, &item.kind) {
        (Some(Id::Transport), Kind::Transport { playing }) => draw_transport(canvas, r, *playing, s),
        (Some(Id::Command(Command::Record) | Id::RecordAutomation), Kind::Button { on, .. }) => {
            draw_record(canvas, r, *on, s);
        }
        (Some(Id::Mode(_)), Kind::Nav { label, active }) => draw_mode(canvas, r, label, *active, s),
        (Some(Id::View(view)), Kind::Nav { label, active }) => draw_view(canvas, r, (view, label), *active, s),
        (Some(id), Kind::Button { label, on: false }) => {
            let Some(color) = button_color(id) else { return false };
            draw_key(canvas, r, color, s);
            draw_label_in(canvas, r, label, theme::ink(), s);
        }
        _ => return false,
    }
    true
}

/// The colour of the frame's button `id`, when it has one.
fn button_color(id: Id) -> Option<Rgb> {
    Some(match id {
        Id::Panic | Id::Command(Command::GenerateDrums) => RED,
        Id::Command(Command::TapTempo) | Id::GeneratePattern => YELLOW,
        Id::Command(Command::GenerateBass) => VIOLET,
        Id::Command(Command::GenerateChords) => PURPLE,
        // The arrangement's groups: the files it writes, the shake-ups.
        Id::SongButton(button) if SongButton::EXPORTS.contains(&button) => VIOLET,
        Id::SongButton(button) if SongButton::SHAKE.contains(&button) => YELLOW,
        _ => return None,
    })
}

/// PLAY with its triangle, STOP with its square, in the transport's greens.
fn draw_transport(canvas: &mut Canvas, r: Rect, playing: bool, s: Scale) {
    draw_key(canvas, r, if playing { theme::LIVE } else { GREEN }, s);
    let label = transport_label(playing);
    let size = SYMBOL * s;
    let x = r.x + (r.w - size - SYMBOL_GAP * s - text_width(label, s)) / 2;
    let symbol = Rect::new(x, r.y + (r.h - size) / 2 - s.px(), size, size);
    if playing {
        fill_rounded(canvas, symbol, theme::ink(), s.px());
    } else {
        icons::draw_play(canvas, symbol, theme::ink());
    }
    let text_y = symbol.y + (size - font::SIZE * s) / 2;
    canvas.text(symbol.right() + SYMBOL_GAP * s, text_y, label, s, theme::ink());
}

/// REC as the round button of a recorder: a red disc, on a red ground while it records.
fn draw_record(canvas: &mut Canvas, r: Rect, on: bool, s: Scale) {
    let (ground, disc) = if on { (RED, WHITE) } else { (WHITE, RED) };
    draw_key(canvas, r, ground, s);
    let centre = (f64::from(r.x) + f64::from(r.w) / 2.0, f64::from(r.y - s.px()) + f64::from(r.h) / 2.0);
    let radius = f64::from(SYMBOL * s) / 2.0 + f64::from(s.px());
    canvas.fill_disc(centre, radius, (theme::ink(), theme::ink()));
    canvas.fill_disc(centre, radius - f64::from(s.px()), (disc, disc));
}

/// A mode of the switch: the one chosen in white on an ink pill, the other on a pale one.
fn draw_mode(canvas: &mut Canvas, r: Rect, label: &str, active: bool, s: Scale) {
    let (ground, text) = if active { (theme::ink(), WHITE) } else { (theme::panel_2(), theme::muted()) };
    fill_rounded(canvas, r, ground, r.h / 2);
    draw_label_in(canvas, r, label, text, s);
}

/// A view: its icon over its name, in a tile of its own colour when it is the one shown.
fn draw_view(canvas: &mut Canvas, r: Rect, (view, label): (ViewButton, &str), active: bool, s: Scale) {
    if active {
        draw_tile(canvas, r, view_color(view), s);
    }
    let color = if active { theme::ink() } else { theme::muted() };
    let icon = Rect::new(r.x + (r.w - VIEW_ICON * s) / 2, r.y + 2 * s, VIEW_ICON * s, VIEW_ICON * s);
    icons::draw_view(canvas, icon, view, color);
    let text_x = r.x + (r.w - text_width(label, s)) / 2;
    canvas.text(text_x, r.bottom() - (font::SIZE + 2) * s, label, s, color);
}

/// An outlined tile without a shadow, over `r`.
fn draw_tile(canvas: &mut Canvas, r: Rect, fill: Rgb, s: Scale) {
    let radius = super::KEY_RADIUS * s;
    fill_framed(canvas, (r, theme::ink(), radius), s.px(), (fill, radius - s.px()));
}

/// The colour of a view's tile: none is its own ground, so that it stands out.
const fn view_color(view: ViewButton) -> Rgb {
    match view {
        ViewButton::Grid => RED,
        ViewButton::PianoRoll => ORANGE,
        ViewButton::Orbit => CYAN,
        ViewButton::Stage => PURPLE,
        ViewButton::Synth => VIOLET,
        ViewButton::Mixer => YELLOW,
        ViewButton::Kit => PINK,
        ViewButton::Song => GREEN,
    }
}
