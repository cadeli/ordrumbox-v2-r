//! Value controls: the value side of a knob or a slider — its range, step
//! and scale, what a drag, a key, the wheel or a typed number make of the
//! value — and the display formats of the track editor, the note editor and
//! the kit editor.
//!
//! The mouse wheel steps any control like an arrow key, Shift drags a knob
//! or a slider finely, and a slider can be logarithmic.

use ordrumbox_core::automation::{hertz_label, pan_label};
use ordrumbox_core::num::{self, round_to};

/// Pixels of vertical drag that cross a knob's whole range (`/ 200`).
const DRAG_RANGE_PX: f64 = 200.0;

/// Decimals a value on a step grid keeps: far below any step, above the float noise.
const GRID_DECIMALS: i32 = 9;

/// A fraction as a percentage: 0.5 is 50 %.
const PERCENT: f64 = 100.0;

/// A time in seconds, in milliseconds: 0.5 is 500 ms.
const MILLIS: f64 = 1000.0;

/// Characters a value's text takes, its unit aside.
const VALUE_CHARS: usize = 8;

/// Milliseconds under which [`Format::FineMillis`] shows a decimal.
const FINE_MILLIS_BELOW: f64 = 10.0;

/// How a value is shown: a knob for a sound, a slider for an amount, a
/// stepper (- 4 +) for a count, a fader (a slider standing up) for a
/// mixer's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Knob,
    Slider,
    Stepper,
    Fader,
}

/// How far a key, a wheel notch or a drag moves a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stride {
    /// A tenth of a step (Shift or Alt held).
    Fine,
    /// A step.
    #[default]
    Normal,
    /// Ten steps (Ctrl held); a drag goes as with [`Self::Normal`].
    Coarse,
}

impl Stride {
    /// The stride the modifiers held say: fine before coarse.
    #[must_use]
    pub const fn held(fine: bool, coarse: bool) -> Self {
        if fine {
            Self::Fine
        } else if coarse {
            Self::Coarse
        } else {
            Self::Normal
        }
    }
}

/// How the user reads and types a control's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// The number as it is.
    Number,
    /// A fraction, out of 100.
    Percent,
    /// Seconds, in milliseconds.
    Millis,
}

impl Reading {
    /// What the value is multiplied by to be read.
    const fn factor(self) -> f64 {
        match self {
            Self::Number => 1.0,
            Self::Percent => PERCENT,
            Self::Millis => MILLIS,
        }
    }
}

/// A control's range: `min`–`max` by `step`, `default` restored by a
/// double-click (`None`: the setting unset), logarithmic when asked and possible.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub style: Style,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: Option<f64>,
    log: bool,
    full_travel: bool,
    reading: Reading,
}

impl Spec {
    /// A control of `style` over `min`–`max`, on a grid of `step` from `min`.
    #[must_use]
    pub const fn new(style: Style, min: f64, max: f64, step: f64, default: f64) -> Self {
        Self { style, min, max, step, default: Some(default), log: false, full_travel: false, reading: Reading::Number }
    }

    #[must_use]
    pub const fn knob(min: f64, max: f64, step: f64, default: f64) -> Self {
        Self::new(Style::Knob, min, max, step, default)
    }

    #[must_use]
    pub const fn slider(min: f64, max: f64, step: f64, default: f64) -> Self {
        Self::new(Style::Slider, min, max, step, default)
    }

    /// A mixer's level: a slider standing up, the top its maximum.
    #[must_use]
    pub const fn fader(min: f64, max: f64, step: f64, default: f64) -> Self {
        Self::new(Style::Fader, min, max, step, default)
    }

    /// A count: whole steps only, one per click on its - and + buttons.
    #[must_use]
    pub const fn stepper(min: f64, max: f64, step: f64, default: f64) -> Self {
        Self::new(Style::Stepper, min, max, step, default)
    }

