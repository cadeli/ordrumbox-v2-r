//! What a knob or a pad of a MIDI controller can be bound to: a control of
//! the live mix, or an action of the program.

use ordrumbox_core::{Stutter, Trigger};

use crate::engine::HOST_TRACKS;

/// A track a knob can move: one of the first [`HOST_TRACKS`], which the
/// live mix has. Built only through [`ControlTrack::new`], so a control
/// never names a track the mix lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlTrack(usize);

impl ControlTrack {
    /// Track `index`, if the live mix has it.
    #[must_use]
    pub const fn new(index: usize) -> Option<Self> {
        if index < HOST_TRACKS { Some(Self(index)) } else { None }
    }

    /// Its index among the pattern's tracks.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0
    }
}

/// Something the program does when a pad is hit, or a value a knob sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// A Perform trigger: hit, or held.
    Trigger(Trigger),
    /// A stutter, played while it is held.
    Stutter(Stutter),
    /// Perform mode by itself.
    PerformAuto,
    /// New lines as the pattern plays.
    Evolve,
    /// The pattern's variation macro.
    Variation,
    /// Play or stop.
    Play,
    Panic,
    PreviousPattern,
    NextPattern,
    Tempo,
    TapTempo,
    /// The notes played are recorded, or no more.
    Record,
    Metronome,
    PreviousKit,
    NextKit,
    /// The JAM screen, or back to the stage.
    Jam,
}

impl Action {
    /// Those that are neither a trigger nor a stutter.
    const PLAIN: [Self; 14] = [
        Self::PerformAuto,
        Self::Evolve,
        Self::Variation,
        Self::Play,
        Self::Panic,
        Self::PreviousPattern,
        Self::NextPattern,
        Self::Tempo,
        Self::TapTempo,
        Self::Record,
        Self::Metronome,
        Self::PreviousKit,
        Self::NextKit,
        Self::Jam,
    ];

    /// Every action, the moves first.
    pub fn all() -> impl Iterator<Item = Self> {
        let moves = Trigger::ALL.into_iter().map(Self::Trigger).chain(Stutter::ALL.into_iter().map(Self::Stutter));
        moves.chain(Self::PLAIN)
    }

    /// Whether it takes a value, as a knob gives, not a press.
    #[must_use]
    pub const fn has_value(self) -> bool {
        matches!(self, Self::Variation | Self::Tempo)
    }

    const fn what(self) -> &'static str {
        match self {
            Self::Trigger(trigger) => trigger.label(),
            Self::Stutter(Stutter::Beat) => "STUTTER 1",
            Self::Stutter(Stutter::Half) => "STUTTER 1/2",
            Self::Stutter(Stutter::Quarter) => "STUTTER 1/4",
            Self::Stutter(Stutter::Eighth) => "STUTTER 1/8",
            Self::PerformAuto => "perform auto",
            Self::Evolve => "evolve",
            Self::Variation => "variation",
            Self::Play => "play or stop",
            Self::Panic => "panic",
            Self::PreviousPattern => "previous pattern",
            Self::NextPattern => "next pattern",
            Self::Tempo => "tempo",
            Self::TapTempo => "tap tempo",
            Self::Record => "record on or off",
            Self::Metronome => "metronome on or off",
            Self::PreviousKit => "previous kit",
            Self::NextKit => "next kit",
            Self::Jam => "JAM on or off",
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Trigger(trigger) => trigger_key(trigger),
            Self::Stutter(Stutter::Beat) => "stutterBeat",
            Self::Stutter(Stutter::Half) => "stutterHalf",
            Self::Stutter(Stutter::Quarter) => "stutterQuarter",
            Self::Stutter(Stutter::Eighth) => "stutterEighth",
            Self::PerformAuto => "performAuto",
            Self::Evolve => "evolve",
            Self::Variation => "variation",
            Self::Play => "play",
            Self::Panic => "panic",
            Self::PreviousPattern => "previousPattern",
            Self::NextPattern => "nextPattern",
            Self::Tempo => "tempo",
            Self::TapTempo => "tapTempo",
            Self::Record => "record",
            Self::Metronome => "metronome",
            Self::PreviousKit => "previousKit",
            Self::NextKit => "nextKit",
            Self::Jam => "jam",
        }
    }
}

/// The key of a trigger in the settings file.
const fn trigger_key(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Fill => "fill",
        Trigger::Drop => "drop",
        Trigger::Sweep => "sweep",
        Trigger::Echo => "echo",
        Trigger::Swap => "swap",
        Trigger::Octave => "octave",
        Trigger::Double => "double",
        Trigger::Shuffle => "shuffle",
        Trigger::Percs => "percs",
        Trigger::Repeat => "repeat",
        Trigger::Half => "half",
        Trigger::Reverse => "reverse",
        Trigger::Gate => "gate",
    }
}

