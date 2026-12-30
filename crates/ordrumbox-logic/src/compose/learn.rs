//! Styles learned from the library: the patterns tagged with a style's name
//! (or with any other tag) tell how often each drum part plays each step of
//! the measure.
//!
//! A tag of a written style blends into it, in proportion to the measures
//! seen (`LEARNING_MEASURES` of them count as much as the written profile); a
//! tag of no style becomes a style of its own. Fewer than `MIN_MEASURES`
//! measures teach nothing.

use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::names::normalize_name;
use ordrumbox_core::num::non_negative;
use ordrumbox_core::tags;
use ordrumbox_core::track::{DEFAULT_STEPS_PER_BEAT, MAX_STEPS_PER_BEAT};
use ordrumbox_core::{Groove, Pattern, Style, StylePart, Styles, Track};

/// Measures a learned style needs at least.
pub const MIN_MEASURES: usize = 4;
/// Measures after which the learned weights count as much as the written ones.
const LEARNING_MEASURES: f64 = 8.0;
/// A step played in this share of the measures is required.
const REQUIRED_SHARE: f64 = 0.9;
/// Below this velocity a hit counts as a ghost note.
const GHOST_VELOCITY: f64 = 0.5;
/// The weight of a step a written part gives none: even odds.
const NEUTRAL_WEIGHT: f64 = 0.5;
/// From this share of the measures seen on, the library outweighs the
/// written part: its required steps replace the written ones.
const OUTWEIGHING_SHARE: f64 = 0.5;

/// What the tracks of one part taught.
#[derive(Debug, Clone, Default)]
struct PartStats {
    /// Measures in which each step was played.
    counts: Vec<usize>,
    /// Hits of each measure seen.
    per_measure: Vec<usize>,
    hits: usize,
    ghosts: usize,
}

impl PartStats {
    /// The measures seen.
    fn measures(&self) -> usize {
        self.per_measure.len()
    }

    /// The share of the measures each step was played in (0–1).
    fn weights(&self) -> Vec<f64> {
        let m = self.measures().max(1) as f64;
        self.counts.iter().map(|&c| (c as f64 / m).min(1.0)).collect()
    }

    /// The median hits a measure.
    fn median_hits(&self) -> f64 {
        let mut hits = self.per_measure.clone();
        hits.sort_unstable();
        hits.get(hits.len() / 2).map_or(0.0, |&h| h as f64)
    }

    /// The part this teaches alone (the forbidden steps those never played).
    fn part(&self) -> StylePart {
        let weights = self.weights();
        let required = steps_where(&weights, |w| w >= REQUIRED_SHARE);
        StylePart {
            forbidden: steps_where(&weights, |w| w == 0.0),
            accents: required.clone(),
            required,
            weights,
            hits_per_measure: self.median_hits(),
            ghost: if self.hits == 0 { 0.0 } else { self.ghosts as f64 / self.hits as f64 },
            ..StylePart::default()
        }
    }
}

/// The steps whose weight passes `test`.
fn steps_where(weights: &[f64], test: impl Fn(f64) -> bool) -> Vec<usize> {
    weights.iter().enumerate().filter(|(_, w)| test(**w)).map(|(i, _)| i).collect()
}

/// Read the drum tracks of `patterns` on a grid of `steps_per_beat` and
/// measures of `beat_count` beats; parts by track name.
fn stats(patterns: &[&Pattern], steps_per_beat: usize, beat_count: usize) -> Vec<(String, PartStats)> {
    let measure = steps_per_beat * beat_count;
    let mut parts: Vec<(String, PartStats)> = Vec::new();
    for track in drum_tracks(patterns) {
        let track_steps_per_beat = non_negative(track.steps_per_beat());
        let measures = non_negative(track.beat_count()) / beat_count;
        if measures == 0 {
            continue;
        }
        let name = normalize_name(&track.name);
        let index = match parts.iter().position(|(n, _)| *n == name) {
            Some(i) => i,
            None => {
                parts.push((name, PartStats { counts: vec![0; measure], ..PartStats::default() }));
                parts.len() - 1
            }
        };
        let stats = &mut parts[index].1;
        let mut played = vec![vec![false; measure]; measures];
        for note in &track.notes {
            let at = non_negative(note.beat) * track_steps_per_beat + non_negative(note.step);
            // On the learning grid, or not counted (a ternary hit on a binary grid).
            if !(at * steps_per_beat).is_multiple_of(track_steps_per_beat) {
                continue;
            }
            let reference = at * steps_per_beat / track_steps_per_beat;
            let m = reference / measure;
            if m < measures && !played[m][reference % measure] {
                played[m][reference % measure] = true;
                stats.hits += 1;
                stats.ghosts += usize::from(note.velocity < GHOST_VELOCITY);
            }
        }
        for measure_played in played {
            for (s, &p) in measure_played.iter().enumerate() {
                stats.counts[s] += usize::from(p);
            }
            stats.per_measure.push(measure_played.iter().filter(|&&p| p).count());
        }
    }
    parts
}

