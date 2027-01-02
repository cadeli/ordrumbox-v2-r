//! The kit editor's state: the sample selected and what was measured of it,
//! the table's scroll (`kit_editor/sample_list.rs`), the map of sounds in its
//! place (`kit_editor/open_map.rs`) and the handle of a waveform held
//! (`kit_editor/wave_drag.rs`). It reads the kits it is given and knows
//! nothing of the session, which edits them (`session_kit.rs`).

mod open_map;
mod sample_list;
mod wave_drag;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ordrumbox_core::num::step_index;
use ordrumbox_core::wording::count_label;
use ordrumbox_dsp::SampleBuffer;
use ordrumbox_engine::analysis::{self, Analysis, SoundTraits, sound_traits};
use ordrumbox_engine::kit::{Kit, folder};

use crate::view::KitLayout;
pub(crate) use open_map::OpenMap;
use ordrumbox_system::kits::KitSet;
pub(crate) use sample_list::SampleList;
pub(crate) use wave_drag::{Wave, WaveDrag};

/// The kit editor: what it shows of the current kit.
#[derive(Debug, Default)]
pub(crate) struct KitEditor {
    /// The sample selected in the current kit, when the editor is open.
    sample: Option<usize>,
    /// Analysis of the sample shown, by url.
    analysis: Option<(String, Analysis)>,
    /// Where the kit and the sample shown are read from (folder, file),
    /// found with the analysis: looking costs a file system call a sample.
    files: (String, Option<PathBuf>),
    /// How the table of samples is scrolled.
    list: SampleList,
    /// The map of the sounds a track could play, when it takes the table's place.
    map: Option<OpenMap>,
    /// The traits of the samples the map has shown so far, by path.
    traits: RefCell<HashMap<String, SoundTraits>>,
    /// A handle of a sample's waveform held by the mouse.
    wave_drag: Option<WaveDrag>,
}

impl KitEditor {
    pub(crate) const fn is_open(&self) -> bool {
        self.sample.is_some()
    }

    /// The editor closed, its sample unselected; it opens on the table again.
    pub(crate) fn close(&mut self) {
        self.sample = None;
        self.map = None;
    }

    // ─── The sample selected ─────────────────────────────────────────────────

    /// The sample selected in the current kit, when the editor is open.
    pub(crate) const fn sample(&self) -> Option<usize> {
        self.sample
    }

    /// Sample `sample` selected, the editor opened if it was not.
    pub(crate) fn select(&mut self, sample: usize) {
        self.sample = Some(sample);
    }

    /// The sample `delta` rows under the one selected, round the `count` of
    /// the kit; whether there is one.
    pub(crate) fn step(&mut self, delta: isize, count: usize) -> bool {
        let Some(sample) = self.sample.filter(|_| count > 0) else { return false };
        self.sample = Some(step_index(sample, delta, count));
        true
    }

    /// The sample selected kept within the `count` of the kit.
    pub(crate) fn keep_within(&mut self, count: usize) {
        self.sample = self.sample.map(|sample| sample.min(count.saturating_sub(1)));
    }

    // ─── What was measured ───────────────────────────────────────────────────

    /// What is shown of the sample selected in kit `kit_index` of `kits`:
    /// its analysis, computed when it changes, and where it is read from.
    pub(crate) fn measure(&mut self, kits: &KitSet, kit_index: usize) {
        let path = self.sample.and_then(|s| kits.sample(kit_index, s)).map(|s| s.path.clone());
        match path {
            Some(path) if self.analysis_of(&path).is_some() => {}
            Some(path) => self.analysis = kits.buffer(&path).map(|b| (path.clone(), analysis::analyze(b))),
            None => self.analysis = None,
        }
        self.files = match (self.sample, kits.kits().get(kit_index)) {
            (Some(sample), Some(kit)) => {
                (kit_folder(kits, kit), kit.samples.get(sample).and_then(|s| kits.file(&s.path)))
            }
            _ => (String::new(), None),
        };
    }

    /// The samples changed: nothing measured of them holds any more.
    pub(crate) fn forget_measures(&mut self) {
        self.analysis = None;
        self.traits.borrow_mut().clear();
    }

