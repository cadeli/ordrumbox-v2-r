//! The energy of a song's clip: how much harder or softer than written its
//! pattern plays there. The pattern keeps its notes; [`shape_hits`] changes
//! what a repetition of it plays, the same way every time (nothing is drawn).

use std::collections::BTreeMap;

use crate::drum_taxonomy::{InstrumentFamily, instrument_family};
use crate::hit::{Hit, Hits};
use crate::pattern_engine::pattern_ticks;
use crate::steps::{TICK, absolute_step, step_to_tick};
use crate::{Pattern, Track};

/// The most a clip's energy goes from 0 (its pattern as written), either way.
pub const ENERGY_MAX: f64 = 100.0;

/// What the velocities keep of themselves at the calmest.
const CALM_VELOCITY: f64 = 0.5;
/// How far to the loudest the velocities go at the most intense.
const INTENSE_VELOCITY: f64 = 0.6;
/// What a hit halfway between two beats counts for over one elsewhere off
/// the beat, as velocity: it goes later.
const HALF_BEAT_WEIGHT: f64 = 0.2;
/// The velocity of a hit added, as a share of its track's mean.
const LIGHT_VELOCITY: f64 = 0.45;
/// The steps a beat is cut in to add hits: sixteenths, on a finer track too.
const LIGHT_STEPS_PER_BEAT: i32 = 4;
/// The families that get hits added, one track each (the busiest), and the
/// share of the free places beside their hits that the most intense fills.
const LIGHT_SHARES: [(InstrumentFamily, f64); 3] =
    [(InstrumentFamily::Hat, 1.0), (InstrumentFamily::Snare, 0.4), (InstrumentFamily::Perc, 0.5)];
/// The hits a beat under which a track is an accent (a crash), given no light hits.
const ACCENTS_PER_BEAT: f64 = 0.25;

/// What [`written_energy`] counts for the busiest pattern: a dozen loud tracks.
const BUSIEST: f64 = 8.0;

/// How intense `pattern` is as written, 0 to 1: how often its tracks play and
/// how loud, a chord counting once and a track twice as busy for less than twice.
#[must_use]
pub fn written_energy(pattern: &Pattern) -> f64 {
    let ticks = pattern_ticks(pattern);
    let beats = ticks as f64 / f64::from(TICK);
    let heard = pattern.tracks.iter().enumerate().filter(|&(t, _)| !pattern.is_track_silent(t));
    let total: f64 = heard.map(|(_, track)| (onset_velocities(track, ticks) / beats).sqrt()).sum();
    // Squared, so that a verse and a chorus, both busy, stand apart.
    (total / BUSIEST).min(1.0).powi(2)
}

/// The velocities of the steps `track` plays in a pass of `ticks`, added up:
/// the loudest note of each.
fn onset_velocities(track: &Track, ticks: i64) -> f64 {
    let mut onsets: BTreeMap<i64, f64> = BTreeMap::new();
    for note in &track.notes {
        for step in track.played_steps(absolute_step(note.beat, note.step, track.steps_per_beat()), ticks) {
            let loudest = onsets.entry(step).or_default();
            *loudest = loudest.max(note.velocity);
        }
    }
    onsets.values().sum()
}

/// `hits`, a pass of `pattern`, played at `energy`: under 0 softer, its drums
/// losing their hits off the beat, the weakest first; over 0 louder, with
/// light hits beside those of its hats, snare and percussion. 0 leaves them.
pub fn shape_hits(hits: &mut Hits, pattern: &Pattern, energy: f64) {
    let amount = (energy / ENERGY_MAX).clamp(-1.0, 1.0);
    if amount < 0.0 {
        calm(hits, pattern, -amount);
    } else if amount > 0.0 {
        intensify(hits, pattern, amount);
    }
}

/// How far `hit` is past its beat, in ticks.
const fn past_beat(hit: &Hit) -> u32 {
    hit.grid_tick % TICK
}

fn calm(hits: &mut Hits, pattern: &Pattern, amount: f64) {
    for (t, _) in pattern.tracks.iter().enumerate().filter(|(_, track)| instrument_family(&track.name).is_drum()) {
        drop_weakest(hits, t, amount);
    }
    for hit in hits.values_mut().flatten() {
        hit.velocity *= 1.0 - (1.0 - CALM_VELOCITY) * amount;
    }
}

