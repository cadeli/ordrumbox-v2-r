//! The kit editor (Ctrl+K): the kit's samples, the one selected and its
//! analysis, and what its keys do (hear, remove, normalize, export).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ordrumbox_core::instruments::catalog;
use ordrumbox_core::num::step_index;
use ordrumbox_core::wording::count_label;
use ordrumbox_engine::analysis::{self, Analysis};
use ordrumbox_engine::kit::edit::{KitText, detected_instruments, no_instrument_message};
use ordrumbox_engine::kit::{Kit, KitSample, file_name, folder};

use super::session_confirm::Pending;
use super::session_types::MainEditor;
use super::{Session, session_instrument_menu};
use crate::canvas::{chars_in, text_width, wrap_lines};
use crate::editors::Choice;
use crate::font;
use crate::kits::KitSet;
use crate::menu_action::InstrumentAction;
use crate::panel::{Dropdown, Id, Item, Kind, MapControl, Rect};
use crate::sample_overlay::{Overlay, Shape};
use crate::scale::Scale;
use crate::view::{KitLayout, KitView};
use crate::{theme, view};

/// The kit editor: what it shows of the current kit.
#[derive(Debug, Default)]
pub(super) struct KitEditor {
    /// The sample selected in the current kit, when the editor is open.
    pub(super) sample: Option<usize>,
    /// Analysis of the sample shown, by url.
    pub(super) analysis: Option<(String, Analysis)>,
    /// Where the kit and the sample shown are read from (folder, file),
    /// found with the analysis: looking costs a file system call a sample.
    pub(super) files: (String, Option<PathBuf>),
    /// How the table of samples is scrolled.
    pub(super) list: super::session_kit_list::KitList,
    /// The map of the sounds a track could play, when it takes the table's place.
    pub(super) map: Option<super::session_sound_map::OpenMap>,
    /// What the map measured of the samples.
    pub(super) traits: super::session_sound_map::TraitsCache,
    /// A handle of a sample's waveform held by the mouse (`session_wave_drag.rs`).
    pub(super) wave_drag: Option<super::session_wave_drag::WaveDrag>,
}

impl KitEditor {
    pub(super) const fn is_open(&self) -> bool {
        self.sample.is_some()
    }

    /// The editor closed, its sample unselected; it opens on the table again.
    pub(super) fn close(&mut self) {
        self.sample = None;
        self.map = None;
    }
}

impl Session {
    // ─── Kit editor ──────────────────────────────────────────────────────────

    pub fn kit_editor_open(&self) -> bool {
        self.kit_editor.is_open()
    }

    /// The editor in the main place, chosen here only.
    pub fn main_editor(&self) -> MainEditor {
        MainEditor::of(self.workspace, self.kit_editor.is_open())
    }

    /// The kit editor's selected sample and the kit's sample count, when open.
    pub fn kit_list(&self) -> Option<(usize, usize)> {
        Some((self.kit_editor.sample?, self.kit_sample_count()))
    }

    /// Samples in the kit of the pattern (0 without a kit).
    pub(super) fn kit_sample_count(&self) -> usize {
        self.kit().map_or(0, |k| k.samples.len())
    }

    /// Ctrl+K: the kit editor, open or closed. On open,
    /// the sample the editor track plays in the kit in use is selected, if it
    /// has one; no sample in that kit (synth, another kit) leaves the first
    /// selected.
    pub fn toggle_kit_editor(&mut self) {
        self.kit_editor.map = None;
        self.kit_editor.sample = match self.kit_editor.sample {
            Some(_) => None,
            None => Some(
                self.editor_track()
                    .and_then(|t| self.track_sample_path(t))
                    .and_then(|path| self.kit()?.samples.iter().position(|s| s.path == path))
                    .unwrap_or(0),
            ),
        };
        self.chrome.widgets.focus = None;
        self.chrome.widgets.close_dropdown();
        self.update_analysis();
    }

    /// The analysis of the sample shown, computed when it changes.
    pub(super) fn update_analysis(&mut self) {
        let path = self.kit_editor.sample.and_then(|s| self.kits.sample(self.kit_index, s)).map(|s| s.path.clone());
        match path {
            Some(path) if self.kit_editor.analysis.as_ref().is_some_and(|(p, _)| *p == path) => {}
            Some(path) => {
                self.kit_editor.analysis = self.kits.buffer(&path).map(|b| (path.clone(), analysis::analyze(b)));
            }
            None => self.kit_editor.analysis = None,
        }
        self.kit_editor.files = match (self.kit_editor.sample, self.kit()) {
            (Some(sample), Some(kit)) => {
                (kit_folder(&self.kits, kit), kit.samples.get(sample).and_then(|s| self.kits.file(&s.path)))
            }
            _ => (String::new(), None),
        };
    }

