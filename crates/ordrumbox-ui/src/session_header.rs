//! The header's widgets, on the metal and cards of `view/header.rs`: the
//! transport and tempo, the pattern (its list, its length, its name, notes
//! and tags), its generation (style, the drum, bass and chord lines, scale,
//! key, quantize, clear, groove, energy and complexity), what plays live (Evolve,
//! Perform, the variation macro, the triggers), the kit and the views. Every
//! control that acts on the whole pattern is here; the menus keep them too.
//! In the song view, a spectrum of the sound playing takes the place of the
//! generation card, and the song's buttons that of the pattern's
//! and the live card's (`session_song_cards.rs`).

use ordrumbox_core::pattern::GROOVE_AMOUNT_RANGE;
use ordrumbox_core::pattern_macros::{MACRO_MAX, MACRO_NEUTRAL};
use ordrumbox_core::scales::OCTAVE;
use ordrumbox_core::steps::MAX_BEATS;
use ordrumbox_core::{Pattern, num, song};
use ordrumbox_logic::generate;

use super::Session;
use super::session_labels::style_label;
use super::session_panel::PanelLayout;
use super::session_types::{PlayMode, Workspace};
use crate::canvas::{Canvas, Rgb, fit};
use crate::control::{Spec, Style};
use crate::editors;
use crate::font;
use crate::menu::Command;
use crate::panel::hardware::CARD_HEAD;
use crate::panel::{Id, Item, Kind, Rect, Skin, ViewButton};
use crate::scale::Scale;
use crate::spectrum::FFT_SIZE;
use crate::theme;
use crate::view::{self, HeaderCard, HeaderControls};

/// The pattern list offers every length up to this one, in beats...
const EVERY_BEAT_UP_TO: i32 = 16;
/// ...then every length this many beats apart, up to the longest.
const LONG_BEAT_STEP: usize = 4;

/// The pattern card's buttons: the previous and the next pattern, new,
/// duplicate, and the form of its name, description and tags.
const PATTERN_BUTTONS: [(&str, Command); 5] = [
    (font::PREVIOUS, Command::PreviousPattern),
    (font::NEXT, Command::NextPattern),
    ("NEW", Command::NewPattern),
    ("DUP", Command::DuplicatePattern),
    ("INFO", Command::PatternInfo),
];
/// The view card's panel buttons: the track editor, the note editor.
const PANEL_BUTTONS: [(&str, Command); 2] = [("TRACK", Command::TrackEditor), ("NOTE", Command::NoteEditor)];
/// The generation card's edit buttons (humanize and compact are in the Edit
/// menu).
const EDIT_BUTTONS: [(&str, Command); 2] = [("QUANT", Command::Quantize), ("CLEAR", Command::ClearPattern)];
/// The generation's line buttons: new lines for that part, once.
const PART_BUTTONS: [(&str, Command); 3] =
    [("DRUMS", Command::GenerateDrums), ("BASS", Command::GenerateBass), ("CHORDS", Command::GenerateChords)];
/// The kit card's buttons: the sound assignment of Shift+H, J and K (a
/// random kit is in the Kit menu, Shift+G).
const KIT_BUTTONS: [(&str, Command); 3] =
    [("SYNTH", Command::ConvertToSynth), ("ASSIGN", Command::AutoAssignAll), ("SHUF", Command::RandomSamples)];
/// The space between a card's edge and its title (at scale 1).
const TITLE_PAD: i32 = 6;

