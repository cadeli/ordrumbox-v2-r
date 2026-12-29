//! Scrollbars around the UI when the window is smaller than the layout at
//! its zoom: the zoom never depends on the window's size. The UI is then
//! drawn whole into a buffer of its own, and the window shows the part the
//! scrollbars choose, the header and the footer in their place.

use crate::canvas::Canvas;
use crate::panel::Rect;
use crate::panel::scroll_thumb::{self, Axis};
use crate::scale::Scale;
use crate::shown_part::{Bands, ShownPart};
use crate::theme;
use crate::ui_input::PointerShape;

/// The smallest window, in logical pixels (scale units at the display's
/// scale): what the layout needs past it scrolls.
pub const MIN_WINDOW: [i32; 2] = [640, 400];

/// A scrollbar's thickness in scale units, at the display's scale (the zoom
/// leaves it alone).
const THICKNESS: i32 = 12;
/// The shortest thumb, in thicknesses.
const MIN_THUMB: i32 = 2;
/// The pixels one line of the wheel scrolls, in scale units.
const WHEEL_STEP: i32 = 40;

/// The rows of the middle, in scale units, under which nothing is kept in
/// place: the header and the footer scroll with it.
const MIN_MIDDLE: i32 = 100;

/// What the UI needs of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needed {
    /// Its layout's size, in pixels.
    pub size: (i32, i32),
    /// What stays in place as the middle scrolls.
    pub bands: Bands,
    /// The empty margin down the middle's right edge: the vertical bar goes there.
    pub margin: i32,
}

/// How the window shows the UI: all of it, or a part with scrollbars along
/// its right and bottom edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    /// The UI's size in pixels: the layout's, or the view's when larger.
    content: (i32, i32),
    /// The part of the window that shows the UI: the window less the
    /// scrollbars that take room from it.
    view: (i32, i32),
    /// What stays in place as the middle scrolls.
    bands: Bands,
    /// The bar along the bottom: the UI is wider than the view.
    horizontal_bar: Option<Rect>,
    /// The bar down the right of the middle: the UI is taller than the view.
    vertical_bar: Option<Rect>,
    thickness: i32,
    /// The display's scale, which the bars are drawn at.
    display: Scale,
}

impl Viewport {
    /// The UI's size in pixels: the layout's, or the view's when larger.
    #[must_use]
    pub fn content(&self) -> (i32, i32) {
        self.content
    }

    /// The part of the window that shows the UI: the window less the scrollbars.
    #[cfg(test)]
    pub(crate) fn view(&self) -> (i32, i32) {
        self.view
    }

    /// A window of `window` pixels showing a layout that needs `needed`, on a
    /// display at `display`.
    #[must_use]
    pub fn new(window: (i32, i32), needed: Needed, display: Scale) -> Self {
        let thickness = THICKNESS * display;
        let (width, height) = (window.0.max(0), window.1.max(0));
        let less = |bar: bool| if bar { thickness } else { 0 };
        let is_wide = needed.size.0 > width;
        let is_tall = needed.size.1 > height - less(is_wide);
        // In the margin, the vertical bar takes no room; else it takes some
        // from the other direction, which may need a bar too.
        let is_in_margin = !is_wide && thickness <= needed.margin;
        let is_wide = is_wide || (!is_in_margin && needed.size.0 > width - less(is_tall));
        let is_tall = needed.size.1 > height - less(is_wide);
        let view = ((width - less(is_tall && !is_in_margin)).max(0), (height - less(is_wide)).max(0));
        let Bands { head, foot } = needed.bands;
        let has_middle = is_tall && view.1 - head - foot >= MIN_MIDDLE * display;
        let bands = if has_middle { needed.bands } else { Bands::default() };
        let middle = view.1 - bands.head - bands.foot;
        Self {
            content: (needed.size.0.max(view.0), needed.size.1.max(view.1)),
            view,
            bands,
            horizontal_bar: is_wide.then(|| Rect::new(0, view.1, view.0, thickness)),
            vertical_bar: is_tall.then(|| Rect::new(width - thickness, bands.head, thickness, middle)),
            thickness,
            display,
        }
    }

    /// The window shows only a part of the UI.
    #[must_use]
    pub const fn scrolls(&self) -> bool {
        self.horizontal_bar.is_some() || self.vertical_bar.is_some()
    }

