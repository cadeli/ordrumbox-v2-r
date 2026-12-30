//! The widgets of the editors (track editor, note editor, kit editor, the
//! grid's volume sliders, the song panel's column): a flat list of [`Item`]s, each with its place, an
//! [`Id`] when it reacts to the mouse or the keyboard, and what it shows.
//! The list is rebuilt from the state at every frame; drawing and
//! finding what is under the mouse both use it. The open drop-down list and the number entry
//! are drawn over everything.

use crate::canvas::{Canvas, char_width, fit, text_width};
use crate::control::{Spec, Style};
use crate::font;
use crate::rect::Rect;
use crate::sample_overlay::Overlay;
use crate::scale::Scale;
use crate::theme;
use crate::theme::Rgb;

/// A text field's caret.
const CARET: Rgb = theme::FOCUS;
/// A lit switch: ON, a wave's screen.
pub const ON: Rgb = theme::LIVE;
/// A button or a segment that is on.
const ACTIVE: Rgb = theme::VALUE;
/// The frame round the active tab, view or mode.
const NAV_FRAME: Rgb = theme::ACCENT;
const TITLE: Rgb = theme::ACCENT;
const LFO: Rgb = theme::CHANCE;
const ENVELOPE: Rgb = theme::LIVE;

/// The row of a list under `y`, rows `row_height` high from `top`; `None`
/// above the list (a division alone would put the pixels just above in row 0).
pub fn row_at(y: i32, top: i32, row_height: i32) -> Option<usize> {
    if y < top || row_height <= 0 {
        return None;
    }
    usize::try_from((y - top) / row_height).ok()
}

/// The step whose cell holds `x`, `step_x` giving the left edge of each, cut to
/// a whole pixel: `at`, where `x` falls among cells not cut, or the next one,
/// whose first pixel it may be.
pub fn step_under(x: i32, at: i64, step_x: impl Fn(i64) -> i32) -> i64 {
    if x >= step_x(at + 1) { at + 1 } else { at }
}

/// The first index after `from`, wrapping round the `count` of a list, that
/// satisfies `matches` (a typed letter jumps to the next name that starts with it).
pub fn next_matching(count: usize, from: usize, matches: impl Fn(usize) -> bool) -> Option<usize> {
    (1..=count).map(|k| (from + k) % count).find(|&i| matches(i))
}

/// How a Perform trigger's button is lit, from the dimmest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TriggerLight {
    /// Neither armed nor playing.
    #[default]
    Off,
    /// Waiting for its beat or for the next loop, or its loop plays outside
    /// the move's span (a fill before its last beat).
    Armed,
    /// Its move is heard now.
    Heard,
}

