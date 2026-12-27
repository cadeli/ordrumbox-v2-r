use super::*;
use crate::canvas::Canvas;
use crate::command::Command;
use crate::overlay_key::OverlayKey;
use crate::panel::{self, GenerationTab, ViewButton};
use crate::play_mode::PlayMode;
use crate::track_state::TrackState;
use crate::ui_input::Button;
use ordrumbox_core::Macro;
use ordrumbox_core::{Library, Styles};
use ordrumbox_engine::SynthPresets;
use ordrumbox_logic::generate;

/// The styles the program ships.
fn factory_styles() -> Styles {
    Styles::from_json(&ordrumbox_core::json::parse(&ordrumbox_test_support::asset_text("styles.json")).unwrap()).0
}

#[test]
fn history_names_an_edit_by_its_label() {
    assert_eq!(history_label(Id::Fx("delayMix")), "Delay Mix");
    assert_eq!(history_label(Id::Fx("saturationMix")), "Saturation Drive");
    assert_eq!(history_label(Id::TrackSelect("delayBeats")), "Delay Beats");
    assert_eq!(history_label(Id::TrackSelect("autoVariant")), "Variant");
    assert_eq!(history_label(Id::Generation("autoPitchChance")), "Pitch");
    assert_eq!(history_label(Id::Generation("hitVariation")), "Hit Variation");
    assert_eq!(history_label(Id::Compose("composeSyncopation")), "Syncopation");
    assert_eq!(history_label(Id::Loop("loopLength")), "Loop Length");
    assert_eq!(history_label(Id::Toggle("pitchScaleLock")), "Scale Lock");
    assert_eq!(history_label(Id::NoteSpin("euclideanPulses")), "Pulses");
    assert_eq!(history_label(Id::NoteSelect("arpDirection")), "Direction");
    assert_eq!(history_label(Id::NoteKnob("velocity")), "Velocity");
}

use crate::test_support::{SIZE, click};

#[test]
fn the_mouse_over_a_tab_or_a_knob_shows_what_it_is() {
    let mut s = session();
    let (width, height, scale) = SIZE;
    let center = |s: &Session, id: Id| {
        let item = panel::find(&s.panel_layout(width, height, scale).items, id).cloned().expect("shown");
        item.rect.center()
    };
    let (x, y) = center(&s, Id::Tab(EditorTab::Loop));
    assert!(s.control_hover(SIZE, x, y));
    assert_eq!(s.chrome.control_hover.map(|(id, _)| id), Some(Id::Tab(EditorTab::Loop)));
    assert!(!s.control_hover(SIZE, x, y), "unchanged");
    let (x, y) = center(&s, Id::KnobBar("transpose"));
    assert!(s.control_hover(SIZE, x, y));
    let mut pixels = vec![0; (width * height) as usize];
    s.draw(&mut Canvas::new(&mut pixels, width as usize, height as usize), scale);
    // Off every control: no tooltip.
    assert!(s.control_hover(SIZE, 1, height - 1));
    assert_eq!(s.chrome.control_hover, None);
}

#[test]
fn the_mouse_over_an_effect_mark_of_a_row_names_the_effect() {
    let mut s = session();
    let layout = s.grid_layout(SIZE).expect("the grid is shown");
    let slider = layout.volume_rect(0);
    for effect in 0..crate::editors::FX_COUNT {
        let mark = layout.fx_mark_rect(0, effect).expect("the row is tall enough");
        let (x, y) = mark.center();
        assert!(s.control_hover(SIZE, x, y), "a new tooltip from mark to mark");
        let fx = u8::try_from(effect).unwrap();
        assert_eq!(s.chrome.control_hover, Some((Id::TrackFx(0, fx), mark)));
        let title = s.control_tip(Id::TrackFx(0, fx)).map(|[title, _]| title);
        assert_eq!(title.as_deref(), Some(crate::editors::FX_DEFS[effect].label));
    }
    // The slider's handle, above the marks, keeps its own tooltip.
    assert!(s.control_hover(SIZE, slider.x + 1, slider.y + 1));
    assert_eq!(s.chrome.control_hover.map(|(id, _)| id), Some(Id::TrackVolume(0)));
}

