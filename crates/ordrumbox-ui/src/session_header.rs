//! The header's widgets, on the metal and cards of `view/header.rs`: the
//! transport and tempo, the pattern (its list, its length, its name, notes
//! and tags), the spectrum of the sound playing, the kit and the views.
//! Every control that acts on the whole pattern is here or in the live bar
//! (`session_live_bar.rs`, its generation included); the menus keep them
//! too. In the song view, the song's buttons take the place of the
//! pattern's (`session_song_cards.rs`).

use ordrumbox_core::steps::MAX_BEAT_COUNT;
use ordrumbox_core::{Pattern, num, song};

use super::Session;
use super::session_panel::PanelLayout;
use super::session_song_cards::song_card_items;
use super::session_types::Workspace;
use crate::canvas::{Canvas, fit};
use crate::command::Command;
use crate::control::{Spec, Style};
use crate::font;
use crate::panel::hardware::card_title_y;
use crate::panel::{Id, Item, Kind, Skin, ViewButton};
use crate::play_mode::PlayMode;
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;
use crate::theme::Rgb;
use crate::view::{self, HeaderCard, HeaderControls};
use ordrumbox_engine::spectrum::FFT_SIZE;
use std::time::Duration;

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
/// The kit card's buttons: the sound assignment of Shift+H, J and K (a
/// random kit is in the Kit menu, Shift+G).
const KIT_BUTTONS: [(&str, Command); 3] =
    [("SYNTHS", Command::ConvertToSynth), ("AUTO", Command::AutoAssignAll), ("RANDOM", Command::RandomSamples)];
/// The space between a card's edge and its title (at scale 1).
pub(super) const TITLE_PAD: i32 = 6;

impl Session {
    /// The header of a `width` wide window: its metal, from edge to edge
    /// under the menu bar down to the body, its cards and their controls.
    pub(super) fn header_items(&self, layout: &mut PanelLayout, width: i32, scale: Scale) {
        let c = view::header_controls(width, scale);
        let top = crate::menu::bar_height(scale);
        let metal = Rect::new(0, top, width.max(c.width(scale)), crate::frame::body_top(scale) - top);
        layout.items.push(Item::new(None, metal, Kind::Panel).skinned(Skin::Metal));
        for rect in c.cards {
            layout.items.push(Item::new(None, rect, Kind::Card).skinned(Skin::Card));
        }
        self.card_titles(layout, &c, scale);
        let first = layout.items.len();
        self.header_selects(layout, &c);
        command_buttons(layout, &KIT_BUTTONS, c.kit_buttons);
        if let Some(pattern) = self.pattern() {
            self.transport_items(layout, &c);
            if !self.shows_song_card() {
                self.pattern_items(layout, pattern, &c);
            }
        } else {
            let at = c.card(HeaderCard::Transport);
            let y = c.play.text_top(scale);
            layout.items.push(Item::text(at.x + TITLE_PAD * scale, y, "no pattern", theme::muted(), scale));
        }
        if self.shows_song_card() {
            song_card_items(layout, &c);
        }
        self.view_buttons(layout, &c);
        // The controls in the cards' look; the texts keep their own colours.
        let items = layout.items.split_off(first);
        layout.items.extend(items.into_iter().map(Item::on_card));
    }

    /// The header's pattern card holds the song (its list and buttons) in the
    /// song view and in song mode, whatever the view: what PLAY plays.
    pub(super) fn shows_song_card(&self) -> bool {
        self.workspace == Workspace::Song || self.is_song_mode()
    }

