use super::NOTE_GAP;
use super::grid::{NoteLook, draw_fx_marks, draw_grid};
use super::kit::{draw_kit, kit_counts};
use super::layout::{COMPACT_ROWS, RULER_HEIGHT};
use super::*;
use crate::canvas::{Canvas, text_width};
use crate::frame::MIN_STATUS_LINES;
use crate::frame::{body_top, footer_top, margin};
use crate::menu;
use crate::note_lane::{MAX_LANE, MAX_LANE_SET, MIN_LANE};
use crate::panel::ViewButton;
use crate::panel::hardware::CARD_HEAD;
use crate::rect::Rect;
use crate::sample_overlay::{Overlay, Shape};
use crate::scale::Scale;
use crate::song_button::SongButton;
use crate::track_switches::TrackBox;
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
fn the_live_bar_shows_the_triggers_in_their_order() {
    let mut shown = TRIGGER_GROUPS.as_flattened().to_vec();
    shown.push(GATE);
    assert_eq!(shown, ordrumbox_core::Trigger::ALL);
}

#[test]
fn every_view_has_a_button_of_its_own() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let c = header_controls(0, scale);
        for (button, rect) in ViewButton::ALL.into_iter().zip(c.views) {
            assert!(rect.w > 0 && rect.h > 0, "scale {scale}: {button:?} has no button");
        }
    }
}

#[test]
fn the_header_cards_are_apart_on_the_metal_and_hold_their_controls() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let (width, _) = min_window_size(scale, Shown::all());
        let c = header_controls(width, scale);
        assert!(c.metal.x >= margin(scale), "scale {scale}: the margin");
        assert!(c.metal.right() <= width, "scale {scale}: the window's edge");
        assert!(c.metal.y >= menu::bar_height(scale), "scale {scale}: the menu bar");
        assert!(c.metal.bottom() <= body_top(scale), "scale {scale}: the body");
        for pair in c.cards.windows(2) {
            assert!(pair[0].x + pair[0].w < pair[1].x, "scale {scale}: {pair:?}");
        }
        for card in c.cards {
            assert!(c.metal.contains_rect(card), "scale {scale}: {card:?}");
        }
        let in_card = |card: HeaderCard, rects: &[Rect]| {
            for r in rects {
                assert!(c.card(card).contains_rect(*r), "scale {scale}: {card:?} {r:?}");
            }
        };
        in_card(HeaderCard::Transport, &[c.mode[0], c.mode[1], c.play, c.record, c.bpm, c.master]);
        in_card(HeaderCard::Transport, &[c.panic, c.metronome, c.tap]);
        in_card(HeaderCard::Pattern, &[c.pattern, c.beats, c.song()]);
        in_card(HeaderCard::Pattern, &c.pattern_buttons);
        let transport = c.card(HeaderCard::Transport);
        let in_band = |r: Rect| r.y >= transport.y && r.bottom() <= transport.y + CARD_HEAD * scale;
        assert!(in_band(c.panic) && in_band(c.metronome) && in_band(c.tap), "scale {scale}: the live buttons");
        in_card(HeaderCard::Kit, &[c.kit]);
        in_card(HeaderCard::View, &c.views);
    }
}