    /// The kits changed: a new bank for playback and exports, the root
    /// notes, the kits saved, the selection kept inside. `message` tells
    /// the user, or what went wrong instead (see [`Self::kits_changed_told`]).
    pub(super) fn kits_changed(&mut self, message: String) {
        match self.kits_changed_told(message) {
            // Either is the action's message already, which the window shows.
            Ok(_) | Err(_) => {}
        }
    }

    /// As [`Self::kits_changed`], for a tool, which must not answer "done"
    /// when it was not: what the action's message now tells, `Err` when the
    /// kits were not saved or samples were not loaded.
    pub(super) fn kits_changed_told(&mut self, message: String) -> Result<String, String> {
        self.saving.kits.clear();
        self.track_analysis.borrow_mut().clear();
        self.kit_editor.traits.borrow_mut().clear();
        let (bank, errors) = self.kits.bank();
        self.roots = super::session_open::root_notes(&bank);
        let bank = Arc::new(bank);
        if let Some(controller) = self.playback.controller_mut() {
            controller.set_bank(bank.clone());
            controller.refresh(self.editor.library());
        }
        let kit = self.kit().map(|k| k.name.clone()).unwrap_or_default();
        self.render = self.render_setup(&bank, kit);
        let told = match (self.write_kits(), errors.first()) {
            (Err(e), _) => Err(e),
            (Ok(()), Some(first)) => {
                Err(format!("{message} ({} not loaded, first: {first})", count_label(errors.len(), "sample")))
            }
            (Ok(()), None) => Ok(message),
        };
        self.kit_index = self.kit_index.min(self.kits.kits().len().saturating_sub(1));
        self.kit_editor.analysis = None;
        self.select_kit(self.kit_index);
        self.message = match &told {
            Ok(text) | Err(text) => text.clone(),
        };
        told
    }

    /// ↑↓: the previous / next sample of the kit.
    pub fn kit_select(&mut self, delta: isize) {
        let Some(sample) = self.kit_editor.sample else { return };
        let count = self.kit_sample_count();
        if count > 0 {
            self.kit_editor.sample = Some(step_index(sample, delta, count));
            self.update_analysis();
        }
    }

    /// A click on the kit editor's list: that sample, heard.
    pub fn kit_click(&mut self, sample: usize) {
        if !self.kit_editor.is_open() {
            return;
        }
        self.kit_editor.sample = Some(sample);
        self.update_analysis();
        self.kit_audition(0.0);
    }

    /// Enter: the selected sample, as it is; a key of the keyboard plays it
    /// `semitones` above its own pitch. On the map, its sound.
    pub fn kit_audition(&mut self, semitones: f64) {
        let Some(sample) = self.kit_editor.sample else { return };
        let path = if self.is_sound_map_open() {
            self.sound_map_path()
        } else {
            self.kits.sample(self.kit_index, sample).map(|s| s.path.clone())
        };
        let Some(path) = path else { return };
        if let Some(controller) = self.playback.controller_mut()
            && let Some(index) = controller.bank().find_path(&path)
        {
            controller.audition_sample(index, semitones);
        }
    }

    /// Delete: the selected sample out of the kit.
    pub fn kit_remove(&mut self) {
        let Some(sample) = self.kit_editor.sample else { return };
        let kit = self.kit_index;
        if self.kits.kits().get(kit).is_some_and(|k| sample < k.samples.len()) {
            self.ask(Pending::RemoveSample { kit, sample });
        }
    }

    pub(super) fn kit_remove_now(&mut self, kit: usize, sample: usize) {
        if let Some(message) = self.kits.kit_mut(kit).and_then(|k| k.remove_sample(sample)) {
            self.kits_changed(message);
        }
    }

    /// N: every sample of the kit to the kits' peak (−3 dB, `KIT_PEAK_DB`).
    pub fn kit_normalize(&mut self) {
        match self.kits.normalize(self.kit_index) {
            Ok(done) if done.count == 0 => self.message = done.message(),
            Ok(done) => self.kits_changed(done.message()),
            Err(e) => self.message = e,
        }
    }

