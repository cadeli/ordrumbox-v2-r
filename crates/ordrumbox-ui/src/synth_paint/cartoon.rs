//! What the cartoon look adds to the synth editor: pipes from a card to the
//! next the sound goes to, and the colour of its card under a curve.

use crate::canvas::{Canvas, Rgb};
use crate::panel::Rect;
use crate::scale::Scale;
use crate::synth_family::Family;
use crate::synth_view::Card;
use crate::theme::{self, Look};

/// Half the thickness of a pipe inside its outline (at scale 1).
const PIPE: i32 = 3;
/// The narrowest side two cards share that takes a pipe (at scale 1).
const MIN_SHARED: i32 = 24;

/// Where the sound goes: from a card to another, by their groups.
fn pipes() -> [(&'static str, &'static str); 3] {
    let (oscillators, envelopes) = (Family::Oscillators.name(), Family::Envelopes.name());
    [(oscillators, "filter"), ("noise", "filter"), ("filter", envelopes)]
}

/// The pipes, under the cards: each in the gap between two cards side by side
/// or one over the other, none when they are apart or folded.
pub(super) fn draw_pipes(canvas: &mut Canvas, cards: &[Card], s: Scale) {
    let card = |group: &str| cards.iter().find(|card| card.framed && card.group == group);
    for (from, to) in pipes() {
        let Some((from, to)) = card(from).zip(card(to)) else { continue };
        let color = theme::synth_card(&from.group).unwrap_or(theme::cartoon::RED);
        let color = if from.bypassed { theme::cartoon::CARD_OFF } else { color };
        if let Some((start, end)) = pipe(from.rect, to.rect, cards, s) {
            let radius = f64::from(PIPE * s);
            canvas.fill_capsule(start, end, radius + f64::from(2 * s.px()), theme::ink());
            canvas.fill_capsule(start, end, radius, color);
        }
    }
}

/// The ends of the pipe from the card `from` to the card `to`, inside both;
/// `None` when another card is between them.
fn pipe(from: Rect, to: Rect, cards: &[Card], s: Scale) -> Option<((f64, f64), (f64, f64))> {
    let shared = |(a, a_end): (i32, i32), (b, b_end): (i32, i32)| {
        let (start, end) = (a.max(b), a_end.min(b_end));
        (end - start >= MIN_SHARED * s).then(|| start + (end - start) / 2)
    };
    let depth = PIPE * s;
    let (start, end) = if to.y >= from.bottom() {
        let x = shared((from.x, from.right()), (to.x, to.right()))?;
        ((x, from.bottom() - depth), (x, to.y + depth))
    } else if to.x >= from.right() {
        let y = shared((from.y, from.bottom()), (to.y, to.bottom()))?;
        ((from.right() - depth, y), (to.x + depth, y))
    } else {
        return None;
    };
    let middle = (i32::midpoint(start.0, end.0), i32::midpoint(start.1, end.1));
    let is_free = !cards.iter().any(|card| card.rect.contains(middle.0, middle.1));
    let exact = |(x, y): (i32, i32)| (f64::from(x), f64::from(y));
    is_free.then(|| (exact(start), exact(end)))
}

/// What is under the curve `points` in the screen `r`, in the colour of the
/// card of `group`: the cartoon look only.
pub(super) fn fill_under(canvas: &mut Canvas, points: &[(i32, i32)], r: Rect, group: &str) {
    let Some(color) = theme::synth_card(group).filter(|_| theme::look() == Look::Cartoon) else { return };
    for pair in points.windows(2) {
        fill_between(canvas, (pair[0], pair[1]), r, color);
    }
}

/// The columns from the point `from` to the point `to`, down to the foot of `r`.
fn fill_between(canvas: &mut Canvas, (from, to): ((i32, i32), (i32, i32)), r: Rect, color: Rgb) {
    let width = f64::from((to.0 - from.0).max(1));
    for x in from.0..to.0 {
        let y = f64::from(from.1) + f64::from(to.1 - from.1) * f64::from(x - from.0) / width;
        let top = (y.round() as i32).clamp(r.y, r.bottom());
        canvas.fill_rect(x, top, 1, r.bottom() - top, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(x: i32, y: i32, w: i32, h: i32) -> Card {
        Card { group: String::new(), rect: Rect::new(x, y, w, h), bypassed: false, plot: None, framed: true }
    }

    #[test]
    fn a_pipe_joins_two_cards_with_nothing_between_them() {
        let cards = [card(0, 0, 100, 50), card(40, 60, 100, 50), card(110, 0, 50, 50), card(0, 120, 100, 50)];
        let joined = |a: usize, b: usize| pipe(cards[a].rect, cards[b].rect, &cards, Scale::ONE);
        assert_eq!(joined(0, 1), Some(((70.0, 47.0), (70.0, 63.0))), "one over the other");
        assert_eq!(joined(0, 2), Some(((97.0, 25.0), (113.0, 25.0))), "side by side");
        assert_eq!(joined(0, 3), None, "a card between them");
        assert_eq!(joined(3, 2), None, "against the sound");
    }
}
