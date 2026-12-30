//! The popup of a setting's LFO, opened from its knob: the setting's value,
//! typed at once, then the LFO, its curve live, its wave and its rate a
//! click each, its ends and its phase. It stays open while the track plays.

use ordrumbox_core::Track;
use ordrumbox_core::lfo::SYNC_RATES;

use crate::editors::{LfoTarget, LfoView, MEASURE_RATES, grey_out, lfo_target};
use crate::font;
use crate::panel::{Id, Item, Kind, LfoControl};
use crate::rect::Rect;
use crate::scale::Scale;
use crate::theme;

/// Its size, its margin and the gap between its rows (at scale 1).
const WIDTH: i32 = 264;
const PAD: i32 = 8;
const GAP: i32 = 3;
/// The height of a row, of the curve and of the knobs (at scale 1).
const ROW_H: i32 = 14;
const CURVE_H: i32 = 44;
const KNOBS_H: i32 = 48;
/// Its whole height: the title and the value, then the LFO's head, its
/// curve, its wave, its two rows of rates and its knobs.
const HEIGHT: i32 = 2 * PAD + 6 * ROW_H + CURVE_H + KNOBS_H + 10 * GAP;
/// The label column, and the widths of a wave's or a rate's button and of
/// the value's field (at scale 1).
const LABEL_W: i32 = 36;
const CHOICE_W: i32 = 30;
const FIELD_W: i32 = 72;
/// The gap between it and the control it is opened from (at scale 1).
const ANCHOR_GAP: i32 = 12;
/// The waves' buttons, in the order of `WAVE_NAMES`.
const WAVE_LABELS: [&str; 5] = ["sin", "tri", "saw", "sqr", "rnd"];

/// The popup open: whose LFO, where, and the value being typed.
#[derive(Debug, Clone, PartialEq)]
pub struct LfoPopup {
    /// The setting, by its place in `LFO_TARGETS`.
    index: u8,
    /// The pattern and the track.
    place: (usize, usize),
    /// The control it is opened from: it stays in sight.
    anchor: Rect,
    /// The number typed; `None` until the first key, which replaces the value shown.
    typed: Option<String>,
}

/// What the popup shows of the track.
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    pub track: &'a Track,
    /// The setting's own value.
    pub setting: f64,
    /// The transport's tick, while it plays.
    pub tick: Option<u64>,
}

impl LfoPopup {
    /// The popup of target `index` of the track at `place` (pattern, track), beside `anchor`.
    #[must_use]
    pub const fn new(index: u8, place: (usize, usize), anchor: Rect) -> Self {
        Self { index, place, anchor, typed: None }
    }

    /// The setting it is of, by its place in `LFO_TARGETS`.
    #[must_use]
    pub const fn index(&self) -> u8 {
        self.index
    }

    /// The pattern and the track it is of.
    #[must_use]
    pub const fn place(&self) -> (usize, usize) {
        self.place
    }

    /// The setting it is of.
    #[must_use]
    pub fn target(&self) -> Option<&'static LfoTarget> {
        lfo_target(self.index)
    }

    /// The number typed so far, if any.
    #[must_use]
    pub fn typed(&self) -> Option<&str> {
        self.typed.as_deref()
    }

    /// `c` typed.
    pub fn type_char(&mut self, c: char) {
        self.typed.get_or_insert_default().push(c);
    }

    /// The last character typed erased, or the value shown.
    pub fn erase(&mut self) {
        self.typed.get_or_insert_default().pop();
    }

    /// What is typed forgotten: the value shows again.
    pub fn forget_typed(&mut self) {
        self.typed = None;
    }

    /// The popup beside its anchor, on the side with more room, in the window of `width` × `height`.
    #[must_use]
    pub fn rect(&self, (width, height, s): (i32, i32, Scale)) -> Rect {
        let (w, h, gap) = (WIDTH * s, HEIGHT * s, ANCHOR_GAP * s);
        let is_left = self.anchor.center().0 > width / 2;
        let x = if is_left { self.anchor.x - gap - w } else { self.anchor.right() + gap };
        let margin = 4 * s;
        Rect::new(
            x.clamp(margin, (width - w - margin).max(margin)),
            self.anchor.y.clamp(margin, (height - h - margin).max(margin)),
            w,
            h,
        )
    }

    /// Its controls, over its ground.
    #[must_use]
    pub fn items(&self, shown: Shown, size: (i32, i32, Scale)) -> Vec<Item> {
        let (Some(target), Some(lfo)) = (self.target(), LfoView::new(shown.track, self.index)) else {
            return Vec::new();
        };
        let (s, r) = (size.2, self.rect(size));
        let mut items = vec![Item::new(Some(Id::LfoPopup(LfoControl::Ground)), r, Kind::Popup)];
        let mut rows = PopupRows { inside: r.inset(PAD * s), y: r.y + PAD * s, s, items: &mut items };
        rows.title(&format!("{} - {}", shown.track.name, target.prop.label));
        rows.value(self.typed().map_or_else(|| lfo.text(shown.setting), str::to_owned), self.typed.is_some());
        rows.lfo(self.index, &lfo, shown.tick);
        items
    }
}

/// Places the popup's rows from top to bottom.
struct PopupRows<'a> {
    inside: Rect,
    y: i32,
    s: Scale,
    items: &'a mut Vec<Item>,
}