    /// The kit editor's widgets: the kit's title and description (a click
    /// edits them), the instrument of each sample in the table, and the hover
    /// area of the File measurement (drawn by the view).
    pub(super) fn kit_items(&self, layout: &KitLayout, scale: Scale) -> Vec<Item> {
        let Some(kit) = self.kit().filter(|_| self.kit_editor.is_open()) else { return Vec::new() };
        let mut items = Vec::new();
        let fitted = |text: &str, rect: Rect| -> String { text.chars().take(chars_in(rect.w, scale)).collect() };
        let text = |text: String| if text.is_empty() { None } else { Some(text) };
        let title = layout.title_rect();
        let (shown, color) = match text(kit.text(KitText::Title).to_owned()) {
            Some(t) => (t, theme::text()),
            None => ("(click to name it)".to_owned(), theme::muted()),
        };
        items.push(Item::new(
            Some(Id::KitText(KitText::Title)),
            title,
            Kind::Text { text: fitted(&shown, title), color },
        ));
        let description = layout.desc_rect(0);
        let lines = match text(kit.text(KitText::Description).to_owned()) {
            Some(d) => wrap_lines(&d, chars_in(description.w, scale)).into_iter().map(|l| (l, theme::text())).collect(),
            None => vec![("(click to write about the kit)".to_owned(), theme::muted())],
        };
        let last = view::KIT_DESC_LINES - 1;
        for (line, (mut text, color)) in lines.iter().cloned().enumerate().take(view::KIT_DESC_LINES) {
            let rect = layout.desc_rect(line);
            // More than fits: the last line says so.
            if line == last && lines.len() > view::KIT_DESC_LINES {
                let cut = fitted(&text, Rect { w: rect.w - text_width(font::ELLIPSIS, scale), ..rect });
                text = format!("{cut}{}", font::ELLIPSIS);
            }
            items.push(Item::new(Some(Id::KitText(KitText::Description)), rect, Kind::Text { text, color }));
        }
        let toggle = Kind::Button { label: "TRY OTHERS".into(), on: self.is_sound_map_open() };
        items.push(Item::new(Some(Id::SoundMap(MapControl::Toggle)), layout.map_button(), toggle));
        if self.is_sound_map_open() {
            return items;
        }
        let column = layout.played_by_rect();
        let played_by = Rect { w: text_width(PLAYED_BY, scale).min(column.w), ..column };
        let label = Kind::Text { text: fitted(PLAYED_BY, played_by), color: theme::text() };
        items.push(Item::new(Some(Id::KitPlayedBy), played_by, label));
        // The File measurement is drawn with the facts; this empty item gives
        // its value a tooltip with the path it stands for.
        items.push(Item::new(
            Some(Id::KitSampleFile),
            layout.fact_rect(view::KIT_FACTS - 1),
            Kind::Text { text: String::new(), color: theme::text() },
        ));
        let first = self.kit_first(layout);
        let detected = detected_instruments(&kit.samples);
        let rows = kit.samples.iter().zip(&detected).enumerate().skip(first).take(layout.shown());
        for (row, (i, (s, detected))) in rows.enumerate() {
            let choice = instrument_choice(s.key.as_deref());
            items.push(Item::new(Some(Id::KitSampleInstrument(i)), layout.instrument_rect(row), choice.kind()));
            // Lit while the instrument is the one its file name gives.
            let on = detected.is_some() && s.key == *detected;
            let auto = Kind::Button { label: "NAME".into(), on };
            items.push(Item::new(Some(Id::KitAutoInstrument(i)), layout.auto_rect(row), auto));
        }
        items
    }

    /// The text entry of the kit's title or description.
    pub(super) fn kit_text_entry(&mut self, which: KitText) {
        let Some(kit) = self.kit() else { return };
        let title = match which {
            KitText::Title => "Kit title:",
            KitText::Description => "Kit description:",
        };
        let text = kit.text(which).to_owned();
        self.show_entry(Id::KitText(which), None, title.into(), text);
    }

    /// The kit's title or description confirmed: saved with the kits.
    pub(super) fn commit_kit_text(&mut self, which: KitText, text: &str) {
        if let Some(message) = self.kits.kit_mut(self.kit_index).and_then(|k| k.set_text(which, text.trim())) {
            self.message = match self.write_kits() {
                Ok(()) => message,
                Err(e) => e,
            };
        }
    }

