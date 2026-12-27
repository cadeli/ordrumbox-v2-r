//! The automation lanes of the song: under the patterns' rows, each
//! over one to four rows, named by its control and instrument in the frozen
//! column (its bottom edge there sets how tall it is), its values drawn step
//! by step (none where it leaves the pattern's), over a dashed line at the
//! level that changes nothing. A lane a control took back, or bypassed, is
//! drawn dim, with a badge beside its name that plays it again.

use super::draw::Page;
use super::lfo_waves::LaneWaves;
use super::row_names::draw_hovered_name;
use super::*;
use crate::panel::{TAG, draw_lfo_tag};
use crate::theme::Look;
use ordrumbox_core::automation::{
    AutomationKind, AutomationLane, AutomationTarget, STEPS_PER_BEAT, STEPS_PER_MEASURE, is_on,
};

/// The narrowest measure (scale units) that shows a line on each beat of a lane.
const BEAT_LINES: i32 = 32;
/// How far (scale units) above a lane's bottom edge a press in the frozen
/// column takes the edge.
const EDGE_GRAB: i32 = 3;
/// The badge of a lane taken back; its room is kept beside every lane's
/// name, so that a name does not move when its lane is taken back.
const LANE_BADGE: &str = "OFF";
/// The side of the face of a lane's instrument, in the cartoon look.
const FACE: i32 = 18;
/// The badge of a lane bypassed, as wide.
const BYPASS_BADGE: &str = "BYP";
/// A dash of the neutral level's line, and the gap after it.
const DASH: i32 = 4;
/// What a lane taken back keeps of its colours.
const TAKEN_BACK_DIM: f64 = 0.35;
/// What a switch lane's step that is on keeps of its colour, over the panel.
const SWITCH_ON_MIX: f64 = 0.6;
/// What a switch lane's step that is off keeps of the muted colour.
const SWITCH_OFF_MIX: f64 = 0.25;
/// What a level lane's fill keeps of its colour, over the panel.
const LEVEL_FILL_MIX: f64 = 0.45;

/// What a lane's values are drawn on.
fn values_ground() -> Rgb {
    match theme::look() {
        Look::Flat => theme::panel(),
        Look::Cartoon => super::cartoon::band_color(),
    }
}

/// Each lane of `song`: its index, its first row counted from the lanes'
/// first, and how many rows it takes.
fn lane_rows(song: &Song) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
    song.automations.iter().enumerate().scan(0, |next, (i, lane)| {
        let rows = lane.row_count() as usize;
        let first = *next;
        *next += rows;
        Some((i, first, rows))
    })
}

/// The rows `song`'s lanes take, under the patterns'.
pub(super) fn lanes_row_count(song: &Song) -> usize {
    song.automations.iter().map(|lane| lane.row_count() as usize).sum()
}

/// A canvas drawn into between two heights only: the rows shown, so that a
/// lane scrolled half out of view draws nothing over the ruler or under
/// the rows.
struct Rows<'c, 'a> {
    canvas: &'c mut Canvas<'a>,
    top: i32,
    bottom: i32,
}

impl Rows<'_, '_> {
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Rgb) {
        let (from, to) = (y.max(self.top), (y + h).min(self.bottom));
        if to > from {
            self.canvas.fill_rect(x, from, w, to - from, color);
        }
    }
}

/// The colour of a lane's control, as the grid's mute and solo boxes; a
/// colour of the controls in the cartoon look, where the accents are pastels.
fn target_color(target: AutomationTarget) -> Rgb {
    if theme::look() == Look::Cartoon {
        return theme::hue(target.label());
    }
    match target {
        AutomationTarget::Mute => theme::ALERT,
        AutomationTarget::Solo => theme::VALUE,
        AutomationTarget::Volume => theme::FOCUS,
        AutomationTarget::Pan => theme::LIVE,
        AutomationTarget::Cutoff | AutomationTarget::Q => theme::CHANCE,
        AutomationTarget::EchoSend
        | AutomationTarget::ReverbSend
        | AutomationTarget::ReverbMix
        | AutomationTarget::DelayMix
        | AutomationTarget::DelayFeedback => theme::GENERATED,
        AutomationTarget::Saturation
        | AutomationTarget::Bitcrush
        | AutomationTarget::HardClip
        | AutomationTarget::CompMix => theme::ACCENT,
        AutomationTarget::Transpose | AutomationTarget::Groove => theme::LIVE,
        AutomationTarget::Probability => theme::CHANCE,
    }
}