    /// The same control shown another way: its range, step and default kept,
    /// its style (a knob, a slider…) changed.
    #[must_use]
    pub const fn styled(self, style: Style) -> Self {
        Self { style, ..self }
    }

    /// No default: a double-click unsets the setting (a compose setting
    /// then follows its style).
    #[must_use]
    pub const fn unset_by_default(self) -> Self {
        Self { default: None, ..self }
    }

    /// A logarithmic scale; ignored (linear) unless `0 < min < max`.
    #[must_use]
    pub const fn log(self) -> Self {
        Self { log: self.min > 0.0 && self.max > self.min, ..self }
    }

    /// A logarithmic knob whose whole range takes `DRAG_RANGE_PX` of drag,
    /// not that many pixels per decade: a three-decade frequency would
    /// otherwise turn too fast.
    #[must_use]
    pub const fn log_full_travel(self) -> Self {
        Self { full_travel: true, ..self.log() }
    }

    /// A fraction shown and typed as a percentage: 0.5 is `50 %`.
    #[must_use]
    pub const fn percent(self) -> Self {
        Self { reading: Reading::Percent, ..self }
    }

    /// A time in seconds shown and typed in milliseconds: 0.5 is `500 ms`.
    #[must_use]
    pub const fn millis(self) -> Self {
        Self { reading: Reading::Millis, ..self }
    }

    /// How the user reads and types `value`: out of 100 for a [`Self::percent`]
    /// spec, in milliseconds for a [`Self::millis`] one.
    #[must_use]
    pub fn shown(&self, value: f64) -> f64 {
        // Rounded: 0.57 * 100 is not exactly 57.
        if self.reading == Reading::Number { value } else { round_to(value * self.reading.factor(), 2) }
    }

    /// The value of a number typed as [`Self::shown`] shows it.
    #[must_use]
    pub fn typed_shown(&self, number: f64) -> f64 {
        number / self.reading.factor()
    }