    /// The instrument menus of sample `sample`, under its row's `rect`: the
    /// categories, as the track's Rename menu has them.
    pub(super) fn kit_instrument_menu(&mut self, sample: usize, rect: Rect) {
        let Some(s) = self.kits.sample(self.kit_index, sample) else { return };
        let lines = session_instrument_menu::category_lines();
        let title = format!("{}: {}", file_name(&s.path), s.key.as_deref().unwrap_or(NO_INSTRUMENT));
        let menu = Dropdown::menu(Id::KitInstrumentMenu(sample), rect.x, rect.bottom(), title, lines)
            .with_search(session_instrument_menu::instrument_lines_where(|_| true), None);
        self.chrome.widgets.open_dropdown(menu);
    }

    /// A line of sample `sample`'s instrument menus, picked in `menu`: a
    /// category opens its instruments beside it, an instrument is the sample's.
    pub(super) fn kit_instrument_menu_pick(&mut self, sample: usize, action: InstrumentAction, menu: Dropdown) {
        match action {
            InstrumentAction::Category(index) => {
                self.category_submenu(Id::KitInstrumentMenu(sample), index, menu, |_| true);
            }
            InstrumentAction::Instrument(id) => self.kit_set_instrument(sample, &id),
            InstrumentAction::FreeName => {}
        }
    }

    /// The instrument select of sample `sample`'s row: that instrument.
    pub(super) fn kit_set_instrument(&mut self, sample: usize, id: &str) {
        if let Some(message) = self.kits.sample_mut(self.kit_index, sample).and_then(|s| s.set_instrument(id)) {
            self.kits_changed(message);
        }
    }

    /// The NAME button of sample `sample`'s row: the instrument its
    /// file name gives, else a message saying it gives none.
    pub(super) fn kit_auto_instrument(&mut self, sample: usize) {
        let Some(kit) = self.kit() else { return };
        let Some(path) = kit.samples.get(sample).map(|s| s.path.clone()) else { return };
        let Some(id) = detected_instruments(&kit.samples).into_iter().nth(sample).flatten() else {
            self.message = no_instrument_message(&path);
            return;
        };
        let Some(s) = self.kits.sample_mut(self.kit_index, sample) else { return };
        match s.set_instrument(&id) {
            Some(message) => self.kits_changed(message),
            None => self.message = format!("already {id}"),
        }
    }

    /// What the kit editor shows, from sample `first` in the table, each
    /// sample metered at the loudest of `levels` (one per track) that play it.
    pub(super) fn kit_view(&self, first: usize, levels: &[f32]) -> Option<KitView<'_>> {
        let sample = self.kit_editor.sample?;
        let kit = self.kit()?;
        let samples = kit.samples.iter().map(|s| file_name(&s.path)).collect();
        let instruments = kit.samples.iter().map(|s| s.key.as_deref().unwrap_or(file_name(&s.path))).collect();
        let selected = kit.samples.get(sample);
        let detected = detected_instruments(&kit.samples).into_iter().nth(sample).flatten();
        let analysis = self
            .kit_editor
            .analysis
            .as_ref()
            .filter(|(path, _)| selected.is_some_and(|s| s.path == *path))
            .map(|(_, a)| a);
        let facts = kit_facts((selected, detected.as_deref()), self.kit_editor.files.1.as_deref(), analysis);
        let overlay = match (selected, analysis) {
            (Some(i), Some(a)) => Overlay::new(&Shape::of(i, a.duration_seconds * 1000.0)),
            _ => None,
        };
        // Which tracks of the pattern play each sample, and how loud.
        let paths: Vec<(usize, String, String, f32)> = (0..self.pattern().map_or(0, |p| p.tracks.len()))
            .filter_map(|t| {
                let level = levels.get(t).copied().unwrap_or(0.0);
                Some((t, self.track_sample_path(t)?, self.track(t)?.name.clone(), level))
            })
            .collect();
        let (users, sample_levels) = kit
            .samples
            .iter()
            .map(|s| {
                let players = paths.iter().filter(|(_, path, ..)| *path == s.path);
                let level = players.clone().map(|&(.., level)| level).fold(0.0, f32::max);
                (players.map(|(_, _, name, _)| name.clone()).collect::<Vec<_>>(), level)
            })
            .unzip();
        let first_player = |s: &KitSample| paths.iter().find(|(_, path, ..)| *path == s.path).map(|&(t, ..)| t);
        let tracks = kit.samples.iter().map(first_player).collect();
        Some(KitView {
            kit: &kit.name,
            folder: self.kit_editor.files.0.clone(),
            samples,
            instruments,
            users,
            tracks,
            levels: sample_levels,
            selected: sample,
            first,
            facts,
            envelope: analysis.map_or(&[][..], |a| &a.envelope),
            overlay,
            is_table_shown: self.is_kit_table_shown(),
        })
    }

    /// The full path under the sample's File field, for its tooltip: where it
    /// is read from, else its path in the kits.
    pub(super) fn kit_file_tip(&self) -> Option<String> {
        let sample = self.kit_editor.sample?;
        self.kit_editor
            .files
            .1
            .as_ref()
            .map(|file| file.display().to_string())
            .or_else(|| self.kit()?.samples.get(sample).map(|s| s.path.clone()))
    }
}