impl SongLayout {
    /// X of `step` (from the start of the song), with `first` the first measure shown.
    pub(super) fn step_x(&self, step: u32, first: u32) -> i32 {
        self.measure_x(f64::from(step) / f64::from(STEPS_PER_MEASURE), first)
    }

    /// The band a lane's values are drawn in, its rows at `y`, `rows` of
    /// them: its top and height.
    fn band(&self, y: i32, rows: usize) -> (i32, i32) {
        let s = self.scale;
        (y + CLIP_INSET * s / 2, rows as i32 * self.row_height() - 2 * CLIP_INSET * s)
    }

    /// The band lane `lane` of the view's song is drawn in, where it is
    /// (above or under the rows shown when scrolled out).
    #[must_use]
    pub fn lane_band(&self, view: &SongView, lane: usize) -> Option<(i32, i32)> {
        let (_, first, rows) = lane_rows(view.song?).nth(lane)?;
        Some(self.band(self.row_y(view.first_lane_row() + first, view.scroll.1), rows))
    }

    /// How many rows lane `lane` takes with its bottom edge dragged to `y`:
    /// the nearest row line, 1 to [`AutomationLane::MAX_ROWS`] (1 without
    /// that lane: the fewest).
    #[must_use]
    pub fn lane_rows_at(&self, view: &SongView, lane: usize, y: i32) -> u32 {
        let Some((_, first, _)) = view.song.and_then(|song| lane_rows(song).nth(lane)) else { return 1 };
        let top = self.row_y(view.first_lane_row() + first, view.scroll.1);
        let rows = (f64::from(y - top) / f64::from(self.row_height().max(1))).round();
        rows.clamp(1.0, f64::from(AutomationLane::MAX_ROWS)) as u32
    }

    /// Whether `y` is on the line of `level` over a lane's band `(top,
    /// height)`, a few pixels either way: where a press grabs a segment.
    #[must_use]
    pub fn is_on_level_line(&self, (top, height): (i32, i32), level: f64, y: i32) -> bool {
        (y - level_y((top, height), level)).abs() <= EDGE_GRAB * self.scale
    }

    /// The end of the room for a lane's name in the frozen column.
    fn lane_name_end(&self) -> i32 {
        self.grid.x + self.label_width() - 6 * self.scale
    }

    /// Where a lane's badge starts across: its name stops before it.
    fn lane_badge_x(&self) -> i32 {
        self.lane_name_end() - text_width(LANE_BADGE, self.scale) - 4 * self.scale
    }

    /// The step shown at `x`, past the frozen column; `first` is the first measure shown.
    #[must_use]
    pub fn step_at(&self, x: i32, first: u32) -> u32 {
        let across = f64::from((x - self.body_left()).max(0)) / f64::from(self.measure_width());
        ((f64::from(first) + across) * f64::from(STEPS_PER_MEASURE)).floor() as u32
    }

    /// The steps from the start of the song to the middle of the pixel's
    /// column at `x`; `first` is the first measure shown.
    fn position_under(&self, x: i32, first: u32) -> f64 {
        (self.measure_under(x, first) + 0.5 / f64::from(self.measure_width().max(1))) * f64::from(STEPS_PER_MEASURE)
    }

    /// The add-automation button, a lane's name or one of its steps at
    /// `(x, y)`, in a song of `total` measures; the button only where it is
    /// drawn, in a song with clips.
    pub(super) fn automation_spot_at(&self, view: &SongView, x: i32, y: i32, total: u32) -> Option<SongSpot> {
        let song = view.song?;
        if !song.clips.is_empty() && self.add_automation_rect(view).contains(x, y) {
            return Some(SongSpot::AddAutomation);
        }
        let shown = row_at(y, self.body_top(), self.row_height()).filter(|&row| row < self.visible_rows())?;
        let offset = (view.scroll.1 + shown).checked_sub(view.first_lane_row())?;
        let (lane, first, rows) = lane_rows(song).find(|&(_, first, rows)| (first..first + rows).contains(&offset))?;
        if x < self.body_left() {
            let bottom = self.row_y(view.first_lane_row() + first + rows, view.scroll.1);
            let at_edge = bottom - y <= EDGE_GRAB * self.scale;
            let has_badge = view.is_taken_back(lane) || song.automations[lane].is_bypassed();
            let on_badge = has_badge && x >= self.lane_badge_x();
            return Some(match (at_edge, on_badge) {
                (true, _) => SongSpot::LaneEdge(lane),
                (false, true) => SongSpot::LaneBadge(lane),
                (false, false) => SongSpot::LaneName(lane),
            });
        }
        let step = self.step_at(x, view.scroll.0);
        (step < total * STEPS_PER_MEASURE).then_some(SongSpot::LaneStep { lane, step })
    }
}