/// What a widget shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// A knob or a slider (by its spec); `text` is its value as shown. A
    /// tall knob shows its label under it, a row knob none.
    Value {
        spec: Spec,
        value: f64,
        label: Option<String>,
        text: String,
        lfo: bool,
    },
    /// A drop-down list: its options (values and labels) and the one shown.
    Select {
        values: Vec<String>,
        labels: Vec<String>,
        selected: usize,
    },
    /// A two-state button: its two options side by side, the selected one
    /// lit; a click picks the half under it.
    TwoState {
        values: [String; 2],
        labels: [String; 2],
        selected: usize,
    },
    /// A one-line display of a choice (the synth cartridge's screen): it
    /// opens its list as a [`Kind::Select`] does; dimmed when `lit` is off.
    Screen {
        values: Vec<String>,
        labels: Vec<String>,
        selected: usize,
        lit: bool,
    },
    /// A choice on a screen with ▲ and ▼ beside it, which step through it;
    /// a click on the screen opens its list. `curve` (values from -1 to 1
    /// across) is drawn on the screen in place of the label when it has any.
    Spin {
        values: Vec<String>,
        labels: Vec<String>,
        selected: usize,
        curve: Vec<f64>,
    },
    /// An ON/OFF button.
    Toggle {
        on: bool,
    },
    Led {
        on: bool,
    },
    Tab {
        label: String,
        active: bool,
    },
    /// A tab of the track editor's main tab bar: a filled block, the active
    /// one lit, over a line that runs under the whole bar.
    MainTab {
        label: String,
        active: bool,
    },
    Button {
        label: String,
        on: bool,
    },
    /// A view or mode button of the header: where the user is, not a switch.
    /// The active one has the selected ground and an accent frame round it.
    Nav {
        label: String,
        active: bool,
    },
    /// A Perform trigger's button (FILL, DROP...): hollow in the armed colour
    /// while armed or its loop plays, filled in green while its move is heard.
    Trigger {
        label: String,
        /// Its own in the cartoon look, while it waits for nothing.
        color: Rgb,
        light: TriggerLight,
    },
    /// The transport's button: PLAY, or STOP while `playing`, in a colour
    /// of its own (green) apart from the other buttons.
    Transport {
        playing: bool,
    },
    /// A control greyed out: shown, not used (a slap's echo feedback), in
    /// the style of the control it stands for (a knob or a fader).
    Disabled {
        label: String,
        style: Style,
    },
    Text {
        text: String,
        color: Rgb,
    },
    /// A sample's waveform (peaks 0–1) and how it plays over it.
    Envelope {
        points: Vec<f64>,
        overlay: Option<Overlay>,
    },
    /// A highlighted row background (the selected setting).
    Highlight,
    /// A panel's background (the track editor's column, under its cards).
    Panel,
    /// A card: a raised block with a border that groups one editor (the
    /// track's, the note's) apart from its neighbour.
    Card,
    /// A cartridge: a framed group of a card's controls (an effect, an LFO,
    /// the synth), darker when it is off.
    Cartridge {
        on: bool,
    },
    /// A place that its view paints, under the items: it takes the focus and the clicks.
    Drawn,
    /// A small square over a control's corner: a state of the control (taken
    /// back from its automation lane), in `color`.
    Mark {
        color: Rgb,
    },
    /// The range an LFO moves the control under it over, along `path`, from
    /// a fraction of its travel to another.
    Swing {
        path: SwingPath,
        from: f64,
        to: f64,
    },
    /// The tag of a control an LFO moves.
    LfoTag,
    /// An LFO's curve (heights 0–1 across), dimmed when it is off, and
    /// its playhead, how far across it is now.
    Curve {
        points: Vec<f64>,
        playhead: Option<f64>,
        lit: bool,
    },
    /// What is under it greyed out: shown, not used.
    Veil,
    /// The ground of a popup.
    Popup,
    /// A number to type: the value until a key is typed, highlighted, then
    /// what is typed with its caret.
    Field {
        text: String,
        is_typed: bool,
    },
}

/// The transport button's label: PLAY, or STOP while playing.
#[must_use]
pub const fn transport_label(playing: bool) -> &'static str {
    if playing { "STOP" } else { "PLAY" }
}

impl Kind {
    /// A [`Kind::Value`] named `label`, at `value` shown as `text`; `lfo`
    /// when an LFO moves it.
    #[must_use]
    pub fn labelled_value(spec: Spec, value: f64, label: &str, text: String, lfo: bool) -> Self {
        Self::Value { spec, value, label: Some(label.to_owned()), text, lfo }
    }

    /// A button named `label`, greyed out unless `is_on_offer`.
    #[must_use]
    pub fn button_on_offer(label: impl Into<String>, is_on_offer: bool) -> Self {
        let label = label.into();
        if is_on_offer { Self::Button { label, on: false } } else { Self::Disabled { label, style: Style::Stepper } }
    }

    /// A choice as a [`Kind::Spin`] showing its label.
    #[must_use]
    pub fn spin(values: Vec<String>, labels: Vec<String>, selected: usize) -> Self {
        Self::Spin { values, labels, selected, curve: Vec::new() }
    }