/// The usual value: the most frequent grid of the drum tracks.
fn usual_steps_per_beat(patterns: &[&Pattern]) -> i32 {
    let mut counts = [0usize; MAX_STEPS_PER_BEAT as usize + 1];
    for track in drum_tracks(patterns) {
        counts[track.steps_per_beat().min(MAX_STEPS_PER_BEAT) as usize] += 1;
    }
    (1..=MAX_STEPS_PER_BEAT)
        .max_by_key(|&s| (counts[s as usize], s == DEFAULT_STEPS_PER_BEAT))
        .unwrap_or(DEFAULT_STEPS_PER_BEAT)
}

/// The swing the drum tracks of `patterns` play (their own groove, or
/// their pattern's), `None` without one: the mean amount of the grooves
/// that are a swing (any other groove, a laid back one say, counts as
/// none), and the grid of the first one swung (1, straight, when none is).
fn learned_swing(patterns: &[&Pattern]) -> Option<(f64, i32)> {
    let grooves: Vec<(&Groove, f64)> =
        patterns.iter().flat_map(|p| drum_tracks_of(p).map(|t| p.groove_of(t))).collect();
    if grooves.is_empty() {
        return None;
    }
    let swing_of = |(groove, _): &(&Groove, f64)| groove.swing_resolution().filter(|resolution| *resolution > 1);
    let amount = grooves.iter().map(|g| if swing_of(g).is_some() { g.1 } else { 0.0 }).sum::<f64>();
    Some((amount / grooves.len() as f64, grooves.iter().find_map(swing_of).unwrap_or(1)))
}

/// The drum tracks of `patterns`.
fn drum_tracks<'a>(patterns: &'a [&Pattern]) -> impl Iterator<Item = &'a Track> {
    patterns.iter().flat_map(|p| drum_tracks_of(p))
}

/// The drum tracks of `pattern`.
fn drum_tracks_of(pattern: &Pattern) -> impl Iterator<Item = &Track> {
    pattern.tracks.iter().filter(|t| instrument_family(&t.name).is_drum())
}

/// Order of the parts in a learned style's track list: kick, snare, the others.
fn rank(name: &str) -> u8 {
    match instrument_family(name) {
        InstrumentFamily::Kick => 0,
        InstrumentFamily::Snare => 1,
        InstrumentFamily::Clap => 2,
        InstrumentFamily::Hat => 3,
        _ => 4,
    }
}

/// The style tag `tag` names: a written style's name (through the aliases),
/// else the tag itself, trimmed and in lower case.
fn style_of_tag(written: &Styles, tag: &str) -> String {
    let tag = tag.trim().to_lowercase();
    written.get(&tag).map_or(tag, |s| s.name.clone())
}

/// `written` with the library's lessons: each style tag of `patterns` (its
/// style through the aliases) blended into its written style, or a style of
/// its own. A feature tag (a bass, chords: [`tags::is_feature`]) is no style.
pub fn learn(written: &Styles, patterns: &[Pattern]) -> Styles {
    let mut learned = written.clone();
    let mut tags: Vec<String> = Vec::new();
    for tag in patterns.iter().flat_map(|p| &p.tags).filter(|tag| !tags::is_feature(tag)) {
        let name = style_of_tag(written, tag);
        if !name.is_empty() && !tags.contains(&name) {
            tags.push(name);
        }
    }
    for name in tags {
        let tagged: Vec<&Pattern> =
            patterns.iter().filter(|p| p.tags.iter().any(|t| style_of_tag(written, t) == name)).collect();
        match learned.list.iter_mut().find(|s| s.name == name) {
            Some(style) => blend(style, &tagged),
            None => {
                if let Some(style) = new_style(&name, &tagged) {
                    learned.list.push(style);
                }
            }
        }
    }
    learned
}