/// How high `level` (0–1) stands in a lane's band `height` pixels tall.
fn level_height(height: i32, level: f64) -> i32 {
    (f64::from(height) * level).round() as i32
}

/// Where the line of `level` is across a lane's band `(top, height)`;
/// [`level_at_y`] is its inverse.
fn level_y((top, height): (i32, i32), level: f64) -> i32 {
    top + height - level_height(height, level)
}

/// The level `y` points at over a lane's band `(top, height)`: 1 at its
/// top, 0 at its bottom, kept within them.
#[must_use]
pub fn level_at_y((top, height): (i32, i32), y: i32) -> f64 {
    (1.0 - f64::from(y - top) / f64::from(height.max(1))).clamp(0.0, 1.0)
}

/// The lanes shown on `page`, rows after the patterns' rows of `view`,
/// those a control took back dim, the one under the pointer lighter.
pub(super) fn draw_lanes(canvas: &mut Canvas, song: &Song, layout: &SongLayout, view: &SongView, page: &Page) {
    let pattern_rows = view.first_lane_row();
    let hovered = match view.hovered {
        Some(SongSpot::LaneName(lane) | SongSpot::LaneEdge(lane) | SongSpot::LaneBadge(lane)) => Some(lane),
        _ => None,
    };
    let top = layout.body_top();
    let mut canvas = Rows { canvas, top, bottom: top + page.shown_rows as i32 * layout.row_height() };
    let shown = page.first_row..page.first_row + page.shown_rows;
    for (i, first, rows) in lane_rows(song) {
        let row = pattern_rows + first;
        if row + rows <= shown.start || row >= shown.end {
            continue;
        }
        let is_taken_back = view.is_taken_back(i);
        let lane = &song.automations[i];
        let waves = LaneWaves::new(view, song, lane);
        let lane = LaneShown { lane, waves, is_taken_back, is_hovered: hovered == Some(i) };
        draw_lane(&mut canvas, &lane, layout, (layout.row_y(row, page.first_row), rows), page);
    }
}

/// A lane as drawn: its points, the LFOs of its control, whether a control took it back, whether
/// its name is under the pointer.
struct LaneShown<'a> {
    lane: &'a AutomationLane,
    waves: LaneWaves<'a>,
    is_taken_back: bool,
    is_hovered: bool,
}

impl LaneShown<'_> {
    /// Not played: taken back or bypassed.
    fn is_dim(&self) -> bool {
        self.is_taken_back || self.lane.is_bypassed()
    }

    /// What its badge says, if it has one.
    fn badge(&self) -> Option<&'static str> {
        match (self.is_taken_back, self.lane.is_bypassed()) {
            (true, _) => Some(LANE_BADGE),
            (false, true) => Some(BYPASS_BADGE),
            (false, false) => None,
        }
    }

    /// The colour of its control, dimmed when it is not played (taken back or
    /// bypassed).
    fn color(&self) -> Rgb {
        let color = target_color(self.lane.target());
        if self.is_dim() { theme::mix(theme::panel(), color, TAKEN_BACK_DIM) } else { color }
    }
}

