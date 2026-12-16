use super::grid::{FX_MARK, FX_MARK_GAP, FX_MARK_TOP, draw_fx_marks, draw_note_cell};
use super::kit::{draw_kit, kit_counts};
use super::layout::{COMPACT_ROWS, MAX_LANE, MIN_STATUS_LINES, NOTE_GAP, RULER_HEIGHT};
use super::*;
use crate::canvas::{Canvas, text_width};
use crate::frame::{body_top, footer_top, margin};
use crate::menu;
use crate::panel::Rect;
use crate::panel::ViewButton;
use crate::panel::hardware::CARD_HEAD;
use crate::sample_overlay::{Overlay, Shape};
use crate::scale::Scale;
use ordrumbox_core::{Library, Note};

#[test]
fn a_wide_grid_shows_more_beats_a_page() {
    let one = Scale::ONE;
    assert_eq!(page_beats(500, one), BEATS_PER_PAGE);
    assert_eq!(page_beats(900, one), 8);
    assert_eq!(page_beats(1600, one), 16);
    assert_eq!(page_beats(1600, Scale::whole(2)), 8, "the same steps at twice the scale");
    assert_eq!(page_beats(-10, one), BEATS_PER_PAGE);
}

#[test]
fn the_compact_grid_shows_a_full_drum_pattern() {
    let tracks: Vec<String> = (0..COMPACT_ROWS).map(|t| format!(r#"{{"name":"T{t}"}}"#)).collect();
    let json = format!(r#"{{"patterns":[{{"name":"p","tracks":[{}]}}]}}"#, tracks.join(","));
    let library = ordrumbox_core::Library::parse(&json).unwrap().0;
    let pattern = &library.patterns[0];
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        for note_editor in [false, true] {
            let shown = Shown { note_editor, ..Shown::grid_alone() };
            let (width, height) = min_window_size(scale, shown);
            assert!(height < min_window_size(scale, Shown::all()).1, "scale {scale}");
            let body = Body::new(width, height, scale, 0, MIN_STATUS_LINES, note_editor);
            let layout =
                Layout::new(body.main_w, body.editor_h, scale, pattern, MIN_STATUS_LINES, BeatWindow::default(), None);
            assert_eq!(layout.tracks, pattern.tracks.len(), "scale {scale}, note editor {note_editor}");
            assert!(layout.bottom <= body.note.y.min(body.main_bottom) || !note_editor, "scale {scale}");
        }
    }
}

#[test]
fn whole_scales_need_whole_multiples_of_the_smallest_window() {
    let (w, h) = min_window_size(Scale::ONE, Shown::all());
    assert_eq!(min_window_size(Scale::whole(2), Shown::all()), (2 * w, 2 * h));
}

#[test]
fn every_trigger_has_one_button_in_the_live_bar() {
    let mut shown = TRIGGER_GROUPS.as_flattened().to_vec();
    shown.push(GATE);
    shown.sort_by_key(|&t| t as usize);
    assert_eq!(shown, ordrumbox_core::Trigger::ALL);
}

#[test]
fn every_view_has_a_button_of_its_own() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let c = header_controls(scale);
        for (button, rect) in ViewButton::ALL.into_iter().zip(c.views) {
            assert!(rect.w > 0 && rect.h > 0, "scale {scale}: {button:?} has no button");
        }
    }
}

