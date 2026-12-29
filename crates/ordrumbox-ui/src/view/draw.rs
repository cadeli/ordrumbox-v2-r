//! Drawing the window's body: the main editor the view shows (grid, kit,
//! song, piano roll) and the footer under it.

use super::body::Body;
use super::grid::draw_grid;
use super::kit::{KitLayout, draw_kit};
use super::{
    BREED_HELP, HELP, JAM_HELP, KIT_HELP, MAP_HELP, MIXER_HELP, MainView, ORBIT_HELP, PEDALS_HELP, PLAYING, ROLL_HELP,
    SONG_HELP, STAGE_HELP, SYNTH_HELP, View,
};
use crate::canvas::{Canvas, chars_width, fit};
use crate::frame::{LINE_HEIGHT, footer_top, info_line, live_bar_top, margin};
use crate::jam_view::bands_top;
use crate::panel::Rect;
use crate::piano_roll::RollLayout;
use crate::scale::Scale;
use crate::song_view::SongLayout;
use crate::{menu, piano_roll, song_view, theme};

/// Draw `view`; `scale` is the UI scale, in quarters (4 at 100 %).
pub fn draw(canvas: &mut Canvas, view: &View, scale: Scale) {
    canvas.clear(theme::bg());
    draw_footer(canvas, view, scale);

    // The window split: one main editor top-left, the track editor down the right.
    let body = Body::new(canvas.width(), canvas.height(), scale, view.right, view.status.len(), view.note_editor);

    // The main editor (top-left): exactly one of the song panel, the kit
    // editor, the synth editor (painted by the session), the piano roll, the grid.
    match &view.main {
        MainView::Song(song, ground) => {
            let layout = SongLayout::new(body.main_w, body.editor_h, scale, view.status.len(), song.zoom);
            // Above the footer, which changes as the song plays: nothing else is drawn there yet.
            let region = Rect::new(0, 0, body.main_w, footer_top(canvas.height(), scale, view.status.len()));
            song_view::draw_cached(canvas, song, &layout, region, ground);
        }
        MainView::Kit(kit) => {
            let layout = KitLayout::new(body.main_w, body.editor_h, scale, view.status.len());
            draw_kit(canvas, kit, &layout);
        }
        // Painted by the session (`draw_synth`, `draw_mixer`, `draw_orbit`, `draw_stage`, `draw_jam`, `draw_pedals`).
        MainView::Synth
        | MainView::Breed
        | MainView::Mixer
        | MainView::Orbit
        | MainView::Stage { .. }
        | MainView::Pedals => {}
        MainView::PianoRoll(roll) => {
            let steps_per_beat = roll.track.steps_per_beat();
            let layout = RollLayout::new(
                body.main_w,
                body.editor_h,
                scale,
                view.status.len(),
                (steps_per_beat, roll.shown_beats),
                view.grid.lane_height,
            );
            piano_roll::draw(canvas, roll, &layout);
        }
        MainView::Grid => {
            if let Some(pattern) = view.pattern {
                let layout = view.grid.layout(&body, scale, pattern, view.status.len());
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
    let is_jam = matches!(view.main, MainView::Stage { has_pads: true });
    let mut footer_y = if is_jam {
        bands_top(canvas.height(), scale, view.status.len())
    } else {
        footer_top(canvas.height(), scale, view.status.len()) + 4 * scale
    };
    for message in view.status {
        canvas.fill_rect(0, footer_y - scale.px(), canvas.width(), LINE_HEIGHT * scale, theme::ALERT);
        let text = fit(&format!("! {message}"), canvas.width() - 2 * margin, scale);
        canvas.text(margin, footer_y, &text, scale, theme::on_accent(theme::bg()));
        footer_y += LINE_HEIGHT * scale;
    }
    debug_assert!(is_jam || footer_y == live_bar_top(canvas.height(), scale));
    // The live bar (the panel's items) lies between the bands and the line.
    let footer_y = info_line(canvas.height(), scale);
    let song_width = chars_width(SONG_CHARS, scale);
    let song_x = canvas.width() - margin - song_width;
    if let Some(song) = view.song {
        let color = if song.is_playing { theme::on_ground(PLAYING) } else { theme::muted() };
        let song = fit(&song.text, song_width, scale);
        canvas.text(song_x, footer_y, &song, scale, color);
    }
    let (text, color) = if !view.message.is_empty() {
        (view.message.into(), theme::text())
    } else {
        let help = view.hint.unwrap_or(match view.main {
            MainView::Kit(ref kit) if !kit.is_table_shown => MAP_HELP,
            MainView::Kit(_) => KIT_HELP,
            MainView::Song(..) => SONG_HELP,
            MainView::PianoRoll(..) => ROLL_HELP,
            MainView::Synth => SYNTH_HELP,
            MainView::Breed => BREED_HELP,
            MainView::Mixer => MIXER_HELP,
            MainView::Orbit => ORBIT_HELP,
            MainView::Stage { has_pads: false } => STAGE_HELP,
            MainView::Stage { has_pads: true } => JAM_HELP,
            MainView::Pedals => PEDALS_HELP,
            MainView::Grid => HELP,
        });
        (menu::shown(help), theme::muted())
    };
    let text = fit(&text, song_x - margin - margin, scale);
    canvas.text(margin, footer_y, &text, scale, color);
}