    const fn bar(&self, axis: Axis) -> Option<Rect> {
        match axis {
            Axis::Horizontal => self.horizontal_bar,
            Axis::Vertical => self.vertical_bar,
        }
    }

    /// What stays in place along `axis`.
    const fn fixed(&self, axis: Axis) -> i32 {
        match axis {
            Axis::Horizontal => 0,
            Axis::Vertical => self.bands.head + self.bands.foot,
        }
    }

    /// The length of `axis`'s bar: along what scrolls in the view.
    const fn track(&self, axis: Axis) -> i32 {
        axis.along(self.view) - self.fixed(axis)
    }

    /// How far the UI scrolls along `axis`.
    const fn range(&self, axis: Axis) -> i32 {
        let range = axis.along(self.content) - axis.along(self.view);
        if range > 0 { range } else { 0 }
    }

    /// The thumb on `axis`'s bar for `offset`: where it starts along the
    /// bar, and its length.
    fn thumb(&self, axis: Axis, offset: i32) -> (i32, i32) {
        // The pixels of the content are the rows of a list.
        let pixels = |length: i32| usize::try_from(length).unwrap_or(0);
        let (track, content) = (self.track(axis), axis.along(self.content) - self.fixed(axis));
        // From the window's edge, as the pointer is.
        let start = if axis == Axis::Vertical { self.bands.head } else { 0 };
        scroll_thumb::thumb((start, track), pixels(offset), pixels(track), pixels(content), MIN_THUMB * self.thickness)
    }

    /// The bar under the window's `at` and the place along it; `None` off the bars.
    fn bar_at(&self, at: (i32, i32)) -> Option<(Axis, i32)> {
        [Axis::Horizontal, Axis::Vertical]
            .into_iter()
            .find(|&axis| self.bar(axis).is_some_and(|bar| bar.contains(at.0, at.1)))
            .map(|axis| (axis, axis.along(at)))
    }

    /// The window's `at` shows no UI: it is on a bar or in the corner between them.
    pub(crate) fn off_view(&self, at: (i32, i32)) -> bool {
        self.scrolls() && (at.0 >= self.view.0 || at.1 >= self.view.1 || self.bar_at(at).is_some())
    }
}

/// A thumb held by the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Drag {
    axis: Axis,
    /// The pointer along the bar when pressed.
    from: i32,
    /// The offset when pressed.
    offset: i32,
}

/// Where the window shows the UI from, and the thumb held, if one is.
#[derive(Debug, Default)]
pub struct Scroll {
    /// The UI's pixel at the view's top-left corner.
    offset: (i32, i32),
    drag: Option<Drag>,
    /// The UI drawn whole while the window shows a part of it.
    content: Vec<u32>,
}

impl Scroll {
    /// The offset kept within what `viewport` scrolls.
    pub fn fit(&mut self, viewport: &Viewport) {
        let clamp = |offset: i32, axis| offset.clamp(0, viewport.range(axis));
        self.offset = (clamp(self.offset.0, Axis::Horizontal), clamp(self.offset.1, Axis::Vertical));
    }

    /// The part of the UI `viewport` shows.
    #[must_use]
    pub const fn part(&self, viewport: &Viewport) -> ShownPart {
        ShownPart { view: viewport.view, content: viewport.content, offset: self.offset, bands: viewport.bands }
    }

    fn set(&mut self, viewport: &Viewport, axis: Axis, offset: i32) -> bool {
        let before = self.offset;
        match axis {
            Axis::Horizontal => self.offset.0 = offset,
            Axis::Vertical => self.offset.1 = offset,
        }
        self.fit(viewport);
        self.offset != before
    }

    /// The left button pressed at the window's `(x, y)`: a thumb is held, or
    /// the bar pages toward the pointer. Whether the press was the bars'.
    pub fn press(&mut self, viewport: &Viewport, at: (i32, i32)) -> bool {
        let Some((axis, along)) = viewport.bar_at(at) else { return viewport.off_view(at) };
        let offset = axis.along(self.offset);
        let (start, length) = viewport.thumb(axis, offset);
        if (start..start + length).contains(&along) {
            self.drag = Some(Drag { axis, from: along, offset });
        } else {
            let page = viewport.track(axis);
            self.set(viewport, axis, if along < start { offset - page } else { offset + page });
        }
        true
    }

