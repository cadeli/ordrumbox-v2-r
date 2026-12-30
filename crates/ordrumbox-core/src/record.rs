//! Typed records mapped onto JSON objects, declared once as a field table.
//!
//! `json_record!` turns a table of `field: Type = default => "jsonKey"` rows
//! into the struct, its `Default`, the ordered key list and a by-key setter, so
//! a key, its type and its default are written in one place only.
//!
//! A row may add the keys older files (and the web version) use for the field:
//! `=> "newKey" | "oldKey"`. Both are read; only the first is written.

use crate::json::{Object, Value};
use crate::num::round2;
use crate::wording::first_of;
use std::ops::RangeInclusive;

/// A Rust type that one JSON field maps to.
pub trait JsonField: Sized {
    /// The value, or `None` when the JSON value has the wrong type.
    fn from_json(value: &Value) -> Option<Self>;
    fn to_json(&self) -> Value;
    /// Why [`Self::from_json`] did not take `value`, for the load's `Issue`.
    fn refusal(value: &Value) -> String {
        refusal(value)
    }
}

impl JsonField for bool {
    fn from_json(value: &Value) -> Option<Self> {
        value.as_bool()
    }
    fn to_json(&self) -> Value {
        Value::Bool(*self)
    }
}

/// Largest number a setting is read as, either side of 0: far past any
/// level, time or frequency, and small enough that settings multiplied
/// together stay finite as `f32`.
pub const MAX_NUMBER: f64 = 1e9;

impl JsonField for f64 {
    /// Numbers within [`MAX_NUMBER`] only.
    fn from_json(value: &Value) -> Option<Self> {
        value.as_f64().filter(|n| n.abs() <= MAX_NUMBER)
    }
    fn to_json(&self) -> Value {
        Value::Number(*self)
    }
}

impl JsonField for i32 {
    /// Integral numbers only: a grid position or a count of 2.5 is a broken file.
    fn from_json(value: &Value) -> Option<Self> {
        let n = value.as_f64()?;
        (n.fract() == 0.0 && n >= f64::from(i32::MIN) && n <= f64::from(i32::MAX)).then_some(n as i32)
    }
    fn to_json(&self) -> Value {
        Value::Number(f64::from(*self))
    }
}

impl JsonField for String {
    fn from_json(value: &Value) -> Option<Self> {
        value.as_str().map(str::to_owned)
    }
    fn to_json(&self) -> Value {
        Value::String(self.clone())
    }
}

/// Kept verbatim (shapes the model does not interpret yet, like `arp`).
impl JsonField for Value {
    fn from_json(value: &Value) -> Option<Self> {
        Some(value.clone())
    }
    fn to_json(&self) -> Value {
        self.clone()
    }
}

impl JsonField for Object {
    fn from_json(value: &Value) -> Option<Self> {
        value.as_object().cloned()
    }
    fn to_json(&self) -> Value {
        Value::Object(self.clone())
    }
}

/// `null` is `None`; anything else must be a valid `T`.
impl<T: JsonField> JsonField for Option<T> {
    fn from_json(value: &Value) -> Option<Self> {
        if value.is_null() { Some(None) } else { T::from_json(value).map(Some) }
    }
    fn to_json(&self) -> Value {
        self.as_ref().map_or(Value::Null, T::to_json)
    }
    fn refusal(value: &Value) -> String {
        T::refusal(value)
    }
}

/// Outcome of setting a record field by its JSON key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetField {
    Set,
    /// The key is a field, but the value has the wrong type: the field keeps its value.
    WrongType,
    /// The key is not a field of this record.
    Unknown,
}

/// One field of a `json_record!` table as it stands: its key, its value as
/// a file holds it, and whether that is its default.
#[derive(Debug, Clone, PartialEq)]
pub struct TableField {
    pub key: &'static str,
    pub value: Value,
    pub is_default: bool,
}