#[test]
fn the_live_bar_sits_between_the_footer_bands_and_the_info_line_and_holds_its_controls() {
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
        assert!(bar.metal.bottom() <= crate::frame::info_line(height, scale), "scale {scale}: the info line");
        assert!(bar.metal.contains_rect(bar.card) && bar.metal.contains_rect(bar.generate_card), "scale {scale}");
        assert!(bar.generate_card.right() < bar.card.x, "scale {scale}: the cards apart");
        assert!(bar.card.right() < bar.tries.card.x && bar.metal.contains_rect(bar.tries.card), "scale {scale}");
        let apart = |a: &Rect, b: &Rect| a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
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
        let tries: Vec<Rect> = bar.tries.places.into_iter().chain([bar.tries.keep]).collect();
        for (card, controls) in [(bar.generate_card, &generation), (bar.card, &live), (bar.tries.card, &tries)] {
            for (i, a) in controls.iter().enumerate() {
                assert!(card.contains_rect(*a), "scale {scale}: {a:?}");
                for b in &controls[i + 1..] {
                    assert!(apart(a, b), "scale {scale}: {a:?} {b:?}");
                }
            }
        }
        let band = |r: Rect| r.bottom() <= bar.card.y + CARD_HEAD * scale;
        assert!(band(bar.perform) && band(bar.evolve), "scale {scale}: the LEDs in the band");
        assert!(bar.perform.right() < bar.evolve.x, "scale {scale}");
        // The song view's title in the band, where it has no LED: the SONG
        // badge, then ARRANGE; its buttons under the band.
        assert!(bar.card.contains_rect(badge_chip(bar.title_x, bar.text_y, SONG_BADGE, scale)), "scale {scale}");
        let title_end = after_badge(bar.title_x, SONG_BADGE, scale) + text_width(ARRANGE_TITLE, scale);
        assert!(title_end < bar.card.right(), "scale {scale}");
        let under_band = |r: &Rect| r.y >= bar.card.y + CARD_HEAD * scale;
        assert_eq!(SongButton::arrange().count(), bar.arrange.len(), "a place for each button");
        for (i, a) in bar.arrange.iter().enumerate() {
            assert!(bar.card.contains_rect(*a) && under_band(a), "scale {scale}: {a:?}");
            assert!(bar.arrange[i + 1..].iter().all(|b| apart(a, b)), "scale {scale}: {a:?}");
        }
        assert!(bar.triggers.as_flattened().iter().chain([&bar.gate]).all(under_band), "scale {scale}: the triggers");
        assert!(bar.title_x + text_width(PERFORM_LABEL, scale) < bar.evolve.x, "scale {scale}");
        // Only its height moves the bar, and only down.
        let taller = live_bar(width + 100, height + 100, scale);
        assert_eq!((taller.card.x, taller.card.w, taller.card.y), (bar.card.x, bar.card.w, bar.card.y + 100));
    }
}

#[test]
fn the_header_fills_the_window_up_to_the_right_margin() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let (smallest, _) = min_window_size(scale, Shown::all());
        for width in [smallest, smallest + 1, 2 * smallest] {
            let c = header_controls(width, scale);
            assert_eq!(c.width(scale), width, "scale {scale}: no empty metal at the right");
            assert!(c.spectrum(scale).right() < c.card(HeaderCard::Kit).x, "scale {scale}: the spectrum in its card");
        }
        let narrow = header_controls(0, scale);
        assert_eq!(header_controls(narrow.width(scale) - 1, scale), narrow, "scale {scale}: never narrower");
    }
}

#[test]
fn the_dj_stands_before_the_cards_or_nowhere() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        assert!(crate::theme::set_scheme(1));
        let narrow = live_bar(0, 0, scale);
        let (width, height) = (narrow.width(scale) + 200 * scale, 600 * scale);
        let flat = live_bar(width, height, scale);
        assert_eq!(flat.dj, None, "{scale}: only in the cartoon look");
        assert!(crate::theme::set_scheme(crate::theme::CARTOON));
        assert_eq!(live_bar(0, 0, scale), narrow, "{scale}: no room, the same bar");
        let bar = live_bar(width, height, scale);
        let dj = bar.dj.unwrap();
        assert!(dj.right() < bar.generate_card.x && bar.width(scale) <= width, "{scale}: before the cards");
        assert!(bar.metal.contains_rect(dj), "{scale}: on the metal");
        assert_eq!((bar.card.w, bar.card.y), (flat.card.w, flat.card.y), "{scale}: the same cards");
        let (smallest, height) = min_window_size(scale, Shown::all());
        assert!(live_bar(smallest, height, scale).dj.is_some(), "{scale}: room in the smallest window");
    }
}

#[test]
fn the_logo_sits_on_the_metal_before_the_play_card_which_starts_with_the_grid() {
    for quarters in 4..=Scale::MAX.quarters() {
        let scale = Scale::from_quarters(quarters);
        let c = header_controls(0, scale);
        let (logo, play) = (c.logo, c.card(HeaderCard::Transport));
        assert!(logo.x >= c.metal.x && logo.right() < play.x, "{scale}: on the metal, left of PLAY");
        let (_, _, grid_left) = super::layout::grid_columns(margin(scale), scale);
        assert_eq!(play.x, grid_left, "{scale}: PLAY over the grid's first step");
        assert!(logo.y >= play.y && logo.bottom() <= play.bottom(), "{scale}: within the card's height");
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
            lane_lfo: None,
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
        draw(&mut canvas, &view, &mut crate::song_view::GroundCache::default(), Scale::ONE);
    }
}