impl Session {
    /// The header of a `width` wide window: its metal, from edge to edge
    /// under the menu bar down to the body, its cards and their controls.
    pub(super) fn header_items(&self, layout: &mut PanelLayout, width: i32, scale: Scale) {
        let c = view::header_controls(scale);
        let top = crate::menu::bar_height(scale);
        let metal = Rect::new(0, top, width.max(c.width(scale)), crate::frame::body_top(scale) - top);
        layout.items.push(Item::new(None, metal, Kind::Panel).skinned(Skin::Metal));
        for (rect, _) in self.shown_cards(&c) {
            layout.items.push(Item::new(None, rect, Kind::Card).skinned(Skin::Card));
        }
        self.card_titles(layout, &c, scale);
        let first = layout.items.len();
        self.header_selects(layout, &c);
        command_buttons(layout, &KIT_BUTTONS, c.kit_buttons);
        if let Some(pattern) = self.pattern() {
            self.transport_items(layout, &c);
            if self.workspace != Workspace::Song {
                self.pattern_items(layout, pattern, &c);
                self.generation_items(layout, pattern, &c);
                self.live_items(layout, &c, scale);
            }
        } else {
            let at = c.card(HeaderCard::Transport);
            let y = c.play.y + (c.play.h - 8 * scale) / 2;
            layout.items.push(Item::text(at.x + TITLE_PAD * scale, y, "no pattern", theme::muted(), scale));
        }
        if self.workspace == Workspace::Song {
            self.song_card_items(layout, &c);
        }
        self.view_buttons(layout, &c);
        // The controls in the cards' look; the texts keep their own colours.
        for item in &mut layout.items[first..] {
            if !matches!(item.kind, Kind::Text { .. } | Kind::Mark { .. }) {
                item.skin = Skin::Card;
            }
        }
    }

    /// The cards' titles in their bands, each one what the card holds; the
    /// badges say the rest without renaming a card. In the song view, a SONG
    /// badge before the title of every card that acts on the song; the PLAY
    /// card's band ends with the mode's badge (what PLAY and Space play,
    /// whatever the view); the pattern card's with NEXT (blinking) while the
    /// pattern shown waits for the one playing to end its loop, the list
    /// framed.
    fn card_titles(&self, layout: &mut PanelLayout, c: &HeaderControls, s: Scale) {
        let song_view = self.workspace == Workspace::Song;
        let waiting = self.waiting_blink().filter(|_| !song_view);
        for (r, card) in self.shown_cards(c) {
            let y = r.y + (CARD_HEAD * s - 8 * s) / 2 + s.px();
            let mut x = c.title_x(card, TITLE_PAD * s, s);
            let (is_song_card, title) = card_head(card, song_view);
            if is_song_card {
                push_badge(layout, (x, y), view::SONG_BADGE, Some(theme::ACCENT), s);
                x = view::after_badge(x, view::SONG_BADGE, s);
            }
            if !title.is_empty() {
                let title = fit(title, r.x + r.w - TITLE_PAD * s - x, s);
                layout.items.push(Item::text(x, y, title, theme::text(), s));
            }
            let right = r.x + r.w - TITLE_PAD * s;
            match card {
                Some(HeaderCard::Transport) => {
                    let word = view::MODES[usize::from(self.is_song_mode())];
                    push_badge(layout, (view::right_badge_x(right, word, s), y), word, Some(theme::ACCENT), s);
                }
                Some(HeaderCard::Pattern) if waiting.is_some() => {
                    let word = view::WAITING_BADGE;
                    let fill = waiting.filter(|on| *on).map(|_| theme::LIVE);
                    push_badge(layout, (view::right_badge_x(right, word, s), y), word, fill, s);
                }
                _ => {}
            }
        }
        if waiting == Some(true) {
            let r = c.pattern;
            let (t, o) = (s.px(), 2 * s.px());
            let sides = [
                Rect::new(r.x - o, r.y - o, r.w + 2 * o, t),
                Rect::new(r.x - o, r.y + r.h + o - t, r.w + 2 * o, t),
                Rect::new(r.x - o, r.y - o, t, r.h + 2 * o),
                Rect::new(r.x + r.w + o - t, r.y - o, t, r.h + 2 * o),
            ];
            for side in sides {
                layout.items.push(Item::new(None, side, Kind::Mark { color: theme::LIVE }));
            }
        }
    }