/// What a knob or a pad moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// The master volume, from silence (knob down) to the one set (knob up).
    Master,
    /// The filter of the whole mix, from dark (knob down) to open (knob up).
    MixFilter,
    /// The whole mix thrown into the shared echo.
    MixEcho,
    /// A track's volume, from silence to the one set.
    Volume(ControlTrack),
    /// A track's pan, moved from the one set (the middle of the knob: none).
    Pan(ControlTrack),
    /// A track's filter cutoff, moved up or down from the one set (the middle: none).
    Cutoff(ControlTrack),
    /// A track muted from the middle of the knob up; a pad mutes it or lets it be heard.
    Mute(ControlTrack),
    /// A track's send to the shared echo, raised from the one set (knob
    /// down) to full (knob up): a knob to throw a sound into the echo.
    EchoSend(ControlTrack),
    /// A track's send to the shared reverb, the same way.
    ReverbSend(ControlTrack),
    /// The echo's feedback, raised from the one set to the top.
    EchoFeedback,
    /// What the program does, or a value of the pattern.
    Action(Action),
}

impl Control {
    /// The controls of the whole mix.
    const OF_MIX: [Self; 4] = [Self::Master, Self::EchoFeedback, Self::MixFilter, Self::MixEcho];

    /// Every control of a pattern of `track_count` tracks (those past the
    /// first [`HOST_TRACKS`] have none): the whole mix's, the actions, then
    /// each track's.
    #[must_use]
    pub fn all(track_count: usize) -> Vec<Self> {
        let tracks = (0..track_count).map_while(ControlTrack::new).flat_map(Self::of_track);
        Self::of_program().chain(tracks).collect()
    }

    /// Those that are no track's.
    fn of_program() -> impl Iterator<Item = Self> {
        Self::OF_MIX.into_iter().chain(Action::all().map(Self::Action))
    }

    /// The controls of track `t`.
    const fn of_track(t: ControlTrack) -> [Self; 6] {
        [Self::Volume(t), Self::Pan(t), Self::Cutoff(t), Self::Mute(t), Self::EchoSend(t), Self::ReverbSend(t)]
    }

    /// What it moves, for a list.
    #[must_use]
    pub const fn what(self) -> &'static str {
        match self {
            Self::Master => "master volume",
            Self::MixFilter => "mix filter",
            Self::MixEcho => "mix echo",
            Self::Volume(_) => "volume",
            Self::Pan(_) => "pan",
            Self::Cutoff(_) => "cutoff",
            Self::Mute(_) => "mute",
            Self::EchoSend(_) => "echo send",
            Self::ReverbSend(_) => "reverb send",
            Self::EchoFeedback => "echo feedback",
            Self::Action(action) => action.what(),
        }
    }

    /// The track it moves, if it is a track's.
    #[must_use]
    pub const fn track(self) -> Option<usize> {
        match self {
            Self::Master | Self::EchoFeedback | Self::MixFilter | Self::MixEcho | Self::Action(_) => None,
            Self::Volume(t)
            | Self::Pan(t)
            | Self::Cutoff(t)
            | Self::Mute(t)
            | Self::EchoSend(t)
            | Self::ReverbSend(t) => Some(t.index()),
        }
    }

    /// The control of settings file key `key`, on `track` for a track's.
    pub(super) fn from_parts(key: &str, track: Option<usize>) -> Option<Self> {
        let of_track = track.and_then(ControlTrack::new).into_iter().flat_map(Self::of_track);
        Self::of_program().chain(of_track).find(|c| c.key() == key)
    }

    /// Whether settings file key `key` is a track's control.
    pub(super) fn is_track_key(key: &str) -> bool {
        ControlTrack::new(0).into_iter().flat_map(Self::of_track).any(|c| c.key() == key)
    }

    /// The key of the control in the settings file: never the label of
    /// [`Self::what`], which may be reworded.
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Master => "master",
            Self::MixFilter => "mixFilter",
            Self::MixEcho => "mixEcho",
            Self::Volume(_) => "volume",
            Self::Pan(_) => "pan",
            Self::Cutoff(_) => "cutoff",
            Self::Mute(_) => "mute",
            Self::EchoSend(_) => "echoSend",
            Self::ReverbSend(_) => "reverbSend",
            Self::EchoFeedback => "echoFeedback",
            Self::Action(action) => action.key(),
        }
    }
}
