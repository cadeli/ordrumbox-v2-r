//! Grid arithmetic: steps, beats and ticks.
//!
//! A beat is [`TICK`] ticks whatever the grid; a track divides its beat into
//! `stepsPerBeat` steps, so a step is `TICK / stepsPerBeat` ticks, rounded per
//! step position. 96 is divided by every usual grid, triplets included (1, 2,
//! 3, 4, 6, 8, 12, 16, 24, 32): only odd grids such as 5 or 7 round.

/// Ticks per **beat** (not per step): 32 would round triplets. MIDI files
/// are written at the same 96 PPQN.
pub const TICK: u32 = 96;
/// Beats in one 4/4 measure.
pub const BEATS_PER_MEASURE: u32 = 4;
/// Transport ticks in one measure.
pub const MEASURE_TICKS: u32 = TICK * BEATS_PER_MEASURE;
/// Beats of a new pattern or track: one measure of 4/4.
pub const DEFAULT_BEAT_COUNT: i32 = 4;
/// Beats of the longest pattern or track an edit makes.
pub const MAX_BEAT_COUNT: i32 = 64;
/// Loops of a pattern an export (WAV, MIDI) holds at most.
pub const MAX_LOOP_COUNT: u32 = 64;
/// Beats of the longest pattern or track a file may hold (an edit stops well
/// before): what plays a pattern works in memory with its length.
pub const MAX_LOADED_BEAT_COUNT: i32 = 1024;
/// Steps a beat of a file may be divided into: every tick of it.
pub const MAX_LOADED_STEPS_PER_BEAT: i32 = TICK as i32;
/// Steps of the longest track a file may hold.
pub const MAX_LOADED_STEP_COUNT: i32 = MAX_LOADED_BEAT_COUNT * MAX_LOADED_STEPS_PER_BEAT;

/// Ticks in `beat_count` beats.
#[must_use]
pub fn beat_ticks(beat_count: i32) -> i64 {
    i64::from(TICK) * i64::from(beat_count)
}

/// Absolute step of a note in its track: `beat * stepsPerBeat + beatStep`.
#[must_use]
pub fn absolute_step(beat: i32, beat_step: i32, steps_per_beat: i32) -> i64 {
    i64::from(beat) * i64::from(steps_per_beat) + i64::from(beat_step)
}

/// `(beat, beatStep)` of an absolute step: the beat is floored and the step
/// is in `0..steps_per_beat`, so `beat * steps_per_beat + beatStep` gives
/// `step` back, before the first beat too. `steps_per_beat > 0`.
#[must_use]
pub fn step_to_beat(step: i64, steps_per_beat: i32) -> (i64, i64) {
    let steps_per_beat = i64::from(steps_per_beat);
    (step.div_euclid(steps_per_beat), step.rem_euclid(steps_per_beat))
}

/// The beat absolute step `step` is in, floored as [`step_to_beat`] does,
/// held to the `i32` a view counts beats in.
#[must_use]
pub fn beat_of_step(step: i64, steps_per_beat: i32) -> i32 {
    let (beat, _) = step_to_beat(step, steps_per_beat);
    i32::try_from(beat).unwrap_or(if beat < 0 { i32::MIN } else { i32::MAX })
}

/// The step `tick` falls in, on a grid of `steps_per_beat` steps per beat:
/// floored, before the first beat too. `steps_per_beat > 0`.
#[must_use]
pub fn tick_to_step(tick: i64, steps_per_beat: i32) -> i64 {
    (tick * i64::from(steps_per_beat)).div_euclid(i64::from(TICK))
}

/// Place of `beat_step` in its beat, in percent, rounded: the `stepPercent`
/// of a note. A grid below one step per beat (a damaged file) counts as one.
#[must_use]
pub fn step_percent(beat_step: i32, steps_per_beat: i32) -> f64 {
    (f64::from(beat_step) * 100.0 / f64::from(steps_per_beat.max(1))).round()
}