/// The share `amount` of the hits of track `t` off the beat taken out: the
/// softest first, of equal ones those the furthest past their beat.
fn drop_weakest(hits: &mut Hits, t: usize, amount: f64) {
    let strength = |hit: &Hit| hit.velocity + if past_beat(hit) == TICK / 2 { HALF_BEAT_WEIGHT } else { 0.0 };
    // Each with its place: its tick, and its index there.
    let mut weakest: Vec<(f64, u32, (u32, usize))> = hits
        .iter()
        .flat_map(|(&tick, at)| at.iter().enumerate().map(move |(index, hit)| ((tick, index), hit)))
        .filter(|(_, hit)| hit.track == t && past_beat(hit) != 0)
        .map(|(place, hit)| (strength(hit), past_beat(hit), place))
        .collect();
    weakest.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
    let count = (weakest.len() as f64 * amount).round() as usize;
    let mut dropped: Vec<(u32, usize)> = weakest[..count].iter().map(|&(_, _, place)| place).collect();
    // The last of a tick first: the indexes of the others hold.
    dropped.sort_unstable_by(|a, b| b.cmp(a));
    for (tick, index) in dropped {
        if let Some(at) = hits.get_mut(&tick) {
            at.remove(index);
        }
    }
    hits.retain(|_, at| !at.is_empty());
}

fn intensify(hits: &mut Hits, pattern: &Pattern, amount: f64) {
    for hit in hits.values_mut().flatten() {
        hit.velocity += (1.0 - hit.velocity).max(0.0) * INTENSE_VELOCITY * amount;
    }
    for (family, share) in LIGHT_SHARES {
        if let Some(t) = busiest_track(hits, pattern, family) {
            add_light_hits(hits, pattern, t, share * amount);
        }
    }
}

/// The hits of track `t`, by their place on the grid (the first of each).
fn hits_of_track(hits: &Hits, t: usize) -> BTreeMap<u32, Hit> {
    let mut by_place = BTreeMap::new();
    for hit in hits.values().flatten().filter(|hit| hit.track == t) {
        by_place.entry(hit.grid_tick).or_insert_with(|| hit.clone());
    }
    by_place
}

/// The track of `family` that plays the most in `hits`, unless it only plays accents.
fn busiest_track(hits: &Hits, pattern: &Pattern, family: InstrumentFamily) -> Option<usize> {
    let beats = pattern_ticks(pattern) as f64 / f64::from(TICK);
    let of_family = pattern.tracks.iter().enumerate();
    of_family
        .filter(|&(t, track)| !pattern.is_track_silent(t) && instrument_family(&track.name) == family)
        .map(|(t, _)| (hits_of_track(hits, t).len(), t))
        .filter(|&(count, _)| count as f64 > ACCENTS_PER_BEAT * beats)
        .max_by_key(|&(count, t)| (count, std::cmp::Reverse(t)))
        .map(|(_, t)| t)
}

/// Light hits of track `t` on the share `share` of its free steps next to one
/// it plays, spread over the pattern; none where a track of its choke group
/// sounds, which they would cut.
fn add_light_hits(hits: &mut Hits, pattern: &Pattern, t: usize, share: f64) {
    let track = &pattern.tracks[t];
    let played = hits_of_track(hits, t);
    if played.is_empty() {
        return;
    }
    let velocity = LIGHT_VELOCITY * played.values().map(|hit| hit.velocity).sum::<f64>() / played.len() as f64;
    let choked = choked_places(hits, pattern, t);
    let steps_per_beat = track.steps_per_beat();
    let stride = i64::from((steps_per_beat / LIGHT_STEPS_PER_BEAT).max(1));
    let place = |step: i64| u32::try_from(step_to_tick(step, steps_per_beat)).ok();
    let hit_at = |step: i64| place(step).and_then(|tick| played.get(&tick));
    let is_choked = |step: i64| place(step).is_some_and(|tick| choked.contains(&tick));
    let ticks = pattern_ticks(pattern);
    let free: Vec<(i64, &Hit)> = (0..)
        .map(|k: i64| k * stride)
        .take_while(|&step| step_to_tick(step, steps_per_beat) < ticks)
        .filter(|&step| hit_at(step).is_none() && !is_choked(step) && !is_choked(step - stride))
        .filter_map(|step| Some((step, hit_at(step - stride).or_else(|| hit_at(step + stride))?)))
        .collect();
    let count = (free.len() as f64 * share.min(1.0)).round() as usize;
    for (i, &(step, beside)) in free.iter().enumerate() {
        // Of `n` places, the `i`th is one of the `count` spread evenly over them.
        let (Some(tick), true) = (place(step), i * count / free.len() != (i + 1) * count / free.len()) else {
            continue;
        };
        let in_beat = step.rem_euclid(i64::from(steps_per_beat));
        let light = Hit {
            source: None,
            is_repeat: false,
            // Within the beats and the steps of a pattern, an i32.
            beat: (step / i64::from(steps_per_beat)) as i32,
            step: in_beat as i32,
            grid_tick: tick,
            velocity,
            ..beside.clone()
        };
        hits.entry(tick).or_default().push(light);
    }
}

