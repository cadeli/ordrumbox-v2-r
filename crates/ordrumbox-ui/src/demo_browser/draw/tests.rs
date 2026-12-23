use super::*;
use ordrumbox_core::Library;

#[test]
fn a_song_tells_its_tempo_and_how_long_it_plays() {
    let text = r#"{"patterns":[{"id":"a","name":"A","tags":["techno","acid"]},{"id":"b","name":"B"}],"songs":[
        {"id":"s","name":"S","bpm":120,"clips":[{"patternId":"a","startMeasure":0,"measureCount":36}]}]}"#;
    let style = DemoStyle::new(Library::parse(text).unwrap().0, "x");
    let details: Vec<String> = (0..4).filter_map(|i| style.item(i)).map(|item| item_detail(&style, item)).collect();
    assert_eq!(
        details,
        ["song, 36 measures, 120 BPM, 1:12", "2 patterns", "pattern, 4 beats: techno, acid", "pattern, 4 beats"]
    );
    let widths = (0..4).filter_map(|i| style.item(i)).map(|item| item_numbers(&style, item).chars().count());
    assert!(widths.into_iter().all(|w| w == TEMPO_CHARS + LENGTH_CHARS), "the columns keep their width");
}

#[test]
fn a_long_description_ends_in_dots_on_its_last_line() {
    let lines = description_lines(&"word ".repeat(100), 20);
    assert_eq!(lines.len(), DESCRIPTION_LINES);
    assert!(lines.last().is_some_and(|l| l.ends_with(font::ELLIPSIS) && l.chars().count() <= 20));
}