#[test]
fn no_control_is_on_the_info_line() {
    let mut s = session();
    let scale = Scale::ONE;
    // The smallest window that holds the layout: a smaller one scrolls.
    let (width, height) = view::min_window_size(scale, view::Shown::all());
    s.set_size((width, height, scale));
    let layout = s.panel_layout(width, height, scale);
    let y = crate::frame::info_line(height, scale);
    for y in y..y + 10 * scale {
        assert!(crate::frame::on_info_line(y, height, scale));
        for x in 0..width {
            assert!(crate::panel::item_at(&layout.items, x, y).is_none(), "a control at {x}, {y}");
        }
    }
}

fn session() -> Session {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","bpm":100,"beatCount":4,"tracks":[{"name":"KICK","notes":[{}]},{"name":"SNARE"}]}]}"#,
    )
    .unwrap();
    let mut session = Session::for_tests(library);
    session.set_size(SIZE);
    session
}

#[test]
fn h_j_k_change_every_track_in_one_undo_step() {
    let mut s = session();
    // No synth patches, no samples: nothing changes.
    s.run(Command::ConvertToSynth);
    assert_eq!(s.message, "no synth presets loaded");
    s.run(Command::RandomSamples);
    assert_eq!(s.message, "no samples loaded");
    assert!(s.editor.history().next_undo().is_none());

    let presets = ordrumbox_core::json::parse(r#"{"BASS0":{},"KICK_SYNTH":{},"SNARE_SYNTH":{}}"#).unwrap();
    s.set_asset_synths(SynthPresets::from_json(&presets).unwrap());
    s.run(Command::ConvertToSynth);
    let tracks = &s.pattern().unwrap().tracks;
    assert!(tracks.iter().all(|t| t.use_synth && !t.auto_assign));
    let keys: Vec<_> = tracks.iter().map(|t| t.synth_preset.as_deref()).collect();
    assert_eq!(keys, [Some("KICK_SYNTH"), Some("SNARE_SYNTH")]);
    assert_eq!(s.message, "all tracks converted to synth presets");
    assert_eq!(s.editor.history().next_undo(), Some("Convert tracks to synth presets"));
    s.run(Command::ConvertToSynth);
    assert_eq!(s.message, "every track already plays its synth preset", "nothing to convert again");

    s.run(Command::AutoAssignAll);
    let tracks = &s.pattern().unwrap().tracks;
    assert!(tracks.iter().all(|t| !t.use_synth && t.auto_assign));
    // One undo brings both tracks back to their synth.
    s.run(Command::Undo);
    assert!(s.pattern().unwrap().tracks.iter().all(|t| t.use_synth));
}

#[test]
fn a_synth_track_shows_none_as_its_sample() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","tracks":[{"name":"BASS","useSynth":true,"synthPreset":"b"},{"name":"KICK"}]}]}"#,
    )
    .unwrap();
    let s = Session::for_tests(library);
    let shown = |t| s.track_view(t).map(|v| v.samples.labels[v.samples.selected].clone());
    assert_eq!(shown(0).as_deref(), Some("none"));
    assert_eq!(shown(1).as_deref(), Some("— no samples —"));
}

