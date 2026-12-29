//! The colours of Perform's moves and of the stutters, the same on the live
//! bar and on JAM's pads: they tell which part of the band a move plays on.

use ordrumbox_core::{Trigger, TriggerReach};

use super::Rgb;
use super::cartoon::{CYAN, RED, VIOLET, YELLOW};

/// The stutters': they repeat the whole mix.
pub const STUTTER: Rgb = YELLOW;

/// The colour of `trigger`.
#[must_use]
pub const fn trigger_color(trigger: Trigger) -> Rgb {
    match trigger.reach() {
        TriggerReach::Drums => RED,
        TriggerReach::BassOrLead => VIOLET,
        TriggerReach::Band => CYAN,
    }
}