#[test]
fn a_note_fills_its_cell_as_high_as_it_is_loud() {
    let filled = |velocity: f64| {
        let (w, h) = (10usize, 40usize);
        let mut pixels = vec![0; w * h];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        let note = Note { velocity, ..Note::default() };
        let track = ordrumbox_core::Track::new("KICK", 4, 4);
        NoteLook::new(&track).draw_note(&mut canvas, Rect::new(0, 0, 10, 40), &note, 1);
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
        assert_eq!(name.bottom(), list.y, "scale {scale}: just above the list");
        assert!(name.right() <= lane.x, "scale {scale}: left of the bars");
        assert_eq!(list.bottom(), lane.bottom(), "scale {scale}: at the bars' foot");
        assert_eq!(list.w, add.w, "scale {scale}: as wide as the add-track button");
        let under = add.bottom();
        assert!(lane.y >= under && lane.y - under < 10 * scale, "scale {scale}: just under the add-track button");
        assert_eq!(lane.h, MAX_LANE * scale, "scale {scale}: no taller than its cap by itself");
        assert!(lane.bottom() < automatic.bottom, "scale {scale}: the room left stays under it");
        let edge = automatic.lane_edge_rect();
        assert_eq!(edge.y, lane.bottom(), "scale {scale}: the edge under the bars");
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
            assert!(edge.bottom() <= below, "scale {scale}, note editor {note_editor}: {edge:?}");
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
                    assert_eq!(body.note.bottom(), body.main_bottom);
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
            instruments: vec!["KICK"; samples.len()],
            users: vec![vec!["KICK".into(), "CRASH".into()]],
            levels: vec![0.5; 30],
            selected: 39,
            first: 24,
            facts: vec![("Pitch", "A4 0ct".into()); KIT_FACTS],
            envelope: &envelope,
            overlay: Overlay::new(&Shape { duration_ms: 100.0, end_ms: 100.0, decay_ms: 50.0, ..Shape::default() }),
            is_table_shown: true,
        };
        draw_kit(&mut canvas, &kit, &KitLayout::new(w as i32, h as i32, Scale::ONE, 0));
    }
    let layout = KitLayout::new(1024, 640, Scale::ONE, 0);
    // The columns in order, the instrument select inside its row, and the
    // measurements right of the controls on the sample's side of the row.
    assert!(layout.left < layout.number_x && layout.number_x < layout.name_x && layout.name_x < layout.instrument_x);
    let meter = layout.meter_rect(1);
    assert!(meter.right() < layout.number_x);
    assert!(meter.y >= layout.list_top + layout.row && meter.bottom() <= layout.list_top + 2 * layout.row);
    let select = layout.instrument_rect(1);
    let auto = layout.auto_rect(1);
    assert!(select.right() < auto.x && auto.right() < layout.users_x);
    assert!(select.y >= layout.list_top + layout.row && select.bottom() <= layout.list_top + 2 * layout.row);
    assert!(layout.desc_rect(KIT_DESC_LINES - 1).y < layout.table_card().y);
    let controls = layout.controls_area();
    assert!(layout.table_card().x < controls.x && controls.right() < layout.facts_x);
    assert!(layout.facts_bottom() <= layout.table_card().y + layout.table_card().h);
    assert_eq!(layout.sample_at(0, 40, layout.left + 2, layout.list_top + 1), Some(0));
    assert_eq!(layout.sample_at(0, 1, layout.left + 2, layout.list_top + layout.row + 1), None);
    assert_eq!(layout.sample_at(0, 40, layout.sample_x + 2, layout.detail_y), None);
    // The kit's card above the row the table and the sample share, the
    // waveform's card below it; the rows and the sample's screen inside theirs.
    let (kit_card, table_card, sample_card, wave_card) =
        (layout.kit_card(), layout.table_card(), layout.sample_card(), layout.wave_card());
    assert!(kit_card.bottom() < table_card.y);
    assert_eq!(table_card.y, sample_card.y);
    assert_eq!(table_card.bottom(), sample_card.bottom());
    assert!(table_card.right() < sample_card.x);
    assert!(wave_card.y > table_card.bottom() && wave_card.w > table_card.w);
    assert!(wave_card.bottom() <= layout.bottom);
    assert!(table_card.y + layout.head_h() < layout.list_top);
    assert!(layout.list_top + layout.list_rows * layout.row <= table_card.bottom());
    assert!(sample_card.y + layout.head_h() < layout.detail_y);
    let (facts, wave) = (layout.facts_screen(), layout.envelope_rect());
    assert!(facts.right() <= sample_card.right() && facts.bottom() <= sample_card.bottom());
    assert!(facts.bottom() < wave.y);
    assert!(wave.y >= wave_card.y && wave.bottom() <= wave_card.bottom());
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
            instruments: vec!["KICK"; sample_count],
            users,
            levels: vec![0.0; sample_count],
            selected: 0,
            first: 0,
            facts: vec![("Pitch", "A4".into()); KIT_FACTS],
            envelope: &envelope,
            overlay: Overlay::new(&Shape::default()),
            is_table_shown: true,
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
        assert!(r.y >= layout.row_top(2) && r.bottom() <= layout.row_top(3), "{b:?} inside its row");
    }
    let (mute, auto) = (layout.box_rect(2, TrackBox::Mute), layout.box_rect(2, TrackBox::Auto));
    assert!(auto.x == mute.x && auto.y > mute.bottom(), "auto under mute");
    assert_eq!(layout.spot_at(pattern, layout.name_x + 2, y), Some(Spot::Name(2)));
    assert_eq!(layout.spot_at(pattern, layout.volume_x + 2, y), Some(Spot::Row(2)));
    assert!(layout.volume_rect(2).contains(layout.volume_x + 2, y));
    assert_eq!(layout.spot_at(pattern, layout.grid_left - 1, y), Some(Spot::Row(2)), "around the slider");
    assert_eq!(layout.spot_at(pattern, layout.left + 1, layout.row_top(2)), Some(Spot::Row(2)), "around the boxes");
    assert_eq!(layout.spot_at(pattern, layout.left - 2, y), Some(Spot::Row(2)), "the VU stripe");
    assert_eq!(layout.spot_at(pattern, layout.left - 9, y), None, "the margin outside the stripe");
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
    assert!(theme::set_scheme(1), "the flat look marks them in the scheme's colours");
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
    let comp = crate::editors::FX_DEFS.iter().position(|fx| fx.key == "compMix").unwrap();
    let mark = |i: usize, fx: usize| {
        let r = layout.fx_mark_rect(i, fx).unwrap();
        assert!(r.y > layout.volume_rect(i).center().1, "under the slider's centre");
        assert!(r.bottom() <= layout.row_top(i) + layout.row, "in its row");
        pixels[(r.y * width + r.x + r.w / 2) as usize]
    };
    assert_eq!(mark(0, comp), crate::theme::LIVE);
    assert_eq!(mark(0, 0), crate::theme::line(), "the reverb is off");
    assert_eq!(mark(1, comp), crate::theme::line());
}