    /// A choice of two options as a [`Kind::TwoState`]; any other count of
    /// options as a [`Kind::Select`].
    #[must_use]
    pub fn two_state(values: Vec<String>, labels: Vec<String>, selected: usize) -> Self {
        match (<[String; 2]>::try_from(values), <[String; 2]>::try_from(labels)) {
            (Ok(values), Ok(labels)) => Self::TwoState { values, labels, selected },
            (values, labels) => Self::Select {
                values: values.map_or_else(|v| v, Vec::from),
                labels: labels.map_or_else(|l| l, Vec::from),
                selected,
            },
        }
    }
}

/// How an item is drawn: in the app's flat look, or in the synth editor's
/// hardware panel (`panel/hardware.rs`), on one of its cards or on the
/// metal around them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Skin {
    #[default]
    Flat,
    Card,
    Metal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: Option<Id>,
    pub rect: Rect,
    pub kind: Kind,
    pub skin: Skin,
}

impl Item {
    pub fn new(id: Option<Id>, rect: Rect, kind: Kind) -> Self {
        Self { id, rect, kind, skin: Skin::Flat }
    }

    pub fn text(x: i32, y: i32, text: impl Into<String>, color: Rgb, scale: Scale) -> Self {
        let text = text.into();
        let rect = Rect::new(x, y, text_width(&text, scale), font::SIZE * scale);
        Self::new(None, rect, Kind::Text { text, color })
    }

    /// The item drawn in `skin`.
    #[must_use]
    pub fn skinned(self, skin: Skin) -> Self {
        Self { skin, ..self }
    }

    /// The item in the look of the hardware cards; a text keeps its own
    /// colour. (A mark or a highlight draws the same in either look.)
    #[must_use]
    pub fn on_card(self) -> Self {
        if matches!(self.kind, Kind::Text { .. }) { self } else { self.skinned(Skin::Card) }
    }

    /// The item on a card in the cartoon look, as it is in the others.
    #[must_use]
    pub fn in_look(self) -> Self {
        if theme::look() == theme::Look::Cartoon { self.on_card() } else { self }
    }

    /// Where the waveform of a [`Kind::Envelope`] is drawn: inside its screen
    /// in the hardware look, over the whole item in the flat one.
    #[must_use]
    pub(crate) fn wave_rect(&self, scale: Scale) -> Rect {
        match self.skin {
            Skin::Flat => self.rect,
            Skin::Card | Skin::Metal => hardware::screen_inside(self.rect, scale),
        }
    }

    /// Takes the keyboard focus (Tab cycles through these).
    pub fn focusable(&self) -> bool {
        self.id.is_some()
            && !matches!(
                self.kind,
                Kind::Text { .. }
                    | Kind::Disabled { .. }
                    | Kind::Envelope { .. }
                    | Kind::Highlight
                    | Kind::Panel
                    | Kind::Card
                    | Kind::Cartridge { .. }
                    | Kind::Mark { .. }
                    | Kind::Swing { .. }
                    | Kind::LfoTag
                    | Kind::Curve { .. }
                    | Kind::Popup
                    | Kind::Veil
                    | Kind::Field { .. }
            )
            && !matches!(self.id, Some(Id::Row(_)))
    }
}

/// The topmost item with an id under `(x, y)`.
pub fn item_at(items: &[Item], x: i32, y: i32) -> Option<&Item> {
    items.iter().rev().find(|i| i.id.is_some() && i.rect.contains(x, y))
}

pub fn find(items: &[Item], id: Id) -> Option<&Item> {
    items.iter().find(|i| i.id == Some(id))
}

/// The focusable item `delta` places from `from` (wrapping).
pub fn next_focus(items: &[Item], from: Option<Id>, delta: isize) -> Option<Id> {
    let ids: Vec<Id> = items.iter().filter(|i| i.focusable()).filter_map(|i| i.id).collect();
    if ids.is_empty() {
        return None;
    }
    let n = ids.len() as isize;
    let at = from.and_then(|f| ids.iter().position(|&i| i == f)).map_or(if delta > 0 { -1 } else { n }, |p| p as isize);
    Some(ids[(at + delta).rem_euclid(n) as usize])
}