impl PopupRows<'_> {
    /// The next row, `h` high (at scale 1).
    fn row(&mut self, h: i32) -> Rect {
        let r = Rect::new(self.inside.x, self.y, self.inside.w, h * self.s);
        self.y = r.bottom() + GAP * self.s;
        r
    }

    /// `text` on row `r` from `x`.
    fn text(&mut self, r: Rect, x: i32, text: &str, color: theme::Rgb) {
        self.items.push(Item::text(x, r.text_top(self.s), text, color, self.s));
    }

    /// Button `id` named `label` from `x` on row `r`; where the next one starts.
    fn button(&mut self, r: Rect, (x, w): (i32, i32), id: Id, label: &str, on: bool) -> i32 {
        let rect = Rect::new(x, r.y, w, r.h);
        self.items.push(Item::new(Some(id), rect, Kind::Button { label: label.into(), on }).on_card());
        rect.right() + 2 * self.s
    }

    fn title(&mut self, title: &str) {
        let r = self.row(ROW_H);
        self.text(r, r.x, title, theme::on_ground(theme::ACCENT));
        self.button(r, (r.right() - r.h, r.h), Id::LfoPopup(LfoControl::Close), font::CLOSE, false);
    }

    /// The setting's own value, `text`, typed when `is_typed`, and what sets it at once.
    fn value(&mut self, text: String, is_typed: bool) {
        let (r, s) = (self.row(ROW_H), self.s);
        self.text(r, r.x, "Value", theme::muted());
        let field = Rect::new(r.x + LABEL_W * s, r.y, FIELD_W * s, r.h);
        self.items.push(Item::new(Some(Id::LfoPopup(LfoControl::Value)), field, Kind::Field { text, is_typed }));
        let mut x = field.right() + 4 * s;
        for (control, label, w) in
            [(LfoControl::Default, "DEFAULT", 50), (LfoControl::Copy, "COPY", 34), (LfoControl::Paste, "PASTE", 38)]
        {
            x = self.button(r, (x, w * s), Id::LfoPopup(control), label, false);
        }
        self.y += GAP * s;
    }

    /// The LFO of target `index`, greyed out where the track does not play it.
    fn lfo(&mut self, index: u8, lfo: &LfoView, tick: Option<u64>) {
        let s = self.s;
        let frame = Rect::new(self.inside.x - 4 * s, self.y - 2 * s, self.inside.w + 8 * s, 0);
        let first = self.items.len();
        self.items.push(Item::new(None, frame, Kind::Cartridge { on: lfo.is_on() }).on_card());
        self.head(index, lfo, tick);
        let from = self.items.len();
        let curve = self.row(CURVE_H);
        self.items.push(Item::new(None, curve, lfo.curve(tick)));
        self.waves(index, lfo);
        self.rates(index, lfo);
        self.knobs(lfo);
        if lfo.unheard().is_some() {
            grey_out(self.items[from..].iter_mut());
            // Shown, not used: a click on them is one on the ground.
            self.items[from..].iter_mut().for_each(|item| item.id = None);
        }
        let bottom = self.y;
        self.items[first].rect.h = bottom - frame.y;
    }

    /// The LFO's LED, and the value it gives the setting now.
    fn head(&mut self, index: u8, lfo: &LfoView, tick: Option<u64>) {
        let (r, s) = (self.row(ROW_H), self.s);
        let led = Rect::new(r.x, r.y, 10 * s, r.h);
        self.items.push(Item::new(Some(Id::LfoPower(index)), led, Kind::Led { on: lfo.is_on() }).on_card());
        self.text(r, led.right() + 2 * s, "LFO", if lfo.is_on() { theme::text() } else { theme::muted() });
        let (text, color) = match (lfo.unheard(), tick) {
            (Some(reason), _) => (reason.to_owned(), theme::muted()),
            (None, Some(tick)) if lfo.is_on() => {
                (format!("now {}", lfo.text(lfo.value_at(tick as f64))), theme::on_ground(theme::CHANCE))
            }
            _ => return,
        };
        self.text(r, r.x + LABEL_W * s, &text, color);
    }

    fn waves(&mut self, index: u8, lfo: &LfoView) {
        let r = self.row(ROW_H);
        let selected = lfo.wave_index();
        self.choices(
            r,
            "Wave",
            (0u8..).zip(WAVE_LABELS).map(|(i, label)| (Id::LfoWave(index, i), label, selected == Some(usize::from(i)))),
        );
    }

    /// The rates: those of whole measures, then those of a note's length. A
    /// rate only the file gives lights none, and is said.
    fn rates(&mut self, index: u8, lfo: &LfoView) {
        let selected = lfo.rate_index();
        let own = if selected.is_none() { lfo.rate_text() } else { String::new() };
        let rates: Vec<_> = (0u8..)
            .zip(&SYNC_RATES)
            .map(|(i, (name, _))| {
                let label = name.strip_suffix("/1").unwrap_or(name);
                (Id::LfoRate(index, i), label, selected == Some(usize::from(i)))
            })
            .collect();
        let (measures, notes) = rates.split_at(MEASURE_RATES);
        for (label, choices, unit) in [("Rate", measures, "measures"), (own.as_str(), notes, "of a note")] {
            let r = self.row(ROW_H);
            let x = self.choices(r, label, choices.iter().copied());
            self.text(r, x + 2 * self.s, unit, theme::muted());
        }
    }

    /// Row `r` of `label`, then a button per choice (its id, its label, chosen); where they end.
    fn choices<'a>(&mut self, r: Rect, label: &str, choices: impl Iterator<Item = (Id, &'a str, bool)>) -> i32 {
        self.text(r, r.x, label, theme::muted());
        choices.fold(r.x + LABEL_W * self.s, |x, (id, label, on)| self.button(r, (x, CHOICE_W * self.s), id, label, on))
    }

    fn knobs(&mut self, lfo: &LfoView) {
        let r = self.row(KNOBS_H);
        let third = r.w / 3;
        for (i, item) in (0..).zip(lfo.knobs()) {
            let rect = Rect::new(r.x + i * third, r.y, third, r.h);
            self.items.push(Item { rect, ..item }.on_card());
        }
    }
}