    /// The analysis of the sample shown, if it is the one of `path`.
    pub(crate) fn analysis_of(&self, path: &str) -> Option<&Analysis> {
        self.analysis.as_ref().filter(|(of, _)| of == path).map(|(_, analysis)| analysis)
    }

    /// The folder the kit shown is read from.
    pub(crate) fn folder(&self) -> &str {
        &self.files.0
    }

    /// The file the sample shown is read from.
    pub(crate) fn file(&self) -> Option<&Path> {
        self.files.1.as_deref()
    }

    /// The traits of the sample of `path`, which plays `buffer`, measured once.
    pub(crate) fn traits_of(&self, path: &str, buffer: &SampleBuffer) -> SoundTraits {
        *self.traits.borrow_mut().entry(path.to_owned()).or_insert_with(|| sound_traits(buffer))
    }

    // ─── The table ───────────────────────────────────────────────────────────

    /// The table's scroll bar.
    pub(crate) fn list(&self) -> &SampleList {
        &self.list
    }

    /// The table's scroll bar, to take it or let it go.
    pub(crate) fn list_mut(&mut self) -> &mut SampleList {
        &mut self.list
    }

    /// The table's first row shown, of `count`.
    pub(crate) fn first_row(&self, layout: &KitLayout, count: usize) -> usize {
        self.list.first(layout, self.sample.unwrap_or(0), count)
    }

    /// The held bar moved to `y`; whether it scrolled the `count` rows.
    pub(crate) fn move_bar(&mut self, layout: &KitLayout, count: usize, y: i32) -> bool {
        self.list.move_bar(layout, self.sample.unwrap_or(0), count, y)
    }

    /// The wheel `lines` notches over the table of `count` rows (positive show what is before).
    pub(crate) fn wheel(&mut self, layout: &KitLayout, count: usize, lines: isize) {
        self.list.wheel(layout, self.sample.unwrap_or(0), count, lines);
    }

    // ─── The map of sounds ───────────────────────────────────────────────────

    /// The map takes the place of the table.
    pub(crate) const fn is_map_open(&self) -> bool {
        self.is_open() && self.map.is_some()
    }

    /// The map in the place of the table, or the table again.
    pub(crate) fn toggle_map(&mut self) {
        self.map = if self.map.is_none() { Some(OpenMap::default()) } else { None };
    }

    /// The map, while it is open.
    pub(crate) fn map(&self) -> Option<&OpenMap> {
        self.map.as_ref().filter(|_| self.is_open())
    }

    /// The map, to change it.
    pub(crate) fn map_mut(&mut self) -> Option<&mut OpenMap> {
        self.map.as_mut()
    }

    // ─── The waveform ────────────────────────────────────────────────────────

    /// The handle of a waveform held by the mouse, if any.
    pub(crate) fn wave_drag(&self) -> Option<WaveDrag> {
        self.wave_drag
    }

    /// The handle of a waveform pressed: held until released.
    pub(crate) fn hold_wave(&mut self, drag: WaveDrag) {
        self.wave_drag = Some(drag);
    }

    /// The mouse let go of the handle held.
    pub(crate) fn release_wave(&mut self) {
        self.wave_drag = None;
    }
}

/// The folder kit `kit`'s samples are read from: the one most of them
/// are in, with how many other folders hold the rest; `-` without
/// samples. Without sample folders (tests), the folder of their paths.
fn kit_folder(kits: &KitSet, kit: &Kit) -> String {
    let mut folders: Vec<(String, usize)> = Vec::new();
    for sample in &kit.samples {
        let folder = match kits.file(&sample.path) {
            Some(file) => file.parent().map_or_else(String::new, |p| p.display().to_string()),
            None => folder(&sample.path).to_owned(),
        };
        match folders.iter_mut().find(|(f, _)| *f == folder) {
            Some((_, count)) => *count += 1,
            None => folders.push((folder, 1)),
        }
    }
    // The first of the most used, in the kit's order.
    let Some(most) = folders.iter().map(|(_, count)| *count).max() else { return "-".to_owned() };
    let Some((main, _)) = folders.iter().find(|(_, count)| *count == most) else { return "-".to_owned() };
    match folders.len() - 1 {
        0 => main.clone(),
        others => format!("{main} (and {})", count_label(others, "other folder")),
    }
}