// ─── Geometry shared by drawing and the mouse ────────────────────────────────

/// Width of a slider row's label.
pub fn label_width(scale: Scale) -> i32 {
    88 * scale
}

/// Width of a slider row's value text.
fn value_width(scale: Scale) -> i32 {
    64 * scale
}

/// The bar of a slider item (with a label, with a value text): left edge and width.
pub fn slider_bar(rect: Rect, labelled: bool, valued: bool, scale: Scale) -> (i32, i32) {
    let left = rect.x + if labelled { label_width(scale) } else { 0 } + 4 * scale;
    let right = rect.right() - if valued { value_width(scale) + 6 * scale } else { 2 * scale };
    (left, (right - left).max(8 * scale))
}

/// The groove of a fader item: its top and its height, over the value text
/// at the item's foot.
pub fn fader_bar(rect: Rect, scale: Scale) -> (i32, i32) {
    let top = rect.y + 6 * scale;
    (top, (rect.bottom() - 18 * scale - top).max(8 * scale))
}

/// The two halves of a [`Kind::TwoState`] button.
#[must_use]
pub fn two_state_halves(rect: Rect) -> [Rect; 2] {
    let left = rect.w / 2;
    [Rect::new(rect.x, rect.y, left, rect.h), Rect::new(rect.x + left, rect.y, rect.w - left, rect.h)]
}

/// Which half of a [`Kind::TwoState`] button `x` is over.
#[must_use]
pub fn two_state_half_at(rect: Rect, x: i32) -> usize {
    usize::from(x >= two_state_halves(rect)[1].x)
}

/// The parts of a stepper item (with a label): its minus button, its value,
/// its plus button. Square buttons the row's height around a value as wide
/// as a slider's; the same width whatever the value.
pub fn stepper_parts(rect: Rect, labelled: bool, scale: Scale) -> [Rect; 3] {
    let left = rect.x + if labelled { label_width(scale) } else { 0 } + 4 * scale;
    let button = rect.h;
    let value = Rect::new(left + button, rect.y, value_width(scale), rect.h);
    [Rect::new(left, rect.y, button, rect.h), value, Rect::new(value.right(), rect.y, button, rect.h)]
}

/// The height of a spin's screen (at scale 1).
pub const SPIN_SCREEN_H: i32 = 20;
/// The width of a spin's ▲ and ▼ (at scale 1).
const SPIN_ARROW_W: i32 = 12;

/// The width of a [`Kind::Spin`] whose screen holds `chars` characters,
/// its ▲ and ▼ included.
#[must_use]
pub fn spin_width(chars: i32, scale: Scale) -> i32 {
    chars * char_width(scale) + 8 * scale + SPIN_ARROW_W * scale
}

/// The parts of a [`Kind::Spin`]: its ▼, its screen, its ▲. The screen at
/// the left of `rect` (at most [`SPIN_SCREEN_H`] high), the ▲ over the ▼
/// on its right.
#[must_use]
pub fn spin_parts(rect: Rect, scale: Scale) -> [Rect; 3] {
    let (arrow_w, screen_h) = (SPIN_ARROW_W * scale, rect.h.min(SPIN_SCREEN_H * scale));
    let screen = Rect::new(rect.x, rect.y, (rect.w - arrow_w).max(0), screen_h);
    let x = screen.right();
    let half = screen_h / 2;
    [Rect::new(x, rect.y + half, arrow_w, screen_h - half), screen, Rect::new(x, rect.y, arrow_w, half)]
}

/// Diameter of a knob in a row of knobs (at scale 1).
pub const KNOB_SIZE: i32 = 26;

/// Where a knob's travel starts, and how far it turns, in degrees (0: right, clockwise).
const KNOB_START: f64 = 135.0;
const KNOB_SWEEP: f64 = 270.0;
/// The height of an item from which its knob is a tall one (at scale 1).
const TALL_KNOB_H: i32 = 40;