    /// The cards shown and what each one is: in song mode, the spectrum
    /// (`None`) in the place of the generation card.
    fn shown_cards(&self, c: &HeaderControls) -> Vec<(Rect, Option<HeaderCard>)> {
        let song = self.workspace == Workspace::Song;
        let mut cards = Vec::with_capacity(HeaderCard::ALL.len());
        for card in HeaderCard::ALL {
            match card {
                HeaderCard::Generate if song => cards.push((c.spectrum_card(), None)),
                _ => cards.push((c.card(card), Some(card))),
            }
        }
        cards
    }

    /// In song mode, take the last samples played into the spectrum; it
    /// keeps falling once they are silence.
    pub(super) fn update_spectrum(&mut self) {
        if self.workspace != Workspace::Song {
            return;
        }
        let Some(controller) = self.playback.controller() else { return };
        let mut samples = [0.0f32; FFT_SIZE];
        controller.scope(&mut samples);
        let rate = controller.sample_rate();
        self.spectrum.update(&samples, rate);
    }

    /// The song mode's spectrum still moves: the window redraws until it is down.
    pub(crate) fn spectrum_moving(&self) -> bool {
        self.workspace == Workspace::Song && self.spectrum.is_moving()
    }

    /// The spectrum in its card, in song mode.
    pub(super) fn draw_spectrum(&self, canvas: &mut Canvas, scale: Scale) {
        if self.workspace == Workspace::Song {
            self.spectrum.draw(canvas, view::header_controls(scale).spectrum(scale), scale);
        }
    }

    /// The pattern (or, in song mode, the song) and kit lists.
    fn header_selects(&self, layout: &mut PanelLayout, c: &HeaderControls) {
        let library = self.editor.library();
        if self.workspace == Workspace::Song {
            self.song_select(layout, c.song());
        } else if !library.patterns.is_empty() {
            let labels = library.patterns.iter().map(|p| p.display_name().to_owned()).collect();
            let values = (0..library.patterns.len()).map(|i| i.to_string()).collect();
            let selected = self.pattern_index.min(library.patterns.len() - 1);
            layout.items.push(Item::new(Some(Id::PatternList), c.pattern, Kind::Select { values, labels, selected }));
        }
        if !self.kits.kits().is_empty() {
            let labels = self.kits.kits().iter().map(|k| k.name.clone()).collect();
            let values = (0..self.kits.kits().len()).map(|i| i.to_string()).collect();
            let selected = self.kit_index.min(self.kits.kits().len() - 1);
            layout.items.push(Item::new(Some(Id::KitList), c.kit, Kind::Select { values, labels, selected }));
        }
    }

    /// The view buttons (the main editor, then the kit editor): the one shown
    /// lit; then the panels beside the view, TRACK and NOTE, lit while shown.
    fn view_buttons(&self, layout: &mut PanelLayout, c: &HeaderControls) {
        let kit_open = self.kit_editor.is_open();
        for (button, rect) in ViewButton::ALL.into_iter().zip(c.views) {
            let on = match button {
                ViewButton::Kit => kit_open,
                _ => !kit_open && self.workspace.view_button() == button,
            };
            layout.items.push(Item::new(
                Some(Id::View(button)),
                rect,
                Kind::Nav { label: button.label().into(), active: on },
            ));
        }
        let panels = [
            (PANEL_BUTTONS[0], c.track_editor, self.is_track_editor_shown()),
            (PANEL_BUTTONS[1], c.note_editor, self.chrome.panes.note_editor()),
        ];
        for ((label, command), rect, on) in panels {
            layout.items.push(Item::new(
                Some(Id::Command(command)),
                rect,
                Kind::Nav { label: label.into(), active: on },
            ));
        }
    }