    /// The cards' titles in their bands, each one what the card holds; the
    /// badges say the rest without renaming a card. With the song card, a SONG
    /// badge before the title of every card that acts on the song; the PLAY
    /// card's band ends with the badge of what is heard, in the transport's
    /// green, else of the mode (what PLAY and Space play), whatever the view;
    /// the pattern card's with NEXT and the beats left (blinking) while the
    /// pattern shown waits for the one playing to end its loop, the list
    /// framed.
    fn card_titles(&self, layout: &mut PanelLayout, c: &HeaderControls, s: Scale) {
        let song_card = self.shows_song_card();
        let waiting = self.waiting().filter(|_| !song_card);
        for (r, card) in c.cards.into_iter().zip(HeaderCard::ALL) {
            let y = card_title_y(r.y, s);
            let mut x = c.title_x(card, TITLE_PAD * s);
            let (is_song_card, title) = card_head(card, song_card);
            if is_song_card {
                push_badge(layout, (x, y), view::SONG_BADGE, Some(theme::ACCENT), s);
                x = view::after_badge(x, view::SONG_BADGE, s);
            }
            if !title.is_empty() {
                let title = fit(title, r.right() - TITLE_PAD * s - x, s);
                layout.items.push(Item::text(x, y, title, theme::text(), s));
            }
            let right = r.right() - TITLE_PAD * s;
            match card {
                HeaderCard::Transport => {
                    let heard = self.play_mode_heard();
                    let word = heard.unwrap_or(self.mode).label();
                    let fill = if heard.is_some() { theme::LIVE } else { theme::ACCENT };
                    push_badge(layout, (view::right_badge_x(right, word, s), y), word, Some(fill), s);
                }
                HeaderCard::Pattern => {
                    if let Some(waiting) = waiting {
                        let word = view::waiting_badge(waiting.beats_left);
                        let fill = waiting.is_lit.then_some(theme::LIVE);
                        push_badge(layout, (view::right_badge_x(right, &word, s), y), &word, fill, s);
                    }
                }
                _ => {}
            }
        }
        if waiting.is_some_and(|waiting| waiting.is_lit) {
            let r = c.pattern;
            let (t, o) = (s.px(), 2 * s.px());
            let sides = [
                Rect::new(r.x - o, r.y - o, r.w + 2 * o, t),
                Rect::new(r.x - o, r.bottom() + o - t, r.w + 2 * o, t),
                Rect::new(r.x - o, r.y - o, t, r.h + 2 * o),
                Rect::new(r.right() + o - t, r.y - o, t, r.h + 2 * o),
            ];
            for side in sides {
                layout.items.push(Item::new(None, side, Kind::Mark { color: theme::LIVE }));
            }
        }
    }

    /// Read the last samples played once, `elapsed` after the last frame:
    /// the header's spectrum (whose bins the mixer shows) and the master's
    /// meter take them, and keep falling once they are silence.
    pub(super) fn update_scope(&mut self, elapsed: Duration) {
        let Some(controller) = self.playback.controller() else {
            self.mixer.hear(0.0, elapsed);
            return;
        };
        let mut samples = [0.0f32; FFT_SIZE];
        controller.scope(&mut samples);
        let rate = controller.sample_rate();
        self.spectrum.update(&samples, rate, elapsed);
        self.mixer.hear(samples.iter().fold(0.0, |m, v| m.max(v.abs())), elapsed);
    }

    /// The spectrum still moves: the window redraws until it is down.
    pub(crate) fn spectrum_moving(&self) -> bool {
        self.spectrum.is_moving()
    }

    /// The spectrum in its card.
    pub(super) fn draw_spectrum(&self, canvas: &mut Canvas, scale: Scale) {
        let bars = view::header_controls(canvas.width(), scale).spectrum(scale);
        self.spectrum.draw(canvas, bars, scale);
    }