#[test]
fn the_header_cards_are_apart_on_the_metal_and_hold_their_controls() {
    let inside = |inner: Rect, outer: Rect| {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.w <= outer.x + outer.w
            && inner.y + inner.h <= outer.y + outer.h
    };
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let c = header_controls(scale);
        let (width, _) = min_window_size(scale, Shown::all());
        assert!(c.metal.x >= margin(scale), "scale {scale}: the margin");
        assert!(c.metal.x + c.metal.w <= width, "scale {scale}: the window's edge");
        assert!(c.metal.y >= menu::bar_height(scale), "scale {scale}: the menu bar");
        assert!(c.metal.y + c.metal.h <= body_top(scale), "scale {scale}: the body");
        for pair in c.cards.windows(2) {
            assert!(pair[0].x + pair[0].w < pair[1].x, "scale {scale}: {pair:?}");
        }
        for card in c.cards {
            assert!(inside(card, c.metal), "scale {scale}: {card:?}");
        }
        let in_card = |card: HeaderCard, rects: &[Rect]| {
            for r in rects {
                assert!(inside(*r, c.card(card)), "scale {scale}: {card:?} {r:?}");
            }
        };
        in_card(HeaderCard::Transport, &[c.mode[0], c.mode[1], c.play, c.record, c.bpm, c.master]);
        in_card(HeaderCard::Transport, &[c.panic, c.metronome, c.tap]);
        in_card(HeaderCard::Pattern, &[c.pattern, c.beats, c.song()]);
        in_card(HeaderCard::Pattern, &c.pattern_buttons);
        let transport = c.card(HeaderCard::Transport);
        let in_band = |r: Rect| r.y >= transport.y && r.y + r.h <= transport.y + CARD_HEAD * scale;
        assert!(in_band(c.panic) && in_band(c.metronome) && in_band(c.tap), "scale {scale}: the live buttons");
        in_card(HeaderCard::Kit, &[c.kit]);
        in_card(HeaderCard::View, &c.views);
    }
}

#[test]
fn the_live_bar_sits_between_the_footer_bands_and_the_info_line_and_holds_its_controls() {
    let inside = |inner: Rect, outer: Rect| {
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner.x + inner.w <= outer.x + outer.w
            && inner.y + inner.h <= outer.y + outer.h
    };
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let (width, height) = min_window_size(scale, Shown::all());
        let bar = live_bar(width, height, scale);
        assert_eq!(bar.metal.w, width, "scale {scale}: across the window");
        assert!(bar.width(scale) <= width, "scale {scale}: the card fits the smallest window");
        for status_count in 0..3 {
            let body = Body::new(width, height, scale, 0, status_count, true);
            assert!(body.panels_bottom < bar.metal.y, "scale {scale}: under the panels");
            assert!(footer_top(height, scale, status_count) < bar.metal.y, "scale {scale}: under the bands");
        }
        assert!(bar.metal.y + bar.metal.h <= crate::frame::info_line(height, scale), "scale {scale}: the info line");
        assert!(inside(bar.card, bar.metal) && inside(bar.generate_card, bar.metal), "scale {scale}");
        assert!(bar.generate_card.x + bar.generate_card.w < bar.card.x, "scale {scale}: the cards apart");
        let apart = |a: &Rect, b: &Rect| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
        let g = bar.generate;
        let generation: Vec<Rect> = [g.style, g.generate, g.scale, g.key, g.groove, g.groove_amount]
            .into_iter()
            .chain(g.parts)
            .chain(g.edit_buttons)
            .chain(g.macros)
            .collect();
        let live: Vec<Rect> = [bar.perform, bar.variation, bar.evolve]
            .into_iter()
            .chain(bar.triggers.into_iter().flatten())
            .chain([bar.gate])
            .chain(bar.stutters)
            .collect();
        for (card, controls) in [(bar.generate_card, &generation), (bar.card, &live)] {
            for (i, a) in controls.iter().enumerate() {
                assert!(inside(*a, card), "scale {scale}: {a:?}");
                for b in &controls[i + 1..] {
                    assert!(apart(a, b), "scale {scale}: {a:?} {b:?}");
                }
            }
        }
        let band = |r: Rect| r.y + r.h <= bar.card.y + CARD_HEAD * scale;
        assert!(band(bar.perform) && band(bar.evolve), "scale {scale}: the LEDs in the band");
        assert!(bar.perform.x + bar.perform.w < bar.evolve.x, "scale {scale}");
        // The song view's title in the band: the SONG badge, then ARRANGE,
        // clear of Evolve's LED; its buttons under the band.
        assert!(inside(badge_chip(bar.title_x, bar.text_y, SONG_BADGE, scale), bar.card), "scale {scale}");
        let title_end = after_badge(bar.title_x, SONG_BADGE, scale) + text_width(ARRANGE_TITLE, scale);
        assert!(title_end < bar.evolve.x, "scale {scale}");
        let under_band = |r: &Rect| r.y >= bar.card.y + CARD_HEAD * scale;
        for a in bar.arrange.as_flattened() {
            assert!(inside(*a, bar.card) && under_band(a), "scale {scale}: {a:?}");
        }
        assert!(bar.triggers.as_flattened().iter().chain([&bar.gate]).all(under_band), "scale {scale}: the triggers");
        assert!(bar.title_x + text_width(LIVE_TITLE, scale) < bar.evolve.x, "scale {scale}");
        // Only its height moves the bar, and only down.
        let taller = live_bar(width + 100, height + 100, scale);
        assert_eq!((taller.card.x, taller.card.w, taller.card.y), (bar.card.x, bar.card.w, bar.card.y + 100));
    }
}

