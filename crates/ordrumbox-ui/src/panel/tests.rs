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
