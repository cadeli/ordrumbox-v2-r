//! The family of a control's parameter (level, tone, time, pitch, space,
//! character), told by the words of its label: what colours a knob in every
//! look but high contrast.

/// What a parameter acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// How much of a sound or a send.
    Level,
    /// Filters and EQ.
    Tone,
    /// Envelopes, delays, rates.
    Time,
    Pitch,
    /// The stereo field and the room.
    Space,
    /// Distortion, dynamics, feedback, chance.
    Character,
}

/// The words of a label that put it in each family; the first family with one of them wins.
const WORDS: [(Family, &[&str]); 6] = [
    (
        Family::Level,
        &[
            "volume",
            "gain",
            "mix",
            "output",
            "makeup",
            "pre",
            "velocity",
            "mastervolu",
            "sub",
            "duck",
            "amount",
            "accent",
            "echo",
            "reverb",
            "rev",
            "level",
            "send",
            "s",
        ],
    ),
    (
        Family::Tone,
        &[
            "cutoff", "f", "q", "filter", "filterf", "filterq", "tone", "low", "mid", "high", "eq", "damp", "cut",
            "slope", "env", "presence",
        ],
    ),
    (
        Family::Time,
        &[
            "attack", "decay", "release", "length", "time", "delay", "a", "d", "r", "fade", "hold", "shift", "rate",
            "freq", "sync", "beats",
        ],
    ),
    (
        Family::Pitch,
        &[
            "pitch",
            "tune",
            "transpose",
            "oct",
            "octave",
            "octaves",
            "semi",
            "cent",
            "glide",
            "detune",
            "range",
            "key",
            "fm",
            "ring",
        ],
    ),
    (Family::Space, &["pan", "width", "spread", "split", "size", "spring"]),
    (
        Family::Character,
        &[
            "drive",
            "bias",
            "crush",
            "clip",
            "thresh",
            "threshold",
            "ratio",
            "knee",
            "multiband",
            "ceiling",
            "feedback",
            "probability",
            "cycle",
        ],
    ),
];

impl Family {
    /// The family of the control labelled `label`; `None` for a label of none.
    #[must_use]
    pub fn of(label: &str) -> Option<Self> {
        let lower = label.to_lowercase();
        let words = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
        let first = |word: &str| WORDS.iter().position(|(_, keys)| keys.contains(&word));
        words.filter_map(first).min().map(|index| WORDS[index].0)
    }
}

#[cfg(test)]
mod tests {
    use super::Family;

    #[test]
    fn a_label_tells_its_family() {
        let families = [
            (Family::Level, ["Volume", "Gain", "Pre-Gain", "S"]),
            (Family::Tone, ["Cutoff", "EQ High", "Mid Freq", "F"]),
            (Family::Time, ["Attack", "Release", "Decay", "freq"]),
            (Family::Pitch, ["Pitch", "Transpose", "Oct", "detune"]),
            (Family::Space, ["Pan", "Width", "spread", "Size"]),
            (Family::Character, ["Drive", "Thresh", "Ratio", "Feedback"]),
        ];
        for (family, labels) in families {
            assert!(labels.iter().all(|label| Family::of(label) == Some(family)), "{family:?}");
        }
        assert_eq!(Family::of("CPLX"), None);
    }
}