#[test]
fn the_logo_sits_small_on_the_metal_before_the_play_card() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let c = header_controls(scale);
        let (logo, play) = (c.logo, c.card(HeaderCard::Transport));
        assert!(logo.x >= c.metal.x && logo.x + logo.w < play.x, "{scale}: on the metal, left of PLAY");
        assert!(logo.y >= play.y && logo.y + logo.h <= play.y + play.h, "{scale}: within the card's height");
        assert!(logo.h <= play.h / 2, "{scale}: discreet, at most half the card's height");
        assert_eq!(logo.w, crate::image::LOGO.width_for(logo.h), "{scale}: its aspect kept");
    }
}

fn library() -> Library {
    Library::parse(
        r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK","loopLength":3,"notes":[{},{"beat":9}]},{"name":"X","stepsPerBeat":0},{"name":"H","stepsPerBeat":2}]}]}"#,
    )
    .unwrap()
    .0
}

#[test]
fn a_sample_label_puts_the_kit_above_the_name_without_its_extension() {
    let label = |path: &str| {
        let l = SoundLabel::sample(path);
        (l.source, l.name)
    };
    let owned = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(label("real/kick.wav"), owned("real", "kick"));
    assert_eq!(label("human/toms/tom.lo.wav"), owned("human/toms", "tom.lo"), "the last dot only");
    assert_eq!(label("chh"), owned("", "chh"), "no kit, no extension");
    assert_eq!(label("real/.wav"), owned("real", ".wav"), "a name is never emptied");
}

#[test]
fn draws_without_panicking_at_any_size() {
    let library = library();
    let song = SongLine { text: "SONG demo  measure 3/66".into(), is_playing: true };
    for (w, h) in [(1, 1), (40, 30), (1024, 640)] {
        let mut pixels = vec![0; w * h];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        let view = View {
            pattern: library.patterns.first(),
            playhead: Some(0.5),
            song: Some(&song),
            main: MainView::Grid,
            sounds: vec![
                SoundLabel::sample("real/kick.wav"),
                SoundLabel { source: "synth".into(), name: "BASS5".into() },
            ],
            right: 300,
            grid: GridPlace::default(),
            note_drop: None,
            lane: (None, 0),
            note_editor: true,
            levels: vec![0.0; 2],
            track_drop: None,
            live_muted: 0b10,
            switches: vec![MuteSolo { mute: true, solo: false }],
            switches_taken_back: Vec::new(),
            hint: None,
            hovered_track: Some(0),
            ruler_marks: crate::pattern_ruler::RulerMarks::default(),
            cursor: Some(StepAt { track: 0, beat: 1, step: 2 }),
            selected: Some((0, 0)),
            zone: None,
            message: "hello",
            status: &["warning".into()],
        };
        draw(&mut canvas, &view, Scale::ONE);
    }
}

