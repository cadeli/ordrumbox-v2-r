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
/// tells which clips play, and the patterns the song does not use), where it
/// is drawn, and the colour scheme.
#[derive(Debug, PartialEq)]
struct GroundKey {
    song: Option<Song>,
    rows: Vec<Row>,
    /// The pattern of each row, as the drawing finds it: the others are not drawn.
    patterns: Vec<Option<Pattern>>,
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
        Self {
            song: song.cloned(),
            rows: rows.to_vec(),
            patterns: row_patterns(rows, patterns).map(Option::<&Pattern>::cloned).collect(),
            playing_clips: playing_clips(view).collect(),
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

    /// Whether the ground drawn from `self` is the one `view` would draw:
    /// [`Self::of`] compared, without a copy of the library at each frame.
    fn is_of(&self, view: &SongView, layout: &SongLayout, region: Rect, canvas: &Canvas) -> bool {
        // Every field, by name, as in `of`.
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
        // The cheap ones first: a frame that differs is told at once.
        self.scroll == *scroll
            && self.hovered == *hovered
            && self.dragged_clips == *dragged_clips
            && self.resized_clip == *resized_clip
            && self.pulled_hill == *pulled_hill
            && self.row_drop == *row_drop
            && self.room == *room
            && self.loop_region == *loop_region
            && self.is_loop_on == *is_loop_on
            && self.zoom == *zoom
            && self.taken_back == *taken_back
            && self.selected_clips == *selected_clips
            && self.current_pattern.as_deref() == *current_pattern
            && self.lasso == *lasso
            && self.layout == *layout
            && self.region == region
            && self.canvas == (canvas.width(), canvas.height())
            && self.scheme == theme::scheme_number()
            && self.playing_clips.iter().copied().eq(playing_clips(view))
            && self.song.as_ref() == *song
            && self.rows == *rows
            && self.patterns.iter().map(Option::as_ref).eq(row_patterns(rows, patterns))
    }
}

/// The pattern of each of `rows`, the first of `patterns` with its id, as
/// the drawing looks it up; `None` for an orphan.
fn row_patterns<'a>(rows: &'a [Row], patterns: &'a [Pattern]) -> impl Iterator<Item = Option<&'a Pattern>> + 'a {
    rows.iter().map(|row| patterns.iter().find(|pattern| pattern.id == row.id))
}

/// The clips of the song of `view` that play, by index.
fn playing_clips<'a>(view: &'a SongView) -> impl Iterator<Item = usize> + 'a {
    let clips = view.song.map_or(&[][..], |song| &song.clips[..]);
    clips.iter().enumerate().filter(|&(i, clip)| view.is_clip_playing(i, clip)).map(|(i, _)| i)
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
        if cache.drawn_from.as_ref().is_some_and(|key| key.is_of(view, layout, region, canvas)) {
            canvas.copy_in(region, &cache.pixels);
        } else {
            draw_ground(canvas, view, layout);
            canvas.copy_out(region, &mut cache.pixels);
            cache.drawn_from = Some(GroundKey::of(view, layout, region, canvas));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scale::Scale;
    use ordrumbox_core::{Library, Note};

    #[test]
    fn the_ground_is_kept_through_edits_it_does_not_show_only() {
        let text = ordrumbox_test_support::asset_text("library.json");
        let library = Library::parse(&text).unwrap().0;
        let song = &library.songs[0];
        let zoom = MeasureZoom::new(MeasureZoom::STEPS);
        let layout = SongLayout::new(900, 600, Scale::ONE, 1, zoom);
        let mut pixels = vec![0; 900 * 600];
        let canvas = Canvas::new(&mut pixels, 900, 600);
        let region = Rect::new(0, 0, 900, 600);
        let rows = super::super::rows(song, &library.patterns);
        let view = SongView { rows: &rows, patterns: &library.patterns, ..key_view(song, zoom) };
        let key = GroundKey::of(&view, &layout, region, &canvas);
        let is_kept = |patterns: &[Pattern]| {
            let rows = super::super::rows(song, patterns);
            key.is_of(&SongView { rows: &rows, patterns, ..key_view(song, zoom) }, &layout, region, &canvas)
        };
        assert!(is_kept(&library.patterns), "nothing changed");
        let edited = |is_used: bool| {
            let mut patterns = library.patterns.clone();
            let used = |id: &str| song.clips.iter().any(|clip| clip.pattern_id == id);
            let pattern = patterns.iter_mut().find(|p| used(&p.id) == is_used).expect("such a pattern");
            pattern.tracks[0].notes.push(Note::default());
            patterns
        };
        assert!(is_kept(&edited(false)), "a pattern the song does not use");
        assert!(!is_kept(&edited(true)), "a pattern of the song");
    }

    /// A view of `song` playing, all else at rest; its rows and patterns to set.
    fn key_view(song: &Song, zoom: MeasureZoom) -> SongView<'_> {
        SongView {
            song: Some(song),
            rows: &[],
            patterns: &[],
            cursor: 1.0,
            playing: true,
            scroll: (0, 0),
            dragged_clips: Vec::new(),
            resized_clip: None,
            pulled_hill: None,
            row_drop: None,
            room: 8,
            loop_region: None,
            is_loop_on: false,
            zoom,
            taken_back: Vec::new(),
            selected_clips: Vec::new(),
            hovered: None,
            current_pattern: None,
            lasso: None,
        }
    }
}
