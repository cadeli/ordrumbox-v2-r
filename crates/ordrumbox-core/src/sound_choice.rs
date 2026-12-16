//! What a track is set to play: the sample its name picks, a sample chosen,
//! or a synth preset, as its `autoAssign`, `useSynth`, `samplePath` and
//! `synthPreset` keys hold it.

use crate::json::Value;
use crate::track::Track;

/// The sound a track is set to play (what the engine finds for it is its
/// `TrackSound`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundChoice {
    /// The kit's sample for the track's name.
    AutoSample,
    /// The sample of this path in the kits; `None`: none chosen yet.
    Sample(Option<String>),
    /// The synth preset of this key; `None`: one drawn by the engine.
    Synth(Option<String>),
}

impl SoundChoice {
    /// What `track` is set to play.
    #[must_use]
    pub fn of(track: &Track) -> Self {
        match (track.use_synth, track.auto_assign) {
            (true, _) => Self::Synth(track.synth_preset.clone()),
            (false, true) => Self::AutoSample,
            (false, false) => Self::Sample(track.sample_path.clone()),
        }
    }

    /// The track settings that set it, as a track edit takes them: the
    /// sample or preset it names, and the two switches. A preset kept while
    /// a sample plays (the synth cartridge's) is left as it is.
    #[must_use]
    pub fn updates(&self) -> Vec<(&'static str, Value)> {
        let text = |key: &Option<String>| key.as_deref().map_or(Value::Null, Value::from);
        match self {
            Self::AutoSample => vec![("autoAssign", Value::Bool(true)), ("useSynth", Value::Bool(false))],
            Self::Sample(path) => {
                vec![("autoAssign", Value::Bool(false)), ("useSynth", Value::Bool(false)), ("samplePath", text(path))]
            }
            Self::Synth(key) => {
                vec![("useSynth", Value::Bool(true)), ("autoAssign", Value::Bool(false)), ("synthPreset", text(key))]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_set_on_a_track_reads_back() {
        let choices = [
            SoundChoice::AutoSample,
            SoundChoice::Sample(Some("real/kick.wav".into())),
            SoundChoice::Synth(Some("ELEC_BASS".into())),
        ];
        for choice in choices {
            let mut track = Track::new("KICK", 4, 4);
            for (key, value) in choice.updates() {
                assert_ne!(track.set_field(key, &value), crate::SetField::WrongType, "{key}");
            }
            assert_eq!(SoundChoice::of(&track), choice);
        }
    }

    #[test]
    fn a_synth_on_wins_over_the_switch_of_the_sample() {
        let track = Track { use_synth: true, auto_assign: true, ..Track::default() };
        assert_eq!(SoundChoice::of(&track), SoundChoice::Synth(None));
    }
}