#[test]
fn a_note_fills_its_cell_as_high_as_it_is_loud() {
    let filled = |velocity: f64| {
        let (w, h) = (10usize, 40usize);
        let mut pixels = vec![0; w * h];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        let note = Note { velocity, ..Note::default() };
        draw_note_cell(&mut canvas, Rect::new(0, 0, 10, 40), &note, 1);
        pixels.chunks(w).filter(|row| row[5] != 0).count()
    };
    assert_eq!(filled(0.5), 20, "half loud, half high");
    assert_eq!(filled(0.1), 10, "the softest still shows");
    assert_eq!(filled(1.0), 40, "the loudest fills it");
}

#[test]
fn the_ruler_sits_above_the_rows_and_its_beats_start_their_cells() {
    let library = library();
    let pattern = library.patterns.first().unwrap();
    for scale in [Scale::ONE, Scale::from_quarters(6), Scale::whole(2)] {
        let layout = Layout::new(1100 * scale, 688 * scale, scale, pattern, 0, BeatWindow::default(), None);
        assert_eq!(layout.top, body_top(scale) + RULER_HEIGHT * scale);
        assert_eq!(layout.spot_at(pattern, layout.grid_left + 2, layout.top - 2), None, "the ruler is not a row");
        for beat in 0..layout.beats {
            let cell = layout.cell_rect(0, layout.start_beat + beat, 0, &pattern.tracks[0]).unwrap();
            assert_eq!(layout.beat_x(beat), cell.x, "beat {beat}");
        }
        assert_eq!(layout.cell_rect(0, layout.start_beat + layout.beats, 0, &pattern.tracks[0]), None, "off the page");
    }
}

#[test]
fn the_lane_hangs_under_the_rows_with_its_name_and_list_at_its_foot() {
    let library = library();
    let pattern = library.patterns.first().unwrap();
    for scale in [Scale::ONE, Scale::from_quarters(5), Scale::whole(2)] {
        let automatic = Layout::new(1100 * scale, 700 * scale, scale, pattern, 0, BeatWindow::default(), None);
        let set = Layout::new(1100 * scale, 700 * scale, scale, pattern, 0, BeatWindow::default(), Some(200));
        let short = Layout::new(1100 * scale, 700 * scale, scale, pattern, 0, BeatWindow::default(), Some(14));
        let (add, name, lane, list) =
            (automatic.add_track_rect(), automatic.lane_name_rect(), automatic.lane_rect(), automatic.lane_list_rect());
        assert_eq!((name.x, name.w), (list.x, list.w), "scale {scale}: as wide as the list");
        assert_eq!(name.y + name.h, list.y, "scale {scale}: just above the list");
        assert!(name.x + name.w <= lane.x, "scale {scale}: left of the bars");
        assert_eq!(list.y + list.h, lane.y + lane.h, "scale {scale}: at the bars' foot");
        assert_eq!(list.w, add.w, "scale {scale}: as wide as the add-track button");
        let under = add.y + add.h;
        assert!(lane.y >= under && lane.y - under < 10 * scale, "scale {scale}: just under the add-track button");
        assert_eq!(lane.h, MAX_LANE * scale, "scale {scale}: no taller than its cap by itself");
        assert!(lane.y + lane.h < automatic.bottom, "scale {scale}: the room left stays under it");
        let edge = automatic.lane_edge_rect();
        assert_eq!(edge.y, lane.y + lane.h, "scale {scale}: the edge under the bars");
        assert_eq!(set.lane_rect(), Rect::new(lane.x, lane.y, lane.w, 200 * scale), "scale {scale}: as tall as set");
        assert_eq!(set.lane_list_rect().y + list.h, lane.y + 200 * scale, "scale {scale}: the list follows the foot");
        assert_eq!(short.lane_rect().h, MIN_LANE * scale, "scale {scale}: the shortest lane");
        assert!(short.lane_rect().y <= short.lane_name_rect().y, "scale {scale}: the shortest lane holds the name");
        // At the grid's bottom, the edge stays clear of the note editor and the footer.
        for note_editor in [false, true] {
            let body = Body::new(1100 * scale, 700 * scale, scale, 0, 0, note_editor);
            let tallest =
                Layout::new(body.main_w, body.editor_h, scale, pattern, 0, BeatWindow::default(), Some(MAX_LANE_SET));
            let edge = tallest.lane_edge_rect();
            assert!(tallest.lane_rect().y + tallest.lane_rect().h <= tallest.bottom, "scale {scale}");
            let below = if note_editor { body.note.y } else { body.main_bottom + margin(scale) };
            assert!(edge.y + edge.h <= below, "scale {scale}, note editor {note_editor}: {edge:?}");
        }
    }
}