#[test]
fn every_track_editor_tab_fits_the_smallest_window() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"name":"p","beatCount":4,"tracks":[{"name":"KICK","notes":[{}]},{"name":"SNARE","autoMode":true}]}]}"#,
    )
    .unwrap();
    let mut s = Session::for_tests(library);
    s.status = vec!["a status line".into()];
    let mut tallest = 0;
    for scale in (Scale::ONE.quarters()..=Scale::MAX.quarters()).map(Scale::from_quarters) {
        let (width, height) = view::min_window_size(scale, view::Shown::all());
        let body = view::Body::new(width, height, scale, s.track_editor_width(width, scale), 1, true);
        for (track, tab, sub, advanced) in (0..2).flat_map(|t| {
            EditorTab::ALL.into_iter().flat_map(move |tab| {
                GenerationTab::ALL.into_iter().flat_map(move |sub| [false, true].map(|a| (t, tab, sub, a)))
            })
        }) {
            s.editors.tab = tab;
            s.editors.generation_tab = sub;
            s.editors.generation_advanced = advanced;
            s.selection.cursor = Some(ordrumbox_logic::block::StepAt { track, beat: 0, step: 0 });
            let mut layout = s.panel_layout(width, height, scale);
            // The live bar under the panels is not theirs.
            layout.items.retain(|i| i.rect.y < body.panels_bottom);
            let bottom = (layout.items.iter())
                .filter(|i| i.rect.x >= width - layout.right)
                .filter(|i| !matches!(i.kind, Kind::Panel | Kind::Card))
                .map(|i| i.rect.bottom())
                .max()
                .unwrap();
            assert!(bottom <= body.main_bottom, "scale {scale} tab {tab:?}/{sub:?}: {bottom}");
            if scale == Scale::ONE {
                tallest = tallest.max(bottom - frame::body_top(scale));
            }
            // The note editor, under the grid: inside its strip.
            let strip = body.note;
            for item in layout.items.iter().filter(|i| i.rect.x < width - layout.right && i.rect.y >= strip.y) {
                if matches!(item.kind, Kind::Panel | Kind::Card) {
                    continue;
                }
                let r = item.rect;
                assert!(r.bottom() <= body.main_bottom, "scale {scale}: {r:?}");
                assert!(r.right() <= strip.right(), "scale {scale}: {r:?}");
            }
        }
        let c = view::header_controls(width, scale);
        let right = |r: panel::Rect| r.right();
        assert!(right(c.track_editor) <= width && right(c.note_editor) <= width, "scale {scale}");
    }
    // The constant is the tallest tab, not more: the window is no taller than it needs.
    assert_eq!(tallest, view::TRACK_EDITOR_HEIGHT);
}

#[test]
fn the_mode_switch_goes_between_the_pattern_and_the_song() {
    let mut s = session();
    let c = view::header_controls(SIZE.0, Scale::ONE);
    let lit = |s: &Session| {
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        [PlayMode::Pattern, PlayMode::Song].map(|mode| {
            match panel::find(&items, Id::Mode(mode)).map(|item| &item.kind) {
                Some(Kind::Nav { active, .. }) => *active,
                other => panic!("mode {mode:?}: {other:?}"),
            }
        })
    };
    assert_eq!(lit(&s), [true, false]);
    click(&mut s, c.mode[1].x + 2, c.mode[1].y + 2);
    s.mouse_up();
    assert!(s.is_song_view_open());
    assert_eq!(lit(&s), [false, true]);
    // Again: nothing changes. The pattern's button brings the grid back.
    click(&mut s, c.mode[1].x + 2, c.mode[1].y + 2);
    s.mouse_up();
    assert!(s.is_song_view_open());
    click(&mut s, c.mode[0].x + 2, c.mode[0].y + 2);
    s.mouse_up();
    assert!(!s.is_song_view_open());
    assert_eq!(lit(&s), [true, false]);
    // The views, the song panel included, leave the mode as it is.
    s.run(crate::command::Command::SongView);
    assert!(s.is_song_view_open());
    assert_eq!(lit(&s), [true, false]);
    for view in [ViewButton::Grid, ViewButton::PianoRoll, ViewButton::Synth, ViewButton::Mixer, ViewButton::Song] {
        s.show_view(view);
        assert_eq!(lit(&s), [true, false], "view {view:?}");
    }
}

#[test]
fn the_song_view_button_shows_the_panel_without_choosing_the_mode() {
    let mut s = session();
    let c = view::header_controls(SIZE.0, Scale::ONE);
    let (_, song) = ViewButton::ALL.into_iter().zip(c.views).find(|(button, _)| *button == ViewButton::Song).unwrap();
    let lit = |s: &Session| {
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        match panel::find(&items, Id::View(ViewButton::Song)).map(|item| &item.kind) {
            Some(Kind::Nav { active, .. }) => *active,
            other => panic!("song view: {other:?}"),
        }
    };
    assert!(!lit(&s));
    click(&mut s, song.x + 2, song.y + 2);
    s.mouse_up();
    assert!(s.is_song_view_open());
    assert!(!s.is_song_mode(), "the view button does not choose the mode");
    assert!(lit(&s));
}

