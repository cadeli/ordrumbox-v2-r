//! A modal over the window made of the panel's widgets: a title, rows of a
//! label and what it shows (a text, a choice on a spin, an ON/OFF button),
//! a line of buttons, and the keys it takes at its foot. Drawing and the
//! mouse share its layout ([`Modal::items`]); the keyboard focus is one of
//! its controls, outlined as the editors outline theirs.

use crate::canvas::{Canvas, text_width};
use crate::panel::{self, Id, Item, Kind, Rect, SPIN_SCREEN_H, Step};
use crate::scale::Scale;
use crate::{font, menu, theme};

/// What a row of a modal shows at the right of its label.
#[derive(Debug, Clone, PartialEq)]
pub enum Field {
    /// A text no key reaches: what the modal acts on, a state.
    Text(String),
    /// A choice among `labels` on a spin, `selected` shown.
    Choice { labels: Vec<String>, selected: usize },
    /// A setting on or off.
    Toggle(bool),
}

impl Field {
    /// Whether the field takes the focus and the clicks.
    const fn is_control(&self) -> bool {
        !matches!(self, Self::Text(_))
    }
}

/// A row of a modal; a row with no label is a line of text across it.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    label: String,
    field: Field,
}

impl Row {
    /// Whether the row is a line of text across the modal: no label, no control.
    fn is_line(&self) -> bool {
        self.label.is_empty() && !self.field.is_control()
    }
}

/// A button at a modal's foot; a lit one is the one the modal is for.
#[derive(Debug, Clone, PartialEq)]
struct Button {
    label: String,
    is_lit: bool,
}

/// How a click or a key moves a control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// ▲ or ▼ of a spin, ← or →: the option before or after, held at the ends.
    Step(Step),
    /// A spin's screen, ENTER: the next option, round the list; a toggle
    /// flipped; a button pressed.
    Activate,
}

impl Press {
    /// The option of a list of `count` that the press leads to from `at`.
    #[must_use]
    pub fn index(self, at: usize, count: usize) -> usize {
        let to = match self {
            Self::Step(step) => step.held_index(at, count),
            Self::Activate => Step::Next.target_index(at, count),
        };
        to.unwrap_or(at)
    }
}

/// Where a click falls on a modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Outside,
    /// On control `index` (its rows' controls, then its buttons).
    Control {
        index: usize,
        press: Press,
    },
    /// Inside, on no control.
    Inside,
}

/// A modal: what it shows, and the control that has the focus.
#[derive(Debug, Clone, PartialEq)]
pub struct Modal {
    title: String,
    rows: Vec<Row>,
    buttons: Vec<Button>,
    help: String,
    focus: usize,
}

/// The height of a row of a label and a control, per scale unit.
const ROW_H: i32 = SPIN_SCREEN_H + 4;
/// The height of a line of text, per scale unit.
const LINE_H: i32 = font::READING_LINE;
/// The width of an ON/OFF button, per scale unit.
const TOGGLE_W: i32 = 40;
/// The height of a button, and the narrowest one, per scale unit.
const BUTTON_H: i32 = 18;
const BUTTON_MIN_W: i32 = 64;
/// The space round the modal's content, and between its buttons, per scale unit.
const PAD: i32 = 16;
const BUTTON_GAP: i32 = 8;
/// From the top of the frame to the title, per scale unit.
const TITLE_TOP: i32 = 10;
/// From the top of the frame to the first row: the title and a line under it.
const ROWS_TOP: i32 = TITLE_TOP + 2 * LINE_H;
/// From the last row to the buttons.
const BUTTONS_ABOVE: i32 = LINE_H;

