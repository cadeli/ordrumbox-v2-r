use super::*;
use crate::panel::{Kind, find};
use crate::play_mode::PlayMode;
use crate::scale::Scale;
use ordrumbox_core::{Library, json};
use ordrumbox_engine::SynthPresets;

/// The lines of the tracks: no kit is loaded, so that only the synth sounds.
const KICK: &str = "KICK - no sound";
const SNARE: &str = "SNARE - no sound";
const BASS: &str = "BASS - synth sub";

const SIZE: (i32, i32, Scale) = (1280, 900, Scale::ONE);

/// Three patterns: `a` (KICK, SNARE), `b` (KICK, BASS, a synth track), both
/// in the song, and `c` (CLAP), out of it.
fn session() -> Session {
    let text = r#"{"patterns":[
        {"id":"a","name":"a","beatCount":4,"tracks":[{"name":"KICK"},{"name":"SNARE"}]},
        {"id":"b","name":"b","beatCount":4,"tracks":[{"name":"KICK"},
            {"name":"BASS","useSynth":true,"synthPreset":"sub"}]},
        {"id":"c","name":"c","beatCount":4,"tracks":[{"name":"CLAP"}]}],
        "songs":[{"id":"s","name":"s","clips":[
            {"patternId":"a","startMeasure":0},{"patternId":"b","startMeasure":1}]}]}"#;
    let mut s = Session::for_tests(Library::parse(text).unwrap().0);
    let presets = json::parse(r#"{"sub":{"instrument":"BASS"},"acid":{"instrument":"BASS"}}"#).unwrap();
    s.set_asset_synths(SynthPresets::from_json(&presets).unwrap());
    s
}

/// The lines of the list as drawn, and the one shown.
fn list(s: &Session) -> (Vec<String>, String) {
    let items = s.panel_layout(SIZE.0, SIZE.1, SIZE.2).items;
    match &find(&items, Id::TrackList).unwrap().kind {
        Kind::Select { labels, selected, .. } => (labels.clone(), labels[*selected].clone()),
        other => panic!("{other:?}"),
    }
}

/// The pattern shown and the track edited, by name.
fn edited(s: &Session) -> (String, String) {
    let pattern = s.pattern().unwrap();
    (pattern.id.clone(), pattern.tracks[s.editor_track().unwrap()].name.clone())
}

#[test]
fn in_pattern_mode_the_list_holds_the_tracks_of_the_pattern() {
    let mut s = session();
    s.set_play_mode(PlayMode::Pattern);
    assert_eq!(list(&s), (vec![KICK.into(), SNARE.into()], KICK.into()));
    s.select(Id::TrackList, "1");
    assert_eq!(edited(&s), ("a".into(), "SNARE".into()));
    assert_eq!(list(&s).1, SNARE);
}

#[test]
fn in_song_mode_the_list_holds_the_tracks_of_the_song_and_shows_the_pattern_of_one() {
    let mut s = session();
    s.set_play_mode(PlayMode::Song);
    let names: Vec<String> = [BASS, KICK, SNARE].map(str::to_owned).into();
    assert_eq!(list(&s), (names.clone(), KICK.into()));
    s.select(Id::TrackList, "SNARE");
    assert_eq!(edited(&s), ("a".into(), "SNARE".into()), "the pattern shown has it");
    s.select(Id::TrackList, "BASS");
    assert_eq!(edited(&s), ("b".into(), "BASS".into()));
    s.select(Id::TrackList, "KICK");
    assert_eq!(edited(&s), ("b".into(), "KICK".into()), "b has one too: it stays shown");
    // A pattern out of the song: its track first, then the song's.
    s.show_pattern(2);
    let (labels, shown) = list(&s);
    assert_eq!((labels.len(), shown.as_str()), (4, "CLAP - no sound"));
    assert_eq!(labels[1..], names);
}