#[test]
fn the_track_and_note_buttons_fold_their_panels_from_every_view() {
    use crate::command::Command;
    let mut s = session();
    let c = view::header_controls(SIZE.0, Scale::ONE);
    let lit = |s: &Session| {
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        [(Command::TrackEditor, c.track_editor), (Command::NoteEditor, c.note_editor)].map(|(command, rect)| {
            match panel::find(&items, Id::Command(command)) {
                Some(item) if item.rect == rect => matches!(item.kind, Kind::Nav { active: true, .. }),
                other => panic!("{command:?}: {other:?}"),
            }
        })
    };
    for view in [ViewButton::Grid, ViewButton::PianoRoll, ViewButton::Song] {
        s.show_view(view);
        let shown = [s.is_track_editor_shown(), s.note_editor_shown()];
        assert_eq!(lit(&s), shown, "view {view:?}");
        for (i, rect) in [c.track_editor, c.note_editor].into_iter().enumerate() {
            click(&mut s, rect.x + 2, rect.y + 2);
            s.mouse_up();
            if i == 1 && !s.edits_notes() {
                assert_eq!(lit(&s), shown, "view {view:?}: it has no notes to edit");
                assert!(s.message.contains("under the grid"), "{}", s.message);
                continue;
            }
            let mut toggled = shown;
            toggled[i] = !toggled[i];
            assert_eq!([s.is_track_editor_shown(), s.note_editor_shown()], toggled, "view {view:?}");
            assert_eq!(lit(&s), toggled, "view {view:?}: lit as shown, in place");
            click(&mut s, rect.x + 2, rect.y + 2);
            s.mouse_up();
            assert_eq!(lit(&s), shown, "view {view:?}: back");
        }
        assert!(!s.is_song_mode(), "view {view:?}: the panels leave the mode as it is");
    }
    // Folded away, the view buttons stay where they were.
    let views = |s: &Session| {
        let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
        ViewButton::ALL.map(|button| panel::find(&items, Id::View(button)).map(|item| item.rect))
    };
    s.show_view(ViewButton::Grid);
    let before = views(&s);
    s.run(Command::SimpleView);
    assert_eq!(lit(&s), [false, false]);
    assert_eq!(views(&s), before);
}

#[test]
fn the_tempo_knob_is_the_songs_in_song_mode_else_the_sessions() {
    let mut s = session();
    let (x, y) = view::header_controls(SIZE.0, Scale::ONE).bpm.center();
    s.show_mode(PlayMode::Song);
    s.run(crate::command::Command::NewSong);
    *s.chrome.widgets.entry_mut().unwrap().text_mut().unwrap() = "verse".into();
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert!(s.is_song_view_open());
    let song_bpm = s.song().unwrap().bpm;
    assert!(s.wheel(SIZE, x, y, 2, false, false));
    assert_eq!((s.song().unwrap().bpm, s.editor.library().bpm), (song_bpm + 2.0, 100.0));
    // The grid in song mode: still the song's.
    s.run(crate::command::Command::SongView);
    assert!(!s.is_song_view_open());
    assert!(s.wheel(SIZE, x, y, 1, false, false));
    assert_eq!((s.song().unwrap().bpm, s.editor.library().bpm), (song_bpm + 3.0, 100.0));
    // The pattern mode takes the song's tempo on, and turns its own.
    s.show_mode(PlayMode::Pattern);
    assert_eq!(s.editor.library().bpm, song_bpm + 3.0);
    assert!(s.wheel(SIZE, x, y, 3, false, false));
    assert_eq!((s.song().unwrap().bpm, s.editor.library().bpm), (song_bpm + 3.0, song_bpm + 6.0));
}

#[test]
fn header_controls_set_tempo_length_and_generation() {
    let mut s = session();
    let c = view::header_controls(SIZE.0, Scale::ONE);
    // The tempo knob: the wheel steps it, a typed number sets it (its
    // right-click menu's "Type a value...").
    let (x, y) = c.bpm.center();
    assert!(s.wheel(SIZE, x, y, 3, false, false));
    assert_eq!(s.editor.library().bpm, 103.0);
    s.mouse_down(SIZE, x, y, Button::Right, false);
    s.pick(0);
    *s.chrome.widgets.entry_mut().unwrap().text_mut().unwrap() = "140".into();
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert_eq!(s.editor.library().bpm, 140.0);
    // The beats list: 8.
    let (x, y) = c.beats.center();
    click(&mut s, x, y);
    for _ in 0..4 {
        s.panel_key(SIZE, PanelKey::Down, false, false);
    }
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert_eq!(s.pattern().unwrap().beat_count, 8);
    // EVOLVE's LED: every track in auto mode, the LED lit. The window of the
    // tests is under the smallest one: a short tab leaves the live bar clear.
    s.editors.tab = EditorTab::Loop;
    let (x, y) = view::live_bar(SIZE.0, SIZE.1, Scale::ONE).evolve.center();
    click(&mut s, x, y);
    assert!(s.pattern().unwrap().tracks.iter().all(|t| t.auto_mode));
    let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
    assert_eq!(panel::find(&layout.items, Id::AutoAll).unwrap().kind, Kind::Led { on: true });
}

