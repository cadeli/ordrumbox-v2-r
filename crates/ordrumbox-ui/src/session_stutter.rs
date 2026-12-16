//! A stutter pressed ([`Stutter`]): where it starts, the stretch of the loop
//! it repeats, and where it stops, each on its own grid (a beat, a half, a
//! quarter or an eighth of one): let go after a hold, on the next one; clicked,
//! at the loop's start, where the pattern plays again.

use std::ops::Range;

use ordrumbox_core::{Move, Pattern, Stutter};

use super::session_perform::{Place, PressAt};
use crate::panel::TriggerLight;

/// A stutter pressed: held, clicked to the loop's start, or let go and
/// playing to the tick it stops on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HeldStutter {
    stutter: Stutter,
    /// The first tick of the stretch it repeats.
    source: u32,
    from: Place,
    /// Where it stops; `None` while held.
    until: Option<Place>,
}

impl HeldStutter {
    /// `stutter` pressed `at`: from the next tick of its grid in the loop
    /// playing (`at.next_tick`), else from the next loop's first.
    pub(super) fn new(stutter: Stutter, at: PressAt) -> Self {
        let from = next_place(at);
        Self { stutter, source: stutter.source(from.tick, at.loop_ticks), from, until: None }
    }

    pub(super) const fn stutter(&self) -> Stutter {
        self.stutter
    }

    pub(super) const fn from(&self) -> Place {
        self.from
    }

    pub(super) const fn is_held(&self) -> bool {
        self.until.is_none()
    }

    /// Stop it at `until`; whether it is still heard at all (it starts before).
    pub(super) fn stop_at(&mut self, until: Place) -> bool {
        self.until = Some(until);
        until > self.from
    }

    /// Let go `at`: it stops on the next tick of its grid. Whether it is
    /// still heard at all.
    pub(super) fn let_go(&mut self, at: PressAt) -> bool {
        self.stop_at(next_place(at))
    }

    /// Clicked: it stops where the loop after the one it starts in starts,
    /// the pattern playing again there. Whether it is still heard at all.
    pub(super) fn stop_at_loop_start(&mut self) -> bool {
        self.stop_at(Place::new(self.from.pass + 1, 0))
    }

    /// Whether it is over once pass `playing` plays.
    pub(super) fn is_over(&self, playing: u64) -> bool {
        self.until.is_some_and(|until| playing > until.pass)
    }

    /// The ticks of the pattern it plays over in pass `pass`, if any.
    pub(super) fn ticks_in(&self, pass: u64) -> Option<Range<u32>> {
        let start = match pass.cmp(&self.from.pass) {
            std::cmp::Ordering::Less => return None,
            std::cmp::Ordering::Equal => self.from.tick,
            std::cmp::Ordering::Greater => 0,
        };
        let end = match self.until {
            Some(until) if until.pass == pass => until.tick,
            Some(until) if until.pass < pass => return None,
            _ => u32::MAX,
        };
        (start < end).then_some(start..end)
    }

    /// Its moves in pass `pass` of `pattern`.
    pub(super) fn moves(&self, pattern: &Pattern, pass: u64) -> Vec<Move> {
        self.ticks_in(pass).map_or_else(Vec::new, |ticks| self.stutter.moves(pattern, self.source, &ticks))
    }

    /// How its button lights, `playing` the pass and tick that play:
    /// heard over its ticks, armed while it waits for them.
    pub(super) fn light(&self, playing: Option<Place>) -> TriggerLight {
        let Some(Place { pass, tick }) = playing else { return TriggerLight::Off };
        if pass < self.from.pass {
            return TriggerLight::Armed;
        }
        match self.ticks_in(pass) {
            Some(ticks) if ticks.contains(&tick) => TriggerLight::Heard,
            Some(ticks) if ticks.end > tick => TriggerLight::Armed,
            _ => TriggerLight::Off,
        }
    }
}