/// Whether the knob of an item in `rect` is a tall one, its name and value
/// under it; else a row's, its value beside it.
fn is_tall(rect: Rect, scale: Scale) -> bool {
    rect.h >= TALL_KNOB_H * scale
}

/// Diameter of the knob of an item in `rect`.
fn knob_size(rect: Rect, scale: Scale) -> i32 {
    if is_tall(rect, scale) { KNOB_SIZE * scale } else { (rect.h - 2 * scale).max(8 * scale) }
}

/// The first row of a window `shown` rows high, now from `first`, moved
/// the least that brings row `at` in sight.
#[must_use]
pub fn in_sight(first: usize, at: usize, shown: usize) -> usize {
    first.min(at).max((at + 1).saturating_sub(shown.max(1)))
}

/// Rectangle outline, `t` wide, inside `r`.
pub fn stroke(canvas: &mut Canvas, r: Rect, t: i32, color: Rgb) {
    canvas.fill_rect(r.x, r.y, r.w, t, color);
    canvas.fill_rect(r.x, r.bottom() - t, r.w, t, color);
    canvas.fill_rect(r.x, r.y, t, r.h, color);
    canvas.fill_rect(r.right() - t, r.y, t, r.h, color);
}

/// `r` filled in `color`, its corners rounded by `radius`.
pub(crate) fn fill_rounded(canvas: &mut Canvas, r: Rect, color: Rgb, radius: i32) {
    canvas.fill_rounded_gradient(r.x, r.y, r.w, r.h, (color, color), radius);
}

/// `r` filled in `edge`, its corners rounded to `radius`, and inside it the
/// rectangle `t` pixels in filled in `fill`, its corners rounded to `inner_radius`:
/// a frame of `edge` round `fill`.
pub(crate) fn fill_framed(
    canvas: &mut Canvas,
    (r, edge, radius): (Rect, Rgb, i32),
    t: i32,
    (fill, inner_radius): (Rgb, i32),
) {
    canvas.fill_rounded_framed((r, edge, radius), (r.inset(t), fill, inner_radius));
}

mod cartoon;
mod controls;
mod draw;
pub(crate) mod dropdown;
mod entry;
pub(crate) mod hardware;
mod id;
mod lfo;
pub(crate) mod scroll_thumb;
mod shapes;
mod tabs;
pub use cartoon::{draw_bubble, draw_speech};
pub use controls::{BreedControl, JamControl, LfoControl, MapControl, OrbitControl, StageFace, SynthButton};
pub use draw::draw;
pub use dropdown::{Choices, Dropdown, MENU_MARK, group_line};
pub use entry::{Entry, Field, draw_field};
pub use id::{ChordControl, Id, LfoParam, Step};
pub use lfo::{SwingPath, TAG, draw_lfo_tag, knob_tag_rect};
#[cfg(test)]
pub use shapes::is_whole;
pub use shapes::{draw_label_in, draw_popup_frame};
pub use tabs::{EditorTab, GenerationTab, ViewButton};

#[cfg(test)]
mod tests {
    use super::dropdown::LIST_ROWS;
    use super::*;
    use crate::menu_action::{LoopAction, LoopTarget};

    #[test]
    fn a_step_wraps_round_the_list() {
        assert_eq!(Step::Next.target_index(0, 3), Some(1));
        assert_eq!(Step::Next.target_index(2, 3), Some(0));
        assert_eq!(Step::Previous.target_index(0, 3), Some(2));
        assert_eq!(Step::Previous.target_index(2, 3), Some(1));
        assert_eq!(Step::Previous.target_index(9, 3), Some(1));
        assert_eq!(Step::Next.target_index(0, 1), Some(0));
        assert_eq!(Step::Next.target_index(0, 0), None);
    }

    #[test]
    fn a_held_step_stops_at_the_ends() {
        assert_eq!(Step::Next.held_index(2, 3), Some(2));
        assert_eq!(Step::Previous.held_index(0, 3), Some(0));
        assert_eq!(Step::Next.held_index(0, 3), Some(1));
        assert_eq!(Step::Previous.held_index(9, 3), Some(1));
        assert_eq!(Step::Next.held_index(0, 0), None);
    }