#[test]
fn the_header_cards_run_the_pattern_commands_and_set_its_key_and_scale() {
    let mut s = session();
    let c = view::header_controls(SIZE.0, Scale::ONE);
    // NEW, then DUP: two patterns more, the copy shown.
    let [.., new, dup, _] = c.pattern_buttons;
    click(&mut s, new.center().0, new.center().1);
    s.mouse_up();
    click(&mut s, dup.center().0, dup.center().1);
    s.mouse_up();
    assert_eq!((s.editor.library().patterns.len(), s.pattern_index), (3, 2));
    // ◄ and ►: the pattern before, the one after, one click each.
    let [previous, next, ..] = c.pattern_buttons;
    click(&mut s, previous.center().0, previous.center().1);
    s.mouse_up();
    assert_eq!(s.pattern_index, 1);
    click(&mut s, next.center().0, next.center().1);
    s.mouse_up();
    assert_eq!(s.pattern_index, 2);
    s.step_pattern(-2);
    // QUANT opens the quantize card over the whole pattern.
    let g = view::live_bar(SIZE.0, SIZE.1, Scale::ONE).generate;
    let quantize = g.edit_buttons[0];
    click(&mut s, quantize.center().0, quantize.center().1);
    s.mouse_up();
    assert!(matches!(s.chrome.overlay, Some(super::super::session_overlay::Overlay::NoteTool(_))));
    s.chrome.overlay = None;
    // The key spin's ▲ and the scale chosen: written to the pattern, one
    // undo step each, no note changed.
    let lines = s.pattern().unwrap().tracks.clone();
    s.wheel(SIZE, g.key.center().0, g.key.center().1, 1, false, false);
    assert_eq!(generate::pattern_key(s.pattern().unwrap()), 1.0);
    assert_eq!(s.editor.history().next_undo(), Some("Set key → +1"));
    s.select(Id::PatternScale, "dorian");
    assert_eq!(generate::pattern_scale(s.pattern().unwrap()).as_deref(), Some("dorian"));
    assert_eq!(s.pattern().unwrap().tracks, lines);
    // DRUMS: new drum lines, once: no track goes into auto mode.
    let drums = g.parts[0];
    click(&mut s, drums.center().0, drums.center().1);
    s.mouse_up();
    assert_eq!(s.editor.history().next_undo(), Some("Generate drums"));
    assert!(s.pattern().unwrap().tracks.iter().all(|t| !t.auto_mode));
}

#[test]
fn the_perform_led_shows_and_turns_perform_on_and_off() {
    let mut s = session();
    let bar = view::live_bar(SIZE.0, SIZE.1, Scale::ONE);
    let led = |s: &Session| {
        panel::find(&s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items, Id::Command(Command::PerformAuto))
            .map(|i| i.kind.clone())
    };
    assert_eq!(led(&s), Some(Kind::Led { on: false }));
    let perform = bar.perform;
    assert!(perform.right() < bar.title_x, "left of its label");
    click(&mut s, perform.center().0, perform.center().1);
    s.mouse_up();
    assert!(s.is_perform_auto());
    assert_eq!(led(&s), Some(Kind::Led { on: true }));
    s.run(Command::Undo);
    assert_eq!(led(&s), Some(Kind::Led { on: false }), "one undo step");
}

