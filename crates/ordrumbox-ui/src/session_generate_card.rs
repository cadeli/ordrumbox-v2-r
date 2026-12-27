//! The generation card's widgets, on the live bar (`view/live_bar.rs`), in
//! every view: the pattern's style and ♫, the drum, bass and chord lines,
//! its scale and key, quantize and clear, its groove and the groove's
//! amount, energy and complexity (variation is on the live card). In the
//! song view they act on the pattern selected in the song.

use ordrumbox_core::pattern::GROOVE_AMOUNT_RANGE;
use ordrumbox_core::pattern_macros::{MACRO_MAX, MACRO_NEUTRAL};
use ordrumbox_core::scales::OCTAVE;
use ordrumbox_core::{Pattern, num};
use ordrumbox_logic::generate;

use super::Session;
use super::session_header::command_buttons;
use super::session_labels::style_label;
use super::session_panel::PanelLayout;
use crate::command::Command;
use crate::control::{Format, Spec};
use crate::editors;
use crate::font;
use crate::panel::{Id, Item, Kind};
use crate::view::{self, GenerateControls};

/// The edit buttons (humanize and compact are in the Edit menu).
const EDIT_BUTTONS: [(&str, Command); 2] = [("QUANT", Command::Quantize), ("CLEAR", Command::ClearPattern)];
/// The line buttons: new lines for that part, once.
const PART_BUTTONS: [(&str, Command); 3] =
    [("DRUMS", Command::GenerateDrums), ("BASS", Command::GenerateBass), ("CHORDS", Command::GenerateChords)];

impl Session {
    /// The generation card's controls over `pattern`, at `c`.
    pub(super) fn generation_items(&self, layout: &mut PanelLayout, pattern: &Pattern, c: &GenerateControls) {
        let styles = self.generators.shown_styles();
        let style = generate::pattern_style_name(pattern).unwrap_or_default();
        let values: Vec<String> =
            std::iter::once(String::new()).chain(styles.list.iter().map(|s| s.name.clone())).collect();
        let labels: Vec<String> =
            std::iter::once("random".to_owned()).chain(styles.list.iter().map(style_label)).collect();
        let selected = styles.get(&style).and_then(|st| values.iter().position(|v| *v == st.name)).unwrap_or(0);
        layout.items.push(Item::new(Some(Id::StyleList), c.style, Kind::Select { values, labels, selected }));
        let button = Kind::Button { label: font::REGENERATE.into(), on: false };
        layout.items.push(Item::new(Some(Id::GeneratePattern), c.generate, button));
        command_buttons(layout, &PART_BUTTONS, c.parts);
        layout.items.push(Item::new(Some(Id::PatternScale), c.scale, scale_spin(pattern)));
        layout.items.push(Item::new(Some(Id::PatternKey), c.key, key_spin(pattern)));
        command_buttons(layout, &EDIT_BUTTONS, c.edit_buttons);
        let groove = editors::Choice::select(editors::groove_names(), editors::groove_name(&pattern.groove)).kind();
        layout.items.push(Item::new(Some(Id::PatternGroove), c.groove, groove));
        let (min, max) = GROOVE_AMOUNT_RANGE;
        let spec = Spec::knob(min, max, 0.01, min).percent();
        let amount = pattern.groove_amount;
        let label = Some(view::GROOVE_AMOUNT_LABEL.into());
        let kind = Kind::Value { spec, value: amount, label, text: Format::Percent.value(amount, ""), lfo: false };
        layout.items.push(Item::new(Some(Id::PatternGrooveAmount), c.groove_amount, kind));
        for (rect, (m, label)) in c.macros.iter().zip(view::MACROS) {
            let value = pattern.macros.get(m);
            let spec = Spec::knob(0.0, MACRO_MAX, 1.0, MACRO_NEUTRAL);
            let kind = Kind::labelled_value(spec, value, label, num::text(value), false);
            layout.items.push(Item::new(Some(Id::Macro(m)), *rect, kind));
        }
    }
}

/// The scale spin: the scales a pattern is generated in, its own selected
/// (else the first, the sections' natural minor).
fn scale_spin(pattern: &Pattern) -> Kind {
    let names = generate::scale_names();
    let current = scale_name(pattern);
    let selected = names.iter().position(|n| *n == current).unwrap_or(0);
    let labels = names.iter().map(|n| short_scale(n).to_owned()).collect();
    Kind::spin(names.iter().map(|n| (*n).to_owned()).collect(), labels, selected)
}

/// The name of the scale `pattern` is in: its own, else the sections', as the spin shows it.
pub(super) fn scale_name(pattern: &Pattern) -> String {
    let names = generate::scale_names();
    let own = generate::pattern_scale(pattern).filter(|own| names.contains(&own.as_str()));
    own.unwrap_or_else(|| names.first().map_or_else(String::new, |name| (*name).to_owned()))
}

/// The key `pattern` is in: the semitones above C, 0–11.
pub(super) fn key_offset(pattern: &Pattern) -> i32 {
    // A whole number of semitones from the file; rounding is meant.
    (generate::pattern_key(pattern).round() as i32).rem_euclid(OCTAVE)
}

/// A scale's name short enough for the spin's screen.
pub(super) fn short_scale(name: &str) -> &str {
    match name {
        "natural minor" => "minor",
        "pentatonic minor" => "penta minor",
        "pentatonic major" => "penta major",
        "blues scale" => "blues",
        "harmonic minor" => "harm. minor",
        other => other,
    }
}

/// The key spin: the semitones the generated lines move up, 0–11.
fn key_spin(pattern: &Pattern) -> Kind {
    let current = key_offset(pattern);
    let values: Vec<String> = (0..OCTAVE).map(|k| k.to_string()).collect();
    let labels = (0..OCTAVE).map(|k| format!("key +{k}")).collect();
    Kind::spin(values, labels, usize::try_from(current).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::super::session_song::tests::session;
    use crate::command::Command;
    use crate::panel::{self, Id};
    use crate::test_support::SIZE;
    use crate::test_support::click;
    use crate::view;

    #[test]
    fn the_song_view_generates_the_pattern_selected_without_leaving_it() {
        let mut s = session();
        assert!(s.is_song_view_open());
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        for id in [Id::GeneratePattern, Id::StyleList, Id::Command(Command::GenerateDrums), Id::PatternGroove] {
            assert!(panel::find(&items, id).is_some(), "{id:?} in the song view");
        }
        // The rects are those of the pattern view: the card never moves.
        let drums = view::live_bar(SIZE.0, SIZE.1, SIZE.2).generate.parts[0];
        assert_eq!(panel::find(&items, Id::Command(Command::GenerateDrums)).map(|i| i.rect), Some(drums));
        let pattern_index = s.pattern_index;
        click(&mut s, drums.x + drums.w / 2, drums.y + drums.h / 2);
        s.mouse_up();
        assert_eq!(s.editor.history().next_undo(), Some("Generate drums"));
        assert!(s.is_song_view_open(), "still the song view");
        assert_eq!(s.pattern_index, pattern_index, "the pattern selected");
    }
}
