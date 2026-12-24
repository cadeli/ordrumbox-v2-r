//! The song panel while the song plays: all of it but the cursor is drawn
//! once, kept, and laid again in each frame until what it shows changes.

use std::cell::RefCell;

use super::draw::{draw_ground, draw_moving};
use super::{MeasureZoom, Row, SongLayout, SongSpot, SongView};
use crate::canvas::Canvas;
use crate::panel::Rect;
use crate::theme::{self, Rgb};
use ordrumbox_core::{Pattern, Song};

/// The panel's ground as last drawn, and what it was drawn from.
#[derive(Debug, Default)]
pub struct GroundCache {
    drawn_from: Option<GroundKey>,
    /// The pixels of the part of the window the panel is drawn in.
    pixels: Vec<Rgb>,
}

/// All that the ground is drawn from: the view (but its cursor, which only
/// tells which clips play), where it is drawn, and the colour scheme.
#[derive(Debug, PartialEq)]
struct GroundKey {
    song: Option<Song>,
    rows: Vec<Row>,
    patterns: Vec<Pattern>,
    playing_clips: Vec<usize>,
    scroll: (u32, usize),
    dragged_clips: Vec<(usize, u32)>,
    resized_clip: Option<(usize, f64)>,
    pulled_hill: Option<(usize, f64)>,
    row_drop: Option<(usize, usize)>,
    room: u32,
    loop_region: Option<(u32, u32)>,
    is_loop_on: bool,
    zoom: MeasureZoom,
    taken_back: Vec<bool>,
    selected_clips: Vec<usize>,
    hovered: Option<SongSpot>,
    current_pattern: Option<String>,
    lasso: Option<((usize, u32), (usize, u32))>,
    layout: SongLayout,
    region: Rect,
    canvas: (i32, i32),
    scheme: usize,
}

impl GroundKey {
    fn of(view: &SongView, layout: &SongLayout, region: Rect, canvas: &Canvas) -> Self {
        // Every field, by name: one added to the view must be weighed here.
        let SongView {
            song,
            rows,
            patterns,
            cursor: _,
            playing: _,
            scroll,
            dragged_clips,
            resized_clip,
            pulled_hill,
            row_drop,
            room,
            loop_region,
            is_loop_on,
            zoom,
            taken_back,
            selected_clips,
            hovered,
            current_pattern,
            lasso,
        } = view;
        let playing_clips = song.map_or_else(Vec::new, |song| {
            (song.clips.iter().enumerate()).filter(|&(i, clip)| view.is_clip_playing(i, clip)).map(|(i, _)| i).collect()
        });
        Self {
            song: song.cloned(),
            rows: rows.to_vec(),
            patterns: patterns.to_vec(),
            playing_clips,
            scroll: *scroll,
            dragged_clips: dragged_clips.clone(),
            resized_clip: *resized_clip,
            pulled_hill: *pulled_hill,
            row_drop: *row_drop,
            room: *room,
            loop_region: *loop_region,
            is_loop_on: *is_loop_on,
            zoom: *zoom,
            taken_back: taken_back.clone(),
            selected_clips: selected_clips.clone(),
            hovered: *hovered,
            current_pattern: current_pattern.map(str::to_owned),
            lasso: *lasso,
            layout: *layout,
            region,
            canvas: (canvas.width(), canvas.height()),
            scheme: theme::scheme_number(),
        }
    }
}

/// Draw the song, its ground then its cursor, `region` the part of the
/// canvas the panel is drawn in, over the window's ground. While the song plays,
/// its ground is kept in `cache` and laid again as long as it would be drawn
/// the same; stopped, it is drawn each time, and nothing is kept.
pub fn draw_cached(
    canvas: &mut Canvas,
    view: &SongView,
    layout: &SongLayout,
    region: Rect,
    cache: &RefCell<GroundCache>,
) {
    let mut cache = cache.borrow_mut();
    if !view.playing {
        *cache = GroundCache::default();
        draw_ground(canvas, view, layout);
    } else {
        let key = GroundKey::of(view, layout, region, canvas);
        if cache.drawn_from.as_ref() == Some(&key) {
            canvas.copy_in(region, &cache.pixels);
        } else {
            draw_ground(canvas, view, layout);
            canvas.copy_out(region, &mut cache.pixels);
            cache.drawn_from = Some(key);
        }
    }
    draw_moving(canvas, view, layout);
}

#[cfg(test)]
impl GroundCache {
    /// The ground kept painted `color` all over: what a frame then shows of
    /// it was laid from the cache, not drawn.
    pub(crate) fn paint_kept(&mut self, color: Rgb) {
        self.pixels.fill(color);
    }
}
