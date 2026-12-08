//! The file picker: a folder at a time, folders first, only the files a
//! command can open; Enter (or a second click) opens a folder or picks a
//! file, Backspace goes up, a letter jumps to the next name starting with
//! it, Escape cancels. On Windows, above a drive are the drives.

use crate::scale::Scale;
use crate::scroll_thumb::Edge;
use std::fs;
use std::path::{Path, PathBuf};

use crate::canvas::{Canvas, Rgb, text_width};
use crate::panel::{Rect, next_matching, row_at};
use crate::theme;
use ordrumbox_logic::midi;

/// What the picked file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    ImportMidi,
    AddSample,
    ReplaceSample,
    /// The track editor's load button: the track's sample replaced.
    ReplaceTrackSample,
    LoadMapping,
    /// A folder, not a file.
    ImportFolder,
    /// A project file (`.odbox`, `.json`), the song panel's Import.
    ImportProject,
    /// Synth presets (`.json`), the synth editor's Import.
    ImportSynth,
    /// A library file (`.json`), File > Import library.
    ImportLibrary,
    /// A backup's folder, File > Restore user data.
    RestoreUserData,
    /// The folder to use as the user data folder.
    UserFolder,
    /// A folder to write a file to.
    Export(Export),
}

/// What is written to the folder picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Export {
    PatternWav,
    SongWav,
    /// Each track of the pattern as a WAV, in a folder of its own made in the folder picked.
    PatternStems,
    /// Each track of the song as a WAV, in a folder of its own made in the folder picked.
    SongStems,
    PatternMidi,
    PatternJson,
    Project,
    /// The project, as a save rather than an export (`savedAt`).
    ProjectSaveAs,
    Synths,
    KitMapping,
    /// The kit with its samples, in a folder of its own made in the folder picked.
    KitFolder,
    Library,
    /// The user's files, in a folder of their own made in the folder picked.
    UserData,
}

impl Export {
    /// What is written is one file, not a folder made in the folder picked.
    pub(crate) fn writes_file(self) -> bool {
        !matches!(self, Self::PatternStems | Self::SongStems | Self::KitFolder | Self::UserData)
    }
}

impl Purpose {
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::ImportMidi => "Import MIDI file",
            Self::AddSample => "Add sample to the kit",
            Self::ReplaceSample => "Replace the selected sample",
            Self::ReplaceTrackSample => "Replace the track's sample",
            Self::LoadMapping => "Load kit mapping",
            Self::ImportFolder => "Import folder as kit",
            Self::ImportProject => "Import project",
            Self::ImportSynth => "Import synth presets",
            Self::ImportLibrary => "Import library",
            Self::RestoreUserData => "Restore user data from a backup folder",
            Self::UserFolder => "Use as the user data folder",
            Self::Export(Export::PatternWav) => "Export pattern as WAV to folder",
            Self::Export(Export::SongWav) => "Export song as WAV to folder",
            Self::Export(Export::PatternStems) => "Export pattern stems to folder",
            Self::Export(Export::SongStems) => "Export song stems to folder",
            Self::Export(Export::PatternMidi) => "Export pattern as MIDI to folder",
            Self::Export(Export::PatternJson) => "Export pattern as JSON to folder",
            Self::Export(Export::Project) => "Export project to folder",
            Self::Export(Export::ProjectSaveAs) => "Save project to folder",
            Self::Export(Export::Synths) => "Export synth presets to folder",
            Self::Export(Export::KitMapping) => "Export kit mapping to folder",
            Self::Export(Export::KitFolder) => "Export kit with its samples to folder",
            Self::Export(Export::Library) => "Export library to folder",
            Self::Export(Export::UserData) => "Back up user data to folder",
        }
    }

    /// The pick is a folder, not a file.
    pub(crate) fn picks_folder(self) -> bool {
        matches!(self, Self::ImportFolder | Self::RestoreUserData | Self::UserFolder | Self::Export(_))
    }

    /// File extensions shown (lowercase); none for a folder.
    pub(crate) fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::ImportMidi => &midi::EXTENSIONS,
            Self::AddSample | Self::ReplaceSample | Self::ReplaceTrackSample => &["wav"],
            Self::LoadMapping => &["json"],
            Self::ImportFolder | Self::RestoreUserData | Self::UserFolder | Self::Export(_) => &[],
            Self::ImportProject => &["odbox", "json"],
            Self::ImportSynth | Self::ImportLibrary => &["json"],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// Pick the folder shown (folder pickers).
    ThisFolder,
    Parent,
    Folder(String),
    File(String),
    /// A drive (Windows, at the top).
    Drive(PathBuf),
}

