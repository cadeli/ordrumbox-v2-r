//! JSON reader and writer (RFC 8259), with no dependency.
//!
//! Output is byte-compatible with the files of the web version, so a file
//! written here and one written by `JSON.stringify` are identical:
//! - numbers use the ECMAScript `Number#toString` format (`1e+21`, `1e-7`,
//!   `0.000001`, `-0` written `0`, non-finite written `null`);
//! - strings are escaped like `JSON.stringify` (short escapes, `\u00xx` for
//!   other control characters, everything else raw UTF-8);
//! - object keys keep ECMAScript property order: integer-like keys (`"0"`, `"12"`) first
//!   in ascending order, then the other keys in insertion order;
//! - `to_json_pretty(n)` matches `JSON.stringify(value, null, n)`.
//!
//! Reading follows `JSON.parse`, with two lenient cases: a leading UTF-8 BOM is
//! skipped (files saved by Windows editors), and a lone UTF-16 surrogate in a
//! `\u` escape becomes U+FFFD (a Rust `String` cannot hold it).

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt;

use write::{Depth, write_number, write_value};

pub use parse::{ParseError, parse};

mod parse;
mod write;

/// A JSON value.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Object),
}

/// A JSON object, keeping ECMAScript property order (see the module docs).
///
/// Lookups are linear: the objects of this app have a handful of keys, where a
/// scan beats hashing and keeps the order for free.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Object {
    entries: Vec<(String, Value)>,
}

impl Object {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.entries.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    #[must_use]
    pub fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Set `key`. An existing key keeps its position and its previous
    /// value is returned; a new one goes where ECMAScript property order puts it.
    pub fn insert(&mut self, key: impl Into<String>, value: Value) -> Option<Value> {
        let key = key.into();
        if let Some(slot) = self.get_mut(&key) {
            return Some(std::mem::replace(slot, value));
        }
        let at = match array_index(&key) {
            Some(index) => self
                .entries
                .iter()
                .position(|(k, _)| array_index(k).is_none_or(|other| other > index))
                .unwrap_or(self.entries.len()),
            None => self.entries.len(),
        };
        self.entries.insert(at, (key, value));
        None
    }

    /// Remove `key`, keeping the order of the other keys.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let at = self.entries.iter().position(|(k, _)| k == key)?;
        Some(self.entries.remove(at).1)
    }

    /// The object of many `entries`, as [`Self::insert`] one by one makes it,
    /// in a time that grows with their number, not with its square.
    fn indexed(entries: Vec<(String, Value)>) -> Self {
        let mut places: HashMap<String, usize> = HashMap::with_capacity(entries.len());
        let mut unique: Vec<(String, Value)> = Vec::with_capacity(entries.len());
        for (key, value) in entries {
            match places.entry(key) {
                Entry::Occupied(place) => unique[*place.get()].1 = value,
                Entry::Vacant(place) => {
                    unique.push((place.key().clone(), value));
                    place.insert(unique.len() - 1);
                }
            }
        }
        // Stable: the keys that are not array indexes keep their order, after those that are.
        unique.sort_by_key(|(key, _)| array_index(key).map_or((true, 0), |index| (false, index)));
        Self { entries: unique }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }
}

impl FromIterator<(String, Value)> for Object {
    fn from_iter<I: IntoIterator<Item = (String, Value)>>(iter: I) -> Self {
        let mut object = Self::new();
        object.extend(iter);
        object
    }
}

/// What [`Object::insert`] does with each entry, at a cost that does not grow
/// with the square of their number: for keys that come from a file.
impl Extend<(String, Value)> for Object {
    fn extend<I: IntoIterator<Item = (String, Value)>>(&mut self, iter: I) {
        let added: Vec<_> = iter.into_iter().collect();
        if self.len() + added.len() > SCANNED_ENTRIES && added.len() > 1 {
            let entries = std::mem::take(&mut self.entries);
            *self = Self::indexed(entries.into_iter().chain(added).collect());
        } else {
            for (key, value) in added {
                self.insert(key, value);
            }
        }
    }
}

/// The most entries an object is filled with one [`Object::insert`] at a time:
/// each one scans those before it, which a file of many keys would make last for minutes.
const SCANNED_ENTRIES: usize = 64;

/// The value of an ECMAScript array-index key (canonical decimal, 0..2^32-2),
/// which ECMAScript orders before every other key.
fn array_index(key: &str) -> Option<u32> {
    let bytes = key.as_bytes();
    let canonical = match bytes {
        [b'0'] => true,
        [b'1'..=b'9', rest @ ..] => rest.iter().all(u8::is_ascii_digit),
        _ => false,
    };
    if !canonical {
        return None;
    }
    key.parse::<u32>().ok().filter(|&index| index != u32::MAX)
}

