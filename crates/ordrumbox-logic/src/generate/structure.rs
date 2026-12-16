//! The song form the generation follows: the section
//! (intro, chorus, verse, break…) a loop falls in and its harmony, the keys
//! and scales a pattern draws. Styles are in `assets/data/styles.json`.

use ordrumbox_core::Rng;
use ordrumbox_core::json::Value;

use super::{num, table, text};

fn structure_table(name: &str) -> Option<&'static Value> {
    table("structure").get(name)
}

/// The items of structure list `name`; none when the table lacks it.
fn structure_list(name: &str) -> &'static [Value] {
    structure_table(name).and_then(Value::as_array).unwrap_or_default()
}

/// The string items of a structure list (`scales`).
fn names(name: &str) -> Vec<&'static str> {
    structure_list(name).iter().filter_map(Value::as_str).collect()
}

/// A tonal centre, 0 more often than the others.
pub(crate) fn random_key_offset(rng: &mut Rng) -> f64 {
    let offsets: Vec<f64> = structure_list("keyOffsets").iter().filter_map(Value::as_f64).collect();
    rng.pick(&offsets).copied().unwrap_or(0.0)
}

/// The scales a pattern is generated in, as `random_scale` draws them.
#[must_use]
pub fn scale_names() -> Vec<&'static str> {
    names("scales")
}

/// A scale drawn from the catalog's, none when it has none.
pub(crate) fn random_scale(rng: &mut Rng) -> Option<String> {
    rng.pick(&names("scales")).map(|s| (*s).to_owned())
}

/// The scale of a section the harmonic table leaves out.
const SECTION_SCALE: &str = "natural minor";

/// The harmony of a section of the song form.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SectionHarmony {
    /// Semitones off the pattern's key.
    pub root: f64,
    /// A scale name.
    pub scale: String,
}

/// The harmony of a section: its root plus the style's chord
/// progression step (none on breaks and outros), and its scale.
pub(crate) fn section_harmony(progression: &[f64], section: Section, loop_in_element: u64) -> SectionHarmony {
    let table = structure_table("harmonicTable").and_then(|t| t.get(section.name()));
    let root = table.and_then(|t| num(t, "root")).unwrap_or(0.0);
    let scale = table.and_then(|t| text(t, "scale")).unwrap_or(SECTION_SCALE).to_owned();
    let offset = if progression.is_empty() || matches!(section, Section::Break | Section::Outro) {
        0.0
    } else {
        usize::try_from(loop_in_element).ok().and_then(|i| progression.get(i % progression.len())).map_or(0.0, |v| *v)
    };
    SectionHarmony { root: root + offset, scale }
}

/// A section of the song form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Intro,
    Verse,
    Chorus,
    /// A loop or two that drops the drums.
    Break,
    Bridge,
    Outro,
}

impl Section {
    pub const ALL: [Self; 6] = [Self::Intro, Self::Verse, Self::Chorus, Self::Break, Self::Bridge, Self::Outro];

    /// Its name in `generators.json`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Intro => "intro",
            Self::Verse => "verse",
            Self::Chorus => "chorus",
            Self::Break => "break",
            Self::Bridge => "bridge",
            Self::Outro => "outro",
        }
    }

    /// The section named `name`, if any.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// Where a loop sits in the song form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionElement {
    pub section: Section,
    /// Which occurrence of that section, from 1.
    pub number: u32,
    /// Which loop of the section, from 0.
    pub loop_in_element: u64,
    /// The last loop before the next section.
    pub is_last_loop_before_change: bool,
    /// The loops the section lasts.
    pub element_loop_count: u64,
}

/// The song form: sections and their lengths in loops, repeating.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure {
    sections: Vec<(Section, u64)>,
}

impl Default for Structure {
    /// The default form: intro 4, chorus 8, verse 8, break 1, chorus 8, verse 8,
    /// break 1, bridge 4, verse 8, outro 4 (54 loops). The form is built in:
    /// a test checks that every section is known and has loops.
    fn default() -> Self {
        let sections = structure_list("sections")
            .iter()
            .filter_map(|s| Some((Section::from_name(text(s, "name")?)?, num(s, "loops").unwrap_or(0.0) as u64)))
            .filter(|(_, loops)| *loops > 0)
            .collect();
        Self { sections }
    }
}

impl Structure {
    /// The loops of the whole form.
    #[must_use]
    pub fn loop_count(&self) -> u64 {
        self.sections.iter().map(|(_, loops)| loops).sum()
    }

    /// The section loop `index` falls in (the form repeats).
    #[expect(clippy::expect_used, reason = "the built-in form has sections with loops (tested)")]
    #[must_use]
    pub fn element(&self, index: u64) -> SectionElement {
        let in_song = index % self.loop_count().max(1);
        let mut cursor = 0;
        let mut counters: Vec<(Section, u32)> = Vec::new();
        let mut elements = self.sections.iter().map(|&(section, loops)| {
            let number = match counters.iter_mut().find(|(s, _)| *s == section) {
                Some((_, count)) => {
                    *count += 1;
                    *count
                }
                None => {
                    counters.push((section, 1));
                    1
                }
            };
            let start = cursor;
            cursor += loops;
            (section, number, start, loops)
        });
        let (section, number, start, loops) =
            elements.find(|&(_, _, start, loops)| in_song < start + loops).expect("the form has loops");
        let loop_in_element = in_song - start;
        SectionElement {
            section,
            number,
            loop_in_element,
            is_last_loop_before_change: loop_in_element + 1 == loops,
            element_loop_count: loops,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_form_has_named_sections_with_loops() {
        let structure = Structure::default();
        let sections: Vec<_> = structure.sections.iter().map(|(section, loops)| (section.name(), *loops)).collect();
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
        assert_eq!(structure.loop_count(), 54);
    }

    #[test]
    fn a_loop_falls_in_its_section_and_the_form_repeats() {
        let structure = Structure::default();
        let second_chorus = structure.element(4 + 8 + 8 + 1 + 7);
        assert_eq!((second_chorus.section, second_chorus.number), (Section::Chorus, 2));
        assert_eq!((second_chorus.loop_in_element, second_chorus.is_last_loop_before_change), (7, true));
        assert_eq!(structure.element(54), structure.element(0));
        assert_eq!(structure.element(0).section, Section::Intro);
    }
}