/// A style learned from `patterns` alone, if they hold enough measures.
fn new_style(name: &str, patterns: &[&Pattern]) -> Option<Style> {
    let steps_per_beat = usual_steps_per_beat(patterns);
    let mut style = Style::neutral(name);
    style.steps_per_beat = steps_per_beat;
    let parts = stats(patterns, non_negative(steps_per_beat), non_negative(style.beat_count));
    let measures = parts.iter().map(|(_, s)| s.measures()).max().unwrap_or(0);
    if measures < MIN_MEASURES {
        return None;
    }
    let mut parts: Vec<(String, StylePart)> = parts.into_iter().map(|(n, s)| (n, s.part())).collect();
    parts.sort_by_key(|(n, _)| rank(n));
    style.tracks = parts.iter().map(|(n, _)| n.clone()).collect();
    if patterns.iter().flat_map(|p| &p.tracks).any(|t| instrument_family(&t.name) == InstrumentFamily::Bass) {
        style.tracks.push("BASS".to_owned());
    }
    style.parts = parts;
    if let Some((amount, resolution)) = learned_swing(patterns) {
        style.swing_amount = amount;
        style.swing_resolution = resolution;
    }
    style.fill.part = style.parts.iter().find(|(n, _)| rank(n) == 1).map_or(style.fill.part, |(n, _)| n.clone());
    style.learned = Some((patterns.len(), measures));
    Some(style)
}

