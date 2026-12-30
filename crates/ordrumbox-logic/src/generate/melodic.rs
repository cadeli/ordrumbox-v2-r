//! Bass lines and chords/melodies.

use ordrumbox_core::Rng;
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::json::Value;
use ordrumbox_core::num::non_negative;
use ordrumbox_core::steps::absolute_step;
use ordrumbox_core::{Note, Pattern, RetriggerSpacing, Scales, Track};

use super::auto::Harmony;
use super::{
    Accent, Contour, Generator, Phrases, VelocitySpec, add_note, apply_loop_point, clamp, cycle, is_true, loop_point,
    num, nums, table_int, text,
};

/// What a groove variant (bass or melody) plays without its setting in the
/// table: its step density, the chance of a scale degree instead of a chord
/// interval, the widest such leap (semitones).
const GROOVE_DENSITY: f64 = 0.5;
const GROOVE_VARIATION: f64 = 0.3;
const GROOVE_MAX_LEAP: f64 = 7.0;
/// A bass groove without its settings: the chance its strong steps take the
/// first interval, the intervals (root, fifth), the beats' roots (the key's).
const BASS_STRONG_BEAT_WEIGHT: f64 = 0.75;
const BASS_STRONG_BEAT_INTERVALS: [f64; 2] = [0.0, 7.0];
const ROOT_PATTERN: [f64; 1] = [0.0];
/// A step-grid bass without its probabilities: each step's chance.
const STEP_GRID_PROBABILITIES: [f64; 4] = [0.7, 0.7, 0.6, 0.7];
/// The loop of a line without its `loopBeats`, in beats.
const LOOP_BEATS: f64 = 2.0;
/// An arpeggio bass without its settings: the chance an off-beat step
/// rests, and how much of its velocity a note loses across the beat.
const ARPEGGIO_REST_CHANCE: f64 = 0.15;
const ARPEGGIO_PHRASE_DECAY: f64 = 0.2;
/// A contour line without its `noteSpacing`: steps between its notes.
const NOTE_SPACING: f64 = 2.0;
/// A melody groove without its intervals: the major triad.
const MELODY_STRONG_BEAT_INTERVALS: [f64; 3] = [0.0, 4.0, 7.0];
/// The degrees a melody arpeggio walks over a scale with none.
const MELODY_ARPEGGIO_DEGREES: [f64; 4] = [0.0, 3.0, 5.0, 7.0];
/// A bass takes the tones above a fourth (5 semitones) an octave down, one
/// tone lower than [`Generator::new`]'s default, to stay low.
const BASS_TONE_THRESHOLD: i32 = 5;

// ─── Bass ────────────────────────────────────────────────────────────────────

/// A line in `harmony` (the variant's scale and register
/// when it names none).
pub(crate) fn bass(
    track: &mut Track,
    variant: Option<&str>,
    density: f64,
    harmony: &Harmony,
    scales: &Scales,
    rng: &mut Rng,
) {
    let mut g = Generator::new("bass", scales, rng);
    g.tone_threshold = BASS_TONE_THRESHOLD;
    let name = g.resolve_variant(variant);
    let Some(config) = g.config(&name).or_else(|| g.config("basic")) else { return };
    let scale_name = harmony.scale.as_deref().or_else(|| text(config, "scaleName"));
    let tones = g.scale_steps(scale_name);
    let root = num(config, "rootNote").unwrap_or(0.0) + harmony.root;
    track.notes.clear();
    match text(config, "mode") {
        Some("stepGrid") => bass_step_grid(&mut g, track, &tones, config, density, root),
        Some("groove") => bass_groove(&mut g, track, &tones, config, density, root),
        Some("arpeggio") => bass_arpeggio(&mut g, track, &tones, config, density, root),
        _ => {
            let approach = nums(config, "approachNotes");
            let mut pitch = |g: &mut Generator<'_>, phrase: &Value, cached: &[f64]| {
                g.phrase_pitch(phrase, &tones, cached, root, approach.as_deref())
            };
            let accent = |_: &Value, step: i32| step % 4 == 0;
            let phrasing = Phrases {
                default_loop_beats: LOOP_BEATS,
                pitch: Some(&mut pitch),
                accent: Some(&accent),
                ..Phrases::default()
            };
            g.phrases(track, config, density, phrasing);
        }
    }
    apply_loop_point(track, config);
}

