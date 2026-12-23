use super::*;
use crate::canvas::Canvas;
use crate::edge::Edge;
use crate::scale::Scale;
use ordrumbox_core::Library;

fn style(name: &str, pattern_count: usize, has_song: bool) -> DemoStyle {
    let pattern_list: Vec<String> =
        (0..pattern_count).map(|i| format!(r#"{{"id":"{name}{i}","name":"P{i}"}}"#)).collect();
    let song = if has_song {
        format!(
            r#","songs":[{{"id":"{name}s","name":"Song","clips":[{{"patternId":"{name}0","startMeasure":0,"measureCount":4}}]}}]"#
        )
    } else {
        String::new()
    };
    let text = format!(
        r#"{{"info":{{"name":"{name}","description":"About {name}."}},"patterns":[{}]{song}}}"#,
        pattern_list.join(",")
    );
    DemoStyle::new(Library::parse(&text).unwrap().0, name)
}

/// The styles of the tests: more than fit in two pages of tiles.
const STYLE_COUNT: usize = 14;

fn styles() -> Vec<DemoStyle> {
    (0..STYLE_COUNT).map(|i| style(&format!("s{i}"), 3, i == 1)).collect()
}

/// The window the tests draw in.
const WINDOW: (usize, usize) = (1000, 700);

fn layout() -> DemoLayout {
    DemoLayout::new(WINDOW.0 as i32, WINDOW.1 as i32, Scale::ONE)
}

fn window_pixels() -> Vec<u32> {
    vec![0; WINDOW.0 * WINDOW.1]
}

#[test]
fn the_keys_open_a_style_and_load_an_item() {
    let styles = styles();
    let mut b = DemoBrowser::new();
    assert_eq!(b.key(&OverlayKey::Side(Step::Next), &styles), Outcome::Browsing);
    assert_eq!(b.key(&OverlayKey::Enter, &styles), Outcome::Browsing);
    assert_eq!(b.style, Some(1));
    assert_eq!(b.key(&OverlayKey::Enter, &styles), Outcome::Load { style: 1, item: DemoItem::Song(0) });
    b.key(&OverlayKey::Move(1), &styles);
    assert_eq!(b.key(&OverlayKey::Enter, &styles), Outcome::Load { style: 1, item: DemoItem::AllPatterns });
    b.key(&OverlayKey::Move(1), &styles);
    assert_eq!(b.key(&OverlayKey::Enter, &styles), Outcome::Load { style: 1, item: DemoItem::Pattern(0) });
    b.key(&OverlayKey::Edge(Edge::End), &styles);
    assert_eq!(b.key(&OverlayKey::Enter, &styles), Outcome::Load { style: 1, item: DemoItem::Pattern(2) });
    b.key(&OverlayKey::Back, &styles);
    assert_eq!((b.style, b.tile), (None, 1), "back on the style that was open");
    assert_eq!(b.key(&OverlayKey::Escape, &styles), Outcome::Close);
}

#[test]
fn up_down_and_the_wheel_move_a_row_of_tiles() {
    let styles = styles();
    let mut b = DemoBrowser::new();
    b.key(&OverlayKey::Side(Step::Next), &styles);
    b.key(&OverlayKey::Move(-1), &styles);
    assert_eq!(b.tile, 1, "no row before the first");
    b.key(&OverlayKey::Move(3), &styles);
    assert_eq!(b.tile, 1 + TILE_COLUMNS, "a wheel turn is one row");
    b.key(&OverlayKey::Move(-1), &styles);
    assert_eq!(b.tile, 1);
    b.tile = 2 * TILE_COLUMNS + 3;
    b.key(&OverlayKey::Move(1), &styles);
    assert_eq!(b.tile, STYLE_COUNT - 1, "a last row too short: its last tile");
    b.key(&OverlayKey::Move(1), &styles);
    assert_eq!(b.tile, STYLE_COUNT - 1, "no row after the last");
}

/// A window too low for every row of tiles.
fn low_layout() -> DemoLayout {
    let layout = DemoLayout::new(WINDOW.0 as i32, 340, Scale::ONE);
    assert!(layout.tile_rows < tile_row_count(STYLE_COUNT), "the window is low enough");
    layout
}

#[test]
fn every_style_is_in_sight_in_a_window_high_enough() {
    let layout = layout();
    assert!(layout.shown_tile_count() >= 16, "{} tiles", layout.shown_tile_count());
}

#[test]
fn the_grid_scrolls_to_the_tile_chosen() {
    let styles = styles();
    let layout = low_layout();
    let mut b = DemoBrowser::new();
    b.key(&OverlayKey::Edge(Edge::End), &styles);
    b.follow(&layout);
    assert_eq!(b.first_tile_row, tile_row_count(STYLE_COUNT) - layout.tile_rows, "the last row at the bottom");
    b.key(&OverlayKey::Edge(Edge::Start), &styles);
    b.follow(&layout);
    assert_eq!(b.first_tile_row, 0);
}

#[test]
fn a_click_on_the_bar_scrolls_and_brings_the_choice_along() {
    let styles = styles();
    let layout = low_layout();
    let mut b = DemoBrowser::new();
    let x = layout.bar.x + 1;
    assert_eq!(b.click(&layout, &styles, x, layout.bar.bottom() - 1), Outcome::Browsing);
    b.follow(&layout);
    assert_eq!(b.first_tile_row, tile_row_count(STYLE_COUNT) - layout.tile_rows, "the end of the grid");
    assert_eq!(b.tile / TILE_COLUMNS, b.first_tile_row, "the choice stays in sight");
    assert_eq!(b.style, None, "the bar opens nothing");
    b.click(&layout, &styles, x, layout.bar.y);
    b.follow(&layout);
    assert_eq!(b.first_tile_row, 0);
}

#[test]
fn a_click_opens_a_tile_goes_back_and_loads_a_row() {
    let styles = styles();
    let layout = layout();
    let mut b = DemoBrowser::new();
    b.first_tile_row = 1;
    let (x, y) = layout.tile_rect(2).center();
    assert_eq!(b.click(&layout, &styles, x, y), Outcome::Browsing);
    assert_eq!(b.style, Some(TILE_COLUMNS + 2));
    let row = (layout.area.x + 2, layout.area.y + 2 * layout.row_h + 2);
    assert_eq!(
        b.click(&layout, &styles, row.0, row.1),
        Outcome::Load { style: TILE_COLUMNS + 2, item: DemoItem::Pattern(1) }
    );
    let all = (layout.area.x + 2, layout.area.y + 2);
    assert_eq!(
        b.click(&layout, &styles, all.0, all.1),
        Outcome::Load { style: TILE_COLUMNS + 2, item: DemoItem::AllPatterns }
    );
    let back = layout.back_line();
    b.click(&layout, &styles, back.x + 2, back.y + 2);
    assert_eq!(b.style, None);
    assert_eq!(b.click(&layout, &styles, 1, 1), Outcome::Close);
}

#[test]
fn the_parts_sit_side_by_side_inside_the_panel() {
    for (width, height) in [(1000, 700), (600, 400), (2000, 1400)] {
        let l = DemoLayout::new(width, height, Scale::ONE);
        assert!(l.area.right() < l.bar.x && l.bar.right() < l.panel.right(), "{width}x{height}");
        assert!(l.area.bottom() < l.summary.y, "{width}x{height}");
        let last = l.tile_rect(l.shown_tile_count() - 1);
        assert!(last.right() <= l.area.right() && last.bottom() <= l.area.bottom(), "{width}x{height}");
        let bottom = l.summary.bottom();
        assert!(bottom <= l.panel.bottom() - l.line, "{width}x{height}: the hint below");
    }
}

#[test]
fn the_panel_keeps_its_place_and_draws() {
    let styles = styles();
    let layout = layout();
    let mut b = DemoBrowser::new();
    let drawn = |b: &mut DemoBrowser| {
        let mut pixels = window_pixels();
        b.follow(&layout);
        draw(&mut Canvas::new(&mut pixels, WINDOW.0, WINDOW.1), b, &styles, &layout);
        pixels
    };
    b.key(&OverlayKey::Edge(Edge::End), &styles);
    let tiles = drawn(&mut b);
    b.key(&OverlayKey::Enter, &styles);
    let list = drawn(&mut b);
    assert!(tiles != list, "the tiles, then a style's list");
    // The same frame round both, its shadow included.
    let (text, panel) = (layout.summary, layout.panel);
    for (i, (tile, item)) in tiles.iter().zip(&list).enumerate() {
        let (x, y) = ((i % WINDOW.0) as i32, (i / WINDOW.0) as i32);
        if !panel.contains(x, y) || x < text.x - 4 || x >= text.right() + 4 {
            assert_eq!(tile, item, "the frame at {x}, {y}");
        }
    }
}