#[test]
fn auto_and_lock_exclude_each_other_on_a_track() {
    let mut s = session();
    s.toggle_track_state(Some(0), TrackState::Auto);
    assert_eq!(TrackState::of(s.track(0).unwrap()), TrackState::Auto);
    // Locking takes the track out of auto mode, one undo step.
    s.toggle_track_state(Some(0), TrackState::Locked);
    let kick = s.track(0).unwrap();
    assert!(kick.compose_lock && !kick.auto_mode);
    assert_eq!(s.editor.history().next_undo(), Some("Lock on KICK"));
    // Again: back to manual.
    s.toggle_track_state(Some(0), TrackState::Locked);
    assert_eq!(TrackState::of(s.track(0).unwrap()), TrackState::Manual);
    s.run(Command::Undo);
    assert_eq!(TrackState::of(s.track(0).unwrap()), TrackState::Locked);
}

#[test]
fn an_empty_style_in_the_file_regenerates_in_the_header_s_style() {
    let (library, _) =
        Library::parse(r#"{"patterns":[{"name":"p","autoGenre":"","tracks":[{"name":"KICK"},{"name":"SNARE"}]}]}"#)
            .unwrap();
    let mut s = Session::for_tests(library);
    s.generators.styles = factory_styles();
    s.generators.style = Some("reggae".to_owned());
    s.regenerate_pattern();
    assert_eq!(s.message, "generated in reggae", "not a style drawn at random");
}

#[test]
fn a_pattern_in_the_chosen_style_and_its_drum_track_composed_from_the_gen_tab() {
    let mut s = session();
    s.generators.styles = factory_styles();
    s.update();
    // The header's style list keeps reggae, no note changed; ♫ makes the pattern in it.
    let before = s.pattern().unwrap().tracks.clone();
    s.select(Id::StyleList, "reggae");
    assert_eq!(s.pattern().unwrap().tracks, before);
    assert_eq!(s.editor.history().next_undo(), Some("Set style → reggae"));
    let (x, y) =
        panel::find(&s.panel_layout(SIZE.0, SIZE.1, Scale::ONE).items, Id::GeneratePattern).unwrap().rect.center();
    click(&mut s, x, y);
    assert_eq!(s.message, "generated in reggae");
    let pattern = s.pattern().unwrap();
    assert_eq!(pattern.extra.get(generate::STYLE_KEY).and_then(|g| g.as_str()), Some("reggae"));
    assert_eq!(pattern.tracks[0].name, "KICK");
    assert_eq!(pattern.tracks[0].notes.iter().map(|n| (n.beat, n.step)).collect::<Vec<_>>(), [(2, 0)]);
    assert!(pattern.tracks.iter().all(|t| t.name != "TOM"));

    // The Generate tab of the KICK: the style's hits, then the track's own.
    s.editors.tab = EditorTab::Generate;
    let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
    let hits = panel::find(&layout.items, Id::Compose("composeHitsPerMeasure")).unwrap();
    assert!(matches!(&hits.kind, Kind::Value { value, text, .. } if *value == 1.0 && text == "1*"));
    s.set_value(Id::Compose("composeHitsPerMeasure"), 3.0);
    assert_eq!(s.track(0).unwrap().compose_hits_per_measure, Some(3.0));
    assert_eq!(s.editor.history().next_undo(), Some("Measure Hits on KICK"));
    // ♫: a new line with three kicks, the third beat among them.
    let regenerate = panel::find(&s.panel_layout(SIZE.0, SIZE.1, Scale::ONE).items, Id::Regenerate).unwrap().rect;
    let (x, y) = regenerate.center();
    click(&mut s, x, y);
    let kick = s.track(0).unwrap();
    assert_eq!(kick.notes.len(), 3);
    assert!(kick.notes.iter().any(|n| (n.beat, n.step) == (2, 0)));
    assert!(kick.notes.iter().all(|n| (n.beat, n.step) != (0, 0)), "one drop: never the downbeat");
    // A double-click gives the setting back to the style.
    s.reset_value(Id::Compose("composeHitsPerMeasure"), None);
    assert_eq!(s.track(0).unwrap().compose_hits_per_measure, None);

    // The ENERGY knob changes no note: the next generation follows it,
    // the one-drop's single kick then played twice.
    let lines = s.pattern().unwrap().tracks.clone();
    s.set_value(Id::Macro(Macro::Energy), 60.0);
    s.set_value(Id::Macro(Macro::Energy), 100.0);
    assert_eq!(s.editor.history().next_undo(), Some("Set energy → 100"));
    assert_eq!(s.pattern().unwrap().tracks, lines);
    let layout = s.panel_layout(SIZE.0, SIZE.1, Scale::ONE);
    let hits = panel::find(&layout.items, Id::Compose("composeHitsPerMeasure")).unwrap();
    assert!(matches!(&hits.kind, Kind::Value { text, .. } if text == "1\u{2192}2*"), "{:?}", hits.kind);

    // A locked KICK stays through ♫; the other tracks get new lines.
    // Without a focused track, Lock has nothing to lock.
    s.run(Command::LockTrack);
    assert!(!s.track(0).unwrap().compose_lock);
    s.selection.put_cursor(ordrumbox_logic::block::StepAt::FIRST);
    s.run(Command::LockTrack);
    assert!(s.track(0).unwrap().compose_lock);
    let kick = s.track(0).unwrap().clone();
    let (x, y) =
        panel::find(&s.panel_layout(SIZE.0, SIZE.1, Scale::ONE).items, Id::GeneratePattern).unwrap().rect.center();
    click(&mut s, x, y);
    assert_eq!(s.pattern().unwrap().tracks.iter().find(|t| t.name == "KICK"), Some(&kick));
    assert_eq!(s.editor.history().next_undo(), Some("Generate \"p\""));
}

#[test]
fn the_grid_names_what_each_track_plays() {
    let (library, _) = Library::parse(
        r#"{"patterns":[{"tracks":[{"name":"KICK"},{"name":"BASS","useSynth":true,"synthPreset":"BASS5"},
            {"name":"X","autoAssign":false,"samplePath":"real/x.wav"}]}]}"#,
    )
    .unwrap();
    let s = Session::for_tests(library);
    // No samples loaded: nothing for the kick, the preset, the sample set by hand.
    let labels: Vec<String> = (0..3).map(|t| s.track_sound_label(t)).collect();
    assert_eq!(labels, ["no sound", "synth BASS5", "real/x.wav"]);
    let lines: Vec<(String, String)> = (0..3).map(|t| s.track_sound_lines(t)).map(|l| (l.source, l.name)).collect();
    let owned = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(lines, [owned("", "no sound"), owned("synth", "BASS5"), owned("real", "x")]);
}

