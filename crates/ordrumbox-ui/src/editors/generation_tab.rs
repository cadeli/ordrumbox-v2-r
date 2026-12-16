//! The track editor's generation tab as rows: its simple part (a style and
//! the compose sliders) and its advanced one (the generator's settings).

use super::tables::{
    FX_DEFS, GENERATION_COMPOSE, GENERATION_ENGINE, GENERATION_GROOVY, GENERATION_MANUAL, GenerationRow, Prop, prop,
    switch_label, track_select_options,
};
use super::values::{EditorState, flag, index_of, moved_value, number, text_of};
use super::{Choice, ComposeView};
use crate::control::Format;
use crate::font;
use crate::panel::{GenerationTab, Id, Item, Kind, Rect};
use crate::scale::Scale;
use crate::theme;
use crate::track_state::TrackState;
use ordrumbox_core::drum_taxonomy::{InstrumentFamily, instrument_family};
use ordrumbox_core::{Track, num};
use ordrumbox_logic::generate;

use super::layout::{Rows, TEXT_LINE, default_of, value_spec};
use super::tabs::fx_strip_bottom;

/// The generation tab of a track (`moved`: values a song lane gives its sliders while it plays).
pub(super) fn generation_tab(
    rows: &mut Rows,
    (track, moved): (&Track, &[(&'static str, f64)]),
    compose: Option<&ComposeView>,
    state: &EditorState,
) {
    rows.group("GENERATE", |rows| simple_generation(rows, (track, moved), compose, state));
    rows.group("ADVANCED", |rows| {
        let s = rows.scale;
        // Everything else, folded.
        let r = rows.row();
        let label = format!("Advanced {}", if state.generation_advanced { font::UNFOLDED } else { font::NEXT });
        let button = Kind::Button { label, on: state.generation_advanced };
        rows.items.push(Item::new(
            Some(Id::GenerationAdvanced),
            Rect::new(r.x, r.y + 2 * s, 120 * s, r.h - 4 * s),
            button,
        ));
        if state.generation_advanced {
            advanced_generation(rows, (track, moved), compose, state);
        }
    });
}

/// The Generate tab's simple view: the track's state (Evolve, Lock), a new
/// line, a few settings.
fn simple_generation(
    rows: &mut Rows,
    (track, moved): (&Track, &[(&'static str, f64)]),
    compose: Option<&ComposeView>,
    state: &EditorState,
) {
    let s = rows.scale;
    simple_head(rows, track, state);
    let melodic = instrument_family(&track.name).is_melodic();
    // The part above Advanced takes the compose view's height whatever the
    // track: Advanced stays put when the sound changes.
    let simple_bottom = simple_part_bottom(rows.y, s);
    match compose {
        Some(view) => {
            rows.text(&format!("{} / {}  (* = style)", view.style, view.shown.part), theme::muted());
            for p in GENERATION_COMPOSE.iter().filter(|p| SIMPLE_COMPOSE.contains(&p.key)) {
                compose_slider(rows, track, view, p, state);
            }
        }
        None if melodic => {
            variant_select(rows, track, state);
            generation_slider(rows, (track, moved), &GENERATION_DENSITY, state);
        }
        None => rows.text("no part for this track in the pattern's style", theme::muted()),
    }
    rows.y = rows.y.max(simple_bottom);
}

/// The head of the Generate tab's simple view: the track's state (Evolve,
/// Lock) and a new line. The height kept for the tab lays it out too.
fn simple_head(rows: &mut Rows, track: &Track, state: &EditorState) {
    // Evolve and Lock exclude each other: a locked track shows Evolve off.
    let track_state = TrackState::of(track);
    generation_toggle(rows, "autoMode", track_state == TrackState::Auto, state);
    generation_toggle(rows, "composeLock", track_state == TrackState::Locked, state);
    let r = rows.row();
    rows.label(r, "New line", None, false);
    let button = Kind::Button { label: font::REGENERATE.into(), on: false };
    rows.items.push(Item::new(Some(Id::Regenerate), rows.field(r, 36 * rows.scale), button));
}

/// A yes/no setting `key` of the generation tab, shown as `label`.
fn generation_toggle(rows: &mut Rows, key: &'static str, on: bool, state: &EditorState) {
    let r = rows.row();
    rows.label(r, switch_label(key).unwrap_or(key), Some(key), state.selected_prop == Some(key));
    rows.items.push(Item::new(Some(Id::Toggle(key)), rows.field(r, 36 * rows.scale), Kind::Toggle { on }));
}

/// The unfolded Advanced part of the generation tab: its tabs (Groovy and
/// Engine, or Manual; Compose) and the settings of the one shown.
fn advanced_generation(
    rows: &mut Rows,
    (track, moved): (&Track, &[(&'static str, f64)]),
    compose: Option<&ComposeView>,
    state: &EditorState,
) {
    let compose_tab = compose.is_some() && state.generation_tab == GenerationTab::Compose;
    // Three slots whatever shows: Compose stays put when Auto turns Engine off.
    let tabs = if track.auto_mode {
        [
            Some((
                Id::GenerationTab(GenerationTab::Groovy),
                None,
                "Groovy",
                !compose_tab && state.generation_tab == GenerationTab::Groovy,
                false,
            )),
            Some((
                Id::GenerationTab(GenerationTab::Engine),
                None,
                "Engine",
                !compose_tab && state.generation_tab == GenerationTab::Engine,
                false,
            )),
            None,
        ]
    } else {
        [Some((Id::GenerationTab(GenerationTab::Groovy), None, "Manual", !compose_tab, false)), None, None]
    };
    let [first, second, _] = tabs;
    let compose_slot =
        compose.map(|_| (Id::GenerationTab(GenerationTab::Compose), None, "Compose", compose_tab, false));
    rows.tabs(&[first, second, compose_slot]);
    if compose_tab && let Some(view) = compose {
        for p in &GENERATION_COMPOSE {
            compose_slider(rows, track, view, p, state);
        }
        return;
    }
    if !track.auto_mode {
        for p in &GENERATION_MANUAL {
            generation_slider(rows, (track, moved), p, state);
        }
        return;
    }
    for row in if state.generation_tab == GenerationTab::Groovy { &GENERATION_GROOVY } else { &GENERATION_ENGINE } {
        match row {
            // A drum line comes from its style (Compose); a melodic one has them above.
            GenerationRow::Select("autoVariant", _) | GenerationRow::Slider(Prop { key: "autoDensity", .. }) => {}
            GenerationRow::Slider(p) => generation_slider(rows, (track, moved), p, state),
            GenerationRow::Toggle(key, _) => generation_toggle(rows, key, flag(track, key), state),
            GenerationRow::Select(key, label) => {
                let values = track_select_options(key).0;
                let selected = index_of(&values, &text_of(track, key));
                let choice = Choice { values, labels: Vec::new(), selected };
                rows.select_row(label, (Some(key), state.selected_prop == Some(key)), (key, 120, choice.kind()));
            }
        }
    }
}

/// The y under the Generate tab's simple part (from `top`): its tallest, a style's
/// line and its compose sliders.
pub(super) fn simple_part_bottom(top: i32, scale: Scale) -> i32 {
    let mut rows = Rows { x: 0, w: 0, y: top, scale, items: Vec::new() };
    rows.y += TEXT_LINE * scale;
    for _ in SIMPLE_COMPOSE {
        rows.row();
    }
    rows.y
}

/// The rows of the Generate tab's tallest sub-tab.
pub(super) const GENERATION_ROWS: usize =
    max_len(&[GENERATION_GROOVY.len(), GENERATION_ENGINE.len(), GENERATION_COMPOSE.len(), GENERATION_MANUAL.len()]);

/// The longest of `lens` (0 for none), in a `const`.
const fn max_len(lens: &[usize]) -> usize {
    let mut max = 0;
    let mut i = 0;
    while i < lens.len() {
        if lens[i] > max {
            max = lens[i];
        }
        i += 1;
    }
    max
}

/// The y under the Gen tab's Advanced settings or the FX tab's strips,
/// whichever is lower (from `top`, under the main tabs); with the Sound
/// tab's, where the note editor starts whatever the tab, so it never moves.
pub(super) fn tallest_tab_bottom(top: i32, scale: Scale) -> i32 {
    let mut rows = Rows { x: 0, w: 0, y: top, scale, items: Vec::new() };
    // The Generate tab: the simple card (its head, laid out as it is drawn, then the part), then Advanced.
    rows.group("", |rows| {
        simple_head(rows, &Track::default(), &EditorState::default());
        rows.y = simple_part_bottom(rows.y, scale);
    });
    rows.group("", |rows| {
        rows.row(); // Advanced
        rows.tabs(&[]);
        for _ in 0..GENERATION_ROWS {
            rows.row();
        }
    });
    let fx_bottom = FX_DEFS.iter().fold(top, |y, fx| fx_strip_bottom(y, fx, scale));
    rows.y.max(fx_bottom)
}

/// The compose settings of the simple view.
pub(super) const SIMPLE_COMPOSE: [&str; 3] = ["composeHitsPerMeasure", "composeComplexity", "composeVariation"];

/// A melodic track's density (the simple view).
pub(super) const GENERATION_DENSITY: Prop = prop("autoDensity", "Density", -1.0, 1.0, 0.01, Format::Density);

/// A slider of generator setting `p`, at the value the generator moved it
/// to when it did, else the track's (or the amount used while unset).
pub(super) fn generation_slider(
    rows: &mut Rows,
    (track, moved): (&Track, &[(&'static str, f64)]),
    p: &Prop,
    state: &EditorState,
) {
    let shown = moved_value(moved, p.key);
    let is_moved = shown.is_some();
    let value = match (shown, p.key) {
        (Some(value), _) => value,
        // Unset until the generator picks them: the amounts used meanwhile.
        (None, "autoHitVariation") => track.auto_hit_amount(),
        (None, "autoNoteVariation") => track.auto_note_amount(),
        (None, key) => number(track, key),
    };
    let spec = value_spec(p, default_of(p.key, p.min), false);
    let r = rows.row();
    if state.selected_prop == Some(p.key) {
        rows.highlight(r);
    }
    let text = p.format.value(value, "");
    let kind = Kind::Value { spec, value, label: Some(p.label.to_owned()), text, lfo: is_moved };
    rows.items.push(Item::new(Some(Id::Generation(p.key)), r, kind));
}

/// The variant a melodic track plays (`""`: its style's).
pub(super) fn variant_select(rows: &mut Rows, track: &Track, state: &EditorState) {
    let key = "autoVariant";
    let values = variant_options(track);
    let selected = index_of(&values, &text_of(track, key));
    let choice = Choice { values, labels: Vec::new(), selected };
    rows.select_row(
        switch_label(key).unwrap_or(key),
        (Some(key), state.selected_prop == Some(key)),
        (key, 120, choice.kind()),
    );
}

/// The variants a melodic track can play (`""`: its style's).
pub(super) fn variant_options(track: &Track) -> Vec<String> {
    let kind = if instrument_family(&track.name) == InstrumentFamily::Bass { "bass" } else { "melody" };
    std::iter::once(String::new()).chain(generate::variant_names(kind).into_iter().map(str::to_owned)).collect()
}

/// A setting of `settings` by its key, if it is one.
pub(super) fn compose_value(key: &str, settings: &ordrumbox_logic::compose::Settings) -> Option<f64> {
    Some(match key {
        "composeHitsPerMeasure" => settings.hits_per_measure,
        "composeComplexity" => settings.complexity,
        "composeSyncopation" => settings.syncopation,
        "composeCoupling" => settings.coupling,
        "composeVariation" => settings.variation,
        "composeStyleWeight" => settings.style_weight,
        _ => return None,
    })
}

/// One compose slider: the track's value, else the style's (its text ends
/// in `*`; a double-click gives a value back to the style); `a→b` when the
/// pattern's macros make it play `b`; the hits show the most a measure holds
/// when asked for more.
pub(super) fn compose_slider(rows: &mut Rows, track: &Track, view: &ComposeView, p: &Prop, state: &EditorState) {
    let own_key = matches!(p.key, "composeStyleWeight" | "composeSeed");
    let own = track.field(p.key).and_then(|v| v.as_f64());
    let style_value = compose_value(p.key, &view.shown.base);
    let value = match (own_key, own.or(style_value)) {
        (false, Some(value)) => value,
        _ => number(track, p.key),
    };
    let mut text = p.format.value(value, "");
    if !own_key {
        if let Some(used) = compose_value(p.key, &view.shown.used) {
            let used = if p.key == "composeHitsPerMeasure" { used.min(view.shown.open_hits as f64) } else { used };
            if (used - value).abs() >= 0.5 {
                text = format!("{text}{}{}", font::PLAYS_AS, num::text(used.round()));
            }
        }
        if own.is_none() {
            text.push('*');
        }
    }
    let r = rows.row();
    if state.selected_prop == Some(p.key) {
        rows.highlight(r);
    }
    let spec = value_spec(p, default_of(p.key, p.min), false);
    let spec = if own_key { spec } else { spec.unset_by_default() };
    let kind = Kind::Value { spec, value, label: Some(p.label.to_owned()), text, lfo: false };
    rows.items.push(Item::new(Some(Id::Compose(p.key)), r, kind));
}