    /// A thumb is held.
    #[must_use]
    pub const fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The held thumb follows the pointer, at the window's `(x, y)`; whether
    /// the view moved.
    pub fn drag_to(&mut self, viewport: &Viewport, at: (i32, i32)) -> bool {
        let Some(drag) = self.drag else { return false };
        let (_, length) = viewport.thumb(drag.axis, drag.offset);
        let travel = viewport.track(drag.axis) - length;
        let moved = (drag.axis.along(at) - drag.from) * viewport.range(drag.axis);
        self.set(viewport, drag.axis, drag.offset + moved.checked_div(travel).unwrap_or(0))
    }

    /// The pointer's shape at the window's `(x, y)` when the bars decide it:
    /// a thumb held or under the pointer, or a place off the view; `None`
    /// over the UI.
    #[must_use]
    pub fn pointer_shape(&self, viewport: &Viewport, at: (i32, i32)) -> Option<PointerShape> {
        if self.is_dragging() {
            return Some(scroll_thumb::HELD_SHAPE);
        }
        match viewport.bar_at(at) {
            Some((axis, along)) => {
                Some(scroll_thumb::hover_shape(viewport.thumb(axis, axis.along(self.offset)), along))
            }
            None => viewport.off_view(at).then_some(PointerShape::Arrow),
        }
    }

    /// The left button released: the thumb is let go; whether one was held.
    pub fn release(&mut self) -> bool {
        self.drag.take().is_some()
    }

    /// The wheel turned by `(columns, lines)` over the UI, which left it
    /// alone; whether the view moved. Without a vertical bar, lines scroll
    /// across.
    pub fn wheel(&mut self, viewport: &Viewport, (columns, lines): (isize, isize)) -> bool {
        let step = WHEEL_STEP * viewport.display;
        let lines = i32::try_from(lines).unwrap_or(0);
        let columns = i32::try_from(columns).unwrap_or(0);
        let (columns, lines) = if viewport.vertical_bar.is_some() { (columns, lines) } else { (columns + lines, 0) };
        let mut moved = false;
        if columns != 0 && viewport.horizontal_bar.is_some() {
            moved |= self.set(viewport, Axis::Horizontal, self.offset.0 - columns * step);
        }
        if lines != 0 && viewport.vertical_bar.is_some() {
            moved |= self.set(viewport, Axis::Vertical, self.offset.1 - lines * step);
        }
        moved
    }

    /// A buffer of `viewport.content` pixels to draw the UI into.
    pub fn content_buffer(&mut self, viewport: &Viewport) -> &mut [u32] {
        let (width, height) = viewport.content;
        // Sizes of a layout and a window: positive and small.
        self.content.resize(width.unsigned_abs() as usize * height.unsigned_abs() as usize, 0);
        &mut self.content
    }