#[test]
fn body_splits_the_window_above_the_footer() {
    let library = library();
    let pattern = library.patterns.first().unwrap();
    for scale in [Scale::ONE, Scale::from_quarters(6), Scale::whole(2)] {
        for (w, h) in [(1100, 680), (1280, 800)] {
            for status in [0, 1, 3] {
                for right in [0, 300 * scale] {
                    let body = Body::new(w, h, scale, right, status, true);
                    assert_eq!(body.main_w, w - right);
                    // The editors stop a margin above the footer.
                    assert_eq!(body.main_bottom, footer_top(h, scale, status) - margin(scale));
                    // The editor height is virtual: a layout built with it
                    // (and the real status count) ends exactly at main_bottom.
                    let grid =
                        Layout::new(body.main_w, body.editor_h, scale, pattern, status, BeatWindow::default(), None);
                    assert_eq!(grid.bottom, body.note.y - NOTE_GAP * scale);
                    assert_eq!(body.note.y + body.note.h, body.main_bottom);
                    let alone = Body::new(w, h, scale, right, status, false);
                    let grid =
                        Layout::new(alone.main_w, alone.editor_h, scale, pattern, status, BeatWindow::default(), None);
                    assert_eq!((grid.bottom, alone.note.h), (body.main_bottom, 0));
                }
            }
        }
    }
}

