//! Drawing the pattern grid, its lane and the header.

use super::grid::draw_grid;
use super::kit::{KitLayout, draw_kit};
use super::layout::{Body, Layout};
use super::{
    HELP, KIT_HELP, MIXER_HELP, MainView, PLAYING, ROLL_HELP, SONG_HELP, SYNTH_HELP, View, WARNING, background_color,
};
use crate::canvas::{Canvas, char_width, chars_in};
use crate::frame::{footer_top, info_line, live_bar_top, margin};
use crate::piano_roll::RollLayout;
use crate::scale::Scale;
use crate::song_view::SongLayout;
use crate::{piano_roll, song_view, theme};

/// Draw `view`; `scale` is the integer UI scale (1 on a standard display, 2 on HiDPI).
pub fn draw(canvas: &mut Canvas, view: &View, scale: Scale) {
    canvas.clear(background_color());
    draw_footer(canvas, view, scale);

    // The window split: one main editor top-left, the track editor down the right.
    let body = Body::new(canvas.width(), canvas.height(), scale, view.right, view.status.len(), view.note_editor);

    // The main editor (top-left): exactly one of the song panel, the kit
    // editor, the synth editor (painted by the session), the piano roll, the grid.
    match &view.main {
        MainView::Song(song) => {
            let layout = SongLayout::new(body.main_w, body.editor_h, scale, view.status.len(), song.zoom);
            song_view::draw(canvas, song, &layout);
        }
        MainView::Kit(kit) => {
            let layout = KitLayout::new(body.main_w, body.editor_h, scale, view.status.len());
            draw_kit(canvas, kit, &layout);
        }
        // Painted by the session (`draw_synth`, `draw_mixer`).
        MainView::Synth | MainView::Mixer => {}
        MainView::PianoRoll(roll, title) => {
            let spb = roll.track.steps_per_beat();
            let layout = RollLayout::new(
                body.main_w,
                body.editor_h,
                scale,
                view.status.len(),
                (spb, roll.shown_beats),
                view.lane_height,
            );
            piano_roll::draw(canvas, roll, &layout, title);
        }
        MainView::Grid => {
            if let Some(pattern) = view.pattern {
                let layout = Layout::new(
                    body.main_w,
                    body.editor_h,
                    scale,
                    pattern,
                    view.status.len(),
                    view.beat_window,
                    view.lane_height,
                )
                .scrolled(view.first_row);
                draw_grid(canvas, pattern, view, &layout);
            }
        }
    }
}

/// Characters kept at the right of the info line for the song, so the
/// message or the help never moves with it.
const SONG_CHARS: usize = 36;

/// The footer: the problems at start, each a band of its own, hard to miss
/// until quit; under them the live bar (`view/live_bar.rs`); then one
/// line: the help of what is under the pointer or of the view (or, toasts
/// off, the last message while it is news), and the song at the right.
fn draw_footer(canvas: &mut Canvas, view: &View, scale: Scale) {
    let margin = margin(scale);
    let mut footer_y = footer_top(canvas.height(), scale, view.status.len()) + 4 * scale;
    for message in view.status {
        canvas.fill_rect(0, footer_y - scale.px(), canvas.width(), 10 * scale, WARNING);
        let text: String = format!("! {message}").chars().take(chars_in(canvas.width() - 2 * margin, scale)).collect();
        canvas.text(margin, footer_y, &text, scale, background_color());
        footer_y += 10 * scale;
    }
    debug_assert_eq!(footer_y, live_bar_top(canvas.height(), scale));
    // The live bar (the panel's items) lies between the bands and the line.
    let footer_y = info_line(canvas.height(), scale);
    let song_width = i32::try_from(SONG_CHARS).unwrap_or(0) * char_width(scale);
    let song_x = canvas.width() - margin - song_width;
    if let Some(song) = view.song {
        let color = if song.is_playing { PLAYING } else { theme::muted() };
        let song: String = song.text.chars().take(SONG_CHARS).collect();
        canvas.text(song_x, footer_y, &song, scale, color);
    }
    let (text, color) = if !view.message.is_empty() {
        (view.message, theme::text())
    } else {
        let help = if let Some(hint) = view.hint {
            hint
        } else {
            match view.main {
                MainView::Kit(_) => KIT_HELP,
                MainView::Song(_) => SONG_HELP,
                MainView::PianoRoll(..) => ROLL_HELP,
                MainView::Synth => SYNTH_HELP,
                MainView::Mixer => MIXER_HELP,
                MainView::Grid => HELP,
            }
        };
        (help, theme::muted())
    };
    let text: String = text.chars().take(chars_in(song_x - margin - margin, scale)).collect();
    canvas.text(margin, footer_y, &text, scale, color);
}