/// `style` with what `patterns` teach on its own grid: the weights and hits
/// of each part moved toward the library's by the share of the measures seen.
fn blend(style: &mut Style, patterns: &[&Pattern]) {
    let parts = stats(patterns, non_negative(style.steps_per_beat.max(1)), non_negative(style.beat_count.max(1)));
    let measures = parts.iter().map(|(_, s)| s.measures()).max().unwrap_or(0);
    if measures < MIN_MEASURES {
        return;
    }
    for (name, stats) in parts {
        let lesson = stats.part();
        let share = stats.measures() as f64 / (stats.measures() as f64 + LEARNING_MEASURES);
        match style.parts.iter_mut().find(|(n, _)| *n == name) {
            Some((_, part)) => {
                // A written profile of another length than the style's grid
                // (or none) gives even odds to the steps it lacks.
                let mut written = part.weights.clone();
                written.resize(lesson.weights.len(), NEUTRAL_WEIGHT);
                part.weights = written.iter().zip(&lesson.weights).map(|(w, l)| w + share * (l - w)).collect();
                part.hits_per_measure =
                    (part.hits_per_measure + share * (lesson.hits_per_measure - part.hits_per_measure)).round();
                if share >= OUTWEIGHING_SHARE {
                    part.required = lesson.required;
                    // A step the library plays every time is no longer forbidden.
                    part.forbidden.retain(|step| !part.required.contains(step));
                }
            }
            None => {
                // A part the written style lacks: learned as is, but nothing forbidden.
                style.parts.push((name.clone(), StylePart { forbidden: Vec::new(), ..lesson }));
                style.tracks.push(name);
            }
        }
    }
    let swing = learned_swing(patterns).map_or(0.0, |(amount, _)| amount);
    let share = measures as f64 / (measures as f64 + LEARNING_MEASURES);
    style.swing_amount += share * (swing - style.swing_amount);
    style.learned = Some((patterns.len(), measures));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::Note;

    fn pattern(tag: &str, kick_steps: &[i32], beats: i32) -> Pattern {
        let mut kick = Track::new("KICK", beats, 4);
        for m in 0..beats / 4 {
            for &s in kick_steps {
                kick.notes.push(Note { beat: m * 4 + s / 4, step: s % 4, velocity: 0.9, ..Note::default() });
            }
        }
        Pattern { tags: vec![tag.to_owned()], tracks: vec![kick], beat_count: beats, ..Pattern::default() }
    }

    #[test]
    fn only_a_swing_groove_teaches_a_swing() {
        let mut laid_back = pattern("mine", &[0, 6, 10], 8);
        laid_back.tracks[0].groove = ordrumbox_core::Groove::preset("Laid back");
        laid_back.tracks[0].groove_amount = 0.8;
        let mut swung = laid_back.clone();
        // The pattern's swing, which its track plays.
        swung.tracks[0].groove = None;
        swung.groove = ordrumbox_core::Groove::swing(2);
        swung.groove_amount = 0.4;
        let styles = learn(&Styles::default(), &[laid_back.clone(), laid_back.clone()]);
        let mine = styles.get("mine").unwrap();
        assert_eq!((mine.swing_amount, mine.swing_resolution), (0.0, 1), "a laid-back groove is no swing");
        let styles = learn(&Styles::default(), &[laid_back, swung]);
        let mine = styles.get("mine").unwrap();
        assert_eq!((mine.swing_amount, mine.swing_resolution), (0.2, 2));
    }

    #[test]
    fn a_tag_of_no_style_teaches_its_steps() {
        let patterns = vec![pattern("mine", &[0, 6, 10], 8), pattern("Mine", &[0, 6, 10], 8)];
        let styles = learn(&Styles::default(), &patterns);
        let mine = styles.get("mine").unwrap();
        assert_eq!(mine.learned, Some((2, 4)));
        let (_, kick) = mine.part_for("KICK").unwrap();
        assert_eq!(kick.required, [0, 6, 10]);
        assert_eq!(kick.hits_per_measure, 3.0);
        assert_eq!(kick.forbidden.len(), 13);
    }

    #[test]
    fn a_feature_tag_teaches_no_style() {
        let mut bass = pattern("bass", &[0, 6, 10], 8);
        bass.tags.insert(0, "mine".into());
        let styles = learn(&Styles::default(), &[bass.clone(), bass]);
        assert!(styles.get("bass").is_none(), "a bass is no style");
        assert_eq!(styles.get("mine").unwrap().learned, Some((2, 4)), "its style is");
    }

    #[test]
    fn under_four_measures_nothing_is_learned() {
        let patterns = vec![pattern("mine", &[0], 8)];
        assert!(learn(&Styles::default(), &patterns).get("mine").is_none());
        let mut written = Styles::default();
        let mut style = Style::neutral("house");
        style.parts = vec![("KICK".into(), StylePart { weights: vec![0.2; 16], ..StylePart::default() })];
        written.list.push(style);
        let patterns = vec![pattern("house", &[3], 8)];
        assert_eq!(learn(&written, &patterns), written);
    }

    #[test]
    fn a_written_style_moves_toward_its_tagged_patterns() {
        let mut written = Styles::default();
        let mut style = Style::neutral("house");
        style.parts = vec![("KICK".into(), StylePart { weights: vec![0.0; 16], ..StylePart::default() })];
        written.list.push(style);
        written.aliases.push(("deep".into(), "house".into()));
        let patterns = vec![pattern("deep", &[3], 16), pattern("other", &[5], 4)];
        let styles = learn(&written, &patterns);
        let house = styles.get("house").unwrap();
        assert_eq!(house.learned, Some((1, 4)));
        let (_, kick) = house.part_for("KICK").unwrap();
        // 4 measures against 8: a third of the way.
        assert!((kick.weights[3] - 1.0 / 3.0).abs() < 1e-9, "{}", kick.weights[3]);
        assert_eq!(kick.weights[5], 0.0);
    }

    #[test]
    fn a_step_the_library_always_plays_is_no_longer_forbidden() {
        let mut written = Styles::default();
        let mut style = Style::neutral("house");
        let kick = StylePart { weights: vec![0.5; 16], forbidden: vec![3, 5], ..StylePart::default() };
        style.parts = vec![("KICK".into(), kick)];
        written.list.push(style);
        // 8 measures against 8: halfway, the lesson's required steps taken.
        let styles = learn(&written, &[pattern("house", &[0, 3], 32)]);
        let (_, kick) = styles.get("house").unwrap().part_for("KICK").unwrap();
        assert_eq!(kick.required, [0, 3]);
        assert_eq!(kick.forbidden, [5], "3 is required now");
    }

    #[test]
    fn the_quiet_hits_teach_the_share_of_ghost_notes() {
        let mut quiet = pattern("mine", &[0, 6, 10], 16);
        for note in &mut quiet.tracks[0].notes[..3] {
            note.velocity = 0.2;
        }
        let styles = learn(&Styles::default(), &[quiet]);
        let (_, kick) = styles.get("mine").unwrap().part_for("KICK").unwrap();
        assert_eq!(kick.ghost, 0.25, "3 hits of 12");
    }

    #[test]
    fn a_style_tagged_by_several_patterns_is_moved_once() {
        let mut style = Style::neutral("house");
        style.parts = vec![("KICK".into(), StylePart { weights: vec![0.0; 16], ..StylePart::default() })];
        let mut written = Styles::default();
        written.list.push(style);
        let mut patterns = [pattern("house", &[3], 8), pattern("house", &[3], 8)];
        for p in &mut patterns {
            p.groove = ordrumbox_core::Groove::swing(2);
            p.groove_amount = 0.6;
        }
        let styles = learn(&written, &patterns);
        let house = styles.get("house").unwrap();
        let (_, kick) = house.part_for("KICK").unwrap();
        // 4 measures against 8: a third of the way, for the steps and for the swing.
        assert!((kick.weights[3] - 1.0 / 3.0).abs() < 1e-9, "{}", kick.weights[3]);
        assert!((house.swing_amount - 0.2).abs() < 1e-9, "{}", house.swing_amount);
    }
}