/// Tick of an absolute step: `beat * TICK + round(beatStep * TICK / stepsPerBeat)`.
#[must_use]
pub fn step_to_tick(step: i64, steps_per_beat: i32) -> i64 {
    let (beat, beat_step) = step_to_beat(step, steps_per_beat);
    beat * i64::from(TICK) + position_to_tick(beat_step as f64, steps_per_beat)
}

/// Tick nearest a position counted in steps, which may fall between steps (a
/// repeat at a fraction of a step). For a whole step `>= 0` it is
/// [`step_to_tick`].
#[must_use]
pub fn position_to_tick(steps: f64, steps_per_beat: i32) -> i64 {
    (steps * f64::from(TICK) / f64::from(steps_per_beat)).round() as i64
}

/// Absolute steps where a note written at `step` of a track of
/// `steps_per_beat` that loops every `loop_steps` plays in a pass of
/// `pattern_ticks`: none past the pass end ([`crate::Track::played_steps`]).
pub(crate) fn steps_in_pass(step: i64, loop_steps: i64, steps_per_beat: i32, pattern_ticks: i64) -> Vec<i64> {
    if step_to_tick(step, steps_per_beat) >= pattern_ticks {
        return Vec::new();
    }
    loop_occurrences(step, loop_steps, steps_per_beat, pattern_ticks)
}

/// Absolute steps where a note at `step` sounds: repeated every loop when it
/// sits inside the loop, once otherwise. Each one is turned into a tick from
/// its own step, so a loop of a fractional tick length (4 steps at 5 a beat,
/// 76.8 ticks) does not drift.
fn loop_occurrences(step: i64, loop_steps: i64, steps_per_beat: i32, pattern_ticks: i64) -> Vec<i64> {
    let tick = |step: i64| step_to_tick(step, steps_per_beat);
    if step >= loop_steps || loop_steps <= 0 || tick(loop_steps) >= pattern_ticks {
        return vec![step];
    }
    (0..).map(|i| step + i * loop_steps).take_while(|&s| tick(s) < pattern_ticks).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_to_tick_rounds_per_step() {
        assert_eq!(step_to_tick(0, 4), 0);
        assert_eq!(step_to_tick(5, 4), 120);
        assert_eq!(step_to_tick(1, 5), 19); // 19.2
        assert_eq!(step_to_tick(3, 5), 58); // 57.6
        assert_eq!(step_to_tick(7, 5), 134); // 96 + 38.4
    }

    #[test]
    fn a_step_before_the_first_beat_gives_its_beat_and_step_back() {
        assert_eq!(step_to_beat(-1, 4), (-1, 3));
        assert_eq!(step_to_beat(-4, 4), (-1, 0));
        assert_eq!(step_to_tick(-1, 4), -24);
        for step in -9..9 {
            let (beat, beat_step) = step_to_beat(step, 4);
            assert_eq!(beat * 4 + beat_step, step);
        }
    }

    #[test]
    fn a_tick_falls_in_the_step_under_it_and_a_step_in_its_beat() {
        assert_eq!((tick_to_step(0, 4), tick_to_step(23, 4), tick_to_step(24, 4), tick_to_step(-1, 4)), (0, 0, 1, -1));
        assert_eq!((beat_of_step(7, 4), beat_of_step(8, 4), beat_of_step(-1, 4)), (1, 2, -1));
    }

    #[test]
    fn step_percent_rounds_and_floors_the_grid() {
        assert_eq!(step_percent(1, 3), 33.0);
        assert_eq!(step_percent(2, 4), 50.0);
        assert_eq!(step_percent(2, 0), 200.0);
    }

    #[test]
    fn the_usual_grids_fall_on_whole_ticks() {
        for steps_per_beat in [1, 2, 3, 4, 6, 8, 12, 16, 24, 32] {
            assert_eq!(TICK % steps_per_beat, 0, "{steps_per_beat} steps a beat");
        }
        assert_eq!(step_to_tick(1, 3), 32);
        assert_eq!(step_to_tick(4, 6), 64);
    }
}