/// `fields` as a file that keeps 2 decimals of the keys of `rounded` holds
/// them: a value that rounds to its default (one of `defaults`, the fields
/// of a default record) is its default, so that a save loads and saves as itself.
#[must_use]
pub(crate) fn rounded_fields(fields: Vec<TableField>, defaults: &[TableField], rounded: &[&str]) -> Vec<TableField> {
    let round = |(field, default): (TableField, &TableField)| match field.value {
        Value::Number(n) if rounded.contains(&field.key) => {
            let value = Value::Number(round2(n));
            TableField { is_default: field.is_default || value == default.value, value, ..field }
        }
        _ => field,
    };
    fields.into_iter().zip(defaults).map(round).collect()
}

/// A problem met while loading a file. The load goes on: the faulty value is
/// replaced by its default (or the faulty item skipped) and reported here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// Where: a JSON path (`patterns[3].tracks[1].notes[0].velocity`), or,
    /// in a folder of files, a path in it (a kit's folder in `kits/`).
    pub at: String,
    /// What is wrong there, and what was done instead.
    pub message: String,
}

impl Issue {
    /// The issue `message` at the JSON path `at`.
    #[must_use]
    pub fn new(at: impl Into<String>, message: impl Into<String>) -> Self {
        Self { at: at.into(), message: message.into() }
    }
}

/// `at: message`; the message alone for the whole file (an empty path).
impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.at.is_empty() { f.write_str(&self.message) } else { write!(f, "{}: {}", self.at, self.message) }
    }
}

/// The status line of what loading `file` reported: the issue itself when
/// there is one, else how many and the first; `None` when there is none.
#[must_use]
pub fn issues_line(file: &str, issues: &[Issue]) -> Option<String> {
    first_of(issues, "problem").map(|told| format!("{file}: {told}"))
}

/// Why a record did not take `value` for a field: a number it cannot hold, or another type.
#[must_use]
pub fn refusal(value: &Value) -> String {
    let what = if value.as_f64().is_some() { "out of range" } else { "wrong type" };
    format!("{what} ({}), default kept", value.to_json())
}

/// The text of `value`, the one at `at` of a file, or `""` without one; a
/// list or an object, which has none, is reported.
pub(crate) fn text_from_json(value: Option<&Value>, at: &str, issues: &mut Vec<Issue>) -> String {
    let Some(value) = value.filter(|value| !value.is_null()) else { return String::new() };
    value.to_text().unwrap_or_else(|| {
        issues.push(Issue::new(at, refusal(value)));
        String::new()
    })
}

/// Report `value` at `at` when it is a number out of `range`, what a file
/// may give for this length, count, position or amount. Whether it was.
pub(crate) fn out_of_range<T: Copy + Into<f64> + std::fmt::Display>(
    value: &Value,
    range: &RangeInclusive<T>,
    at: String,
    issues: &mut Vec<Issue>,
) -> bool {
    let Some(n) = value.as_f64() else { return false };
    let bound = if n > (*range.end()).into() {
        format!("past {}", range.end())
    } else if n < (*range.start()).into() {
        format!("below {}", range.start())
    } else {
        return false;
    };
    issues.push(Issue::new(at, format!("{bound} ({}), default kept", value.to_json())));
    true
}

