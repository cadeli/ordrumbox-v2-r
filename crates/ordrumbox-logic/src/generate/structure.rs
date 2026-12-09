//! The song form the generation follows: the section
//! (intro, chorus, verse, break…) a loop falls in and its harmony, the keys
//! and scales a pattern draws. Styles are in `assets/data/styles.json`.

use ordrumbox_core::Rng;
use ordrumbox_core::json::Value;

use super::{num, table, text};

fn structure_table(name: &str) -> Option<&'static Value> {
    table("structure").get(name)
}

/// The string items of a structure list (`scales`).
fn names(name: &str) -> Vec<&'static str> {
    structure_table(name).and_then(Value::as_array).unwrap_or_default().iter().filter_map(Value::as_str).collect()
}

/// A tonal centre, 0 more often than the others.
pub(crate) fn random_key_offset(rng: &mut Rng) -> f64 {
    let offsets: Vec<f64> = structure_table("keyOffsets")
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    rng.pick(&offsets).copied().unwrap_or(0.0)
}

/// The scales a pattern is generated in, as `random_scale` draws them.
#[must_use]
pub fn scale_names() -> Vec<&'static str> {
    names("scales")
}

/// A scale drawn from the catalog's, empty when it has none.
pub(crate) fn random_scale(rng: &mut Rng) -> String {
    rng.pick(&names("scales")).map_or_else(String::new, |s| (*s).to_owned())
}

/// The scale of a section the harmonic table leaves out.
const SECTION_SCALE: &str = "natural minor";

/// The harmony of a section: its root plus the style's chord
/// progression step (none on breaks and outros), and its scale.
pub(crate) fn section_harmony(progression: &[f64], section: &str, loop_in_element: u64) -> (f64, String) {
    let table = structure_table("harmonicTable").and_then(|t| t.get(section));
    let root = table.and_then(|t| num(t, "root")).unwrap_or(0.0);
    let scale = table.and_then(|t| text(t, "scale")).unwrap_or(SECTION_SCALE).to_owned();
    let offset = if !progression.is_empty() && section != "break" && section != "outro" {
        progression[(loop_in_element % progression.len() as u64) as usize]
    } else {
        0.0
    };
    (root + offset, scale)
}

/// Where a loop sits in the song form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionElement {
    /// `intro`, `chorus`, `verse`, `break`, `bridge`, `outro`.
    pub name: String,
    /// Which occurrence of that section, from 1.
    pub number: u32,
    pub loop_in_element: u64,
    /// The last loop before the next section.
    pub is_last_loop_before_change: bool,
    pub element_loops: u64,
}

/// The song form: sections and their lengths in loops, repeating.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure {
    sections: Vec<(String, u64)>,
}

impl Default for Structure {
    /// The default form: intro 4, chorus 8, verse 8, break 1, chorus 8, verse 8,
    /// break 1, bridge 4, verse 8, outro 4 (54 loops). The form is built in:
    /// a test checks that every section has a name and loops.
    fn default() -> Self {
        let sections = structure_table("sections")
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            .map(|s| (text(s, "name").unwrap_or_default().to_owned(), num(s, "loops").unwrap_or(0.0) as u64))
            .filter(|(name, loops)| !name.is_empty() && *loops > 0)
            .collect();
        Self { sections }
    }
}

impl Structure {
    pub fn total_loops(&self) -> u64 {
        self.sections.iter().map(|(_, loops)| loops).sum()
    }

    /// The section loop `index` falls in (the form repeats).
    #[expect(clippy::expect_used, reason = "the built-in form has sections with loops (tested)")]
    #[must_use]
    pub fn element(&self, index: u64) -> SectionElement {
        let in_song = index % self.total_loops().max(1);
        let mut cursor = 0;
        let mut counters: Vec<(&str, u32)> = Vec::new();
        let mut elements = self.sections.iter().map(|(name, loops)| {
            let number = match counters.iter_mut().find(|(n, _)| n == name) {
                Some((_, c)) => {
                    *c += 1;
                    *c
                }
                None => {
                    counters.push((name, 1));
                    1
                }
            };
            let start = cursor;
            cursor += loops;
            (name, number, start, *loops)
        });
        let (name, number, start, loops) =
            elements.find(|&(_, _, start, loops)| in_song < start + loops).expect("the form has loops");
        let loop_in_element = in_song - start;
        SectionElement {
            name: name.clone(),
            number,
            loop_in_element,
            is_last_loop_before_change: loop_in_element + 1 == loops,
            element_loops: loops,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_form_has_named_sections_with_loops() {
        let structure = Structure::default();
        let sections: Vec<_> = structure.sections.iter().map(|(name, loops)| (name.as_str(), *loops)).collect();
        let expected = [
            ("intro", 4),
            ("chorus", 8),
            ("verse", 8),
            ("break", 1),
            ("chorus", 8),
            ("verse", 8),
            ("break", 1),
            ("bridge", 4),
            ("verse", 8),
            ("outro", 4),
        ];
        assert_eq!(sections, expected);
        assert_eq!(structure.total_loops(), 54);
    }

    #[test]
    fn a_loop_falls_in_its_section_and_the_form_repeats() {
        let structure = Structure::default();
        let second_chorus = structure.element(4 + 8 + 8 + 1 + 7);
        assert_eq!((second_chorus.name.as_str(), second_chorus.number), ("chorus", 2));
        assert_eq!((second_chorus.loop_in_element, second_chorus.is_last_loop_before_change), (7, true));
        assert_eq!(structure.element(54), structure.element(0));
        assert_eq!(structure.element(0).name, "intro");
    }
}
