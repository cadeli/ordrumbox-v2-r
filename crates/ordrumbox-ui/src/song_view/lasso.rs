//! The rectangle a lasso draws over the grid.

use super::draw::draw_outline;
use super::*;

/// The lasso of `view`, over the rows and measures it spans that are shown.
pub(super) fn draw(canvas: &mut Canvas, view: &SongView, layout: &SongLayout) {
    let Some(((a_row, a), (b_row, b))) = view.lasso else { return };
    let (first_measure, first_row) = view.scroll;
    let rows = a_row.min(b_row).max(first_row)..(a_row.max(b_row) + 1).min(first_row + layout.visible_rows());
    let end = first_measure + layout.visible_measures();
    let measures = a.min(b).max(first_measure)..a.max(b).saturating_add(1).min(end);
    if rows.is_empty() || measures.is_empty() {
        return;
    }
    let left = layout.measure_x(f64::from(measures.start), first_measure);
    let right = layout.measure_x(f64::from(measures.end), first_measure);
    let height = i32::try_from(rows.len()).unwrap_or(0) * layout.row_height();
    let r = Rect::new(left, layout.row_y(rows.start, first_row), right - left, height);
    draw_outline(canvas, r, layout.scale.px(), theme::FOCUS);
}