/// The next tick of the grid of a press `at`: in the loop playing, else the next loop's first.
fn next_place(at: PressAt) -> Place {
    at.next_tick.map_or(Place::new(at.place.pass + 1, 0), |tick| Place::new(at.place.pass, tick))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::steps::TICK;

    /// A press in pass `pass` of a pattern of four beats, on tick `tick`,
    /// the next tick of the grid `next_tick`.
    fn at(pass: u64, tick: u32, next_tick: Option<u32>) -> PressAt {
        PressAt { place: Place::new(pass, tick), next_tick, loop_ticks: 4 * TICK }
    }

    #[test]
    fn held_it_plays_from_its_next_tick_through_the_loops_to_come() {
        let held = HeldStutter::new(Stutter::Half, at(2, 100, Some(TICK + TICK / 2)));
        assert_eq!(held.source, TICK, "the half beat heard before");
        assert_eq!(held.ticks_in(1), None);
        assert_eq!(held.ticks_in(2), Some(TICK + TICK / 2..u32::MAX));
        assert_eq!(held.ticks_in(3), Some(0..u32::MAX), "held: the next loop too");
        assert!(!held.is_over(9));
    }

    #[test]
    fn pressed_with_no_tick_left_it_starts_the_next_loop_on_its_last_stretch() {
        let held = HeldStutter::new(Stutter::Beat, at(0, 4 * TICK - 1, None));
        assert_eq!((held.from, held.source), (Place::new(1, 0), 3 * TICK));
        assert_eq!(held.ticks_in(0), None);
    }

    #[test]
    fn let_go_it_stops_on_the_next_tick_of_its_grid() {
        let mut held = HeldStutter::new(Stutter::Quarter, at(0, 10, Some(TICK / 4)));
        assert!(held.let_go(at(1, 30, Some(2 * TICK / 4))));
        assert_eq!((held.ticks_in(0), held.ticks_in(1)), (Some(TICK / 4..u32::MAX), Some(0..TICK / 2)));
        assert_eq!(held.ticks_in(2), None);
        assert!(!held.is_over(1) && held.is_over(2));
    }

    #[test]
    fn let_go_before_its_first_tick_it_is_never_heard() {
        let mut held = HeldStutter::new(Stutter::Beat, at(0, 10, Some(TICK)));
        assert!(!held.let_go(at(0, 20, Some(TICK))));
        assert_eq!(held.ticks_in(0), None);
    }

    #[test]
    fn a_click_plays_its_stutter_to_the_start_of_the_loop() {
        let mut held = HeldStutter::new(Stutter::Eighth, at(1, 2 * TICK, Some(2 * TICK + TICK / 8)));
        assert!(held.stop_at_loop_start());
        assert_eq!(held.ticks_in(0), None);
        assert_eq!(held.ticks_in(1), Some(2 * TICK + TICK / 8..u32::MAX));
        assert_eq!(held.ticks_in(2), None, "the loop after starts the pattern anew");
        assert!(!held.is_over(1) && held.is_over(3));
        assert_eq!(held.light(Some(Place::new(0, 4 * TICK - 1))), TriggerLight::Armed, "it waits for the next loop");
        assert_eq!(held.light(Some(Place::new(1, 2 * TICK + TICK / 8))), TriggerLight::Heard);
    }

    #[test]
    fn a_click_lights_armed_then_heard_to_the_start_of_the_loop() {
        let mut held = HeldStutter::new(Stutter::Quarter, at(0, 10, Some(TICK / 4)));
        held.stop_at_loop_start();
        assert_eq!(held.light(Some(Place::new(0, 10))), TriggerLight::Armed, "before its first tick");
        assert_eq!(held.light(Some(Place::new(0, TICK / 4))), TriggerLight::Heard);
        assert_eq!(held.light(Some(Place::new(0, 4 * TICK - 1))), TriggerLight::Heard, "to the loop's end");
        assert_eq!(held.light(Some(Place::new(1, 0))), TriggerLight::Off);
    }

    #[test]
    fn it_lights_armed_while_held_before_its_ticks_and_heard_over_them() {
        let mut held = HeldStutter::new(Stutter::Beat, at(0, 10, Some(TICK)));
        assert_eq!(held.light(Some(Place::new(0, 50))), TriggerLight::Armed);
        assert_eq!(held.light(Some(Place::new(0, TICK))), TriggerLight::Heard);
        held.let_go(at(0, TICK + 5, Some(2 * TICK)));
        assert_eq!(held.light(Some(Place::new(0, 2 * TICK - 1))), TriggerLight::Heard, "to the tick it stops on");
        assert_eq!(held.light(Some(Place::new(0, 2 * TICK))), TriggerLight::Off);
    }
}
