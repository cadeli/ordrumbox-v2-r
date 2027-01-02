//! The new demos of an upgrade: at the start of the program, the patterns and songs of the assets'
//! starter library that the user's library has not been offered yet are added to it (one undo step). The
//! ids offered so far are the `demos` setting of `settings.json`; the first start only records
//! them. A demo that changed or went away in the assets is not touched: Help > Factory reset... does.

use ordrumbox_core::json::{Object, Value};
use ordrumbox_logic::new_demos::{self, KnownDemos};

use super::Session;
use super::session_user_data::read_library;
use ordrumbox_system::store;

/// The setting holding the ids of the demos offered.
const DEMOS_KEY: &str = "demos";
const PATTERNS_KEY: &str = "patterns";
const SONGS_KEY: &str = "songs";

/// The ids `value` holds, those of the wrong type left out and reported;
/// `None` (reported) when it is not a list.
fn ids(value: Option<&Value>, key: &str, issues: &mut Vec<String>) -> Option<Vec<String>> {
    let Some(items) = value.and_then(Value::as_array) else {
        issues.push(format!("settings.json: {DEMOS_KEY}.{key}: not a list, no new demo added"));
        return None;
    };
    let ids = items
        .iter()
        .filter_map(|item| {
            let id = item.as_str().map(str::to_owned);
            if id.is_none() {
                issues.push(format!("settings.json: {DEMOS_KEY}.{key}: {item} is not an id, ignored"));
            }
            id
        })
        .collect();
    Some(ids)
}

/// The demos offered so far; `None` (reported) when the setting cannot
/// tell, so that no demo the user deleted comes back.
fn known_from_json(value: &Value, issues: &mut Vec<String>) -> Option<KnownDemos> {
    let pattern_ids = ids(value.get(PATTERNS_KEY), PATTERNS_KEY, issues);
    let song_ids = ids(value.get(SONGS_KEY), SONGS_KEY, issues);
    Some(KnownDemos { pattern_ids: pattern_ids?, song_ids: song_ids? })
}

fn known_to_json(known: &KnownDemos) -> Value {
    let list = |ids: &[String]| Value::from(ids.iter().map(|id| Value::from(id.as_str())).collect::<Vec<_>>());
    let mut object = Object::new();
    object.insert(PATTERNS_KEY, list(&known.pattern_ids));
    object.insert(SONGS_KEY, list(&known.song_ids));
    Value::from(object)
}

/// "new demos added: A, B, C, D and 2 more" (the names of the first few).
fn added_line(added: &new_demos::AddedDemos) -> String {
    const SHOWN: usize = 4;
    let names: Vec<&str> = added.song_names.iter().chain(&added.pattern_names).map(String::as_str).collect();
    let more = names.len().saturating_sub(SHOWN);
    let shown = names.iter().take(SHOWN).copied().collect::<Vec<_>>().join(", ");
    let more = if more == 0 { String::new() } else { format!(" and {more} more") };
    format!("new demos added: {shown}{more}")
}

impl Session {
    /// At start of the program: add the demos the user's library has not been offered, and keep
    /// the ids of all those of the assets. Nothing when the user's library could not be read: they
    /// are offered once it can.
    pub fn add_new_demos(&mut self) {
        if self.saving.library_path.is_none() {
            return;
        }
        let (Some(settings), Some(_), Some(starter_path)) =
            (self.saving.settings_file.clone(), &self.saving.settings, self.starter_library_path())
        else {
            return;
        };
        let starter = match read_library(&starter_path) {
            Ok((starter, _)) => starter,
            Err(e) => {
                self.status.push(format!("new demos not looked for: {e}"));
                return;
            }
        };
        let saved = self.saving.setting(DEMOS_KEY);
        let all = KnownDemos::of(&starter);
        // None saved (the first start) or a setting that cannot tell: only recorded.
        let mut issues = Vec::new();
        let known = saved.as_ref().and_then(|saved| known_from_json(saved, &mut issues));
        self.status.extend(issues);
        if let Some(known) = &known {
            let mut library = self.editor.library().clone();
            let added = new_demos::add_new_demos(&mut library, &starter, known);
            if !added.is_empty() {
                self.put_grown_library(library, "Add the new demos");
                let line = added_line(&added);
                self.status.push(line.clone());
                self.message = line;
            }
        }
        if known.as_ref() != Some(&all)
            && let Err(e) = store::save_setting(&settings, DEMOS_KEY, known_to_json(&all))
        {
            self.status.push(store::failed("settings not saved", &settings, e));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_known_ids_survive_the_json() {
        let known = KnownDemos { pattern_ids: vec!["a".into(), "b".into()], song_ids: vec!["s".into()] };
        let mut issues = Vec::new();
        assert_eq!(known_from_json(&known_to_json(&known), &mut issues), Some(known));
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn a_wrong_setting_is_reported_and_tells_nothing() {
        let mut issues = Vec::new();
        assert_eq!(known_from_json(&Value::from("x"), &mut issues), None);
        assert_eq!(issues.len(), 2);
        // One list of the two wrong: nothing known either, so that no deleted demo comes back.
        let mut issues = Vec::new();
        let half = ordrumbox_core::json::parse(r#"{"patterns":["a"],"songs":3}"#).unwrap();
        assert_eq!(known_from_json(&half, &mut issues), None);
        assert_eq!(issues, ["settings.json: demos.songs: not a list, no new demo added"]);
    }

    #[test]
    fn the_line_names_the_first_demos_and_counts_the_rest() {
        let added = new_demos::AddedDemos {
            pattern_names: (1..=5).map(|i| format!("P{i}")).collect(),
            song_names: vec!["S".into()],
        };
        assert_eq!(added_line(&added), "new demos added: S, P1, P2, P3 and 2 more");
    }
}