    /// The unit [`Self::shown`] reads in, if it adds one.
    #[must_use]
    pub const fn shown_unit(&self) -> Option<&'static str> {
        match self.reading {
            Reading::Number => None,
            Reading::Percent => Some("%"),
            Reading::Millis => Some("ms"),
        }
    }

    // Not `f64::clamp`: that keeps a NaN (a typed text that is no number
    // reaches here as one) and panics on a range upside down.
    fn clamp(&self, value: f64) -> f64 {
        value.max(self.min).min(self.max)
    }

    /// Where `value` sits, 0–1 (the knob's arc is 270° of it).
    #[must_use]
    pub fn fraction(&self, value: f64) -> f64 {
        let f = if self.log {
            (value.max(self.min).log10() - self.min.log10()) / (self.max.log10() - self.min.log10())
        } else {
            (value - self.min) / (self.max - self.min)
        };
        if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) }
    }

    /// The value at `position` (0–1) of a logarithmic range.
    fn log_value(&self, position: f64) -> f64 {
        let log_min = self.min.log10();
        10f64.powf(log_min + position * (self.max.log10() - log_min))
    }

    /// `raw` on the grid of `step` from `min` (the one grid of the control:
    /// its minimum and default are on it), inside the range.
    fn clamp_step(&self, raw: f64, step: f64) -> f64 {
        let on_grid = self.min + ((raw - self.min) / step).round() * step;
        // Without the float noise of the sum (-1 + 1.37 is 0.3700000000000001).
        self.clamp(round_to(on_grid, GRID_DECIMALS))
    }

    /// A knob dragged `dy` pixels up (negative: down) from `start`, by `stride`.
    #[must_use]
    pub fn drag(&self, start: f64, dy: f64, stride: Stride) -> f64 {
        let fine = stride == Stride::Fine;
        let step = if fine { self.step * 0.1 } else { self.step };
        let base = match (self.log, self.full_travel) {
            (true, true) => 1.0 / DRAG_RANGE_PX,
            (true, false) => (self.max.log10() - self.min.log10()) / DRAG_RANGE_PX,
            (false, _) => (self.max - self.min) / DRAG_RANGE_PX,
        };
        let sensitivity = if fine { base * 0.1 } else { base };
        if self.log {
            let pos = (self.fraction(start) + dy * sensitivity).clamp(0.0, 1.0);
            self.clamp_step(self.log_value(pos), step)
        } else {
            self.clamp_step(start + dy * sensitivity, step)
        }
    }

    /// An arrow key, or a wheel notch: one `stride` up or down. A knob
    /// keeps to its (fine) step; a slider is only kept in range. A stepper has no fine step.
    #[must_use]
    pub fn nudge(&self, value: f64, up: bool, stride: Stride) -> f64 {
        let fine = stride == Stride::Fine && self.style != Style::Stepper;
        let multiplier = match stride {
            Stride::Fine if fine => 0.1,
            Stride::Coarse => 10.0,
            _ => 1.0,
        };
        let delta = if up { 1.0 } else { -1.0 } * self.step * multiplier;
        match self.style {
            Style::Knob | Style::Stepper => {
                self.clamp_step(value + delta, if fine { self.step * 0.1 } else { self.step })
            }
            Style::Slider | Style::Fader => self.clamp(value + delta),
        }
    }

    /// A slider pressed or dragged at `fraction` of its width: the range
    /// input's value there, on the step grid.
    #[must_use]
    pub fn slider_at(&self, fraction: f64) -> f64 {
        let fraction = fraction.clamp(0.0, 1.0);
        let raw = if self.log { self.log_value(fraction) } else { self.min + fraction * (self.max - self.min) };
        self.clamp_step(raw, self.step)
    }

    /// A slider dragged finely (Shift) by `dfraction` of its width from `start`.
    #[must_use]
    pub fn slider_fine(&self, start: f64, dfraction: f64) -> f64 {
        let raw = if self.log {
            self.log_value((self.fraction(start) + dfraction * 0.1).clamp(0.0, 1.0))
        } else {
            start + dfraction * (self.max - self.min) * 0.1
        };
        self.clamp_step(raw, self.step * 0.1)
    }

    /// A number typed in: a knob or a stepper on its step grid, a
    /// slider in range.
    #[must_use]
    pub fn typed(&self, number: f64) -> f64 {
        match self.style {
            Style::Knob | Style::Stepper => self.clamp_step(number, self.step),
            Style::Slider | Style::Fader => self.clamp(number),
        }
    }
}

// ─── Display ─────────────────────────────────────────────────────────────────

/// How a value is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    /// Two decimals at most: `0.5`, `0.33`.
    TwoDecimals,
    /// The number as is.
    Plain,
    /// A fraction as a percentage: `50 %` for 0.5.
    Percent,
    /// A pan: `L 20`, `center`, `R 20`.
    Pan,
    /// A chance out of 100: `50 %`.
    Chance,
    /// Knob bar pitch: `+3`.
    SignedPlain,
    /// Whole milliseconds: `250 ms`.
    Millis,
    /// Filter frequency: `850 Hz`, `1.2 kHz`.
    Freq,
    /// Exactly two decimals: `0.50`.
    Fixed2,
    /// Exactly one decimal: `0.5`.
    Fixed1,
    /// A gain in dB with its sign: `+1.0`.
    SignedFixed1,
    /// Auto density: `Form` below 0 (the density follows the form), else a percentage.
    Density,
    /// A seed: `new` below 1 (a new line each time).
    Seed,
    /// A level in dB, one decimal: `-18.0 dB`.
    Decibels,
    /// A gain in dB with its sign and unit: `+1.0 dB`.
    SignedDecibels,
    /// A compressor ratio, one decimal: `4.0:1`.
    Ratio,
    /// Milliseconds, one decimal under 10: `2.5 ms`, `120 ms`.
    FineMillis,
    /// Seconds in milliseconds, as [`Self::FineMillis`]: `2.0 ms` for 0.002.
    SecondsAsMillis,
}