    /// The mode switch, PLAY, REC, the tempo knob and the master volume; in
    /// the band, PANIC, the metronome and tap tempo.
    fn transport_items(&self, layout: &mut PanelLayout, c: &HeaderControls) {
        let song = self.is_song_mode();
        let modes = [PlayMode::Pattern, PlayMode::Song];
        for ((rect, label), mode) in c.mode.iter().zip(view::MODES).zip(modes) {
            let kind = Kind::Nav { label: label.into(), active: song == (mode == PlayMode::Song) };
            layout.items.push(Item::new(Some(Id::Mode(mode)), *rect, kind));
        }
        let kind = Kind::Transport { playing: self.is_playing() };
        layout.items.push(Item::new(Some(Id::Transport), c.play, kind));
        // REC: the song's automation in song mode, the notes played in pattern mode.
        let (id, on) = if song {
            (Id::RecordAutomation, self.is_recording_automation())
        } else {
            (Id::Command(Command::Record), self.is_recording())
        };
        layout.items.push(Item::new(Some(id), c.record, Kind::Button { label: "REC".into(), on }));
        let spec = Spec::knob(song::MIN_BPM, song::MAX_BPM, 1.0, song::DEFAULT_BPM);
        let bpm = self.tempo();
        let kind = Kind::Value { spec, value: bpm, label: Some("BPM".into()), text: num::text(bpm), lfo: false };
        layout.items.push(Item::new(Some(Id::Bpm), c.bpm, kind));
        let volume = crate::output::VOLUME;
        let master = f64::from(self.output_panel.master().master);
        let spec = volume.spec.styled(Style::Knob);
        let text = volume.format.value(master, volume.unit);
        let kind = Kind::Value { spec, value: master, label: Some("MASTER".into()), text, lfo: false };
        layout.items.push(Item::new(Some(Id::Master(volume.key)), c.master, kind));
        let panic = Kind::Button { label: "PANIC".into(), on: false };
        layout.items.push(Item::new(Some(Id::Panic), c.panic, panic));
        let click = Kind::Button { label: "CLICK".into(), on: self.transport.is_metronome_on };
        layout.items.push(Item::new(Some(Id::Command(Command::Metronome)), c.metronome, click));
        let tap = Kind::Button { label: "TAP".into(), on: false };
        layout.items.push(Item::new(Some(Id::Command(Command::TapTempo)), c.tap, tap));
    }

    /// The live card: the LEDs of Evolve (the tracks in auto get new lines
    /// as they play) and Perform (the pattern plays its moves by itself, in
    /// the title band left of LIVE), a click turns one on or off; the
    /// triggers, lit while armed and while their loop plays, in the
    /// transport's green while their move is heard.
    fn live_items(&self, layout: &mut PanelLayout, c: &HeaderControls, s: Scale) {
        layout.items.push(Item::new(Some(Id::AutoAll), c.evolve, Kind::Led { on: self.pattern_auto() }));
        let y = c.evolve.y + (c.evolve.h - 8 * s) / 2;
        let text = Item::text(view::led_label_x(c.evolve, s), y, view::EVOLVE_LABEL, theme::text(), s);
        layout.items.push(text.skinned(Skin::Card));
        let perform =
            Item::new(Some(Id::Command(Command::PerformAuto)), c.perform, Kind::Led { on: self.perform_auto() });
        layout.items.push(perform);
        for (&trigger, &rect) in view::TRIGGER_ROWS.as_flattened().iter().zip(c.triggers.as_flattened()) {
            let kind = Kind::Trigger { label: trigger.label().into(), light: self.trigger_light(trigger) };
            layout.items.push(Item::new(Some(Id::Command(Command::Perform(trigger))), rect, kind));
        }
    }

    /// The pattern's length and its buttons.
    fn pattern_items(&self, layout: &mut PanelLayout, pattern: &Pattern, c: &HeaderControls) {
        let (values, selected) = beat_choices(pattern.beat_count);
        let labels = values.iter().map(|v| format!("{v} beats")).collect();
        layout.items.push(Item::new(Some(Id::Beats), c.beats, Kind::Select { values, labels, selected }));
        command_buttons(layout, &PATTERN_BUTTONS, c.pattern_buttons);
    }