impl Entry {
    fn label(&self) -> String {
        match self {
            Self::ThisFolder => "[ Use this folder ]".into(),
            Self::Parent => "..".into(),
            Self::Folder(name) => format!("{name}/"),
            Self::File(name) => name.clone(),
            Self::Drive(path) => path.display().to_string(),
        }
    }

    /// What a letter jumps by: a folder's or a file's name, a drive's path
    /// (`C:\`); nothing for the other lines.
    fn name(&self) -> &str {
        match self {
            Self::Folder(name) | Self::File(name) => name,
            // Drives are built from ASCII letters (`drives`): always UTF-8.
            Self::Drive(path) => path.to_str().unwrap_or(""),
            Self::ThisFolder | Self::Parent => "",
        }
    }
}

/// What a step of the picker ends with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Still picking.
    Browsing,
    Picked(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Picker {
    purpose: Purpose,
    /// `None`: the list of drives (Windows).
    dir: Option<PathBuf>,
    entries: Vec<Entry>,
    selected: usize,
    /// Why the folder could not be listed, or what of it could not be read.
    error: Option<String>,
}

/// The user's home folder, else the working folder (which may be gone).
fn home() -> std::io::Result<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map_or_else(std::env::current_dir, Ok)
}

fn drives() -> Vec<Entry> {
    if !cfg!(windows) {
        return Vec::new();
    }
    (b'A'..=b'Z').map(|l| PathBuf::from(format!("{}:\\", l as char))).filter(|p| p.is_dir()).map(Entry::Drive).collect()
}

impl Picker {
    /// A picker for `purpose`, in `start` (else the home folder; else the
    /// drives, with why).
    pub fn new(purpose: Purpose, start: Option<&Path>) -> Self {
        let dir = match start.filter(|d| d.is_dir()) {
            Some(start) => Ok(start.to_path_buf()),
            None => home(),
        };
        let mut picker =
            Self { purpose, dir: dir.as_ref().ok().cloned(), entries: Vec::new(), selected: 0, error: None };
        picker.list();
        if let Err(e) = dir {
            picker.error = Some(format!("no home or working folder: {e}"));
        }
        picker
    }

    /// Read the folder shown.
    fn list(&mut self) {
        self.error = None;
        self.selected = 0;
        let Some(dir) = &self.dir else {
            self.entries = drives();
            return;
        };
        let mut entries = Vec::new();
        if self.purpose.picks_folder() {
            entries.push(Entry::ThisFolder);
        }
        if dir.parent().is_some() || cfg!(windows) {
            entries.push(Entry::Parent);
        }
        let (mut folders, mut files) = (Vec::new(), Vec::new());
        match fs::read_dir(dir) {
            Ok(read) => {
                let mut unreadable = Vec::new();
                for entry in read {
                    let entry = match entry {
                        Ok(entry) => entry,
                        Err(e) => {
                            unreadable.push(e);
                            continue;
                        }
                    };
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        continue;
                    }
                    let path = entry.path();
                    if path.is_dir() {
                        folders.push(name);
                    } else if self.accepts(&path) {
                        files.push(name);
                    }
                }
                if let Some(first) = unreadable.first() {
                    self.error = Some(format!("{} item(s) not listed, first: {first}", unreadable.len()));
                }
            }
            Err(e) => self.error = Some(format!("{}: {e}", dir.display())),
        }
        let by_name = |a: &String, b: &String| a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(b));
        folders.sort_by(by_name);
        files.sort_by(by_name);
        entries.extend(folders.into_iter().map(Entry::Folder));
        entries.extend(files.into_iter().map(Entry::File));
        self.entries = entries;
    }

    fn accepts(&self, path: &Path) -> bool {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        self.purpose.extensions().contains(&ext.as_str())
    }

    /// Show `dir`, the entry of `select` (a child name) selected.
    fn show(&mut self, dir: Option<PathBuf>, select: Option<&str>) {
        self.dir = dir;
        self.list();
        if let Some(name) = select {
            self.selected = self.entries.iter().position(|e| e.name() == name).unwrap_or(0);
        }
    }

    /// What the file is picked for.
    #[must_use]
    pub const fn purpose(&self) -> Purpose {
        self.purpose
    }

    /// The folder shown, `None` for the list of drives.
    #[must_use]
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Backspace: the parent folder (the drives above a Windows drive).
    pub fn up(&mut self) {
        let Some(dir) = self.dir.clone() else { return };
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned());
        match dir.parent() {
            Some(parent) => self.show(Some(parent.to_path_buf()), name.as_deref()),
            // The drive left, selected among the drives.
            None if cfg!(windows) => self.show(None, dir.to_str()),
            None => {}
        }
    }

    /// Enter: open the selected folder, or pick the selected file.
    pub fn activate(&mut self) -> Outcome {
        let Some(entry) = self.entries.get(self.selected).cloned() else { return Outcome::Browsing };
        match entry {
            Entry::ThisFolder => {
                if let Some(dir) = &self.dir {
                    return Outcome::Picked(dir.clone());
                }
            }
            Entry::Parent => self.up(),
            Entry::Folder(name) => {
                let dir = self.dir.as_ref().map(|d| d.join(&name));
                self.show(dir, None);
            }
            Entry::Drive(path) => self.show(Some(path), None),
            Entry::File(name) => {
                if let Some(dir) = &self.dir {
                    return Outcome::Picked(dir.join(name));
                }
            }
        }
        Outcome::Browsing
    }

    /// Move the selection by `delta` entries (clamped).
    pub fn step(&mut self, delta: isize) {
        let last = self.entries.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(delta).min(last);
    }

    pub fn home_end(&mut self, edge: Edge) {
        self.selected = edge.index_in(self.entries.len());
    }

    /// A typed letter: the next entry whose name starts with it.
    pub fn jump(&mut self, letter: char) {
        let letter = letter.to_lowercase().next().unwrap_or(letter);
        let starts = |i: usize| self.entries[i].name().to_lowercase().starts_with(letter);
        if let Some(i) = next_matching(self.entries.len(), self.selected, starts) {
            self.selected = i;
        }
    }

    /// A click on entry `i`: select it, or (already selected) activate it.
    pub fn click(&mut self, i: usize) -> Outcome {
        if i >= self.entries.len() {
            return Outcome::Browsing;
        }
        if i == self.selected {
            return self.activate();
        }
        self.selected = i;
        Outcome::Browsing
    }
}

