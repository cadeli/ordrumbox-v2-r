use super::*;
use crate::edge::Edge;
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
fn up_down_and_the_wheel_move_along_the_one_row() {
    let styles = styles();
    let mut b = DemoBrowser::new();
    b.key(&OverlayKey::Move(3), &styles);
    assert_eq!(b.tile, 1, "a wheel turn is one tile");
    b.key(&OverlayKey::Move(-1), &styles);
    b.key(&OverlayKey::Move(-1), &styles);
    assert_eq!(b.tile, 0);
    b.key(&OverlayKey::Edge(Edge::End), &styles);
    b.key(&OverlayKey::Move(1), &styles);
    assert_eq!(b.tile, 13, "no tile after the last");
}

#[test]
fn the_row_scrolls_to_the_tile_chosen() {
    let styles = styles();
    let layout = layout();
    let mut b = DemoBrowser::new();
    for _ in 0..VISIBLE_TILES {
        b.key(&OverlayKey::Side(Step::Next), &styles);
        b.follow(&layout);
    }
    assert_eq!((b.tile, b.first_tile), (VISIBLE_TILES, 1), "one tile further");
    b.key(&OverlayKey::Edge(Edge::End), &styles);
    b.follow(&layout);
    assert_eq!(b.first_tile, STYLE_COUNT - VISIBLE_TILES, "the last tile at the right end");
    b.key(&OverlayKey::Edge(Edge::Start), &styles);
    b.follow(&layout);
    assert_eq!(b.first_tile, 0);
}

#[test]
fn the_arrows_scroll_a_page_as_far_as_the_row_goes() {
    let styles = styles();
    let layout = layout();
    let mut b = DemoBrowser::new();
    let (x, y) = layout.previous.center();
    b.click(&layout, &styles, x, y);
    assert_eq!((b.first_tile, b.tile), (0, 0), "nothing before the first");
    let (x, y) = layout.next.center();
    for page in 1..=3 {
        assert_eq!(b.click(&layout, &styles, x, y), Outcome::Browsing);
        b.follow(&layout);
        let first = (page * VISIBLE_TILES).min(STYLE_COUNT - VISIBLE_TILES);
        assert_eq!((b.first_tile, b.tile), (first, first), "page {page}: the choice comes along");
    }
    let (x, y) = layout.previous.center();
    b.click(&layout, &styles, x, y);
    b.follow(&layout);
    assert_eq!(b.first_tile, STYLE_COUNT - 2 * VISIBLE_TILES);
    assert!(b.tile < b.first_tile + VISIBLE_TILES, "the choice stays in sight");
    assert_eq!(b.style, None, "an arrow opens nothing");
}

#[test]
fn the_bar_pages_on_either_side_of_its_thumb() {
    let styles = styles();
    let layout = layout();
    let mut b = DemoBrowser::new();
    let thumb = layout.thumb(0, STYLE_COUNT);
    assert_eq!(thumb.x, layout.bar.x);
    assert!(thumb.w < layout.bar.w / 2, "the share of the tiles shown");
    b.click(&layout, &styles, layout.bar.right() - 2, layout.bar.y + 1);
    assert_eq!(b.first_tile, VISIBLE_TILES);
    let thumb = layout.thumb(b.first_tile, STYLE_COUNT);
    b.click(&layout, &styles, thumb.x + 1, thumb.y + 1);
    assert_eq!(b.first_tile, VISIBLE_TILES, "on the thumb: no move");
    b.click(&layout, &styles, layout.bar.x + 1, layout.bar.y + 1);
    assert_eq!(b.first_tile, 0);
    let last = layout.thumb(STYLE_COUNT - VISIBLE_TILES, STYLE_COUNT);
    assert_eq!(last.right(), layout.bar.right(), "at the end of the bar at the end of the row");
    assert_eq!(layout.thumb(0, 3), layout.bar, "all shown: the whole bar");
}

#[test]
fn a_click_opens_a_tile_goes_back_and_loads_a_row() {
    let styles = styles();
    let layout = layout();
    let mut b = DemoBrowser::new();
    b.first_tile = 3;
    let (x, y) = layout.tile_rect(2).center();
    assert_eq!(b.click(&layout, &styles, x, y), Outcome::Browsing);
    assert_eq!(b.style, Some(5));
    let row = (layout.area.x + 2, layout.area.y + 2 * layout.line + 2);
    assert_eq!(b.click(&layout, &styles, row.0, row.1), Outcome::Load { style: 5, item: DemoItem::Pattern(1) });
    let all = (layout.area.x + 2, layout.area.y + 2);
    assert_eq!(b.click(&layout, &styles, all.0, all.1), Outcome::Load { style: 5, item: DemoItem::AllPatterns });
    let back = layout.back_line();
    b.click(&layout, &styles, back.x + 2, back.y + 2);
    assert_eq!(b.style, None);
    assert_eq!(b.click(&layout, &styles, 1, 1), Outcome::Close);
}

#[test]
fn the_parts_sit_side_by_side_inside_the_panel() {
    for (width, height) in [(1000, 700), (600, 400), (2000, 1400)] {
        let l = DemoLayout::new(width, height, Scale::ONE);
        assert!(l.previous.right() < l.row.x && l.row.right() < l.next.x, "{width}x{height}");
        assert!(l.row.bottom() < l.bar.y && l.bar.bottom() < l.summary.y, "{width}x{height}");
        let last = l.tile_rect(VISIBLE_TILES - 1);
        assert!(last.right() <= l.row.right(), "{width}x{height}");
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
    let (area, panel) = (layout.area, layout.panel);
    for (i, (tile, item)) in tiles.iter().zip(&list).enumerate() {
        let (x, y) = ((i % WINDOW.0) as i32, (i / WINDOW.0) as i32);
        if !panel.contains(x, y) || x < area.x - 4 || x >= area.right() + 4 {
            assert_eq!(tile, item, "the frame at {x}, {y}");
        }
    }
}

#[test]
fn an_item_line_keeps_its_width() {
    let style = style("x", 2, true);
    let chars = 60;
    for item in (0..style.item_count()).filter_map(|i| style.item(i)) {
        assert_eq!(item_line(&style, item, chars).chars().count(), chars, "{item:?}");
    }
}

#[test]
fn a_long_description_ends_in_dots_on_its_last_line() {
    let lines = description_lines(&"word ".repeat(100), 20);
    assert_eq!(lines.len(), DESCRIPTION_LINES);
    assert!(lines.last().is_some_and(|l| l.ends_with(font::ELLIPSIS) && l.chars().count() <= 20));
}