/// One lane, its `rows` rows at `y`: its name (in the first of them shown)
/// and its badge when not played (taken back or bypassed), a band under its steps, its values and
/// the step and beat lines over them.
fn draw_lane(canvas: &mut Rows, shown: &LaneShown, layout: &SongLayout, (y, rows): (i32, usize), page: &Page) {
    let s = layout.scale;
    let (rh, left) = (layout.row_height(), layout.body_left());
    let lane = shown.lane;
    let color = shown.color();
    let bottom = y + rows as i32 * rh;
    canvas.fill_rect(layout.grid.x, bottom - s.px(), layout.label_width() + page.body_w, s.px(), theme::line());
    // Its name in the first of its rows shown.
    let hidden = ((canvas.top - y).max(0) + rh - 1) / rh.max(1);
    let top = y + hidden * rh;
    let text_y = layout.name_cell(top).text_top(s);
    if text_y + crate::font::SIZE * s <= canvas.bottom.min(bottom) {
        if shown.is_hovered {
            draw_hovered_name(canvas.canvas, layout, top);
        }
        // The control's name first, fitted to the column; the instrument's in what is left.
        let column_end = layout.lane_badge_x() - 2 * s;
        let label = fit(lane.target().label(), column_end - layout.grid.x, s);
        let x = canvas.canvas.text(layout.grid.x, text_y, &label, s, theme::on_ground(color)) + 4 * s;
        let name = fit(lane.instrument(), column_end - x, s);
        let name_color = if shown.is_dim() { theme::muted() } else { theme::text() };
        canvas.canvas.text(x, text_y, &name, s, name_color);
        if let Some(badge) = shown.badge() {
            draw_badge(canvas.canvas, layout, (badge, shown.is_taken_back), text_y);
        } else if !shown.waves.is_empty() {
            let (w, h) = (TAG.0 * s, TAG.1 * s);
            draw_lfo_tag(canvas.canvas, Rect::new(layout.lane_name_end() - w, text_y - s.px(), w, h), s);
        }
        draw_scale(canvas, shown, layout, (text_y + rh, bottom));
    }

    let (band_y, band_h) = layout.band(y, rows);
    canvas.fill_rect(left, band_y, page.body_w, band_h, values_ground());
    draw_values(canvas, shown, layout, (band_y, band_h), page);
    draw_waves(canvas, shown, layout, (band_y, band_h), page);
    if let Some(level) = lane.target().neutral_level() {
        draw_neutral_line(canvas, layout, (band_y, band_h), level, page);
    }
    let std::ops::Range { start: first_step, end: end_step } = page.shown_steps();
    let x_of = |step: u32| shown_x(layout, page, step);
    if layout.measure_width() >= MeasureZoom::STEPS * s {
        let tick_h = band_h / 4;
        for step in (first_step..end_step).filter(|step| step % STEPS_PER_BEAT != 0) {
            canvas.fill_rect(x_of(step) - s.px(), band_y + band_h - tick_h, s.px(), tick_h, theme::panel_2());
        }
    }
    if layout.measure_width() >= BEAT_LINES * s {
        for step in (first_step..end_step).step_by(STEPS_PER_BEAT as usize).filter(|step| step % STEPS_PER_MEASURE != 0)
        {
            canvas.fill_rect(x_of(step) - s.px(), band_y, s.px(), band_h, theme::panel_2());
        }
    }
}

/// A lane's badge beside its name: filled when a control took the lane back,
/// framed only when it is bypassed, so that the two differ in any scheme.
fn draw_badge(canvas: &mut Canvas, layout: &SongLayout, (badge, is_taken_back): (&str, bool), text_y: i32) {
    let s = layout.scale;
    let x = layout.lane_badge_x();
    let (w, h, y) = (layout.lane_name_end() - x, 12 * s, text_y - 2 * s);
    let ink = if is_taken_back {
        canvas.fill_rect(x, y, w, h, theme::TAKEN_BACK);
        theme::bg()
    } else {
        let t = s.px();
        for (x, y, w, h) in [(x, y, w, t), (x, y + h - t, w, t), (x, y, t, h), (x + w - t, y, t, h)] {
            canvas.fill_rect(x, y, w, h, theme::muted());
        }
        theme::muted()
    };
    canvas.text(x + 2 * s, text_y, badge, s, ink);
}

/// The bottom and the top of a level lane's range, under its name when it has
/// a second row for it, from `top` down to `bottom`.
fn draw_scale(canvas: &mut Rows, shown: &LaneShown, layout: &SongLayout, (top, bottom): (i32, i32)) {
    let s = layout.scale;
    let target = shown.lane.target();
    let text_y = bottom - (layout.row_height() + 8 * s) / 2;
    if target.kind() != AutomationKind::Level || text_y < top || text_y + 8 * s > canvas.bottom {
        return;
    }
    let range = format!("{}..{}", target.value_label(0.0), target.value_label(1.0));
    let end = layout.lane_name_end();
    let range = fit(&range, end - layout.grid.x, s);
    let x = canvas.canvas.text(end - text_width(&range, s), text_y, &range, s, theme::muted()) - text_width(&range, s);
    let face = Rect::new(layout.grid.x, bottom - layout.row_height() + s.px(), FACE * s, FACE * s);
    if theme::look() == Look::Cartoon && face.right() < x && face.bottom() <= canvas.bottom {
        super::cartoon::draw_lane_face(canvas.canvas, face, shown.lane.instrument(), shown.color());
    }
}