    /// The generation card: the pattern's style, ♫, the line buttons, its
    /// scale and key, quantize and clear, its groove and the groove's amount; the macros
    /// (variation in the live card).
    fn generation_items(&self, layout: &mut PanelLayout, pattern: &Pattern, c: &HeaderControls) {
        let styles = self.generators.shown_styles();
        let style = pattern.extra.get(generate::STYLE_KEY).and_then(|g| g.as_str()).unwrap_or_default();
        let values: Vec<String> =
            std::iter::once(String::new()).chain(styles.list.iter().map(|s| s.name.clone())).collect();
        let labels: Vec<String> =
            std::iter::once("random".to_owned()).chain(styles.list.iter().map(style_label)).collect();
        let selected = styles.get(style).and_then(|st| values.iter().position(|v| *v == st.name)).unwrap_or(0);
        layout.items.push(Item::new(Some(Id::StyleList), c.style, Kind::Select { values, labels, selected }));
        let button = Kind::Button { label: font::REGENERATE.into(), on: false };
        layout.items.push(Item::new(Some(Id::GeneratePattern), c.generate, button));
        command_buttons(layout, &PART_BUTTONS, c.parts);
        layout.items.push(Item::new(Some(Id::PatternScale), c.scale, scale_spin(pattern)));
        layout.items.push(Item::new(Some(Id::PatternKey), c.key, key_spin(pattern)));
        command_buttons(layout, &EDIT_BUTTONS, c.edit_buttons);
        let values = editors::groove_names();
        let selected = values.iter().position(|v| v == editors::groove_name(&pattern.groove)).unwrap_or(0);
        let groove = Kind::Select { labels: values.clone(), values, selected };
        layout.items.push(Item::new(Some(Id::PatternGroove), c.groove, groove));
        let (min, max) = GROOVE_AMOUNT_RANGE;
        let spec = Spec::knob(min, max, 0.01, min);
        let amount = pattern.groove_amount;
        let label = Some(view::GROOVE_AMOUNT_LABEL.into());
        let kind = Kind::Value { spec, value: amount, label, text: crate::control::fmt(amount), lfo: false };
        layout.items.push(Item::new(Some(Id::PatternGrooveAmount), c.groove_amount, kind));
        for (rect, (m, label)) in c.macros.iter().zip(view::MACROS) {
            let value = pattern.macros.get(m);
            let spec = Spec::knob(0.0, MACRO_MAX, 1.0, MACRO_NEUTRAL);
            let kind = Kind::Value { spec, value, label: Some(label.into()), text: num::text(value), lfo: false };
            layout.items.push(Item::new(Some(Id::Macro(m)), *rect, kind));
        }
    }
}

/// Whether a card acts on the song (its SONG badge), and its title: what
/// it holds. The pattern card holds the song list in the song view, which
/// its badge says alone.
const fn card_head(card: Option<HeaderCard>, song_view: bool) -> (bool, &'static str) {
    match card {
        None => (true, view::SPECTRUM_TITLE),
        Some(HeaderCard::Pattern) if song_view => (true, ""),
        Some(HeaderCard::Live) if song_view => (true, view::ARRANGE_TITLE),
        Some(card) => (false, card.title()),
    }
}

/// A badge: `word` at `at` on its chip, filled with `fill` (the word in the
/// panel's colour on it), or hollow, the word muted.
fn push_badge(layout: &mut PanelLayout, at: (i32, i32), word: &str, fill: Option<Rgb>, s: Scale) {
    let color = match fill {
        Some(fill) => {
            layout.items.push(Item::new(None, view::badge_chip(at.0, at.1, word, s), Kind::Mark { color: fill }));
            crate::panel::background_color()
        }
        None => theme::muted(),
    };
    layout.items.push(Item::text(at.0, at.1, word, color, s));
}

/// Buttons that run the menus' `buttons`, one in each of `rects`.
fn command_buttons<const N: usize>(layout: &mut PanelLayout, buttons: &[(&str, Command); N], rects: [Rect; N]) {
    for ((label, command), rect) in buttons.iter().zip(rects) {
        let kind = Kind::Button { label: (*label).into(), on: false };
        layout.items.push(Item::new(Some(Id::Command(*command)), rect, kind));
    }
}

