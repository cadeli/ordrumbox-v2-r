//! The filter, delay, reverb and saturation types of a track's strip, and the names the files
//! write them as.

use crate::json::Value;
use crate::record::JsonField;

/// Lowest frequency a filter cutoff can take, in Hz.
pub const MIN_FILTER_FREQ: f64 = 20.0;
/// Highest frequency a filter cutoff can take, in Hz.
pub const MAX_FILTER_FREQ: f64 = 20_000.0;

/// An enum of named types: its variants, each with the name a file writes,
/// and its default. A file's unknown name is refused (its `Issue` lists the
/// names known), so the field keeps its default.
macro_rules! named_types {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident => $text:literal, )*
        }
        default $default:ident;
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $( $(#[$vmeta])* $variant, )*
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl $name {
            /// Every type, in the order the files' names are listed.
            pub const ALL: &'static [Self] = &[$( Self::$variant ),*];

            /// The name a file writes.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $( Self::$variant => $text, )*
                }
            }

            /// The type a file's `name` stands for; `None` for an unknown name.
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $( $text => Some(Self::$variant), )*
                    _ => None,
                }
            }
        }

        /// A name of [`Self::ALL`].
        impl JsonField for $name {
            fn from_json(value: &Value) -> Option<Self> {
                value.as_str().and_then(Self::from_name)
            }
            fn to_json(&self) -> Value {
                Value::from(self.name())
            }
            fn refusal(value: &Value) -> String {
                if value.as_str().is_none() {
                    return crate::record::refusal(value);
                }
                let names: Vec<&str> = Self::ALL.iter().map(|t| t.name()).collect();
                format!("unknown name ({}), default kept; one of {}", value.to_json(), names.join(", "))
            }
        }
    };
}

named_types! {
    /// A track's filter: `Allpass` skips it.
    pub enum FilterType {
        Allpass => "allpass",
        Lowpass => "lowpass",
        Highpass => "highpass",
        Bandpass => "bandpass",
        Notch => "notch",
    }
    default Allpass;
}

named_types! {
    /// A track's delay: `None` skips it, `Slap` plays one echo, `Tape` has
    /// wow and a darker feedback, `PingPong` starts on the left and
    /// alternates. A track that does not say plays `Tape` (its `delayMix`
    /// turns it on).
    pub enum DelayType {
        None => "none",
        Slap => "slap",
        Tape => "tape",
        PingPong => "pingpong",
    }
    default Tape;
}

named_types! {
    /// A track's reverb: `None` skips it, the others are rooms of their own
    /// (`ordrumbox_engine::strip_settings`).
    pub enum ReverbType {
        None => "none",
        Room => "room",
        Hall => "hall",
        Plate => "plate",
        Spring => "spring",
        Gated => "gated",
    }
    default None;
}

named_types! {
    /// The curve of a track's saturation: `Soft` rounds, `Hard` clips,
    /// `Tape` and `Tube` bend one side more, `Fold` turns the peaks back down.
    pub enum SaturationType {
        Soft => "soft",
        Hard => "hard",
        Tape => "tape",
        Tube => "tube",
        Fold => "fold",
    }
    default Soft;
}

/// How steeply a track's filter cuts. A file writes it in dB per octave:
/// 12, or 24 (two stages); a number between reads as the nearer, one
/// outside is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterSlope {
    #[default]
    Db12,
    Db24,
}

impl FilterSlope {
    /// From this many dB per octave up, two stages.
    const DB24_FROM: f64 = 18.0;

    /// Its dB per octave.
    #[must_use]
    pub const fn db_per_octave(self) -> f64 {
        match self {
            Self::Db12 => 12.0,
            Self::Db24 => 24.0,
        }
    }
}

/// A number of dB per octave.
impl JsonField for FilterSlope {
    fn from_json(value: &Value) -> Option<Self> {
        let range = Self::Db12.db_per_octave()..=Self::Db24.db_per_octave();
        let db = value.as_f64().filter(|db| range.contains(db))?;
        Some(if db < Self::DB24_FROM { Self::Db12 } else { Self::Db24 })
    }
    fn to_json(&self) -> Value {
        Value::Number(self.db_per_octave())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slope_reads_as_the_nearer_of_12_and_24() {
        let read = |db: f64| FilterSlope::from_json(&Value::Number(db));
        assert_eq!(
            (read(12.0), read(17.9), read(18.0), read(24.0)),
            (Some(FilterSlope::Db12), Some(FilterSlope::Db12), Some(FilterSlope::Db24), Some(FilterSlope::Db24))
        );
        assert_eq!(FilterSlope::Db24.to_json(), Value::Number(24.0));
        assert_eq!(FilterSlope::from_json(&Value::from("24")), None);
        for refused in [0.0, -5.0, 6.0, 96.0] {
            assert_eq!(read(refused), None, "{refused}: refused, so the load says it");
        }
    }

    #[test]
    fn each_type_reads_back_its_name() {
        for &t in FilterType::ALL {
            assert_eq!(FilterType::from_json(&t.to_json()), Some(t));
        }
        for &t in DelayType::ALL {
            assert_eq!(DelayType::from_json(&t.to_json()), Some(t));
        }
        for &t in ReverbType::ALL {
            assert_eq!(ReverbType::from_json(&t.to_json()), Some(t));
        }
        for &t in SaturationType::ALL {
            assert_eq!(SaturationType::from_json(&t.to_json()), Some(t));
        }
    }

    #[test]
    fn an_unknown_name_is_refused_with_the_names_known() {
        assert_eq!(FilterType::from_json(&Value::from("Lowpass")), None);
        assert_eq!(ReverbType::from_json(&Value::from("Hall")), None, "a reverb named in capitals is said");
        assert_eq!(DelayType::from_json(&Value::from(1)), None);
        let message = DelayType::refusal(&Value::from("echo"));
        assert_eq!(message, r#"unknown name ("echo"), default kept; one of none, slap, tape, pingpong"#);
        assert_eq!(DelayType::refusal(&Value::from(1)), crate::record::refusal(&Value::from(1)));
    }
}