// ─── Drawing ─────────────────────────────────────────────────────────────────

fn shade_color() -> Rgb {
    theme::shade()
}
fn panel_color() -> Rgb {
    theme::panel()
}
fn border_color() -> Rgb {
    theme::line()
}
fn highlight_color() -> Rgb {
    theme::highlight()
}
const ACCENT: Rgb = theme::ACCENT;
const WARNING: Rgb = theme::ALERT;

/// Where the picker's list is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickerLayout {
    panel: Rect,
    list_top: i32,
    row: i32,
    rows: usize,
    scale: Scale,
}

impl PickerLayout {
    pub fn new(width: i32, height: i32, scale: Scale) -> Self {
        let margin = 40 * scale;
        let (w, h) = ((width - 2 * margin).max(80 * scale), (height - 2 * margin).max(80 * scale));
        let (x, y) = ((width - w) / 2, (height - h) / 2);
        let row = 12 * scale;
        let list_top = y + 36 * scale;
        let rows = usize::try_from((y + h - 20 * scale - list_top) / row).unwrap_or(0).max(1);
        Self { panel: Rect::new(x, y, w, h), list_top, row, rows, scale }
    }

    /// First entry shown so that `selected` is visible.
    fn first(&self, selected: usize) -> usize {
        selected.saturating_sub(self.rows - 1)
    }

    /// The entry under `(x, y)`.
    pub fn entry_at(&self, picker: &Picker, x: i32, y: i32) -> Option<usize> {
        if y < self.list_top || x < self.panel.x || x >= self.panel.x + self.panel.w {
            return None;
        }
        let row = row_at(y, self.list_top, self.row)?;
        let i = self.first(picker.selected) + row;
        (row < self.rows && i < picker.entries.len()).then_some(i)
    }

    /// Inside the panel.
    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.panel.contains(x, y)
    }
}