#[test]
fn kit_editor_draws_and_finds_samples() {
    let samples: Vec<&str> = (0..40).map(|_| "kick.wav").collect();
    let envelope = [0.0, 1.0, 0.5, 0.25];
    for (w, h) in [(1, 1), (40, 30), (1024, 640)] {
        let mut pixels = vec![0; w * h];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        let kit = KitView {
            kit: "real",
            folder: "/a/very/long/folder/name/that/does/not/fit/in/the/header/line/of/the/kit/editor/real".into(),
            samples: samples.clone(),
            users: vec![vec!["KICK".into(), "CRASH".into()]],
            levels: vec![0.5; 30],
            selected: 39,
            first: 24,
            facts: vec![("Pitch", "A4 0ct".into()); KIT_FACTS],
            envelope: &envelope,
            overlay: Overlay::new(&Shape { duration_ms: 100.0, end_ms: 100.0, decay_ms: 50.0, ..Shape::default() }),
        };
        draw_kit(&mut canvas, &kit, &KitLayout::new(w as i32, h as i32, Scale::ONE, 0));
    }
    let layout = KitLayout::new(1024, 640, Scale::ONE, 0);
    // The columns in order, the instrument select inside its row, and the
    // measurements right of the controls on the sample's side of the row.
    assert!(layout.left < layout.number_x && layout.number_x < layout.name_x && layout.name_x < layout.instrument_x);
    let meter = layout.meter_rect(1);
    assert!(meter.x + meter.w < layout.number_x);
    assert!(meter.y >= layout.list_top + layout.row && meter.y + meter.h <= layout.list_top + 2 * layout.row);
    let select = layout.instrument_rect(1);
    let auto = layout.auto_rect(1);
    assert!(select.x + select.w < auto.x && auto.x + auto.w < layout.users_x);
    assert!(select.y >= layout.list_top + layout.row && select.y + select.h <= layout.list_top + 2 * layout.row);
    assert!(layout.desc_rect(KIT_DESC_LINES - 1).y < layout.table_card().y);
    let controls = layout.controls_area();
    assert!(layout.table_card().x < controls.x && controls.x + controls.w < layout.facts_x);
    assert!(layout.facts_bottom() <= layout.table_card().y + layout.table_card().h);
    assert_eq!(layout.sample_at(0, 40, layout.left + 2, layout.list_top + 1), Some(0));
    assert_eq!(layout.sample_at(0, 1, layout.left + 2, layout.list_top + layout.row + 1), None);
    assert_eq!(layout.sample_at(0, 40, layout.sample_x + 2, layout.detail_y), None);
    // The kit's card above the row the table and the sample share, the
    // waveform's card below it; the rows and the sample's screen inside theirs.
    let (kit_card, table_card, sample_card, wave_card) =
        (layout.kit_card(), layout.table_card(), layout.sample_card(), layout.wave_card());
    assert!(kit_card.y + kit_card.h < table_card.y);
    assert_eq!(table_card.y, sample_card.y);
    assert_eq!(table_card.y + table_card.h, sample_card.y + sample_card.h);
    assert!(table_card.x + table_card.w < sample_card.x);
    assert!(wave_card.y > table_card.y + table_card.h && wave_card.w > table_card.w);
    assert!(wave_card.y + wave_card.h <= layout.bottom);
    assert!(table_card.y + layout.head_h() < layout.list_top);
    assert!(layout.list_top + layout.list_rows * layout.row <= table_card.y + table_card.h);
    assert!(sample_card.y + layout.head_h() < layout.detail_y);
    let (facts, wave) = (layout.facts_screen(), layout.envelope_rect());
    assert!(facts.x + facts.w <= sample_card.x + sample_card.w && facts.y + facts.h <= sample_card.y + sample_card.h);
    assert!(facts.y + facts.h < wave.y);
    assert!(wave.y >= wave_card.y && wave.y + wave.h <= wave_card.y + wave_card.h);
}

#[test]
fn the_kit_name_stays_put_whatever_its_counts_say() {
    let envelope = [0.0, 1.0];
    let (w, h) = (1024, 640);
    let layout = KitLayout::new(w as i32, h as i32, Scale::ONE, 0);
    // The kit's title band, from its name to the editor's right edge.
    let band = layout.kit_card();
    let name = "a name long enough to reach the counts ".repeat(8);
    // Up to where the longest counts drawn start: the name stops before them all.
    let (longest_samples, longest_used) = (150, 99);
    let name_end =
        layout.left + layout.inner_width - text_width(&kit_counts(longest_samples, longest_used), Scale::ONE);
    let draw = |sample_count: usize, used_count: usize| {
        let samples = vec!["kick.wav"; sample_count];
        let mut users = vec![Vec::new(); sample_count];
        users.iter_mut().take(used_count).for_each(|u| u.push("KICK".to_owned()));
        let kit = KitView {
            kit: &name,
            folder: "-".into(),
            samples,
            users,
            levels: vec![0.0; sample_count],
            selected: 0,
            first: 0,
            facts: vec![("Pitch", "A4".into()); KIT_FACTS],
            envelope: &envelope,
            overlay: Overlay::new(&Shape::default()),
        };
        let mut pixels = vec![0; w * h];
        draw_kit(&mut Canvas::new(&mut pixels, w, h), &kit, &layout);
        let head = usize::try_from(band.y).unwrap()..usize::try_from(band.y + layout.head_h()).unwrap();
        head.map(|y| pixels[y * w..y * w + usize::try_from(name_end).unwrap()].to_vec()).collect::<Vec<_>>()
    };
    let shortest = draw(1, 0);
    for (sample_count, used_count) in [(1, 1), (12, 3), (12, 12), (longest_samples, longest_used)] {
        assert!(draw(sample_count, used_count) == shortest, "{sample_count} samples, {used_count} played");
    }
}