/// One beat, the root then random tones, each
/// step with its probability (one row of `probabilitySets`).
fn bass_step_grid(g: &mut Generator<'_>, track: &mut Track, tones: &[f64], config: &Value, density: f64, root: f64) {
    let loop_point = i64::from(loop_point(track, config, LOOP_BEATS));
    let steps_per_beat = track.steps_per_beat();
    let beat = table_int(num(config, "beat").unwrap_or(0.0));
    // A row of the sets drawn (one draw, as the sets' own order), else the
    // single list, else the default; a row with a non-number is no row.
    let row = super::list(config, "probabilitySets")
        .and_then(|sets| g.pick(sets))
        .and_then(Value::as_array)
        .and_then(|row| row.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>());
    let probabilities = row
        .or_else(|| nums(config, "probabilities"))
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| STEP_GRID_PROBABILITIES.to_vec());
    let mut pitches = vec![tones.first().copied().unwrap_or(0.0) + root];
    for _ in 1..steps_per_beat {
        let tone = g.random_tone(tones);
        pitches.push(tone + root);
    }
    let accents = config.get("velocity").and_then(|v| nums(v, "accentPattern"));
    for step in 0..steps_per_beat {
        if absolute_step(beat, step, steps_per_beat) >= loop_point {
            continue;
        }
        let probability = cycle(&probabilities, non_negative(step)).unwrap_or(0.0);
        if g.random() < probability * density {
            let accent = accents.as_deref().and_then(|a| cycle(a, non_negative(step))).unwrap_or(0.0);
            let context = VelocitySpec { accent: Accent::By(accent), fixed: false, ..VelocitySpec::default() };
            let velocity = g.velocity(config.get("velocity"), context);
            add_note(track, beat, step, pitches[non_negative(step)], velocity);
        }
    }
}

/// Each beat on its root (`rootPattern`), the
/// other steps by chance, mostly strong intervals, sometimes a scale degree.
fn bass_groove(g: &mut Generator<'_>, track: &mut Track, scale: &[f64], config: &Value, density: f64, root: f64) {
    let roots = nums(config, "rootPattern").unwrap_or_else(|| ROOT_PATTERN.to_vec());
    let weight = num(config, "strongBeatWeight").unwrap_or(BASS_STRONG_BEAT_WEIGHT);
    let intervals = nums(config, "strongBeatIntervals").unwrap_or_else(|| BASS_STRONG_BEAT_INTERVALS.to_vec());
    let voice = GrooveVoice {
        root_of: |beat: i32| cycle(&roots, non_negative(beat)).unwrap_or(0.0) + root,
        is_strong: |step: i32, _| step == 0,
        chord_tone: |g: &mut Generator<'_>, root_pitch: f64| {
            let interval = if g.random() < weight { intervals.first() } else { intervals.get(1) };
            // A list of one interval: the second is the root.
            root_pitch + interval.copied().unwrap_or(0.0)
        },
        marks: Marks::KeptDegrees,
    };
    groove_line(g, track, (scale, config, density), voice);
}