/// The scale spin: the scales a pattern is generated in, its own selected
/// (else the first, the sections' natural minor).
fn scale_spin(pattern: &Pattern) -> Kind {
    let names = generate::scale_names();
    let current = generate::pattern_scale(pattern);
    let selected = current.and_then(|s| names.iter().position(|n| *n == s)).unwrap_or(0);
    let labels = names.iter().map(|n| short_scale(n).to_owned()).collect();
    Kind::spin(names.iter().map(|n| (*n).to_owned()).collect(), labels, selected)
}

/// A scale's name short enough for the spin's screen.
fn short_scale(name: &str) -> &str {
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
    // A whole number of semitones from the file; rounding is meant.
    let current = (generate::pattern_key(pattern).round() as i32).rem_euclid(OCTAVE);
    let values: Vec<String> = (0..OCTAVE).map(|k| k.to_string()).collect();
    let labels = (0..OCTAVE).map(|k| format!("key +{k}")).collect();
    Kind::spin(values, labels, usize::try_from(current).unwrap_or(0))
}

/// The lengths the beats list offers, and the index of `current`, added when it
/// is none of them (set by the keys).
fn beat_choices(current: i32) -> (Vec<String>, usize) {
    let long = (EVERY_BEAT_UP_TO..=MAX_BEATS).step_by(LONG_BEAT_STEP).skip(1);
    let mut beats: Vec<i32> = (1..=EVERY_BEAT_UP_TO).chain(long).collect();
    let selected = beats.binary_search(&current).unwrap_or_else(|at| {
        beats.insert(at, current);
        at
    });
    (beats.iter().map(i32::to_string).collect(), selected)
}

#[cfg(test)]
mod tests {
    use super::super::session_song::tests::{SIZE, session};
    use super::*;
    use crate::canvas::text_width;

    /// The header's texts in the title band of `card`: their words, left to right.
    fn band_words(s: &Session, card: Rect) -> Vec<String> {
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        let band = Rect::new(card.x, card.y, card.w, CARD_HEAD);
        let mut words: Vec<(i32, String)> = items
            .iter()
            .filter_map(|item| match &item.kind {
                Kind::Text { text, .. } if band.contains(item.rect.x, item.rect.y) => Some((item.rect.x, text.clone())),
                _ => None,
            })
            .collect();
        words.sort();
        words.into_iter().map(|(_, word)| word).collect()
    }

    #[test]
    fn header_cards_have_one_title_each() {
        let titles: Vec<&str> = HeaderCard::ALL.iter().map(|card| card.title()).collect();
        for (i, title) in titles.iter().enumerate() {
            assert!(!titles[..i].contains(title), "{title} twice");
            assert!(![view::WAITING_BADGE, view::SONG_BADGE].contains(title), "{title} is a badge");
            assert!(!view::MODES.contains(title), "{title} is a mode");
        }
        for song_view in [false, true] {
            for card in HeaderCard::ALL.map(Some).into_iter().chain([None]) {
                let (_, title) = card_head(card, song_view);
                assert!(![view::WAITING_BADGE, view::SONG_BADGE].contains(&title), "{card:?}: {title}");
            }
        }
    }

    #[test]
    fn the_song_view_badges_its_cards_and_the_play_card_says_the_mode() {
        let mut s = session();
        let c = view::header_controls(SIZE.2);
        assert!(s.song_view_open() && !s.is_song_mode());
        assert_eq!(band_words(&s, c.card(HeaderCard::Transport)), ["PLAY", "PATT"]);
        assert_eq!(band_words(&s, c.card(HeaderCard::Pattern)), [view::SONG_BADGE]);
        assert_eq!(band_words(&s, c.spectrum_card()), [view::SONG_BADGE, view::SPECTRUM_TITLE]);
        assert_eq!(band_words(&s, c.card(HeaderCard::Live)), [view::SONG_BADGE, view::ARRANGE_TITLE]);
        assert_eq!(band_words(&s, c.card(HeaderCard::Kit)), ["KIT"]);
        s.show_mode(PlayMode::Song);
        assert_eq!(band_words(&s, c.card(HeaderCard::Transport)), ["PLAY", "SONG"]);
        s.toggle_song_view();
        assert!(s.is_song_mode(), "the view leaves the mode");
        assert_eq!(band_words(&s, c.card(HeaderCard::Transport)), ["PLAY", "SONG"]);
        assert_eq!(band_words(&s, c.card(HeaderCard::Pattern)), ["PATTERN"]);
        assert_eq!(band_words(&s, c.card(HeaderCard::Live)), ["LIVE", view::EVOLVE_LABEL]);
    }

