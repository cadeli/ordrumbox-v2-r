//! The master bus settings as `settings.json` holds them (`settings.master`).

use ordrumbox_dsp::MasterSettings;

use crate::settings_section::Section;

/// The key of the compressor's switch, on when the others are off: true leaves the compressor out.
pub const COMP_BYPASS: &str = "compBypass";

/// The keys of the stages' switches, booleans apart from [`KEYS`]. All but [`COMP_BYPASS`] are true when the stage plays.
pub const SWITCHES: [&str; 5] = [COMP_BYPASS, "lowcutOn", "presenceOn", "saturationOn", "limiterOn"];

/// The numeric settings' keys ([`SWITCHES`] are apart).
pub const KEYS: [&str; 13] = [
    "volume",
    "preGain",
    "threshold",
    "ratio",
    "attack",
    "release",
    "knee",
    "makeup",
    "multiband",
    "lowcut",
    "presence",
    "saturation",
    "ceiling",
];

/// `settings.master`; `hicut` was the high cut of earlier releases.
pub const SECTION: Section<MasterSettings> =
    Section::new("master", (&KEYS, &SWITCHES), field, MasterSettings::clamped).without(&["hicut"]);

/// The field holding setting `key`; `key` is one of [`KEYS`] or [`SWITCHES`].
#[expect(clippy::panic, reason = "an invariant: `SECTION` asks only for its own keys, each tested")]
fn field<'a>(master: &'a mut MasterSettings, key: &str) -> &'a mut f32 {
    match key {
        "volume" => &mut master.master,
        "preGain" => &mut master.pre_gain,
        "threshold" => &mut master.threshold,
        "ratio" => &mut master.ratio,
        "attack" => &mut master.attack,
        "release" => &mut master.release,
        "knee" => &mut master.knee,
        "makeup" => &mut master.makeup,
        "multiband" => &mut master.multiband,
        "lowcut" => &mut master.lowcut,
        "saturation" => &mut master.saturation,
        "presence" => &mut master.presence,
        "ceiling" => &mut master.ceiling,
        COMP_BYPASS => &mut master.bypass,
        "lowcutOn" => &mut master.lowcut_on,
        "presenceOn" => &mut master.presence_on,
        "saturationOn" => &mut master.saturation_on,
        "limiterOn" => &mut master.limiter_on,
        _ => panic!("no master setting {key:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_core::json::{self, Value};

    #[test]
    fn every_key_has_its_own_field() {
        SECTION.assert_every_key_has_its_own_field(MasterSettings::default());
    }

    #[test]
    fn settings_round_trip_over_the_defaults() {
        let (master, issues) = SECTION.read_json(
            &json::parse(r#"{"volume":1.5,"compBypass":true,"hicut":18500,"lowcut":9999,"ratio":"x","gain":1}"#)
                .unwrap(),
        );
        assert_eq!((master.master, master.bypass, master.lowcut, master.ratio), (1.5, 1.0, 500.0, 3.0));
        assert_eq!(
            issues,
            [
                "master.ratio: not a number (\"x\"), default kept",
                "master.gain: unknown setting, ignored",
                "master.lowcut: 9999 out of range, 500 used",
            ]
        );
        assert_eq!(SECTION.read_json(&SECTION.to_json(&master)), (master, Vec::new()));
        assert_eq!(SECTION.to_json(&MasterSettings::default()).get("compBypass"), Some(&Value::Bool(false)));
    }
}

#[cfg(test)]
mod files_tests;
