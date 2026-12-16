//! A random line for a track (`randomizeTrack`, the editor's RANDOMIZE):
//! no style, no auto mode, the `random` table of `generators.json`.

use ordrumbox_core::json::Value;
use ordrumbox_core::{Note, Rng, Track};

use super::table;

/// A random track: a share of the steps, at random pitches and velocities,
/// as the `random` table of `generators.json` sets them (15–35 % of the
/// steps, ±6, 0.5–1), the track looping over its length.
#[expect(clippy::expect_used, reason = "the built-in table holds these numbers (tested)")]
pub fn random_track(track: &mut Track, rng: &mut Rng) {
    let config = table("random");
    let get = |key: &str| config.get(key).and_then(Value::as_f64).expect("generators.json: random holds its numbers");
    track.notes.clear();
    let steps_per_beat = track.steps_per_beat();
    let total = track.whole_loop_steps();
    track.loop_steps = Some(total);
    let count =
        ((f64::from(total) * (get("densityMin") + rng.next_f64() * get("densitySpread"))).floor() as i32).max(1);
    let mut used: Vec<i32> = Vec::new();
    for _ in 0..count.min(total) {
        let step = loop {
            let step = (rng.next_f64() * f64::from(total)).floor() as i32;
            if !used.contains(&step) {
                break step;
            }
        };
        used.push(step);
        let pitch = (rng.next_f64() * get("pitchRange")).floor() + get("pitchMin");
        let velocity = get("velocityMin") + rng.next_f64() * get("velocitySpread");
        track.notes.push(Note {
            beat: step / steps_per_beat,
            step: step % steps_per_beat,
            pitch,
            velocity,
            ..Note::default()
        });
    }
}