    #[test]
    fn the_live_controls_stay_in_the_header_in_every_view() {
        let mut s = session();
        for song_view in [false, true] {
            if song_view {
                s.toggle_song_view();
            }
            let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
            for id in [Id::Master("volume"), Id::Panic, Id::Command(Command::Metronome), Id::Command(Command::TapTempo)]
            {
                assert!(items.iter().any(|item| item.id == Some(id)), "song view {song_view}: {id:?}");
            }
        }
    }

    #[test]
    fn the_header_master_is_the_mixer_master_a_setting_not_an_undo_step() {
        let mut s = session();
        let rect = crate::panel::find(&s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items, Id::Master("volume"))
            .map(|item| item.rect)
            .unwrap();
        assert!(s.wheel(SIZE, rect.x + rect.w / 2, rect.y + 10, -10, false, false));
        assert!((s.output_panel.master().master - 0.9).abs() < 1e-6, "one value, the mixer's");
        assert!(s.saving.master.pending(), "saved with the master settings");
        assert!(s.message.ends_with("(not undoable)"), "a setting, as in the mixer: {}", s.message);
    }

    #[test]
    fn the_badges_fit_their_bands_beside_the_titles() {
        let inside = |inner: Rect, outer: Rect| {
            inner.x >= outer.x
                && inner.y >= outer.y
                && inner.x + inner.w <= outer.x + outer.w
                && inner.y + inner.h <= outer.y + outer.h
        };
        for quarters in 4..=Scale::MAX.quarters() {
            let s = Scale::from_quarters(quarters);
            let c = view::header_controls(s);
            let y_of = |r: Rect| r.y + (CARD_HEAD * s - 8 * s) / 2 + s.px();
            let band = |r: Rect| Rect::new(r.x, r.y, r.w, CARD_HEAD * s);
            // Left badges, then their titles: SONG before ARRANGE, SPECTRUM, nothing.
            for (card, title) in [
                (Some(HeaderCard::Pattern), ""),
                (Some(HeaderCard::Live), view::ARRANGE_TITLE),
                (None, view::SPECTRUM_TITLE),
            ] {
                let r = card.map_or(c.spectrum_card(), |card| c.card(card));
                let x = c.title_x(card, TITLE_PAD * s, s);
                let chip = view::badge_chip(x, y_of(r), view::SONG_BADGE, s);
                assert!(inside(chip, band(r)), "scale {s}: {card:?}");
                let after = view::after_badge(x, view::SONG_BADGE, s);
                assert!(after > chip.x + chip.w, "scale {s}: {card:?}");
                assert!(after + text_width(title, s) <= r.x + r.w - TITLE_PAD * s, "scale {s}: {card:?}");
            }
            // Right badges, clear of the titles they share a band with.
            for (card, words) in
                [(HeaderCard::Transport, &view::MODES[..]), (HeaderCard::Pattern, &[view::WAITING_BADGE][..])]
            {
                let r = c.card(card);
                let title_end = c.title_x(Some(card), TITLE_PAD * s, s) + text_width(card.title(), s);
                for word in words {
                    let x = view::right_badge_x(r.x + r.w - TITLE_PAD * s, word, s);
                    let chip = view::badge_chip(x, y_of(r), word, s);
                    assert!(inside(chip, band(r)), "scale {s}: {card:?} {word}");
                    assert!(chip.x > title_end, "scale {s}: {card:?} {word}");
                    // The mode badge leaves the live buttons their room.
                    if card == HeaderCard::Transport {
                        for control in [c.panic, c.metronome, c.tap] {
                            assert!(control.x + control.w <= chip.x, "scale {s}: {control:?} under {word}");
                        }
                    }
                }
            }
        }
    }
}