#[test]
fn the_pattern_menu_renames_and_describes() {
    let mut s = session();
    s.run(Command::RenamePattern);
    *s.chrome.widgets.entry_mut().unwrap().text_mut().unwrap() = " Verse ".into();
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert_eq!(s.pattern().unwrap().name.as_deref(), Some("Verse"));
    s.run(Command::PatternDescription);
    assert_eq!(s.chrome.widgets.entry().map(|e| e.text()), Some(""));
    s.panel_text('x');
    s.panel_key(SIZE, PanelKey::Space, false, false);
    s.panel_text('y');
    s.panel_key(SIZE, PanelKey::Enter, false, false);
    assert_eq!(s.pattern().unwrap().description, "x y");
    s.undo();
    assert_eq!(s.pattern().unwrap().description, "");
}

#[test]
fn the_track_editor_stays_with_every_main_editor() {
    let mut s = session();
    // The grid: its volume sliders and the track editor together; the
    // master now sits in the header, in every view.
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::TrackVolume(_)))));
    assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::Master("volume")))));
    assert!(layout.right > 0);
    // The song panel folds its own, closed until asked for.
    s.toggle_song_view();
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::SongButton(crate::song_button::SongButton::New)))));
    assert_eq!(layout.right, 0);
    s.toggle_track_editor();
    assert!(s.panel_layout(SIZE.0, SIZE.1, SIZE.2).right > 0);
    // The mixer too.
    s.toggle_song_view();
    s.toggle_mixer();
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::Master(_)))));
    assert!(layout.right > 0);
    // The kit editor opens over the main editor, the header's master stays.
    s.toggle_kit_editor();
    let layout = s.panel_layout(SIZE.0, SIZE.1, SIZE.2);
    assert!(layout.items.iter().any(|i| matches!(i.id, Some(Id::Master("volume")))));
    assert!(layout.right > 0);
}

#[test]
fn factory_reset_opens_a_confirmation_overlay() {
    let mut s = session();
    assert!(!s.overlay_open());
    s.run(Command::FactoryReset);
    assert!(s.overlay_open());
    // Esc cancels without touching anything.
    s.overlay_key(OverlayKey::Escape);
    assert!(!s.overlay_open());
}