    /// The pattern (or, in song mode, the song) and kit lists.
    fn header_selects(&self, layout: &mut PanelLayout, c: &HeaderControls) {
        let library = self.editor.library();
        if self.shows_song_card() {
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
        let shown = [self.is_track_editor_shown(), self.note_editor_shown()];
        let panels = PANEL_BUTTONS.into_iter().zip([c.track_editor, c.note_editor]).zip(shown);
        for (((label, command), rect), on) in panels {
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
        for (rect, mode) in c.mode.iter().zip(PlayMode::ALL) {
            let kind = Kind::Nav { label: mode.label().into(), active: mode == self.mode };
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
        let kind = Kind::labelled_value(spec, bpm, "BPM", num::text(bpm), false);
        layout.items.push(Item::new(Some(Id::Bpm), c.bpm, kind));
        let volume = crate::output::VOLUME;
        let master = f64::from(self.output_panel.master().master);
        let spec = volume.spec.styled(Style::Knob);
        let text = volume.format.value(master, volume.unit);
        let kind = Kind::labelled_value(spec, master, "MASTER", text, false);
        layout.items.push(Item::new(Some(Id::Master(volume.key)), c.master, kind));
        let panic = Kind::Button { label: "PANIC".into(), on: false };
        layout.items.push(Item::new(Some(Id::Panic), c.panic, panic));
        let click = Kind::Button { label: "CLICK".into(), on: self.transport.is_metronome_on };
        layout.items.push(Item::new(Some(Id::Command(Command::Metronome)), c.metronome, click));
        let tap = Kind::Button { label: "TAP".into(), on: false };
        layout.items.push(Item::new(Some(Id::Command(Command::TapTempo)), c.tap, tap));
    }

    /// The pattern's length and its buttons.
    fn pattern_items(&self, layout: &mut PanelLayout, pattern: &Pattern, c: &HeaderControls) {
        let (values, selected) = beat_choices(pattern.beat_count());
        let labels = values.iter().map(|v| format!("{v} beats")).collect();
        layout.items.push(Item::new(Some(Id::Beats), c.beats, Kind::Select { values, labels, selected }));
        command_buttons(layout, &PATTERN_BUTTONS, c.pattern_buttons);
    }
}

/// Whether a card acts on the song (its SONG badge), and its title: what
/// it holds. The pattern card holds the song list with the song card, which
/// its badge says alone.
const fn card_head(card: HeaderCard, song_card: bool) -> (bool, &'static str) {
    match card {
        HeaderCard::Pattern if song_card => (true, ""),
        card => (false, card.title()),
    }
}

/// A badge: `word` at `at` on its chip, filled with `fill` (the word in the
/// panel's colour on it), or hollow, the word muted.
pub(super) fn push_badge(layout: &mut PanelLayout, at: (i32, i32), word: &str, fill: Option<Rgb>, s: Scale) {
    let color = match fill {
        Some(fill) => {
            layout.items.push(Item::new(None, view::badge_chip(at.0, at.1, word, s), Kind::Mark { color: fill }));
            theme::on_accent(theme::panel())
        }
        None => theme::muted(),
    };
    layout.items.push(Item::text(at.0, at.1, word, color, s));
}

/// Buttons that run the menus' `buttons`, one in each of `rects`.
pub(super) fn command_buttons<const N: usize>(
    layout: &mut PanelLayout,
    buttons: &[(&str, Command); N],
    rects: [Rect; N],
) {
    for ((label, command), rect) in buttons.iter().zip(rects) {
        let kind = Kind::Button { label: (*label).into(), on: false };
        layout.items.push(Item::new(Some(Id::Command(*command)), rect, kind));
    }
}

/// The lengths the beats list offers, and the index of `current`, added when it
/// is none of them (set by the keys).
fn beat_choices(current: i32) -> (Vec<String>, usize) {
    let long = (EVERY_BEAT_UP_TO..=MAX_BEAT_COUNT).step_by(LONG_BEAT_STEP).skip(1);
    let mut beats: Vec<i32> = (1..=EVERY_BEAT_UP_TO).chain(long).collect();
    let selected = beats.binary_search(&current).unwrap_or_else(|at| {
        beats.insert(at, current);
        at
    });
    (beats.iter().map(i32::to_string).collect(), selected)
}

#[cfg(test)]
mod tests {
    use super::super::session_song::tests::session;
    use super::*;
    use crate::canvas::text_width;
    use crate::panel::hardware::CARD_HEAD;
    use crate::panel::{EditorTab, is_whole};
    use crate::test_support::SIZE;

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
            assert_ne!(*title, view::SONG_BADGE, "{title} is a badge");
            assert!(!PlayMode::ALL.map(PlayMode::label).contains(title), "{title} is a mode");
        }
        for song_view in [false, true] {
            for card in HeaderCard::ALL {
                let (_, title) = card_head(card, song_view);
                assert_ne!(title, view::SONG_BADGE, "{card:?}");
            }
        }
    }

    #[test]
    fn the_song_view_badges_its_cards_and_the_play_card_says_the_mode() {
        let mut s = session();
        let c = view::header_controls(SIZE.0, SIZE.2);
        assert!(s.is_song_view_open() && !s.is_song_mode());
        assert_eq!(band_words(&s, c.card(HeaderCard::Transport)), ["PLAY", "PATT"]);
        assert_eq!(band_words(&s, c.card(HeaderCard::Pattern)), [view::SONG_BADGE]);
        assert_eq!(band_words(&s, c.card(HeaderCard::Spectrum)), [view::SPECTRUM_TITLE]);
        let bar = view::live_bar(SIZE.0, SIZE.1, SIZE.2);
        assert_eq!(band_words(&s, bar.card), [view::SONG_BADGE, view::ARRANGE_TITLE]);
        assert_eq!(band_words(&s, bar.generate_card), [view::generate_title()], "generation in the song view");
        assert_eq!(band_words(&s, c.card(HeaderCard::Kit)), ["KIT"]);
        s.show_mode(PlayMode::Song);
        assert_eq!(band_words(&s, c.card(HeaderCard::Transport)), ["PLAY", "SONG"]);
        s.toggle_song_view();
        assert!(s.is_song_mode(), "the view leaves the mode");
        assert_eq!(band_words(&s, c.card(HeaderCard::Transport)), ["PLAY", "SONG"]);
        assert_eq!(band_words(&s, c.card(HeaderCard::Pattern)), [view::SONG_BADGE], "the song card in song mode");
        assert!(band_words(&s, bar.card).is_empty(), "no live card in song mode");
        assert!(band_words(&s, bar.generate_card).is_empty(), "no generation in song mode");
        assert_eq!(band_words(&s, c.card(HeaderCard::Spectrum)), [view::SPECTRUM_TITLE], "in every view");
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        assert!(items.iter().any(|item| item.id == Some(Id::SongList)), "the song list in song mode");
        assert!(!items.iter().any(|item| item.id == Some(Id::Beats)), "not the pattern's controls");
        s.show_mode(PlayMode::Pattern);
        assert_eq!(band_words(&s, c.card(HeaderCard::Pattern)), ["PATTERN"], "the pattern card in pattern mode");
        assert_eq!(band_words(&s, bar.card), [view::PERFORM_LABEL, view::EVOLVE_LABEL, view::STUTTER_LABEL]);
        assert_eq!(band_words(&s, bar.generate_card), [view::generate_title()], "generation in pattern mode");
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
    fn the_header_master_is_the_mixer_master() {
        let mut s = session();
        let rect = crate::panel::find(&s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items, Id::Master("volume"))
            .map(|item| item.rect)
            .unwrap();
        assert!(s.wheel(SIZE, rect.x + rect.w / 2, rect.y + 10, -10, false, false));
        assert!((s.output_panel.master().master - 0.9).abs() < 1e-6, "one value, the mixer's");
        assert!(s.saving.output.is_pending(), "saved with the master settings");
        s.undo();
        assert_eq!(s.output_panel.master().master, 1.0, "an undo step, as in the mixer");
    }

    #[test]
    fn the_badges_fit_their_bands_beside_the_titles() {
        for quarters in 4..=Scale::MAX.quarters() {
            let s = Scale::from_quarters(quarters);
            let c = view::header_controls(0, s);
            let y_of = |r: Rect| card_title_y(r.y, s);
            let band = |r: Rect| Rect::new(r.x, r.y, r.w, CARD_HEAD * s);
            // The pattern card's left badge in the song view: SONG, alone (the song list).
            let r = c.card(HeaderCard::Pattern);
            let x = c.title_x(HeaderCard::Pattern, TITLE_PAD * s);
            let chip = view::badge_chip(x, y_of(r), view::SONG_BADGE, s);
            assert!(band(r).contains_rect(chip), "scale {s}");
            assert!(view::after_badge(x, view::SONG_BADGE, s) > chip.right(), "scale {s}");
            // Right badges, clear of the titles they share a band with.
            let modes = PlayMode::ALL.map(PlayMode::label);
            let waiting = view::waiting_badge(MAX_BEAT_COUNT);
            for (card, words) in [(HeaderCard::Transport, &modes[..]), (HeaderCard::Pattern, &[waiting.as_str()][..])] {
                let r = c.card(card);
                let title_end = c.title_x(card, TITLE_PAD * s) + text_width(card.title(), s);
                for word in words {
                    let x = view::right_badge_x(r.right() - TITLE_PAD * s, word, s);
                    let chip = view::badge_chip(x, y_of(r), word, s);
                    assert!(band(r).contains_rect(chip), "scale {s}: {card:?} {word}");
                    assert!(chip.x > title_end, "scale {s}: {card:?} {word}");
                    // The mode badge leaves the live buttons their room.
                    if card == HeaderCard::Transport {
                        for control in [c.panic, c.metronome, c.tap] {
                            assert!(control.right() <= chip.x, "scale {s}: {control:?} under {word}");
                        }
                    }
                }
            }
        }
    }

    /// The words drawn whole at ×1 are whole at every scale: in the header
    /// and the live bar, all of them; in the editors, on every tab.
    #[test]
    fn no_word_is_cut_short_at_a_scale_that_is_whole_at_another() {
        let at = |s: &Session, quarters: i32| {
            let scale = Scale::from_quarters(quarters);
            let (w, h) = view::min_window_size(scale, view::Shown::all());
            (s.panel_layout(w, h, scale).items, scale, h)
        };
        let check = |s: &Session, what: &str| {
            let (first, one, height) = at(s, Scale::ONE.quarters());
            let bars = [crate::frame::body_top(one), view::live_bar(0, height, one).metal.y];
            for quarters in Scale::ONE.quarters()..=Scale::MAX.quarters() {
                let (items, scale, _) = at(s, quarters);
                assert_eq!(items.len(), first.len());
                for (item, first) in items.iter().zip(&first) {
                    let is_list = matches!(item.kind, Kind::Select { .. });
                    let is_on_bar = (first.rect.y < bars[0] || first.rect.y >= bars[1]) && !is_list;
                    let must_fit = is_on_bar || is_whole(first, one);
                    assert!(!must_fit || is_whole(item, scale), "{what}, x{scale}: {item:?}");
                }
            }
        };
        let mut s = session();
        check(&s, "pattern");
        for tab in EditorTab::ALL {
            s.editors.tab = tab;
            check(&s, "a tab of the track editor");
        }
        s.toggle_song_view();
        check(&s, "song view");
    }

    #[test]
    fn every_control_of_the_header_and_the_live_bar_has_a_tooltip() {
        let mut s = session();
        for song_view in [true, false] {
            if !song_view {
                s.toggle_song_view();
            }
            let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
            let bottom = view::live_bar(SIZE.0, SIZE.1, SIZE.2).metal.y;
            let bars = items.iter().filter(|i| i.rect.y < crate::frame::body_top(SIZE.2) || i.rect.y >= bottom);
            let missing: Vec<Id> =
                bars.filter_map(|item| item.id).filter(|&id| crate::control_help::help(id).is_none()).collect();
            assert!(missing.is_empty(), "song view {song_view}: no tooltip for {missing:?}");
        }
    }
}