/// What the kit editor shows of a sample: [`view::KIT_FACTS`] lines, label
/// and value, `-` for what is not known (no sample, no analysis yet). The
/// file is its name, read from `file` or the kits; its path is the field's tooltip.
/// `detected` is the instrument the sample's file name gives.
fn kit_facts(
    (sample, detected): (Option<&KitSample>, Option<&str>),
    file: Option<&Path>,
    analysis: Option<&analysis::Analysis>,
) -> Vec<(&'static str, String)> {
    let unknown = || "-".to_owned();
    let db = |v: f64| if v.is_finite() { format!("{v:.1} dB") } else { unknown() };
    let detected = sample.map_or_else(unknown, |_| detected.unwrap_or("none").to_owned());
    let facts = vec![
        ("Pitch", analysis.and_then(|a| a.note).map_or_else(unknown, |n| n.to_string())),
        ("Length", analysis.map_or_else(unknown, |a| format!("{:.0} ms", a.duration_seconds * 1000.0))),
        ("Peak", analysis.map_or_else(unknown, |a| db(a.peak_db))),
        ("RMS", analysis.map_or_else(unknown, |a| db(a.rms_db))),
        ("Detected", detected),
        (
            "File",
            file.and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned())
                .or_else(|| sample.map(|s| file_name(&s.path).to_owned()))
                .unwrap_or_else(unknown),
        ),
    ];
    debug_assert_eq!(facts.len(), view::KIT_FACTS);
    facts
}

/// The title of the table's last column.
const PLAYED_BY: &str = "Played by track";

/// What a sample of no known instrument shows as its instrument.
const NO_INSTRUMENT: &str = "—";