    #[test]
    fn rows_start_at_the_top() {
        assert_eq!(row_at(9, 10, 16), None);
        assert_eq!(row_at(10, 10, 16), Some(0));
        assert_eq!(row_at(26, 10, 16), Some(1));
    }

    #[test]
    fn bringing_a_row_in_sight_moves_as_little_as_it_can() {
        assert_eq!(in_sight(0, 2, 3), 0);
        assert_eq!(in_sight(0, 5, 3), 3);
        assert_eq!(in_sight(4, 1, 3), 1);
    }

    #[test]
    fn focus_cycles_over_focusable_items() {
        let r = Rect::new(0, 0, 10, 10);
        let items = vec![
            Item::new(Some(Id::Tab(EditorTab::Fx)), r, Kind::Tab { label: "FX".into(), active: true }),
            Item::new(None, r, Kind::Card),
            Item::new(Some(Id::Row("x")), r, Kind::Highlight),
            Item::new(Some(Id::Toggle("mono")), r, Kind::Toggle { on: false }),
        ];
        assert_eq!(next_focus(&items, None, 1), Some(Id::Tab(EditorTab::Fx)));
        assert_eq!(next_focus(&items, Some(Id::Tab(EditorTab::Fx)), 1), Some(Id::Toggle("mono")));
        assert_eq!(next_focus(&items, Some(Id::Tab(EditorTab::Fx)), -1), Some(Id::Toggle("mono")));
        assert_eq!(item_at(&items, 5, 5).and_then(|i| i.id), Some(Id::Toggle("mono")));
    }

    #[test]
    fn dropdown_scrolls_and_finds_options() {
        let labels: Vec<String> = (0..40).map(|i| format!("item{i}")).collect();
        let mut d = Dropdown::new(Id::Sample, Rect::new(10, 10, 100, 12), labels.clone(), labels, 30);
        assert!(d.first() <= 30 && 30 < d.first() + LIST_ROWS);
        d.step(100);
        assert_eq!(d.at(), 39);
        d.scroll(-100);
        assert_eq!(d.first(), 0);
        assert_eq!(d.at(), LIST_ROWS - 1);
        let r = d.rect(800, 600, Scale::ONE);
        assert_eq!(d.option_at(800, 600, Scale::ONE, r.x + 5, r.y + 2 + 12 * 3 + 1), Some(3));
        // A menu: its title row takes no click.
        let lines =
            [LoopAction::Toggle(LoopTarget::Song), LoopAction::Clear(LoopTarget::Song)].map(|a| (a, format!("{a:?}")));
        let m = Dropdown::menu(Id::SongMenu, 10, 10, "title".into(), lines);
        let r = m.rect(800, 600, Scale::ONE);
        assert_eq!(m.option_at(800, 600, Scale::ONE, r.x + 5, r.y + 3), None);
        assert_eq!(m.option_at(800, 600, Scale::ONE, r.x + 5, r.y + 2 + 12 + 1), Some(0));
        assert_eq!(m.option_at(800, 600, Scale::ONE, r.x + 5, r.y + 2 + 24 + 1), Some(1));
    }

    #[test]
    fn a_long_list_has_a_bar_whose_thumb_scrolls_it() {
        let labels: Vec<String> = (0..40).map(|i| format!("item{i}")).collect();
        let mut d = Dropdown::new(Id::PatternList, Rect::new(10, 10, 100, 12), labels.clone(), labels, 0);
        let bar = d.scroll_bar(800, 600, Scale::ONE).expect("40 options: a bar");
        assert_eq!(bar.w, 8);
        let r = d.rect(800, 600, Scale::ONE);
        assert_eq!(bar.right(), r.right() - 1, "at the right of the rows");
        assert_eq!(d.option_at(800, 600, Scale::ONE, bar.x + 2, bar.y + 30), None, "the bar picks no option");
        assert!(d.bar_to((800, 600, Scale::ONE), bar.bottom()));
        assert_eq!(d.first(), 40 - LIST_ROWS, "the thumb at the bottom: the last options");
        assert!((d.first()..d.first() + LIST_ROWS).contains(&d.at()), "the highlight kept in view");
        let (start, len) = d.thumb(bar, Scale::ONE);
        assert_eq!(start + len, bar.bottom());
        let short = Dropdown::new(Id::KitList, Rect::new(10, 10, 100, 12), vec!["x".into(); 3], vec!["x".into(); 3], 0);
        assert_eq!(short.scroll_bar(800, 600, Scale::ONE), None);
    }