#[test]
fn spots_match_the_drawing() {
    let library = library();
    let pattern = &library.patterns[0];
    let layout = Layout::new(1024, 640, Scale::ONE, pattern, 0, BeatWindow::default(), None);
    let y = layout.row_top(2) + layout.row / 2;
    let spots = [Spot::Mute(2), Spot::Solo(2), Spot::Auto(2), Spot::Lock(2)];
    for (b, spot) in TrackBox::ALL.into_iter().zip(spots) {
        let r = layout.box_rect(2, b);
        assert_eq!(layout.spot_at(pattern, r.x + 1, r.y + 1), Some(spot));
        assert!(r.y >= layout.row_top(2) && r.y + r.h <= layout.row_top(3), "{b:?} inside its row");
    }
    let (mute, auto) = (layout.box_rect(2, TrackBox::Mute), layout.box_rect(2, TrackBox::Auto));
    assert!(auto.x == mute.x && auto.y > mute.y + mute.h, "auto under mute");
    assert_eq!(layout.spot_at(pattern, layout.name_x + 2, y), Some(Spot::Name(2)));
    assert_eq!(layout.spot_at(pattern, layout.volume_x + 2, y), None);
    assert!(layout.volume_rect(2).contains(layout.volume_x + 2, y));
    assert_eq!(layout.spot_at(pattern, layout.grid_left - 1, y), None);
    assert_eq!(layout.spot_at(pattern, layout.grid_left, y), Some(Spot::Cell { track: 2, beat: 0, step: 0 }));
    // Track H: 2 steps per beat; the middle of beat 1's second step.
    let x = layout.step_x(3, 2) + 2;
    assert_eq!(layout.spot_at(pattern, x, y), Some(Spot::Cell { track: 2, beat: 1, step: 1 }));
    assert_eq!(layout.spot_at(pattern, layout.grid_left + layout.grid_width + 5, y), None);
    assert_eq!(layout.spot_at(pattern, x, layout.row_top(3) + 1), None);
    assert_eq!(layout.spot_at(pattern, x, layout.top - 1), None);
}

#[test]
fn a_row_marks_its_effects_under_its_volume_lit_when_on() {
    let json = r#"{"patterns":[{"name":"p","tracks":[{"name":"A","compMix":0.5},{"name":"B"}]}]}"#;
    let library = Library::parse(json).unwrap().0;
    let pattern = &library.patterns[0];
    let (width, height, scale) = (900, 600, Scale::ONE);
    let body = Body::new(width, height, scale, 0, MIN_STATUS_LINES, false);
    let layout = Layout::new(body.main_w, body.editor_h, scale, pattern, MIN_STATUS_LINES, BeatWindow::default(), None);
    let mut pixels = vec![0; (width * height) as usize];
    let mut canvas = Canvas::new(&mut pixels, width as usize, height as usize);
    for (i, track) in pattern.tracks.iter().enumerate() {
        draw_fx_marks(&mut canvas, track, i, &layout);
    }
    let comp = crate::editors::FX_DEFS.iter().position(|fx| fx.key == "compMix").unwrap() as i32;
    let mark = |i: usize, fx: i32| {
        let slider = layout.volume_rect(i);
        let x = slider.x + fx * (FX_MARK.0 + FX_MARK_GAP) + FX_MARK.0 / 2;
        let y = slider.y + slider.h / 2 + FX_MARK_TOP;
        assert!(y + 2 <= layout.row_top(i) + layout.row, "in its row");
        pixels[(y * width + x) as usize]
    };
    assert_eq!(mark(0, comp), crate::theme::LIVE);
    assert_eq!(mark(0, 0), crate::theme::line(), "the reverb is off");
    assert_eq!(mark(1, comp), crate::theme::line());
}