/// A contour over the scale from each beat's
/// root; off-beat notes may rest and fade across the beat.
fn bass_arpeggio(g: &mut Generator<'_>, track: &mut Track, scale: &[f64], config: &Value, density: f64, root: f64) {
    let roots = nums(config, "rootPattern").unwrap_or_else(|| ROOT_PATTERN.to_vec());
    let start = num(config, "startDegree").unwrap_or(0.0);
    let rest_chance = clamp(num(config, "restChance").unwrap_or(ARPEGGIO_REST_CHANCE), 0.0, 1.0);
    let decay = clamp(num(config, "phraseDecay").unwrap_or(ARPEGGIO_PHRASE_DECAY), 0.0, 1.0);
    let plays = |g: &mut Generator<'_>, step: i32| {
        let rests = step != 0 && g.random() < rest_chance;
        !rests && g.random() < density
    };
    let add = |g: &mut Generator<'_>, track: &mut Track, note: Walked| {
        let downbeat = note.step == 0;
        let steps_per_beat = f64::from(track.steps_per_beat());
        let fade = if downbeat { 1.0 } else { 1.0 - decay * (f64::from(note.step) / steps_per_beat) };
        let context =
            VelocitySpec { variation: note.is_variation, scale: fade, ..VelocitySpec::accent(downbeat, false) };
        let velocity = g.velocity(config.get("velocity"), context);
        let root_pitch = cycle(&roots, non_negative(note.beat)).unwrap_or(0.0) + root;
        add_note(track, note.beat, note.step, root_pitch + note.degree, velocity);
    };
    contour_line(g, track, (scale, config), (start, &[0.0]), plays, add);
}

// ─── Bass and melody alike ───────────────────────────────────────────────────

/// Which notes of a groove line its velocity takes as variations.
#[derive(Clone, Copy)]
enum Marks {
    /// The scale degrees kept within the leap.
    KeptDegrees,
    /// Every step that is not strong.
    OffBeats,
}

/// What a groove line's player chooses: each beat's root, its strong
/// steps (step, steps a beat), the chord tone a step plays off a root.
struct GrooveVoice<R, S, C> {
    root_of: R,
    is_strong: S,
    chord_tone: C,
    marks: Marks,
}