impl Format {
    /// The value's text.
    #[must_use]
    pub fn text(self, v: f64) -> String {
        match self {
            Self::TwoDecimals => two_decimals(v),
            Self::Plain => num::text(v),
            Self::Percent => num::text((v * PERCENT).round()),
            Self::Pan => pan_label(v),
            Self::Chance => num::text(v.round()),
            Self::SignedPlain => format!("{}{}", if v >= 0.0 { "+" } else { "" }, num::text(v)),
            Self::Millis => format!("{} ms", num::text(v.round())),
            Self::Freq => hertz_label(if v.is_finite() { v } else { 20.0 }),
            Self::Fixed2 => to_fixed_text(v, 2),
            Self::Fixed1 => to_fixed_text(v, 1),
            Self::SignedFixed1 | Self::SignedDecibels => {
                format!("{}{}", if v >= 0.0 { "+" } else { "" }, to_fixed_text(v, 1))
            }
            Self::Decibels => to_fixed_text(v, 1),
            Self::Ratio => format!("{}:1", to_fixed_text(v, 1)),
            Self::FineMillis => {
                let digits = if v < FINE_MILLIS_BELOW { 1 } else { 0 };
                format!("{} ms", to_fixed_text(v, digits))
            }
            Self::SecondsAsMillis => Self::FineMillis.text(v * MILLIS),
            Self::Seed => {
                if v < 1.0 {
                    "new".to_owned()
                } else {
                    num::text(v)
                }
            }
            Self::Density => {
                if v < 0.0 {
                    "Form".to_owned()
                } else {
                    Self::Percent.value(v, "")
                }
            }
        }
    }

    /// The unit the format gives its text, if any: `%` for a percentage.
    #[must_use]
    pub const fn unit(self) -> &'static str {
        match self {
            Self::Percent | Self::Chance => "%",
            Self::Decibels | Self::SignedDecibels => "dB",
            _ => "",
        }
    }

    /// The text fitted to [`VALUE_CHARS`] characters, then the unit (the format's own when `unit` is empty).
    #[must_use]
    pub fn value(self, v: f64, unit: &str) -> String {
        let unit = if unit.is_empty() { self.unit() } else { unit };
        let text = fit_decimals(self.text(v), VALUE_CHARS);
        if unit.is_empty() { text } else { format!("{text} {unit}") }
    }
}

/// A number's `text` in `width` characters when it is longer: its decimals
/// rounded off, as many as fit. Its whole part and its sign are kept, even
/// past `width` (a value cut short would read ten times smaller); a text that
/// is not a plain number is kept as it is.
fn fit_decimals(text: String, width: usize) -> String {
    if text.chars().count() <= width {
        return text;
    }
    let (sign, digits) = text.strip_prefix('+').map_or(("", text.as_str()), |digits| ("+", digits));
    let (Some(point), Ok(v)) = (digits.find('.'), digits.parse::<f64>()) else { return text };
    let decimals = width.saturating_sub(sign.len() + point + 1);
    let decimals = i32::try_from(decimals).unwrap_or(i32::MAX);
    format!("{sign}{}", num::text(round_to(v, decimals)))
}

/// `v` with two decimals at most (`0.5`, `0.33`).
#[must_use]
pub fn two_decimals(v: f64) -> String {
    num::text(round_to(v, 2))
}

/// `v` with exactly `digits` decimals, rounded as [`round_to`] does (the
/// formatter alone would round an exact tie such as 0.125 to even).
#[must_use]
pub fn to_fixed_text(v: f64, digits: usize) -> String {
    let rounded = round_to(v, i32::try_from(digits).unwrap_or(i32::MAX));
    format!("{rounded:.digits$}")
}

#[cfg(test)]
mod tests;