    /// The view's part of the UI drawn into `pixels` (`width` pixels a row),
    /// then the scrollbars.
    pub fn show(&self, viewport: &Viewport, pixels: &mut [u32], width: usize, height: usize) {
        let part = self.part(viewport);
        let pixel_count = |length: i32| usize::try_from(length).unwrap_or(0);
        let (content_w, left) = (pixel_count(viewport.content.0), pixel_count(self.offset.0));
        let view_w = pixel_count(viewport.view.0).min(width);
        for (y, row) in (0..viewport.view.1).zip(pixels.chunks_exact_mut(width.max(1))) {
            let start = pixel_count(y + part.rows_up(part.zone_at(y))) * content_w + left;
            row[..view_w].copy_from_slice(&self.content[start..start + view_w]);
        }
        let mut canvas = Canvas::new(pixels, width, height);
        let display = viewport.display;
        // Drawn as the bars of the lists are; the pointer shows a held thumb.
        if let Some(bar) = viewport.horizontal_bar {
            scroll_thumb::draw_across(&mut canvas, bar, viewport.thumb(Axis::Horizontal, self.offset.0), display);
        }
        if let Some(bar) = viewport.vertical_bar {
            scroll_thumb::draw(&mut canvas, bar, viewport.thumb(Axis::Vertical, self.offset.1), display);
        }
        let t = viewport.thickness;
        let (view_w, view_h) = viewport.view;
        if viewport.horizontal_bar.is_some() && view_w < canvas.width() {
            canvas.fill_rect(view_w, view_h, t, t, theme::panel());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layout of `size` with no margin and nothing kept in place.
    fn plain(size: (i32, i32)) -> Needed {
        Needed { size, bands: Bands::default(), margin: 0 }
    }

    fn bars(viewport: &Viewport) -> (bool, bool) {
        (viewport.horizontal_bar.is_some(), viewport.vertical_bar.is_some())
    }

    #[test]
    fn bars_show_only_where_the_layout_overflows() {
        let fits = Viewport::new((800, 600), plain((800, 600)), Scale::ONE);
        assert!(!fits.scrolls());
        assert_eq!((fits.content, fits.view), ((800, 600), (800, 600)));
        let taller = Viewport::new((800, 600), plain((700, 900)), Scale::ONE);
        assert_eq!(bars(&taller), (false, true));
        assert_eq!(taller.view, (800 - THICKNESS, 600));
        assert_eq!(taller.content, (800 - THICKNESS, 900), "the UI fills the view across");
        // The vertical bar takes the width the layout needed: a bar across too.
        let both = Viewport::new((800, 600), plain((795, 900)), Scale::ONE);
        assert_eq!(bars(&both), (true, true));
        assert_eq!(both.view, (800 - THICKNESS, 600 - THICKNESS));
        assert_eq!(Viewport::new((800, 600), plain((700, 900)), Scale::whole(2)).view.0, 800 - 2 * THICKNESS);
        // In the layout's own margin, it takes none.
        let in_margin = Viewport::new((800, 600), Needed { margin: 16, ..plain((800, 900)) }, Scale::ONE);
        assert_eq!((bars(&in_margin), in_margin.view), ((false, true), (800, 600)));
        assert!(in_margin.off_view((795, 300)) && !in_margin.off_view((780, 300)));
    }

    #[test]
    fn the_header_and_the_footer_stay_unless_nothing_is_left_between_them() {
        let bands = Bands { head: 120, foot: 110 };
        let needed = Needed { bands, ..plain((700, 900)) };
        let mut scroll = Scroll::default();
        let viewport = Viewport::new((800, 600), needed, Scale::ONE);
        assert_eq!(viewport.vertical_bar, Some(Rect::new(800 - THICKNESS, 120, THICKNESS, 370)));
        assert!(scroll.press(&viewport, (795, 125)) && scroll.is_dragging(), "the thumb, under the header");
        scroll.drag_to(&viewport, (795, 1000));
        assert_eq!(scroll.part(&viewport).offset, (0, 300), "down to the last row of the middle");
        assert_eq!(Viewport::new((800, 300), needed, Scale::ONE).bands, Bands::default());
    }

    #[test]
    fn a_thumb_drags_the_view_from_end_to_end() {
        let viewport = Viewport::new((400, 300), plain((300, 1200)), Scale::ONE);
        let mut scroll = Scroll::default();
        let bar_x = viewport.view.0 + 1;
        assert!(scroll.press(&viewport, (bar_x, 5)), "the thumb, at the top");
        assert!(scroll.is_dragging());
        assert!(scroll.drag_to(&viewport, (bar_x, 1000)));
        assert_eq!(scroll.offset, (0, 900), "down to the bottom, no further");
        assert!(scroll.release());
        assert!(scroll.press(&viewport, (bar_x, 2)), "above the thumb: a page up");
        assert_eq!(scroll.offset, (0, 600));
        assert!(scroll.wheel(&viewport, (0, 1)));
        assert_eq!(scroll.offset, (0, 600 - WHEEL_STEP));
        assert!(!scroll.press(&viewport, (10, 10)), "the view is the UI's");
    }

    #[test]
    fn the_view_shows_the_part_scrolled_to() {
        let viewport = Viewport::new((4, 3), plain((1, 6)), Scale::from_quarters(1));
        assert_eq!(viewport.view, (1, 3), "a thickness of 3 at ×¼");
        let mut scroll = Scroll::default();
        for (i, pixel) in scroll.content_buffer(&viewport).iter_mut().enumerate() {
            *pixel = i as u32 + 100;
        }
        scroll.offset = (0, 2);
        let mut pixels = vec![0; 12];
        scroll.show(&viewport, &mut pixels, 4, 3);
        let shown: Vec<u32> = pixels.as_chunks::<4>().0.iter().map(|row| row[0]).collect();
        assert_eq!(shown, [102, 103, 104], "rows 2 to 4 of a one-pixel-wide UI");
    }
}