/// Where the tracks of the choke group of track `t`, itself aside, play.
fn choked_places(hits: &Hits, pattern: &Pattern, t: usize) -> Vec<u32> {
    let Some(group) = pattern.tracks[t].choke() else { return Vec::new() };
    let is_other = |hit: &&Hit| {
        hit.track != t
            && !pattern.is_track_silent(hit.track)
            && pattern.tracks.get(hit.track).is_some_and(|track| track.choke() == Some(group))
    };
    hits.values().flatten().filter(is_other).map(|hit| hit.grid_tick).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Library, Rng, Scales, expand_hits};

    #[test]
    fn the_tracks_that_count_are_those_heard() {
        let (mut muted, mut soloed) = (pattern(), pattern());
        muted.tracks[1].mute = true;
        soloed.tracks[1].solo = true;
        let hits = |pattern: &Pattern| {
            let mut hits = expand_hits(pattern, 0, &mut Rng::new(1), &Scales::default());
            shape_hits(&mut hits, pattern, ENERGY_MAX);
            hits_of_track(&hits, 1).len()
        };
        assert_eq!(hits(&muted), 8, "no light hit on a hat not heard");
        assert!(hits(&soloed) > 8);
        let both = {
            let mut both = soloed.clone();
            both.tracks[1].mute = true;
            both
        };
        assert_eq!((hits(&both), written_energy(&both)), (hits(&soloed), written_energy(&soloed)), "its solo wins");
    }

    /// Four beats: a kick on each and one off it, eighth-note hats, a snare on 2 and 4, a bass line.
    fn pattern() -> Pattern {
        let hats: Vec<String> = (0..4).flat_map(|b| [0, 2].map(|s| format!(r#"{{"beat":{b},"step":{s}}}"#))).collect();
        let json = format!(
            r#"{{"patterns":[{{"beatCount":4,"tracks":[
            {{"name":"KICK","beatCount":4,"notes":[{{"beat":0}},{{"beat":1}},{{"beat":2}},{{"beat":3}},{{"beat":3,"step":3}}]}},
            {{"name":"CHH","beatCount":4,"notes":[{}]}},
            {{"name":"SNARE","beatCount":4,"notes":[{{"beat":1}},{{"beat":3}}]}},
            {{"name":"BASS","beatCount":4,"notes":[{{"beat":0,"step":1}},{{"beat":2,"step":3}}]}}]}}]}}"#,
            hats.join(",")
        );
        Library::parse(&json).unwrap().0.patterns.remove(0)
    }

    fn shaped(pattern: &Pattern, energy: f64) -> Hits {
        let mut hits = expand_hits(pattern, 0, &mut Rng::new(1), &Scales::default());
        shape_hits(&mut hits, pattern, energy);
        hits
    }

    /// The steps (sixteenths) track `t` plays.
    fn steps(hits: &Hits, t: usize) -> Vec<u32> {
        hits.iter().flat_map(|(tick, at)| at.iter().filter(|h| h.track == t).map(move |_| tick * 4 / TICK)).collect()
    }

    fn mean_velocity(hits: &Hits, t: usize) -> f64 {
        let of_track: Vec<f64> = hits.values().flatten().filter(|h| h.track == t).map(|h| h.velocity).collect();
        of_track.iter().sum::<f64>() / of_track.len() as f64
    }

    #[test]
    fn no_energy_leaves_the_hits_as_written() {
        let pattern = pattern();
        assert_eq!(shaped(&pattern, 0.0), expand_hits(&pattern, 0, &mut Rng::new(1), &Scales::default()));
    }

    #[test]
    fn a_calm_clip_is_softer_and_loses_the_drums_off_the_beat() {
        let pattern = pattern();
        let (written, calmest) = (shaped(&pattern, 0.0), shaped(&pattern, -ENERGY_MAX));
        assert_eq!(steps(&calmest, 0), [0, 4, 8, 12], "the kicks on the beats stay");
        assert_eq!(steps(&calmest, 1), [0, 4, 8, 12]);
        assert_eq!(steps(&calmest, 3), steps(&written, 3), "a line keeps its notes");
        assert!((mean_velocity(&calmest, 3) - mean_velocity(&written, 3) * CALM_VELOCITY).abs() < 1e-12);
        assert_eq!(steps(&shaped(&pattern, -50.0), 1).len(), 6, "half of the four off the beat");
    }

    #[test]
    fn an_intense_clip_is_louder_with_light_hits_beside_the_written_ones() {
        let pattern = pattern();
        let (written, most) = (shaped(&pattern, 0.0), shaped(&pattern, ENERGY_MAX));
        assert_eq!(steps(&most, 0), steps(&written, 0), "no kick added");
        assert_eq!(steps(&most, 1), (0..16).collect::<Vec<_>>(), "sixteenths");
        assert!(steps(&most, 2).len() > 2);
        assert_eq!(steps(&most, 3), steps(&written, 3));
        assert!(mean_velocity(&most, 0) > mean_velocity(&written, 0));
        let light: Vec<&Hit> = most.values().flatten().filter(|h| h.source.is_none()).collect();
        assert!(light.iter().all(|h| h.velocity < mean_velocity(&written, 1)));
        let place = |h: &Hit| (h.beat * 4 + h.step) as u32 * TICK / 4;
        assert!(light.iter().all(|h| place(h) == h.grid_tick), "each on the beat and the step it plays on");
        let half = shaped(&pattern, 50.0);
        assert_eq!(steps(&half, 1), [0, 2, 3, 4, 6, 7, 8, 10, 11, 12, 14, 15], "spread over the pattern");
        assert!(most.values().flatten().all(|h| (0.0..=1.0).contains(&h.velocity)));
    }

    #[test]
    fn a_light_hat_leaves_an_open_one_sounding() {
        let json = r#"{"patterns":[{"beatCount":1,"tracks":[
            {"name":"CHH","beatCount":1,"notes":[{"beat":0}]},
            {"name":"OHH","beatCount":1,"notes":[{"beat":0,"step":2}]}]}]}"#;
        let pattern = Library::parse(json).unwrap().0.patterns.remove(0);
        let added = steps(&shaped(&pattern, ENERGY_MAX), 0);
        assert!(added.contains(&1) && !added.contains(&2) && !added.contains(&3), "{added:?}");
    }

    #[test]
    fn a_busier_louder_pattern_has_more_energy_as_written() {
        let full = pattern();
        let mut soft = full.clone();
        soft.tracks.iter_mut().flat_map(|t| &mut t.notes).for_each(|n| n.velocity *= 0.5);
        let mut sparse = full.clone();
        sparse.tracks.truncate(1);
        let empty = Pattern { tracks: Vec::new(), ..full.clone() };
        let energies = [&empty, &sparse, &full].map(written_energy);
        assert!(energies.is_sorted() && energies[0] == 0.0 && energies[2] <= 1.0, "{energies:?}");
        assert!(written_energy(&soft) < energies[2]);
    }

    #[test]
    fn the_softer_of_two_hits_of_a_step_goes_first() {
        let json = r#"{"patterns":[{"beatCount":1,"tracks":[{"name":"SNARE","notes":[
            {"step":1,"velocity":0.9},{"step":1,"velocity":0.2}]}]}]}"#;
        let pattern = Library::parse(json).unwrap().0.patterns.remove(0);
        let left: Vec<Hit> = shaped(&pattern, -50.0).into_values().flatten().collect();
        assert_eq!(left.len(), 1);
        assert!(left[0].velocity > 0.5, "the loud one stays: {}", left[0].velocity);
    }
}