/// The instruments to choose from for a sample of instrument `key`: the
/// catalog's, and `key` first when the catalog has no such instrument (a
/// sample nothing was detected for, or none), so that the select shows what
/// it is; choosing it changes nothing.
fn instrument_choice(key: Option<&str>) -> Choice {
    let key = key.unwrap_or(NO_INSTRUMENT);
    let mut values: Vec<String> = catalog().instruments.iter().map(|i| i.id.clone()).collect();
    let selected = values.iter().position(|v| v == key).unwrap_or_else(|| {
        values.insert(0, key.to_owned());
        0
    });
    Choice { values, labels: Vec::new(), selected }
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

#[cfg(test)]
mod tests {
    use super::*;
    use ordrumbox_engine::kit::edit::SampleField;

    use crate::kits::KitSet;
    use ordrumbox_core::Library;
    use ordrumbox_dsp::SampleBuffer;
    use ordrumbox_engine::SampleBank;
    use ordrumbox_engine::kit::{BankSample, Kit};

    use crate::test_support::{SIZE, click};

    /// A session on kit `real`: a KICK and a sample of no known instrument,
    /// its kit editor open.
    fn session() -> Session {
        let mut s = session_of(&[("KICK", "real/kick.wav"), ("WEIRD", "real/x.wav")]);
        s.toggle_kit_editor();
        s
    }

    /// A session of a KICK track on kit `real`, of `samples` (instrument, path).
    fn session_of(samples: &[(&str, &str)]) -> Session {
        session_with_tracks(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#, samples)
    }

    /// `session_of` with the tracks of `library` instead of a single KICK.
    fn session_with_tracks(library: &str, samples: &[(&str, &str)]) -> Session {
        let (library, _) = Library::parse(library).unwrap();
        let sample =
            |key: &str, path: &str| KitSample { key: Some(key.into()), path: path.into(), ..Default::default() };
        let samples: Vec<_> = samples.iter().map(|&(key, path)| sample(key, path)).collect();
        let buffer = Arc::new(SampleBuffer::mono(vec![0.25, -0.5, 0.1], 44_100));
        let bank = SampleBank::from_samples(
            samples
                .iter()
                .map(|s| BankSample { kit: "real".into(), sample: s.clone(), buffer: buffer.clone() })
                .collect(),
        );
        let kits = vec![Kit { name: "real".into(), samples, ..Kit::default() }];
        let mut s = Session::new(library, KitSet::new(kits, &bank, None, None, None), Vec::new());
        s.set_size(SIZE);
        s.kits_changed("kits loaded".into());
        s
    }

    /// The middle of the panel item `id`.
    fn item_at(s: &Session, id: Id) -> (i32, i32) {
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        let item = layout.items.iter().find(|i| i.id == Some(id)).expect("the item");
        item.rect.center()
    }

    #[test]
    fn the_playback_controls_set_the_samples_start_reverse_and_loop() {
        let mut s = session();
        s.set_value(Id::KitKnob(SampleField::Start), 20.0);
        s.set_value(Id::KitKnob(SampleField::Hold), 50.0);
        s.activate(Id::KitToggle(SampleField::Reverse));
        s.activate(Id::KitToggle(SampleField::Loop));
        let sample = s.kits.sample(0, 0).unwrap();
        assert_eq!((sample.start_ms, sample.hold_ms, sample.reverse, sample.looping), (20.0, 50.0, true, true));
        s.activate(Id::KitToggle(SampleField::Loop));
        assert!(!s.kits.sample(0, 0).unwrap().looping, "a second click turns it off");
        // The track editor's controls act on the same sample.
        s.set_value(Id::SampleKnob(SampleField::Attack), 30.0);
        assert_eq!(s.kits.sample(0, 0).unwrap().attack_ms, Some(30.0));
    }

    #[test]
    fn the_controls_leave_the_envelope_room_at_every_scale() {
        for quarters in 4..=Scale::MAX.quarters() {
            let scale = Scale::from_quarters(quarters);
            let mut s = session();
            let (w, h) = view::min_window_size(scale, view::Shown::all());
            s.set_size((w, h, scale));
            let room = s.kit_layout((w, h, scale)).envelope_rect().h;
            assert!(room >= 8 * scale, "scale {scale}: {room} px left for the envelope");
        }
    }

    #[test]
    fn opening_the_kit_editor_selects_the_current_track_sound() {
        let library = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"WEIRD"},
            {"name":"X","autoAssign":false,"samplePath":"real/x.wav"},
            {"name":"BASS","useSynth":true},
            {"name":"OTHER","autoAssign":false,"samplePath":"other/x.wav"}]}]}"#;
        let mut s = session_with_tracks(library, &[("KICK", "real/kick.wav"), ("WEIRD", "real/x.wav")]);
        let cursor = |track| ordrumbox_logic::block::StepAt { track, beat: 0, step: 0 };
        // The sound of the cursor's track, not the first row of the table.
        s.selection.cursor = Some(cursor(1));
        s.toggle_kit_editor();
        let shown = s.kit_view(0, &[]).unwrap();
        assert_eq!(s.kit_list(), Some((1, 2)));
        assert_eq!(shown.selected, 1);
        assert_eq!(shown.facts.iter().find(|(label, _)| *label == "File").unwrap().1, "x.wav");
        // A sample set by hand on the track selects the same row.
        s.toggle_kit_editor();
        s.selection.cursor = Some(cursor(2));
        s.toggle_kit_editor();
        assert_eq!(s.kit_list(), Some((1, 2)));
        // No sample of the kit (a synth, a sample of another kit): the first row.
        s.toggle_kit_editor();
        s.selection.cursor = Some(cursor(3));
        s.toggle_kit_editor();
        assert_eq!(s.kit_list(), Some((0, 2)));
        s.toggle_kit_editor();
        s.selection.cursor = Some(cursor(4));
        s.toggle_kit_editor();
        assert_eq!(s.kit_list(), Some((0, 2)));
    }

    #[test]
    fn the_bar_and_the_wheel_scroll_a_long_table() {
        let paths: Vec<String> = (0..40).map(|i| format!("real/s{i}.wav")).collect();
        let samples: Vec<(&str, &str)> = paths.iter().map(|p| ("KICK", p.as_str())).collect();
        let mut s = session_of(&samples);
        s.toggle_kit_editor();
        let layout = s.kit_layout(SIZE);
        let shown = layout.shown();
        assert!(40 > shown);
        assert_eq!(s.kit_first(&layout), 0);
        // The wheel moves the table, not the selection, and stops at the ends.
        let bar = layout.scroll_bar();
        let (x, y) = (bar.x - 40, bar.y + 5);
        assert!(s.kit_wheel(SIZE, x, y, -3));
        assert_eq!((s.kit_first(&layout), s.kit_list()), (3, Some((0, 40))));
        assert!(s.kit_wheel(SIZE, x, y, -1000));
        assert_eq!(s.kit_first(&layout), 40 - shown);
        assert!(s.kit_wheel(SIZE, x, y, 1000));
        // Under an open list, the wheel is the list's.
        let labels: Vec<String> = (0..60).map(|i| format!("line {i}")).collect();
        let list =
            crate::panel::Dropdown::new(Id::Sample, crate::panel::Rect::new(x, y, 80, 12), labels.clone(), labels, 0);
        s.chrome.widgets.open_dropdown(list);
        assert!(!s.kit_wheel(SIZE, x, y, -3));
        assert!(s.wheel(SIZE, x + 4, y + 20, -3, false, false));
        s.chrome.widgets.dropdown_back();
        assert_eq!(s.kit_first(&layout), 0);
        // The bar held at its foot shows the last rows, at its head the first.
        assert!(s.kit_bar_press(SIZE, bar.x + 1, bar.bottom() - 1));
        assert_eq!(s.kit_first(&layout), 40 - shown);
        assert!(s.kit_bar_to(SIZE, bar.y));
        assert_eq!(s.kit_first(&layout), 0);
        // A click beside the bar is the table's, one on the bar is not.
        s.mouse_up();
        assert!(!s.kit_bar_press(SIZE, x, y));
    }

    #[test]
    fn each_sample_meters_the_loudest_track_playing_it() {
        let library = r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"},{"name":"KICK"},{"name":"SNARE"}]}]}"#;
        let mut s = session_with_tracks(library, &[("KICK", "real/kick.wav"), ("WEIRD", "real/x.wav")]);
        s.toggle_kit_editor();
        let view = s.kit_view(0, &[0.25, 0.75, 0.5]).unwrap();
        for (users, track) in view.users.iter().zip(&view.tracks) {
            let name = track.and_then(|t| s.track(t)).map(|t| &t.name);
            assert_eq!(name, users.first(), "the colour of the first track that plays it");
        }
        // The kit has no snare: the SNARE plays the kick too.
        assert_eq!(view.users, [vec!["KICK".to_owned(), "KICK".to_owned(), "SNARE".to_owned()], vec![]]);
        assert_eq!(view.levels, [0.75, 0.0], "the loudest of the three; x.wav played by none");
        // Silent while nothing plays.
        assert_eq!(s.kit_view(0, &[]).unwrap().levels, [0.0, 0.0]);
    }

    #[test]
    fn the_table_names_the_files_and_the_folder() {
        let mut s = session();
        let view = s.kit_view(0, &[]).unwrap();
        assert_eq!(view.samples, ["kick.wav", "x.wav"]);
        assert_eq!(view.folder, "real");
        assert_eq!(view.facts.iter().find(|(label, _)| *label == "File").unwrap().1, "kick.wav");
        // The field's value is the name; its tooltip is the whole path.
        let (x, y) = item_at(&s, Id::KitSampleFile);
        assert!(s.control_hover(SIZE, x, y));
        let (id, _) = s.chrome.control_hover.expect("a tooltip");
        let [title, text] = s.control_tip(id).expect("its text");
        assert_eq!(title, "File");
        assert_eq!(text, "real/kick.wav");
        // A click on the value does nothing.
        let before = s.chrome.widgets.dropdown().is_some() || s.chrome.widgets.entry().is_some();
        click(&mut s, x, y);
        assert_eq!(s.chrome.widgets.dropdown().is_some() || s.chrome.widgets.entry().is_some(), before);
    }

    #[test]
    fn an_instrument_is_picked_by_category_as_a_track_is_renamed() {
        let mut s = session();
        let (x, y) = item_at(&s, Id::KitSampleInstrument(1));
        assert!(click(&mut s, x, y));
        assert_eq!(s.chrome.widgets.dropdown().map(|d| d.id()), Some(Id::KitInstrumentMenu(1)));
        s.pick_labelled("Percussion >");
        s.pick_labelled("COWBELL");
        assert_eq!(s.kits.sample(0, 1).and_then(|i| i.key.as_deref()), Some("COWBELL"));
        assert_eq!(s.kits.sample(0, 0).and_then(|i| i.key.as_deref()), Some("KICK"), "only that sample");
    }

    #[test]
    fn the_sound_tab_picks_the_instrument_by_category_among_the_sampled_ones() {
        let mut s = session_of(&[("KICK", "real/kick.wav"), ("COWBELL", "real/bell.wav"), ("SNARE", "real/sn.wav")]);
        s.selection.cursor = Some(ordrumbox_logic::block::StepAt::FIRST);
        s.editors.tab = crate::panel::EditorTab::Sound;
        let (x, y) = item_at(&s, Id::Instrument);
        assert!(click(&mut s, x, y));
        let menu = s.chrome.widgets.dropdown().expect("a menu");
        assert_eq!(menu.id(), Id::InstrumentMenu);
        assert_eq!(menu.title(), Some("Instrument: KICK"));
        assert!(!menu.labels().contains(&"Toms >".to_owned()), "no tom sampled: {:?}", menu.labels());
        s.pick_labelled("Percussion >");
        let labels = &s.chrome.widgets.dropdown().expect("the submenu").labels();
        assert_eq!(labels, &["COWBELL"], "only the sampled ones");
        s.pick_labelled("COWBELL");
        assert!(s.chrome.widgets.dropdown().is_none());
        assert_eq!(s.pattern().unwrap().tracks[0].sample_path.as_deref(), Some("real/bell.wav"));
    }

    #[test]
    fn the_played_by_column_says_what_it_shows() {
        let mut s = session();
        let (x, y) = item_at(&s, Id::KitPlayedBy);
        assert!(s.control_hover(SIZE, x, y));
        let (id, _) = s.chrome.control_hover.expect("a tooltip");
        let [title, text] = s.control_tip(id).expect("its text");
        assert_eq!(title, "Played by track");
        assert!(text.contains("tracks") && text.contains("pattern"), "{text}");
        // A click on the title does nothing.
        let before = s.chrome.widgets.dropdown().is_some() || s.chrome.widgets.entry().is_some();
        click(&mut s, x, y);
        assert_eq!(s.chrome.widgets.dropdown().is_some() || s.chrome.widgets.entry().is_some(), before);
    }

    #[test]
    fn each_row_guesses_its_instrument_from_its_file_name() {
        let mut s = session();
        s.kit_set_instrument(0, "SNARE");
        let (x, y) = item_at(&s, Id::KitAutoInstrument(0));
        assert!(s.control_hover(SIZE, x, y));
        assert_eq!(
            s.chrome.control_hover.and_then(|(id, _)| s.control_tip(id)).map(|[title, _]| title).as_deref(),
            Some("From name")
        );
        assert!(!name_lit(&s, 0), "SNARE is not what kick.wav gives");
        click(&mut s, x, y);
        assert_eq!(s.kits.sample(0, 0).and_then(|k| k.key.as_deref()), Some("KICK"), "kick.wav");
        assert!(name_lit(&s, 0), "KICK is");
        click(&mut s, x, y);
        assert_eq!(s.message, "already KICK");
        // x.wav names no instrument: the sample keeps its own.
        let (x, y) = item_at(&s, Id::KitAutoInstrument(1));
        click(&mut s, x, y);
        assert_eq!(s.kits.sample(0, 1).and_then(|k| k.key.as_deref()), Some("WEIRD"));
        assert!(s.message.contains("x.wav"), "{}", s.message);
        assert!(!name_lit(&s, 1), "no guess, never lit");
    }

    /// Whether the NAME button of sample `sample` (the instrument named from the file) is lit.
    fn name_lit(s: &Session, sample: usize) -> bool {
        let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
        let item = layout.items.iter().find(|i| i.id == Some(Id::KitAutoInstrument(sample))).expect("the button");
        matches!(item.kind, Kind::Button { on: true, .. })
    }

    #[test]
    fn the_text_entries_open_at_the_mouse() {
        let mut s = session();
        let (x, y) = item_at(&s, Id::KitText(KitText::Description));
        assert!(click(&mut s, x, y));
        let entry = s.chrome.widgets.entry().expect("the entry");
        assert_eq!(entry.id(), Id::KitText(KitText::Description));
        let r = entry.rect(SIZE.0, SIZE.1, SIZE.2);
        assert_eq!((r.x + 12, r.y + 22), (x, y), "its field starts at the mouse");
        // Near the window's edge, it stays inside.
        s.chrome.widgets.pointer = (SIZE.0 - 2, SIZE.1 - 2);
        s.kit_text_entry(KitText::Title);
        let r = s.chrome.widgets.entry().unwrap().rect(SIZE.0, SIZE.1, SIZE.2);
        assert!(r.right() <= SIZE.0 && r.bottom() <= SIZE.1);
    }
}
