//! The grips of a zone drawn over the grid or the piano roll: the move icon
//! on its top left corner, a drag of which moves the zone's notes, and its
//! four edges, each with a resize icon at its middle, a drag of which
//! resizes the selection.

use crate::canvas::Canvas;
use crate::panel::scroll_thumb::Axis;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;
use crate::ui_input::PointerShape;
use ordrumbox_logic::block::ZoneEdge;

/// What of a zone a press takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Move,
    Left,
    Right,
    Top,
    Bottom,
}

impl Grip {
    /// The pointer's shape over it.
    #[must_use]
    pub const fn pointer_shape(self) -> PointerShape {
        match self {
            Self::Move => PointerShape::Move,
            Self::Left | Self::Right => PointerShape::ResizeHorizontal,
            Self::Top | Self::Bottom => PointerShape::ResizeVertical,
        }
    }

    /// The edge of the zone it moves; none for the move icon.
    #[must_use]
    pub const fn edge(self) -> Option<ZoneEdge> {
        match self {
            Self::Move => None,
            Self::Left => Some(ZoneEdge::Start),
            Self::Right => Some(ZoneEdge::End),
            Self::Top => Some(ZoneEdge::Top),
            Self::Bottom => Some(ZoneEdge::Bottom),
        }
    }
}

/// The side of the move icon, per scale unit.
const MOVE_SIDE: i32 = 13;
/// The side of an edge's icon, per scale unit.
const EDGE_SIDE: i32 = 9;
/// How far off an edge a press still takes it, per scale unit.
const EDGE_REACH: i32 = 3;

/// A square of `side` centred on `(x, y)`.
fn square((x, y): (i32, i32), side: i32) -> Rect {
    Rect::new(x - side / 2, y - side / 2, side, side)
}

/// The move icon of `zone`.
#[must_use]
pub fn move_icon(zone: Rect, s: Scale) -> Rect {
    square((zone.x, zone.y), MOVE_SIDE * s)
}

/// The resize icon in the middle of each edge of `zone`.
fn edge_icons(zone: Rect, s: Scale) -> [(Grip, Rect); 4] {
    let (mx, my) = zone.center();
    [
        (Grip::Left, (zone.x, my)),
        (Grip::Right, (zone.right(), my)),
        (Grip::Top, (mx, zone.y)),
        (Grip::Bottom, (mx, zone.bottom())),
    ]
    .map(|(grip, at)| (grip, square(at, EDGE_SIDE * s)))
}

/// The grip of `zone` at `(x, y)`: the move icon, an edge's icon, else the
/// edge within reach.
#[must_use]
pub fn grip_at(zone: Rect, x: i32, y: i32, s: Scale) -> Option<Grip> {
    if move_icon(zone, s).contains(x, y) {
        return Some(Grip::Move);
    }
    if let Some((grip, _)) = edge_icons(zone, s).into_iter().find(|(_, r)| r.contains(x, y)) {
        return Some(grip);
    }
    let reach = EDGE_REACH * s;
    let along_x = (zone.x - reach..=zone.right() + reach).contains(&x);
    let along_y = (zone.y - reach..=zone.bottom() + reach).contains(&y);
    let near = |edge: i32, at: i32| (at - edge).abs() <= reach;
    // The far edges first: on a zone narrower than the reach, a drag grows it.
    [
        (Grip::Right, along_y && near(zone.right(), x)),
        (Grip::Left, along_y && near(zone.x, x)),
        (Grip::Bottom, along_x && near(zone.bottom(), y)),
        (Grip::Top, along_x && near(zone.y, y)),
    ]
    .into_iter()
    .find_map(|(grip, is_near)| is_near.then_some(grip))
}

/// Draw the grips of `zone`.
pub fn draw(canvas: &mut Canvas, zone: Rect, s: Scale) {
    for (grip, r) in edge_icons(zone, s) {
        let axis = if matches!(grip, Grip::Left | Grip::Right) { Axis::Horizontal } else { Axis::Vertical };
        draw_icon(canvas, r, s, |canvas, c| double_arrow(canvas, c, s, 3, axis));
    }
    draw_icon(canvas, move_icon(zone, s), s, |canvas, c| {
        double_arrow(canvas, c, s, 5, Axis::Horizontal);
        double_arrow(canvas, c, s, 5, Axis::Vertical);
    });
}

/// An icon's box in `r`, and on it what `paint` draws round its centre.
fn draw_icon(canvas: &mut Canvas, r: Rect, s: Scale, paint: impl FnOnce(&mut Canvas, (i32, i32))) {
    canvas.fill_rect(r.x, r.y, r.w, r.h, theme::ZONE);
    let t = s.px();
    canvas.fill_rect(r.x + t, r.y + t, r.w - 2 * t, r.h - 2 * t, theme::bg());
    paint(canvas, r.center());
}

/// A two-headed arrow of half length `reach` (per scale unit) centred on
/// `(x, y)`, along `axis`.
fn double_arrow(canvas: &mut Canvas, (x, y): (i32, i32), s: Scale, reach: i32, axis: Axis) {
    let t = s.px();
    let mut dot = |along: i32, off: i32| {
        let (dx, dy) = match axis {
            Axis::Horizontal => (along, off),
            Axis::Vertical => (off, along),
        };
        canvas.fill_rect(x + dx * t - t / 2, y + dy * t - t / 2, t, t, theme::WHITE);
    };
    for along in -reach..=reach {
        dot(along, 0);
    }
    for end in [-1, 1] {
        for off in [-1, 1] {
            dot(end * (reach - 1), off);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_corner_moves_and_the_edges_resize() {
        let zone = Rect::new(100, 100, 60, 40);
        let at = |x, y| grip_at(zone, x, y, Scale::ONE);
        assert_eq!(at(100, 100), Some(Grip::Move));
        assert_eq!(at(100, 120), Some(Grip::Left));
        assert_eq!(at(161, 130), Some(Grip::Right));
        assert_eq!(at(130, 99), Some(Grip::Top));
        assert_eq!(at(145, 141), Some(Grip::Bottom));
        assert_eq!(at(130, 120), None, "inside");
        assert_eq!(at(60, 120), None, "away");
    }
}
