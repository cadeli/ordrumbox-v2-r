//! Which tracks are not heard, the same in every view: the grid, Orbit and
//! the stage show them pale, asleep, and never lit by the playhead.

use crate::theme::{self, Rgb};
use crate::track_switches::MuteSolo;
use ordrumbox_core::switch::is_silenced;

/// How much of its colour what is not heard keeps.
const SILENT_SHARE: f64 = 0.35;

/// `color` on `ground`, pale when it is of a track that is `is_silent`.
#[must_use]
pub fn silent_color(color: Rgb, ground: Rgb, is_silent: bool) -> Rgb {
    if is_silent { theme::mix(ground, color, SILENT_SHARE) } else { color }
}

/// The switches of the tracks as they play, and those a MIDI controller mutes (a bit each).
#[derive(Debug, Clone, Copy)]
pub struct Heard<'a> {
    pub switches: &'a [MuteSolo],
    pub live_muted: u64,
}

impl Heard<'_> {
    /// Whether track `t` is muted, by itself or by a MIDI controller.
    #[must_use]
    pub fn is_muted(self, t: usize) -> bool {
        ordrumbox_engine::host_muted(self.live_muted, t) || self.switches.get(t).is_some_and(|track| track.mute)
    }

    /// Whether track `t` is not heard: by its mute, by a solo, or by a MIDI
    /// controller, whose mute is over both.
    #[must_use]
    pub fn is_silent(self, t: usize) -> bool {
        let is_solo_on = self.switches.iter().any(|track| track.solo);
        ordrumbox_engine::host_muted(self.live_muted, t)
            || self.switches.get(t).is_some_and(|track| is_silenced(track.mute, track.solo, is_solo_on))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_is_silent_muted_by_itself_or_by_midi_or_left_out_by_a_solo() {
        let [plain, mute, solo] =
            [(false, false), (true, false), (false, true)].map(|(mute, solo)| MuteSolo { mute, solo });
        let silent = |switches: &[MuteSolo], live_muted| {
            let heard = Heard { switches, live_muted };
            (0..switches.len()).map(|t| heard.is_silent(t)).collect::<Vec<_>>()
        };
        assert_eq!(silent(&[plain, mute, plain], 0b100), [false, true, true]);
        assert_eq!(silent(&[plain, mute, solo], 0), [true, true, false]);
        assert_eq!(
            silent(&[MuteSolo { mute: true, solo: true }, solo], 0),
            [false, false],
            "its solo wins over its mute"
        );
        assert_eq!(silent(&[plain, solo], 0b10), [true, true], "a MIDI controller's mute wins over a solo");
    }
}