impl Value {
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// A flag is on only when it is `true`.
    #[must_use]
    pub fn is_true(&self) -> bool {
        matches!(self, Self::Bool(true))
    }

    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// The number a file means here: a finite number, or a string holding a
    /// finite one once trimmed (`"140"`). `None` for anything else, a number
    /// too large to hold (`1e400`) as the same number in quotes.
    #[must_use]
    pub fn to_number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n).filter(|n| n.is_finite()),
            Self::String(s) => s.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
            _ => None,
        }
    }

    /// The text a file means here: a string, or a number or boolean written
    /// out as the file writes it (`140`, `1e21`, `true`). `None` for null,
    /// arrays and objects.
    #[must_use]
    pub fn to_text(&self) -> Option<String> {
        match self {
            Self::String(s) => Some(s.clone()),
            Self::Number(n) => {
                let mut text = String::new();
                write_number(&mut text, *n);
                Some(text)
            }
            Self::Bool(b) => Some(b.to_string()),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_object(&self) -> Option<&Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }

    pub fn as_object_mut(&mut self) -> Option<&mut Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }

    /// `self[key]` when `self` is an object.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_object()?.get(key)
    }

    /// The first of `keys` that `self` has, with its value: a key and the
    /// spellings files of earlier versions used for it.
    pub fn first_of<'k>(&self, keys: impl IntoIterator<Item = &'k str>) -> Option<(&'k str, &Value)> {
        keys.into_iter().find_map(|key| self.get(key).map(|value| (key, value)))
    }

    /// Compact text, as `JSON.stringify(value)`.
    #[must_use]
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        write_value(&mut out, self, Depth { indent: 0, level: 0 });
        out
    }

    /// Indented text, as `JSON.stringify(value, null, indent)`.
    pub fn to_json_pretty(&self, indent: usize) -> String {
        let mut out = String::new();
        write_value(&mut out, self, Depth { indent, level: 0 });
        out
    }

    /// The text of a file the app writes: indented by two spaces, ended by a newline.
    #[must_use]
    pub fn to_file_text(&self) -> String {
        self.to_json_pretty(2) + "\n"
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_json())
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Self::Bool(b)
    }
}

impl From<f64> for Value {
    fn from(n: f64) -> Self {
        Self::Number(n)
    }
}

impl From<i32> for Value {
    fn from(n: i32) -> Self {
        Self::Number(f64::from(n))
    }
}

impl From<u32> for Value {
    fn from(n: u32) -> Self {
        Self::Number(f64::from(n))
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::String(s.to_owned())
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Self::String(s)
    }
}

impl From<Vec<Value>> for Value {
    fn from(items: Vec<Value>) -> Self {
        Self::Array(items)
    }
}

impl From<Object> for Value {
    fn from(object: Object) -> Self {
        Self::Object(object)
    }
}

#[cfg(test)]
mod tests {
    use super::parse::MAX_DEPTH;
    use super::*;

    fn num(n: f64) -> String {
        Value::Number(n).to_json()
    }