/// Report `key`, read, when an earlier key of the same object gave the same
/// `field` (a web-version name and its current one): the later value is
/// used, unless it could not be read (`is_used`), which leaves the earlier one.
pub(crate) fn check_duplicate(
    seen: &mut Vec<&'static str>,
    (field, is_used): (Option<&'static str>, bool),
    key: &str,
    at: &str,
    issues: &mut Vec<Issue>,
) {
    let Some(field) = field else { return };
    if seen.contains(&field) {
        let kept = if is_used { "this value used" } else { "the earlier value kept" };
        issues.push(Issue::new(format!("{at}.{key}"), format!("same setting as an earlier key ({field}), {kept}")));
    } else if is_used {
        seen.push(field);
    }
}

/// A JSON record type declared once: each field with its default and its
/// key (`| "web"` for the keys read, never written), then the fields kept
/// out of the file table. Shared with the crates above (`KitSample`).
#[macro_export]
macro_rules! json_record {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            $( $(#[$fmeta:meta])* $field:ident : $ty:ty = $default:expr => $key:literal $(| $web:literal)*, )*
        }
        other_fields {
            $( $(#[$ometa:meta])* $ofield:ident : $oty:ty = $odefault:expr, )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name {
            $( $(#[$fmeta])* pub $field: $ty, )*
            $( $(#[$ometa])* pub $ofield: $oty, )*
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $( $field: $default, )* $( $ofield: $odefault, )* }
            }
        }

        impl $name {
            /// JSON keys of the table fields, in declaration order.
            pub const KEYS: &'static [&'static str] = &[$( $key ),*];
            /// The other spellings read for a field, each with the key it is
            /// written under: `(alternative, key)`.
            pub const ALTERNATIVE_KEYS: &'static [(&'static str, &'static str)] = &[$( $( ($web, $key), )* )*];

            /// The key a field is written under, for its key or one of its
            /// web-version keys; `None` for a key that names no field.
            #[must_use]
            pub fn canonical_key(key: &str) -> Option<&'static str> {
                match key {
                    $( $key $(| $web)* => Some($key), )*
                    _ => None,
                }
            }

            /// Set the field named `key`. `null` resets it to its default; a
            /// field of type `Option` reads `null` as `None` instead, which
            /// is its default as long as no table gives one a default of
            /// `Some`.
            pub fn set_field(&mut self, key: &str, value: &$crate::json::Value) -> $crate::SetField {
                use $crate::{JsonField, SetField};
                match key {
                    $( $key $(| $web)* => match <$ty as JsonField>::from_json(value) {
                        Some(v) => { self.$field = v; SetField::Set }
                        None if value.is_null() => { self.$field = $default; SetField::Set }
                        None => SetField::WrongType,
                    }, )*
                    _ => SetField::Unknown,
                }
            }

            /// Why the field named `key` did not take `value` (its type's
            /// `JsonField::refusal`).
            #[must_use]
            pub fn refusal(key: &str, value: &$crate::json::Value) -> String {
                use $crate::JsonField;
                match key {
                    $( $key $(| $web)* => <$ty as JsonField>::refusal(value), )*
                    _ => $crate::refusal(value),
                }
            }

            /// The value of the field named `key`, as JSON.
            #[must_use]
            pub fn field(&self, key: &str) -> Option<$crate::json::Value> {
                use $crate::JsonField;
                match key {
                    $( $key $(| $web)* => Some(<$ty as JsonField>::to_json(&self.$field)), )*
                    _ => None,
                }
            }

            /// Each table field, in declaration order.
            #[must_use]
            pub fn table_fields(&self) -> Vec<$crate::TableField> {
                use $crate::JsonField;
                vec![ $( $crate::TableField {
                    key: $key,
                    value: <$ty as JsonField>::to_json(&self.$field),
                    is_default: self.$field == $default,
                }, )* ]
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issues_make_one_line_a_file() {
        assert_eq!(issues_line("a.json", &[]), None);
        let one = Issue::new("x.y", "wrong type (1), default kept");
        assert_eq!(
            issues_line("a.json", std::slice::from_ref(&one)).as_deref(),
            Some("a.json: x.y: wrong type (1), default kept")
        );
        let whole = Issue::new("", "not an object");
        assert_eq!(issues_line("a.json", &[whole, one]).as_deref(), Some("a.json: 2 problems, first: not an object"));
    }

    #[test]
    fn field_types() {
        assert_eq!(i32::from_json(&Value::from(3)), Some(3));
        assert_eq!(i32::from_json(&Value::Number(2.5)), None);
        assert_eq!(f64::from_json(&Value::from("1")), None);
        assert_eq!(Option::<i32>::from_json(&Value::Null), Some(None));
        assert_eq!(Option::<i32>::from_json(&Value::from(7)), Some(Some(7)));
        assert_eq!(Option::<i32>::from_json(&Value::from("7")), None);
        assert_eq!(Option::<String>::None.to_json(), Value::Null);
    }
}