pub fn draw(canvas: &mut Canvas, picker: &Picker, layout: &PickerLayout) {
    let s = layout.scale;
    canvas.fill_rect(
        layout.panel.x - 4 * s,
        layout.panel.y - 4 * s,
        layout.panel.w + 8 * s,
        layout.panel.h + 8 * s,
        shade_color(),
    );
    canvas.fill_rect(layout.panel.x, layout.panel.y, layout.panel.w, layout.panel.h, border_color());
    canvas.fill_rect(
        layout.panel.x + s.px(),
        layout.panel.y + s.px(),
        layout.panel.w - 2 * s,
        layout.panel.h - 2 * s,
        panel_color(),
    );
    let x = layout.panel.x + 10 * s;
    canvas.text(x, layout.panel.y + 8 * s, picker.purpose.title(), s, ACCENT);
    let place = picker.dir.as_ref().map_or_else(|| "Drives".to_owned(), |d| d.display().to_string());
    // Keep the end of a long path visible.
    let room = ((layout.panel.w - 20 * s) / text_width("W", s)).max(4) as usize;
    let count = place.chars().count();
    let place =
        if count > room { format!("...{}", place.chars().skip(count - room + 3).collect::<String>()) } else { place };
    canvas.text(x, layout.panel.y + 20 * s, &place, s, theme::muted());
    if let Some(error) = &picker.error {
        canvas.text(x, layout.list_top, error, s, WARNING);
    } else if picker.entries.is_empty() {
        canvas.text(x, layout.list_top, "(nothing to open here)", s, theme::muted());
    }
    let first = layout.first(picker.selected);
    for (row, (i, entry)) in picker.entries.iter().enumerate().skip(first).take(layout.rows).enumerate() {
        let y = layout.list_top + row as i32 * layout.row;
        let selected = i == picker.selected;
        if selected {
            canvas.fill_rect(layout.panel.x + 4 * s, y - 2 * s, layout.panel.w - 8 * s, layout.row, highlight_color());
        }
        let color = match entry {
            _ if selected => ACCENT,
            Entry::File(_) => theme::text(),
            _ => theme::muted(),
        };
        canvas.text(x, y, &entry.label(), s, color);
    }
    let hint = "ENTER or click again: open / choose   BACKSPACE: up   a letter: jump   ESC: cancel";
    canvas.text(x, layout.panel.y + layout.panel.h - 14 * s, hint, s, theme::muted());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browses_and_picks() {
        let dir = crate::test_support::scratch_dir("picker");
        fs::create_dir_all(dir.join("Beats")).unwrap();
        fs::create_dir_all(dir.join("alpha")).unwrap();
        for name in ["b.mid", "A.MID", "notes.txt", ".hidden.mid"] {
            fs::write(dir.join(name), b"x").unwrap();
        }
        fs::write(dir.join("Beats").join("groove.midi"), b"x").unwrap();
        let mut picker = Picker::new(Purpose::ImportMidi, Some(&dir));
        let labels: Vec<String> = picker.entries.iter().map(Entry::label).collect();
        assert_eq!(labels, ["..", "alpha/", "Beats/", "A.MID", "b.mid"]);
        picker.jump('b');
        assert_eq!(picker.entries[picker.selected], Entry::Folder("Beats".into()));
        assert_eq!(picker.activate(), Outcome::Browsing);
        assert_eq!(picker.dir.as_deref(), Some(dir.join("Beats").as_path()));
        assert_eq!(picker.click(1), Outcome::Browsing); // select groove.midi
        assert_eq!(picker.click(1), Outcome::Picked(dir.join("Beats").join("groove.midi")));
        picker.up();
        assert_eq!(picker.entries[picker.selected], Entry::Folder("Beats".into()));

        let mut folders = Picker::new(Purpose::ImportFolder, Some(&dir));
        assert_eq!(folders.entries[0], Entry::ThisFolder);
        assert!(folders.entries.iter().all(|e| !matches!(e, Entry::File(_))));
        assert_eq!(folders.activate(), Outcome::Picked(dir.clone()));

        let mut destination = Picker::new(Purpose::Export(Export::ProjectSaveAs), Some(&dir));
        assert_eq!(destination.entries[0], Entry::ThisFolder);
        assert!(destination.entries.iter().all(|e| !matches!(e, Entry::File(_))));
        assert_eq!(destination.activate(), Outcome::Picked(dir.clone()));

        let layout = PickerLayout::new(800, 600, Scale::ONE);
        let mut pixels = vec![0; 800 * 600];
        draw(&mut Canvas::new(&mut pixels, 800, 600), &picker, &layout);
        assert_eq!(layout.entry_at(&picker, layout.panel.x + 20, layout.list_top + 1), Some(0));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_letter_jumps_to_a_drive() {
        let entries = ["C:\\", "D:\\"].map(|d| Entry::Drive(PathBuf::from(d))).to_vec();
        let mut picker = Picker { purpose: Purpose::ImportMidi, dir: None, entries, selected: 0, error: None };
        picker.jump('d');
        assert_eq!(picker.selected, 1);
        picker.jump('C');
        assert_eq!(picker.selected, 0);
    }
}