    #[test]
    fn numbers_are_written_as_short_as_they_read_back() {
        let cases: &[(f64, &str)] = &[
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-1.5, "-1.5"),
            (0.1, "0.1"),
            (0.1 + 0.2, "0.30000000000000004"),
            (100.0, "100"),
            (123.456, "123.456"),
            (0.000001, "0.000001"),
            (1e-7, "1e-7"),
            (1.23e-18, "1.23e-18"),
            (1e21, "1e+21"),
            (1.5e21, "1.5e+21"),
            (123456789012345680000.0, "123456789012345680000"),
            (9007199254740992.0, "9007199254740992"),
            (f64::MAX, "1.7976931348623157e+308"),
            (5e-324, "5e-324"),
            (f64::NAN, "null"),
            (f64::INFINITY, "null"),
        ];
        for &(n, expected) in cases {
            assert_eq!(num(n), expected, "for {n:e}");
        }
    }

    #[test]
    fn many_keys_make_the_object_that_inserts_make() {
        // Plain keys, array indexes out of order, and keys given twice.
        let entries: Vec<(String, Value)> = (0..500u32)
            .map(|i| (if i % 3 == 0 { (997 - i).to_string() } else { format!("k{}", i % 200) }, Value::from(i)))
            .collect();
        let mut inserted = Object::new();
        for (key, value) in entries.clone() {
            inserted.insert(key, value);
        }
        assert_eq!(entries.iter().cloned().collect::<Object>(), inserted);
        let mut extended: Object = entries[..30].iter().cloned().collect();
        extended.extend(entries[30..].iter().cloned());
        assert_eq!(extended, inserted);
    }

    #[test]
    fn parses_scalars() {
        assert_eq!(parse("null").unwrap(), Value::Null);
        assert_eq!(parse(" true ").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
        assert_eq!(parse("-12.5e1").unwrap(), Value::Number(-125.0));
        assert_eq!(parse("0").unwrap(), Value::Number(0.0));
        assert_eq!(parse("1e400").unwrap(), Value::Number(f64::INFINITY));
        assert_eq!(parse("\"a\\u00e9\\n\\/\"").unwrap(), Value::from("aé\n/"));
    }

    #[test]
    fn parses_surrogates() {
        assert_eq!(parse(r#""\ud83e\udd41""#).unwrap(), Value::from("🥁"));
        assert_eq!(parse(r#""\ud83e""#).unwrap(), Value::from("\u{fffd}"));
        assert_eq!(parse(r#""\ud83e\u0041""#).unwrap(), Value::from("\u{fffd}A"));
    }

    #[test]
    fn rejects_invalid_text() {
        for bad in [
            "",
            "01",
            "1.",
            "1e",
            "-",
            "+1",
            ".5",
            "[1,]",
            "{\"a\":1,}",
            "{a:1}",
            "[1 2]",
            "\"\t\"",
            "\"\\x\"",
            "tru",
            "nul",
            "[",
            "{\"a\"}",
            "1 2",
            "'a'",
            "NaN",
        ] {
            assert!(parse(bad).is_err(), "accepted {bad:?}");
        }
    }

    #[test]
    fn locates_errors() {
        let err = parse("{\n  \"a\": 1,\n  \"b\": x\n}").unwrap_err();
        assert_eq!((err.line, err.column), (3, 8));
        assert_eq!(err.to_string(), "unexpected character at line 3, column 8");
    }

    #[test]
    fn limits_depth() {
        let deep = "[".repeat(MAX_DEPTH + 1) + &"]".repeat(MAX_DEPTH + 1);
        assert_eq!(parse(&deep).unwrap_err().message, "nesting too deep");
        let ok = "[".repeat(MAX_DEPTH) + &"]".repeat(MAX_DEPTH);
        assert!(parse(&ok).is_ok());
    }

    #[test]
    fn skips_bom() {
        assert_eq!(parse("\u{feff}[1]").unwrap(), Value::Array(vec![Value::from(1)]));
    }

    #[test]
    fn whole_number_keys_come_first_then_the_others_as_written() {
        let v = parse(r#"{"b":1,"2":2,"a":3,"0":4,"b":5,"10":6,"01":7}"#).unwrap();
        assert_eq!(v.to_json(), r#"{"0":4,"2":2,"10":6,"b":5,"a":3,"01":7}"#);
    }

    #[test]
    fn object_insert_and_remove() {
        let mut o = Object::new();
        assert_eq!(o.insert("x", Value::from(1)), None);
        o.insert("y", Value::from(2));
        assert_eq!(o.insert("x", Value::from(3)), Some(Value::from(1)));
        assert_eq!(Value::from(o.clone()).to_json(), r#"{"x":3,"y":2}"#);
        assert_eq!(o.remove("x"), Some(Value::from(3)));
        assert_eq!(o.remove("x"), None);
        assert_eq!(o.len(), 1);
        assert!(o.contains_key("y"));
    }

    #[test]
    fn control_characters_quotes_and_backslashes_are_escaped() {
        let s = Value::from("q\"b\\\u{8}\u{c}\n\r\t\u{1}\u{1f}é/🥁");
        assert_eq!(s.to_json(), r#""q\"b\\\b\f\n\r\t\u0001\u001fé/🥁""#);
    }

    #[test]
    fn pretty_text_puts_an_entry_a_line_and_empty_ones_on_theirs() {
        let v = parse(r#"{"a":[1,[],{}],"b":{"c":null},"d":[]}"#).unwrap();
        let expected =
            "{\n  \"a\": [\n    1,\n    [],\n    {}\n  ],\n  \"b\": {\n    \"c\": null\n  },\n  \"d\": []\n}";
        assert_eq!(v.to_json_pretty(2), expected);
        assert_eq!(v.to_json_pretty(0), v.to_json());
    }

    #[test]
    fn accessors() {
        let v = parse(r#"{"n":2,"s":"x","a":[true],"o":{}}"#).unwrap();
        assert_eq!(v.get("n").and_then(Value::as_f64), Some(2.0));
        assert_eq!(v.get("s").and_then(Value::as_str), Some("x"));
        assert_eq!(v.get("a").and_then(Value::as_array).map(<[Value]>::len), Some(1));
        assert!(v.get("o").and_then(Value::as_object).is_some_and(Object::is_empty));
        assert!(v.get("missing").is_none());
        assert!(Value::Null.get("x").is_none());
    }
}