/// A dashed line at `level` over a lane's band `(top, height)`, kept inside
/// it: where the lane changes nothing.
fn draw_neutral_line(canvas: &mut Rows, layout: &SongLayout, (top, height): (i32, i32), level: f64, page: &Page) {
    let s = layout.scale;
    let thick = s.px();
    let y = level_y((top, height), level).clamp(top, top + height - thick);
    let left = layout.body_left();
    let dash = DASH * s;
    let dashes = (left..left + page.body_w).step_by(usize::try_from(2 * dash).unwrap_or(1).max(1));
    for x in dashes {
        canvas.fill_rect(x, y, dash.min(left + page.body_w - x), thick, theme::muted());
    }
}

/// The x of `step`, held to the measures `page` shows.
fn shown_x(layout: &SongLayout, page: &Page, step: u32) -> i32 {
    let shown = page.shown_steps();
    layout.step_x(step.clamp(shown.start, shown.end), page.first_measure)
}

/// A lane's values over its band `(top, height)`. A switch: each from its
/// point to the next, on full and in its colour, off full and faint, with a
/// mark where it changes. A level: column by column, as high as it is where
/// it glides too, its top drawn. Nothing where the lane leaves the pattern's.
fn draw_values(canvas: &mut Rows, shown: &LaneShown, layout: &SongLayout, band: (i32, i32), page: &Page) {
    match shown.lane.target().kind() {
        AutomationKind::Switch => draw_switch(canvas, shown, layout, band, page),
        AutomationKind::Level => draw_level(canvas, shown, layout, band, page),
    }
}

fn draw_switch(canvas: &mut Rows, shown: &LaneShown, layout: &SongLayout, (top, height): (i32, i32), page: &Page) {
    let s = layout.scale;
    let (lane, color) = (shown.lane, shown.color());
    let std::ops::Range { start: first_step, end: end_step } = page.shown_steps();
    let x_of = |step: u32| shown_x(layout, page, step);
    let points = lane.points();
    for (i, point) in points.iter().enumerate() {
        let end = points.get(i + 1).map_or(end_step, |next| next.step);
        let (from, to) = (x_of(point.step), x_of(end));
        let Some(value) = point.value.filter(|_| to > from) else { continue };
        let fill = if is_on(value) {
            theme::mix(theme::panel(), color, SWITCH_ON_MIX)
        } else {
            theme::mix(theme::panel(), theme::muted(), SWITCH_OFF_MIX)
        };
        canvas.fill_rect(from, top, to - from, height, fill);
    }
    for point in points.iter().filter(|point| (first_step..end_step).contains(&point.step)) {
        let mark = match point.value.map(is_on) {
            Some(true) => color,
            Some(false) => theme::muted(),
            None => theme::line(),
        };
        canvas.fill_rect(x_of(point.step), top, 2 * s, height, mark);
    }
}

/// The wave of the control's LFO over the band `band`, where the lane leaves
/// the control to it.
fn draw_waves(canvas: &mut Rows, shown: &LaneShown, layout: &SongLayout, band: (i32, i32), page: &Page) {
    if shown.waves.is_empty() {
        return;
    }
    let (left, heights) = (layout.body_left(), (canvas.top, canvas.bottom));
    for x in left..left + page.body_w {
        let is_set = shown.lane.value_at_position(layout.position_under(x, page.first_measure)).is_some();
        if is_set && !shown.is_dim() {
            continue;
        }
        let (from, to) = (layout.measure_under(x, page.first_measure), layout.measure_under(x + 1, page.first_measure));
        if let Some(column) = shown.waves.column(from, to, layout.scale) {
            column.draw(canvas.canvas, x, band, heights, layout.scale);
        }
    }
}

fn draw_level(canvas: &mut Rows, shown: &LaneShown, layout: &SongLayout, (top, height): (i32, i32), page: &Page) {
    let s = layout.scale;
    let (lane, color) = (shown.lane, shown.color());
    let fill = theme::mix(theme::panel(), color, LEVEL_FILL_MIX);
    let line = if theme::look() == Look::Cartoon { 2 * s.px() } else { s.px() };
    let left = layout.body_left();
    for x in left..left + page.body_w {
        let Some(level) = lane.value_at_position(layout.position_under(x, page.first_measure)) else { continue };
        let h = level_height(height, level);
        canvas.fill_rect(x, top + height - h, 1, h, fill);
        canvas.fill_rect(x, top + height - h, 1, line.min(h.max(1)), color);
    }
}
