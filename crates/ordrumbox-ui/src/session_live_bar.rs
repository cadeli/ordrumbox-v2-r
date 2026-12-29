//! The live bar's widgets, on the metal and cards of `view/live_bar.rs`, at
//! the window's foot, in pattern mode only (in song mode the metal stays
//! bare, but the song view's arrangement). In every view, the generation
//! card (`session_generate_card.rs`) and the tries (`session_tries.rs`). Over a pattern: the LEDs of Perform
//! (the pattern plays its moves by itself) and Evolve (the tracks in auto
//! get new lines as they play), a click turns one on or off; the triggers
//! (`Trigger::ALL`), lit while armed and while their loop plays, in the
//! transport's green while their move is heard; the stutters, lit the same
//! way; the variation macro. In the song view, the arrangement's buttons
//! (`session_song_cards.rs`).

use ordrumbox_core::pattern_macros::{MACRO_MAX, MACRO_NEUTRAL};
use ordrumbox_core::{Pattern, Stutter, num};

use super::Session;
use super::session_header::{TITLE_PAD, push_badge};
use super::session_panel::PanelLayout;
use super::session_types::Workspace;
use crate::command::Command;
use crate::control::{Spec, Style};
use crate::panel::{Id, Item, Kind, Skin, TriggerLight};
use crate::scale::Scale;
use crate::song_button::SongButton;
use crate::theme::{self, Rgb};
use crate::view::{self, LiveBar};

impl Session {
    /// The live bar of a `width` × `height` window: its metal across the
    /// window, its cards and their controls.
    pub(super) fn live_bar_items(&self, layout: &mut PanelLayout, width: i32, height: i32, s: Scale) {
        let bar = view::live_bar(width, height, s);
        layout.items.push(Item::new(None, bar.metal, Kind::Panel).skinned(Skin::Metal));
        let is_song_view = self.workspace == Workspace::Song;
        // In song mode the generation and the live card go, their place kept
        // on the metal; the song view keeps its arrangement's buttons.
        let is_pattern_mode = !self.is_song_mode();
        let cards = [
            (bar.generate_card, is_pattern_mode),
            (bar.card, is_pattern_mode || is_song_view),
            (bar.tries.card, is_pattern_mode),
        ];
        for (card, _) in cards.into_iter().filter(|&(_, is_shown)| is_shown) {
            layout.items.push(Item::new(None, card, Kind::Card).skinned(Skin::Card));
        }
        let first = layout.items.len();
        if is_pattern_mode {
            let title_x = bar.generate_card.x + TITLE_PAD * s;
            layout.items.push(Item::text(title_x, bar.text_y, view::generate_title(), theme::text(), s));
            if let Some(pattern) = self.pattern() {
                self.generation_items(layout, pattern, &bar.generate);
            }
            self.try_items(layout, (&bar.tries, bar.text_y), s);
        }
        if is_song_view {
            push_badge(layout, (bar.title_x, bar.text_y), view::SONG_BADGE, Some(theme::ACCENT), s);
            let x = view::after_badge(bar.title_x, view::SONG_BADGE, s);
            layout.items.push(Item::text(x, bar.text_y, view::ARRANGE_TITLE, theme::text(), s));
            for (id, rect) in SongButton::arrange().zip(bar.arrange) {
                layout.items.push(self.arrange_item(id, rect));
            }
        } else if is_pattern_mode && let Some(pattern) = self.pattern() {
            self.live_items(layout, pattern, &bar, s);
        }
        // The controls in the cards' look; the texts keep their own colours.
        let items = layout.items.split_off(first);
        layout.items.extend(items.into_iter().map(Item::on_card));
    }

    /// The button of a move or a stutter, greyed out while a song is heard.
    fn move_button(&self, label: &str, color: Rgb, light: TriggerLight) -> Kind {
        if self.are_moves_off() {
            return Kind::button_on_offer(label, false);
        }
        Kind::Trigger { label: label.into(), color, light }
    }

    /// Perform's LED and the title, the triggers, the variation macro and
    /// Evolve's LED.
    fn live_items(&self, layout: &mut PanelLayout, pattern: &Pattern, bar: &LiveBar, s: Scale) {
        let perform =
            Item::new(Some(Id::Command(Command::PerformAuto)), bar.perform, Kind::Led { on: self.is_perform_auto() });
        layout.items.push(perform);
        layout.items.push(Item::text(bar.title_x, bar.text_y, view::PERFORM_LABEL, theme::text(), s));
        let shown =
            view::TRIGGER_GROUPS.as_flattened().iter().copied().zip(bar.triggers.as_flattened().iter().copied());
        for (trigger, rect) in shown.chain([(view::GATE, bar.gate)]) {
            let light = self.trigger_light(trigger);
            let kind = self.move_button(trigger.label(), theme::trigger_color(trigger), light);
            layout.items.push(Item::new(Some(Id::Command(Command::Perform(trigger))), rect, kind));
        }
        let text = Item::text(bar.stutters[0].x, bar.text_y, view::STUTTER_LABEL, theme::text(), s);
        layout.items.push(text.skinned(Skin::Card));
        for (&stutter, &rect) in Stutter::ALL.iter().zip(&bar.stutters) {
            let kind = self.move_button(stutter.label(), theme::STUTTER, self.playback.stutter_light(stutter));
            layout.items.push(Item::new(Some(Id::Stutter(stutter)), rect, kind));
        }
        let [_, _, (m, label)] = view::MACROS;
        let text = Item::text(bar.variation_label_x, bar.variation_text_y, label, theme::text(), s);
        layout.items.push(text.skinned(Skin::Card));
        let value = pattern.macros.get(m);
        let spec = Spec::knob(0.0, MACRO_MAX, 1.0, MACRO_NEUTRAL).styled(Style::Slider);
        let kind = Kind::Value { spec, value, label: None, text: num::text(value), lfo: false };
        layout.items.push(Item::new(Some(Id::Macro(m)), bar.variation, kind));
        layout.items.push(Item::new(Some(Id::AutoAll), bar.evolve, Kind::Led { on: self.is_pattern_auto() }));
        let x = view::led_label_x(bar.evolve, s);
        let text = Item::text(x, bar.text_y, view::EVOLVE_LABEL, theme::text(), s);
        layout.items.push(text.skinned(Skin::Card));
    }
}