#[test]
fn the_mouse_finds_each_effect_mark_of_a_row_and_nothing_beside_them() {
    let library = library();
    let pattern = library.patterns.first().unwrap();
    let layout = Layout::new(1024, 640, Scale::ONE, pattern, 0, BeatWindow::default(), None);
    for effect in 0..crate::editors::FX_COUNT {
        let mark = layout.fx_mark_rect(0, effect).unwrap();
        let (x, y) = mark.center();
        assert_eq!(layout.fx_mark_at(0, x, y), Some((effect, mark)));
    }
    let slider = layout.volume_rect(0);
    assert_eq!(layout.fx_mark_at(0, slider.x, slider.y), None, "the slider's top is its own");
    let last = layout.fx_mark_rect(0, crate::editors::FX_COUNT - 1).unwrap();
    assert_eq!(layout.fx_mark_at(0, last.right() + 4, last.y), None, "past the last mark");
}

#[test]
fn the_focused_track_stands_out_in_the_list_and_its_steps() {
    assert!(theme::set_scheme(1), "the flat look frames the list with the accent");
    let library = library();
    let pattern = library.patterns.first().unwrap();
    let layout = Layout::new(1024, 640, Scale::ONE, pattern, 0, BeatWindow::default(), None);
    let (width, height) = (1024usize, 640usize);
    let draw_at = |track: usize| {
        let mut pixels = vec![0; width * height];
        let mut canvas = Canvas::new(&mut pixels, width, height);
        let view = View {
            pattern: Some(pattern),
            playhead: None,
            song: None,
            main: MainView::Grid,
            sounds: Vec::new(),
            right: 0,
            grid: GridPlace::default(),
            note_drop: None,
            ruler_marks: crate::pattern_ruler::RulerMarks::default(),
            note_editor: false,
            lane: (None, 0),
            lane_lfo: None,
            levels: Vec::new(),
            track_drop: None,
            live_muted: 0,
            switches: Vec::new(),
            switches_taken_back: Vec::new(),
            hint: None,
            hovered_track: None,
            cursor: Some(StepAt { track, beat: 0, step: 0 }),
            selected: None,
            zone: None,
            message: "",
            status: &[],
        };
        draw_grid(&mut canvas, pattern, &view, &layout);
        pixels
    };
    let focused_first = draw_at(0);
    let focused_second = draw_at(1);
    let frame_x = (layout.left - 4 * Scale::ONE) as usize;
    let row_y = |i: usize| usize::try_from(layout.row_top(i) + layout.row / 2).unwrap();
    assert_eq!(focused_first[row_y(0) * width + frame_x], theme::selection(), "the focused list framed");
    assert_ne!(focused_first[row_y(1) * width + frame_x], theme::selection(), "the other list not framed");
    assert_eq!(focused_second[row_y(1) * width + frame_x], theme::selection());
    // An empty step of the focused track is shaded with the selected row.
    let cell = layout.cell_rect(1, 0, 1, &pattern.tracks[1]).unwrap();
    let px = usize::try_from(cell.y + cell.h / 2).unwrap() * width + usize::try_from(cell.x + cell.w / 2).unwrap();
    assert_ne!(focused_first[px], focused_second[px], "the focused track's steps are shaded");
    assert_eq!(
        focused_second[px],
        theme::mix(theme::cell(), theme::selected_row(), 0.6),
        "the steps keep the selected ground"
    );
}