    #[test]
    fn draws_every_kind() {
        let mut pixels = vec![0; 400 * 300];
        let mut canvas = Canvas::new(&mut pixels, 400, 300);
        let spec = Spec::knob(0.0, 1.0, 0.01, 0.0);
        let items = vec![
            Item::new(
                Some(Id::KnobBar("volume")),
                Rect::new(0, 0, 60, 50),
                Kind::Value { spec, value: 0.5, label: Some("Vol".into()), text: "50 %".into(), lfo: false },
            ),
            Item::new(
                Some(Id::Fx("reverbMix")),
                Rect::new(0, 60, 160, 16),
                Kind::Value { spec, value: 0.2, label: None, text: "0.2".into(), lfo: true },
            ),
            Item::new(
                Some(Id::Generation("hitVariation")),
                Rect::new(0, 80, 300, 16),
                Kind::Value {
                    spec: Spec::slider(0.0, 100.0, 1.0, 0.0),
                    value: 30.0,
                    label: Some("Hit Variation".into()),
                    text: "30".into(),
                    lfo: false,
                },
            ),
            Item::new(
                Some(Id::Sample),
                Rect::new(0, 100, 120, 12),
                Kind::Select { values: vec!["a".into()], labels: vec!["a".into()], selected: 0 },
            ),
            Item::new(
                Some(Id::Synth),
                Rect::new(130, 100, 120, 12),
                Kind::Screen { values: vec!["bass".into()], labels: vec!["bass".into()], selected: 0, lit: true },
            ),
            Item::new(None, Rect::new(0, 120, 300, 40), Kind::Envelope { points: vec![0.0, 1.0], overlay: None }),
        ];
        draw(&mut canvas, &items, Some(Id::Sample), Scale::ONE);
        // The same in the hardware look, with the kinds only the track editor's rows have.
        let rows = [
            Kind::Cartridge { on: false },
            Kind::Value {
                spec: Spec::stepper(1.0, 8.0, 1.0, 4.0),
                value: 8.0,
                label: Some("Steps".into()),
                text: "8".into(),
                lfo: false,
            },
            Kind::TwoState { values: ["12".into(), "24".into()], labels: ["12".into(), "24".into()], selected: 1 },
            Kind::MainTab { label: "FX".into(), active: true },
            Kind::Tab { label: "Engine".into(), active: false },
        ];
        let rows = (0..).zip(rows).map(|(i, kind)| Item::new(None, Rect::new(0, 170 + 20 * i, 300, 16), kind));
        let skinned: Vec<Item> = items.into_iter().chain(rows).map(|item| item.skinned(Skin::Card)).collect();
        draw(&mut canvas, &skinned, None, Scale::ONE);
        Dropdown::new(Id::Sample, Rect::new(390, 290, 20, 12), vec!["x".into(); 3], vec!["x".into(); 3], 0)
            .draw(&mut canvas, Scale::ONE);
        let spec = Spec::knob(20.0, 5000.0, 10.0, 500.0);
        Entry::new(Id::Decay, Some(spec), "Enter value".into(), "12".into(), (390, 290)).draw(&mut canvas, Scale::ONE);
        Dropdown::menu(Id::SongMenu, 390, 290, "Loop".into(), [(LoopAction::Clear(LoopTarget::Song), "Clear".into())])
            .draw(&mut canvas, Scale::ONE);
    }
}
