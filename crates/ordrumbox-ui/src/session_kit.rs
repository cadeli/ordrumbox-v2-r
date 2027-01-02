//! The session's side of the kit editor (Ctrl+K, `kit_editor.rs`): what it
//! shows of the kit, and what its keys do (hear, remove, normalize, export).

use std::path::Path;
use std::sync::Arc;

use ordrumbox_core::instruments::catalog;
use ordrumbox_core::wording::count_label;
use ordrumbox_engine::analysis;
use ordrumbox_engine::kit::edit::{KitText, detected_instruments, no_instrument_message};
use ordrumbox_engine::kit::{KitSample, file_name};

use super::session_confirm::Pending;
use super::session_types::MainEditor;
use super::{Session, session_instrument_menu};
use crate::canvas::{chars_in, text_width, wrap_lines};
use crate::editors::Choice;
use crate::font;
use crate::menu_action::InstrumentAction;
use crate::panel::{Dropdown, Id, Item, Kind, MapControl};
use crate::rect::Rect;
use crate::sample_overlay::{Overlay, Shape};
use crate::scale::Scale;
use crate::view::{KitLayout, KitView};
use crate::{theme, view};

impl Session {
    // ─── Kit editor ──────────────────────────────────────────────────────────

    pub fn kit_editor_open(&self) -> bool {
        self.kit_editor.is_open()
    }

    /// The editor in the main place, chosen here only.
    pub fn main_editor(&self) -> MainEditor {
        if self.kit_editor.is_open() {
            MainEditor::Kit
        } else if self.chrome.has_pedals {
            MainEditor::Pedals
        } else {
            self.workspace.into()
        }
    }

    /// The kit editor's selected sample and the kit's sample count, when open.
    pub fn kit_list(&self) -> Option<(usize, usize)> {
        Some((self.kit_editor.sample()?, self.kit_sample_count()))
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
        if self.kit_editor.is_open() {
            self.kit_editor.close();
        } else {
            let played = self
                .editor_track()
                .and_then(|t| self.track_sample_path(t))
                .and_then(|path| self.kit()?.samples.iter().position(|s| s.path == path));
            self.kit_editor.select(played.unwrap_or(0));
        }
        self.chrome.widgets.focus = None;
        self.chrome.widgets.close_dropdown();
        self.update_analysis();
    }

    /// The analysis of the sample shown, computed when it changes.
    pub(super) fn update_analysis(&mut self) {
        self.kit_editor.measure(&self.kits, self.kit_index);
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
    /// when it was not: what the action's message now tells, the samples of
    /// any kit that could not be loaded with it; `Err` when the kits were not
    /// saved.
    pub(super) fn kits_changed_told(&mut self, message: String) -> Result<String, String> {
        self.saving.kits.clear();
        self.sample_analyses.forget();
        self.kit_editor.forget_analysis();
        let (bank, errors) = self.kits.bank();
        self.roots = super::session_open::root_notes(&bank);
        let bank = Arc::new(bank);
        if let Some(controller) = self.playback.controller_mut() {
            controller.set_bank(self.editor.library(), bank.clone());
        }
        let kit = self.kit().map(|k| k.name.clone()).unwrap_or_default();
        self.render = self.render_setup(&bank, kit);
        let told = match (self.write_kits(), errors.first()) {
            (Err(e), _) => Err(e),
            (Ok(()), Some(first)) => {
                Ok(format!("{message} ({} not loaded, first: {first})", count_label(errors.len(), "sample")))
            }
            (Ok(()), None) => Ok(message),
        };
        self.kit_index = self.kit_index.min(self.kits.kits().len().saturating_sub(1));
        self.select_kit(self.kit_index);
        self.message = match &told {
            Ok(text) | Err(text) => text.clone(),
        };
        told
    }

    /// ↑↓: the previous / next sample of the kit.
    pub fn kit_select(&mut self, delta: isize) {
        if self.kit_editor.step(delta, self.kit_sample_count()) {
            self.update_analysis();
        }
    }

    /// A click on the kit editor's list: that sample, heard.
    pub fn kit_click(&mut self, sample: usize) {
        if !self.kit_editor.is_open() {
            return;
        }
        self.choose_kit_sample(sample);
        self.kit_audition(0.0);
    }

    /// Sample `sample` of the list is the one shown and edited.
    pub(super) fn choose_kit_sample(&mut self, sample: usize) {
        self.kit_editor.select(sample);
        self.update_analysis();
    }

    /// Enter: the selected sample, as it is; a key of the keyboard plays it
    /// `semitones` above its own pitch. On the map, its sound.
    pub fn kit_audition(&mut self, semitones: f64) {
        let Some(sample) = self.kit_editor.sample() else { return };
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
        let Some(sample) = self.kit_editor.sample() else { return };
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
            // Lit where it has something to do: the file name gives another instrument.
            let on = detected.is_some() && s.key != *detected;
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
        let sample = self.kit_editor.sample()?;
        let kit = self.kit()?;
        let samples = kit.samples.iter().map(|s| file_name(&s.path)).collect();
        let instruments = kit.samples.iter().map(|s| s.key.as_deref().unwrap_or(file_name(&s.path))).collect();
        let selected = kit.samples.get(sample);
        let detected = detected_instruments(&kit.samples).into_iter().nth(sample).flatten();
        let analysis = selected.and_then(|s| self.kit_editor.analysis_of(&s.path));
        let facts = kit_facts((selected, detected.as_deref()), self.kit_editor.file(), analysis);
        let overlay = match (selected, analysis) {
            (Some(i), Some(a)) => Overlay::new(&Shape::of(i, a.duration_seconds * 1000.0)),
            _ => None,
        };
        // Which tracks of the pattern play each sample, and how loud.
        let paths: Vec<(String, String, f32)> = (0..self.pattern().map_or(0, |p| p.tracks.len()))
            .filter_map(|t| {
                let level = levels.get(t).copied().unwrap_or(0.0);
                Some((self.track_sample_path(t)?, self.track(t)?.name.clone(), level))
            })
            .collect();
        let (users, sample_levels) = kit
            .samples
            .iter()
            .map(|s| {
                let players = paths.iter().filter(|(path, ..)| *path == s.path);
                let level = players.clone().map(|&(.., level)| level).fold(0.0, f32::max);
                (players.map(|(_, name, _)| name.clone()).collect::<Vec<_>>(), level)
            })
            .unzip();
        Some(KitView {
            kit: &kit.name,
            folder: self.kit_editor.folder().to_owned(),
            samples,
            instruments,
            users,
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
        let sample = self.kit_editor.sample()?;
        self.kit_editor
            .file()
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

#[cfg(test)]
#[path = "session_kit/tests.rs"]
mod tests;