impl Modal {
    /// An empty modal called `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into(), rows: Vec::new(), buttons: Vec::new(), help: String::new(), focus: 0 }
    }

    #[must_use]
    fn row(mut self, label: impl Into<String>, field: Field) -> Self {
        self.rows.push(Row { label: label.into(), field });
        self
    }

    /// A row of `label` and `text`; with no label, a line of text across the modal.
    #[must_use]
    pub fn text(self, label: impl Into<String>, text: impl Into<String>) -> Self {
        self.row(label, Field::Text(text.into()))
    }

    /// A row of `label` and a choice among `labels`, `selected` shown.
    #[must_use]
    pub fn choice(self, label: impl Into<String>, labels: Vec<String>, selected: usize) -> Self {
        self.row(label, Field::Choice { labels, selected })
    }

    /// A row of `label` and an ON/OFF button.
    #[must_use]
    pub fn toggle(self, label: impl Into<String>, is_on: bool) -> Self {
        self.row(label, Field::Toggle(is_on))
    }

    /// A button at the foot, lit when `is_lit`.
    #[must_use]
    pub fn button(mut self, label: impl Into<String>, is_lit: bool) -> Self {
        self.buttons.push(Button { label: label.into(), is_lit });
        self
    }

    /// The keys the modal takes, under its buttons.
    #[must_use]
    pub fn help(self, help: impl Into<String>) -> Self {
        Self { help: help.into(), ..self }
    }

    /// The focus on control `index` (its rows' controls, then its buttons).
    #[must_use]
    pub fn focus(self, index: usize) -> Self {
        Self { focus: index, ..self }
    }

    /// The widest a field is drawn: a choice as wide as its longest option,
    /// whichever is shown, so that the modal never changes width.
    fn field_width(field: &Field, scale: Scale) -> i32 {
        match field {
            Field::Text(text) => text_width(text, scale),
            Field::Choice { labels, .. } => {
                let chars = labels.iter().map(|l| l.chars().count()).max().unwrap_or(0);
                panel::spin_width(i32::try_from(chars).unwrap_or(i32::MAX), scale)
            }
            Field::Toggle(_) => TOGGLE_W * scale,
        }
    }

    fn button_width(button: &Button, scale: Scale) -> i32 {
        (text_width(&button.label, scale) + 16 * scale).max(BUTTON_MIN_W * scale)
    }

    fn buttons_width(&self, scale: Scale) -> i32 {
        let widths: i32 = self.buttons.iter().map(|b| Self::button_width(b, scale)).sum();
        let gap_count = i32::try_from(self.buttons.len().saturating_sub(1)).unwrap_or(0);
        widths + BUTTON_GAP * scale * gap_count
    }

    /// The height of `row`.
    fn row_height(row: &Row, scale: Scale) -> i32 {
        if row.is_line() { LINE_H * scale } else { ROW_H * scale }
    }

    /// The modal's frame in a window of `window` pixels.
    fn frame(&self, window: (i32, i32), scale: Scale) -> Rect {
        let label_w = self.label_width(scale);
        let content = self.rows.iter().map(|row| {
            let field = Self::field_width(&row.field, scale);
            if row.label.is_empty() { field } else { label_w + field }
        });
        let width = content
            .chain([text_width(&self.title, scale.title()), self.buttons_width(scale), text_width(&self.help, scale)])
            .max()
            .unwrap_or(0)
            + 2 * PAD * scale;
        let rows: i32 = self.rows.iter().map(|row| Self::row_height(row, scale)).sum();
        let help = if self.help.is_empty() { 0 } else { 2 * LINE_H * scale };
        let height = ROWS_TOP * scale + rows + BUTTONS_ABOVE * scale + BUTTON_H * scale + help + PAD * scale;
        let x = ((window.0 - width) / 2).max(0);
        let y = ((window.1 - height) / 2).max(menu::bar_height(scale));
        Rect::new(x, y, width, height)
    }

    /// The width of the labels' column, the gap to the fields included.
    fn label_width(&self, scale: Scale) -> i32 {
        let widest = self.rows.iter().map(|row| text_width(&row.label, scale)).max().unwrap_or(0);
        if widest == 0 { 0 } else { widest + 12 * scale }
    }

    /// The modal's widgets in a window of `window` pixels: its labels, its
    /// fields, its buttons, its help; the controls with their ids.
    #[must_use]
    pub fn items(&self, window: (i32, i32), scale: Scale) -> (Rect, Vec<Item>) {
        let frame = self.frame(window, scale);
        let left = frame.x + PAD * scale;
        let field_x = left + self.label_width(scale);
        let mut items = vec![Item::text(
            left,
            frame.y + TITLE_TOP * scale,
            &self.title,
            theme::on_ground(theme::ACCENT),
            scale.title(),
        )];
        let mut y = frame.y + ROWS_TOP * scale;
        let mut index = 0;
        for row in &self.rows {
            let h = Self::row_height(row, scale);
            let text_y = font::line_top(y, h, scale);
            if row.is_line() {
                let Field::Text(text) = &row.field else { continue };
                items.push(Item::text(left, y, text, theme::text(), scale));
                y += h;
                continue;
            }
            items.push(Item::text(left, text_y, &row.label, theme::muted(), scale));
            let control_h = SPIN_SCREEN_H * scale;
            let control = |w: i32| Rect::new(field_x, y + (h - control_h) / 2, w, control_h);
            let id = Some(Id::ModalControl(index));
            match &row.field {
                Field::Text(text) => items.push(Item::text(field_x, text_y, text, theme::text(), scale)),
                Field::Choice { labels, selected } => {
                    let rect = control(Self::field_width(&row.field, scale));
                    let kind = Kind::spin(labels.clone(), labels.clone(), *selected);
                    items.push(Item::new(id, rect, kind));
                }
                Field::Toggle(on) => items.push(Item::new(id, control(TOGGLE_W * scale), Kind::Toggle { on: *on })),
            }
            index += usize::from(row.field.is_control());
            y += h;
        }
        y += BUTTONS_ABOVE * scale;
        let mut x = frame.right() - PAD * scale - self.buttons_width(scale);
        for button in &self.buttons {
            let w = Self::button_width(button, scale);
            let kind = Kind::Button { label: button.label.clone(), on: button.is_lit };
            items.push(Item::new(Some(Id::ModalControl(index)), Rect::new(x, y, w, BUTTON_H * scale), kind));
            x += w + BUTTON_GAP * scale;
            index += 1;
        }
        if !self.help.is_empty() {
            items.push(Item::text(left, y + BUTTON_H * scale + LINE_H * scale, &self.help, theme::muted(), scale));
        }
        (frame, items)
    }

    /// The modal over the window, its focused control outlined.
    pub fn draw(&self, canvas: &mut Canvas, scale: Scale) {
        let (frame, items) = self.items((canvas.width(), canvas.height()), scale);
        let items: Vec<Item> = items.into_iter().map(Item::in_look).collect();
        panel::draw_popup_frame(canvas, frame, scale);
        panel::draw(canvas, &items, Some(Id::ModalControl(self.focus)), scale);
    }

    /// Where `(x, y)` falls on the modal in a window of `window` pixels.
    #[must_use]
    pub fn hit(&self, window: (i32, i32), scale: Scale, (x, y): (i32, i32)) -> Hit {
        let (frame, items) = self.items(window, scale);
        if !frame.contains(x, y) {
            return Hit::Outside;
        }
        let Some(Item { id: Some(Id::ModalControl(index)), rect, kind, .. }) = panel::item_at(&items, x, y) else {
            return Hit::Inside;
        };
        let press = match kind {
            Kind::Spin { .. } => {
                let [down, _, up] = panel::spin_parts(*rect, scale);
                if down.contains(x, y) {
                    Press::Step(Step::Previous)
                } else if up.contains(x, y) {
                    Press::Step(Step::Next)
                } else {
                    Press::Activate
                }
            }
            _ => Press::Activate,
        };
        Hit::Control { index: *index, press }
    }

    /// The rectangle of control `index` in a window of `window` pixels:
    /// where a test clicks it.
    #[cfg(test)]
    #[must_use]
    pub fn control_rect(&self, window: (i32, i32), scale: Scale, index: usize) -> Option<Rect> {
        let (_, items) = self.items(window, scale);
        panel::find(&items, Id::ModalControl(index)).map(|item| item.rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (i32, i32) = (800, 600);

    fn modal(selected: usize, focus: usize) -> Modal {
        let labels = vec!["1/4".to_owned(), "a long option".to_owned()];
        Modal::new("Title")
            .text("Notes", "the pattern")
            .choice("Grid", labels, selected)
            .toggle("Swing", true)
            .button("Cancel", false)
            .button("Run", true)
            .help("Esc: leave")
            .focus(focus)
    }

    #[test]
    fn the_controls_are_numbered_rows_then_buttons() {
        let m = modal(0, 0);
        for index in 0..4 {
            let rect = m.control_rect(WINDOW, Scale::ONE, index).unwrap();
            assert!(matches!(m.hit(WINDOW, Scale::ONE, rect.center()), Hit::Control { index: i, .. } if i == index));
        }
        assert_eq!(m.control_rect(WINDOW, Scale::ONE, 4), None, "the text row is no control");
        assert_eq!(m.hit(WINDOW, Scale::ONE, (1, 1)), Hit::Outside);
    }

    #[test]
    fn a_spin_steps_with_its_arrows_and_cycles_with_its_screen() {
        let m = modal(0, 0);
        let rect = m.control_rect(WINDOW, Scale::ONE, 0).unwrap();
        let [down, screen, up] = panel::spin_parts(rect, Scale::ONE);
        let press = |r: Rect| match m.hit(WINDOW, Scale::ONE, r.center()) {
            Hit::Control { press, .. } => press,
            hit => panic!("{hit:?}"),
        };
        assert_eq!(press(down), Press::Step(Step::Previous));
        assert_eq!(press(up), Press::Step(Step::Next));
        assert_eq!(press(screen), Press::Activate);
        assert_eq!(Press::Step(Step::Next).index(1, 2), 1, "held at the end");
        assert_eq!(Press::Activate.index(1, 2), 0, "round the list");
    }

    #[test]
    fn the_layout_stays_put_whatever_is_chosen() {
        let rects = |m: &Modal| m.items(WINDOW, Scale::ONE).1.iter().map(|i| i.rect).collect::<Vec<_>>();
        assert_eq!(rects(&modal(0, 0)), rects(&modal(1, 3)));
    }
}