/// A groove line: on each beat, off its root, the strong steps always and
/// the others by chance (`density`); a step plays a chord tone, or
/// sometimes (`variation`) a scale degree within `maxLeap`.
fn groove_line(
    g: &mut Generator<'_>,
    track: &mut Track,
    (scale, config, density): (&[f64], &Value, f64),
    mut voice: GrooveVoice<impl Fn(i32) -> f64, impl Fn(i32, i32) -> bool, impl FnMut(&mut Generator<'_>, f64) -> f64>,
) {
    let loop_point = i64::from(loop_point(track, config, LOOP_BEATS));
    let steps_per_beat = track.steps_per_beat();
    let note_density = num(config, "density").unwrap_or(GROOVE_DENSITY);
    let variation = num(config, "variation").unwrap_or(GROOVE_VARIATION);
    let max_leap = num(config, "maxLeap").unwrap_or(GROOVE_MAX_LEAP);
    for beat in 0..track.beat_count() {
        let root_pitch = (voice.root_of)(beat);
        let mut last = root_pitch;
        for step in (0..steps_per_beat).filter(|&step| absolute_step(beat, step, steps_per_beat) < loop_point) {
            let strong = (voice.is_strong)(step, steps_per_beat);
            if !step_plays(g, strong, note_density * density) {
                continue;
            }
            let (pitch, kept) = if strong || g.random() > variation {
                ((voice.chord_tone)(g, root_pitch), false)
            } else {
                scale_step(g, scale, root_pitch, last, max_leap)
            };
            last = pitch;
            let is_variation = match voice.marks {
                Marks::KeptDegrees => kept,
                Marks::OffBeats => !strong,
            };
            let context = VelocitySpec { variation: is_variation, ..VelocitySpec::accent(strong, false) };
            let velocity = g.velocity(config.get("velocity"), context);
            add_note(track, beat, step, pitch, velocity);
        }
    }
}

/// A step a contour line reaches: where, the degree of the contour it
/// plays, and whether that degree is a variation (not the contour's first).
struct Walked {
    beat: i32,
    step: i32,
    degree: f64,
    is_variation: bool,
}

/// A contour line: each beat walks a contour over `scale` (`phraseLength`
/// degrees, `contour`, from degree `start`; `fallback` without a scale),
/// a note every `noteSpacing` steps give or take `spacingJitter`; a step
/// `plays`, and is added by `add`.
fn contour_line(
    g: &mut Generator<'_>,
    track: &mut Track,
    (scale, config): (&[f64], &Value),
    (start, fallback): (f64, &[f64]),
    mut plays: impl FnMut(&mut Generator<'_>, i32) -> bool,
    mut add: impl FnMut(&mut Generator<'_>, &mut Track, Walked),
) {
    let loop_point = i64::from(loop_point(track, config, LOOP_BEATS));
    let steps_per_beat = track.steps_per_beat();
    let length = non_negative(table_int(num(config, "phraseLength").unwrap_or(scale.len() as f64).max(2.0)));
    let contour = Contour::from_name(text(config, "contour"));
    let sequence = Generator::contour(scale, length, contour, start, fallback);
    let average = table_int(num(config, "noteSpacing").unwrap_or(NOTE_SPACING).max(1.0));
    let jitter = table_int(num(config, "spacingJitter").unwrap_or(0.0).max(0.0));
    for beat in 0..track.beat_count() {
        let (mut step, mut index) = (0, 0usize);
        while step < steps_per_beat && absolute_step(beat, step, steps_per_beat) < loop_point {
            if plays(g, step) {
                let degree = cycle(&sequence, index).unwrap_or(0.0);
                add(g, track, Walked { beat, step, degree, is_variation: index % sequence.len() != 0 });
            }
            index += 1;
            step += g.step_advance(average, jitter);
        }
    }
}

// ─── Chords and melodies ─────────────────────────────────────────────────────

/// The most frequent pitch of the pattern's bass
/// track (the first to reach the top count), `None` without bass notes.
fn bass_root(pattern: &Pattern) -> Option<f64> {
    let bass = pattern.tracks.iter().find(|t| instrument_family(&t.name) == InstrumentFamily::Bass)?;
    let mut counts: Vec<(f64, usize)> = Vec::new();
    let (mut best, mut best_count) = (bass.notes.first()?.pitch, 0);
    for note in &bass.notes {
        let count = match counts.iter_mut().find(|(p, _)| *p == note.pitch) {
            Some((_, c)) => {
                *c += 1;
                *c
            }
            None => {
                counts.push((note.pitch, 1));
                1
            }
        };
        if count > best_count {
            best_count = count;
            best = note.pitch;
        }
    }
    Some(best)
}

/// A melody for track `t` of `pattern`: chords that avoid
/// doubling the bass root (an octave up), grooves and arpeggios in `harmony`.
pub(crate) fn melody(
    pattern: &mut Pattern,
    t: usize,
    variant: Option<&str>,
    density: f64,
    harmony: &Harmony,
    scales: &Scales,
    rng: &mut Rng,
) {
    let bass_root = bass_root(pattern);
    let Some(track) = pattern.tracks.get_mut(t) else { return };
    let mut g = Generator::new("melody", scales, rng);
    if variant == Some("break") {
        melody_break(&mut g, track, density, harmony);
        return;
    }
    if matches!(variant, Some("intro" | "outro")) {
        return; // the notes stay as they are
    }
    let name = g.resolve_variant(variant);
    let Some(config) = g.config(&name).or_else(|| g.config("sparse")) else { return };
    let (tones, bias) = melody_register(&g, config, harmony);
    track.notes.clear();
    match text(config, "mode") {
        Some("groove") => melody_groove(&mut g, track, &tones, config, density, bias),
        Some("arpeggio") => melody_arpeggio(&mut g, track, &tones, config, density, bias),
        _ => {
            // A chord note on the bass root's pitch class goes an octave up.
            let mut pitch = |g: &mut Generator<'_>, phrase: &Value, cached: &[f64]| {
                let base = g.phrase_pitch(phrase, &tones, cached, 0.0, None);
                match bass_root {
                    Some(bass) if base.rem_euclid(12.0) == bass.rem_euclid(12.0) => base + 12.0 + bias,
                    _ => base + bias,
                }
            };
            let accent = |_: &Value, step: i32| step % 2 == 0;
            let phrasing = Phrases {
                default_loop_beats: LOOP_BEATS,
                pitch: Some(&mut pitch),
                accent: Some(&accent),
                ghost: None,
                stacking: true,
                keep_accents: false,
            };
            g.phrases(track, config, density, phrasing);
        }
    }
    apply_loop_point(track, config);
}

/// The `break` melody: its phrases, accented and ghosted as they say, in
/// `harmony`.
fn melody_break(g: &mut Generator<'_>, track: &mut Track, density: f64, harmony: &Harmony) {
    let Some(config) = g.config("break") else { return };
    track.notes.clear();
    let (tones, bias) = melody_register(g, config, harmony);
    let mut pitch = |g: &mut Generator<'_>, phrase: &Value, _: &[f64]| g.phrase_pitch(phrase, &tones, &[], bias, None);
    let accent = |p: &Value, _: i32| is_true(p, "accent");
    let ghost = |p: &Value, _: i32| is_true(p, "ghost");
    let phrasing = Phrases {
        default_loop_beats: LOOP_BEATS,
        pitch: Some(&mut pitch),
        accent: Some(&accent),
        ghost: Some(&ghost),
        stacking: false,
        keep_accents: false,
    };
    g.phrases(track, config, density, phrasing);
    apply_loop_point(track, config);
}

/// The tones a melody variant `config` plays in `harmony` (the variant's
/// scale when it names none), and the pitch they start from (its octave).
fn melody_register(g: &Generator<'_>, config: &Value, harmony: &Harmony) -> (Vec<f64>, f64) {
    let tones = g.scale_steps(harmony.scale.as_deref().or_else(|| text(config, "scaleName")));
    (tones, harmony.root + num(config, "octaveShift").unwrap_or(1.0) * 12.0)
}

/// Whether a step plays: a strong one always does, the others by chance
/// (`chance`; a NaN one keeps nothing).
fn step_plays(g: &mut Generator<'_>, strong: bool, chance: f64) -> bool {
    strong || g.random() < chance
}

/// A scale degree off `root_pitch`: the pitch (the root again when it
/// leaps more than `max_leap` from `last`), and whether the degree was kept.
/// A scale with no degree gives the root.
fn scale_step(g: &mut Generator<'_>, scale: &[f64], root_pitch: f64, last: f64, max_leap: f64) -> (f64, bool) {
    let pitch = root_pitch + g.pick(scale).copied().unwrap_or(0.0);
    if (pitch - last).abs() > max_leap { (root_pitch, false) } else { (pitch, true) }
}

/// Strong steps on chord intervals, the
/// others by chance, sometimes a scale degree within `maxLeap`.
fn melody_groove(g: &mut Generator<'_>, track: &mut Track, scale: &[f64], config: &Value, density: f64, bias: f64) {
    let intervals = nums(config, "strongBeatIntervals").unwrap_or_else(|| MELODY_STRONG_BEAT_INTERVALS.to_vec());
    let voice = GrooveVoice {
        root_of: |_| bias,
        is_strong: |step: i32, steps_per_beat: i32| step == 0 || step == steps_per_beat / 2,
        chord_tone: |g: &mut Generator<'_>, root_pitch: f64| root_pitch + g.pick(&intervals).copied().unwrap_or(0.0),
        marks: Marks::OffBeats,
    };
    groove_line(g, track, (scale, config, density), voice);
}

/// Make `note` an arpeggio of `count` notes at `rate` when there is an `arp`.
fn arpeggiate(note: &mut Note, arp: Option<&Value>, count: i32, rate: f64) {
    let Some(arp) = arp else { return };
    note.arp = arp.clone();
    note.retrigger_count = count;
    note.retrigger_spacing = RetriggerSpacing::from_code(rate);
}

/// A contour over the scale, every
/// `noteSpacing` steps, each note an arpeggio when the variant has one.
fn melody_arpeggio(g: &mut Generator<'_>, track: &mut Track, scale: &[f64], config: &Value, density: f64, bias: f64) {
    let arp = config.get("arp").filter(|a| !a.is_null());
    let count = num(config, "retriggerCount").unwrap_or(1.0);
    let rate = num(config, "retriggerRate").unwrap_or(1.0);
    let plays = |g: &mut Generator<'_>, _| g.random() < density;
    let add = |g: &mut Generator<'_>, track: &mut Track, note: Walked| {
        let context = VelocitySpec { variation: note.is_variation, ..VelocitySpec::accent(note.step % 4 == 0, false) };
        let velocity = g.velocity(config.get("velocity"), context);
        arpeggiate(add_note(track, note.beat, note.step, bias + note.degree, velocity), arp, table_int(count), rate);
    };
    contour_line(g, track, (scale, config), (0.0, &MELODY_ARPEGGIO_DEGREES), plays, add);
}

#[cfg(test)]
mod tests {
    use super::super::{list, nums, table};
    use ordrumbox_core::json::Value;

    /// What a mode of a table reads, by kind: numbers, lists of numbers,
    /// texts.
    struct Reads {
        table: &'static str,
        mode: &'static str,
        numbers: &'static [&'static str],
        lists: &'static [&'static str],
        texts: &'static [&'static str],
    }

    /// What each mode of the bass and melody tables reads with a default.
    const READS: [Reads; 5] = [
        Reads {
            table: "bass",
            mode: "groove",
            numbers: &["density", "variation", "strongBeatWeight", "maxLeap"],
            lists: &["rootPattern", "strongBeatIntervals"],
            texts: &[],
        },
        Reads {
            table: "bass",
            mode: "arpeggio",
            numbers: &["startDegree", "restChance", "phraseDecay", "phraseLength", "noteSpacing", "spacingJitter"],
            lists: &["rootPattern"],
            texts: &["contour"],
        },
        Reads { table: "bass", mode: "stepGrid", numbers: &["beat"], lists: &["probabilities"], texts: &[] },
        Reads {
            table: "melody",
            mode: "groove",
            numbers: &["density", "variation", "maxLeap", "octaveShift"],
            lists: &["strongBeatIntervals"],
            texts: &[],
        },
        Reads {
            table: "melody",
            mode: "arpeggio",
            numbers: &[
                "phraseLength",
                "noteSpacing",
                "spacingJitter",
                "retriggerCount",
                "retriggerRate",
                "octaveShift",
            ],
            lists: &[],
            texts: &["contour"],
        },
    ];

    /// The table holds what each mode reads, so that its defaults never
    /// stand in for a typing mistake in `generators.json`.
    #[test]
    fn the_tables_hold_what_each_mode_reads() {
        for reads in &READS {
            let mut checked = 0;
            for (name, config) in table(reads.table).iter() {
                if config.get("mode").and_then(Value::as_str) != Some(reads.mode) {
                    continue;
                }
                checked += 1;
                let at = |key: &str| format!("{}.{name}.{key}", reads.table);
                for key in reads.numbers {
                    assert!(config.get(key).and_then(Value::as_f64).is_some(), "{}", at(key));
                }
                for key in reads.lists {
                    assert!(nums(config, key).is_some_and(|v| !v.is_empty()), "{}", at(key));
                }
                for key in reads.texts {
                    assert!(config.get(key).and_then(Value::as_str).is_some(), "{}", at(key));
                }
            }
            assert!(checked > 0, "no {} variant in {}", reads.mode, reads.table);
        }
        for (name, config) in table("bass").iter() {
            for row in list(config, "probabilitySets").unwrap_or_default() {
                assert!(row.as_array().is_some_and(|r| r.iter().all(|v| v.as_f64().is_some())), "bass.{name}");
            }
        }
    }
}