#[test]
fn a_sample_s_character_takes_its_room_from_the_name_only() {
    for scale in [Scale::ONE, Scale::whole(2)] {
        let (w, h) = min_window_size(scale, Shown::all());
        let [flat, cartoon] = [1, theme::CARTOON].map(|number| {
            assert!(theme::set_scheme(number));
            KitLayout::new(w, h, scale, 0)
        });
        assert!(cartoon.name_x >= flat.name_x + kit::KIT_ROW * scale, "{scale}: room for it");
        assert_eq!(cartoon.instrument_rect(0), flat.instrument_rect(0), "{scale}: the same columns");
        assert_eq!((cartoon.users_x, cartoon.number_x), (flat.users_x, flat.number_x));
    }
}

#[test]
fn a_click_takes_the_cell_drawn_under_it_at_every_width() {
    let library = library();
    let pattern = &library.patterns[0];
    for width in 900..960 {
        let layout = Layout::new(width, 640, Scale::ONE, pattern, 0, BeatWindow::default(), None);
        let y = layout.row_top(2) + layout.row / 2;
        let steps_per_beat = pattern.tracks[2].steps_per_beat();
        for step in 0..layout.beats() * steps_per_beat {
            let x = layout.step_x(i64::from(step), steps_per_beat);
            let cell = |step: i32| Spot::Cell { track: 2, beat: step / steps_per_beat, step: step % steps_per_beat };
            assert_eq!(layout.spot_at(pattern, x, y), Some(cell(step)), "{width}: step {step}");
            if step > 0 {
                assert_eq!(layout.spot_at(pattern, x - 1, y), Some(cell(step - 1)), "{width}: before step {step}");
            }
        }
    }
}

#[test]
fn a_notice_keeps_its_frame_as_it_scrolls() {
    let lines: Vec<String> = (0..200).map(|i| "x".repeat(60 + i % 41)).collect();
    let (width, height) = (1000, 400);
    let frame = |scroll: usize| {
        let mut pixels = vec![0; width * height];
        let mut canvas = Canvas::new(&mut pixels, width, height);
        draw_notice_scrolled(&mut canvas, "Keys", &lines, scroll, Scale::ONE);
        let is_drawn = |x: &usize| (0..height).any(|y| pixels[y * width + x] != 0);
        ((0..width).find(is_drawn), (0..width).rev().find(is_drawn))
    };
    let first = frame(0);
    assert!(first.0.is_some());
    for scroll in 1..45 {
        assert_eq!(frame(scroll), first, "from line {scroll}");
    }
}

#[test]
fn a_toast_too_long_says_it_is_cut() {
    let message = "not exported: /a/long/path/".repeat(20);
    let (rect, text) = notice::toast_layout(600, &message, 300, Scale::ONE);
    assert!(text.ends_with(crate::font::ELLIPSIS), "{text}");
    assert!(rect.x >= 0 && rect.right() <= 600);
}

#[test]
fn the_help_line_of_a_view_names_the_key_that_leaves_it() {
    let lines = [
        (ViewButton::Orbit, ORBIT_HELP),
        (ViewButton::PianoRoll, ROLL_HELP),
        (ViewButton::Synth, SYNTH_HELP),
        (ViewButton::Mixer, MIXER_HELP),
        (ViewButton::Stage, STAGE_HELP),
        (ViewButton::Kit, KIT_HELP),
        (ViewButton::Song, SONG_HELP),
    ];
    for (view, help) in lines {
        let keys = crate::menu::written(view.command());
        let key = keys.split(", ").next().unwrap();
        assert!(help.contains(&format!("{key} or Esc")), "{view:?}: {key} in {help}");
    }
}
