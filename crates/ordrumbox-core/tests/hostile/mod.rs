//! The damages the tests of damaged files make to a JSON file: each of its
//! values replaced by a value of another type, or out of range. Held once
//! here, for `ordrumbox-core`'s tests and `ordrumbox-engine`'s, which take
//! this file by its path (`ordrumbox-test-support` has no JSON to hold it).

#![allow(clippy::expect_used, reason = "a test: a failed expectation fails the test")]

use ordrumbox_core::json::{Object, Value};

/// The values put in place of each value of a file: other types, and numbers
/// out of the range of most settings.
pub fn hostile_values() -> Vec<Value> {
    let mut nested = Object::new();
    nested.insert("0", Value::from("a"));
    let numbers = [-1.0, 0.0, 0.5, 300.0, 1e9, -1e9, 1e308, -1e308].map(Value::from);
    let others = [
        Value::Null,
        Value::Bool(true),
        Value::from(""),
        Value::from("NaN"),
        Value::Array(Vec::new()),
        Value::Array(vec![Value::Null]),
        Value::Object(Object::new()),
        Value::Object(nested),
    ];
    numbers.into_iter().chain(others).collect()
}

/// The path to every value of `value`, itself first: keys and indices from the root.
pub fn paths(value: &Value, at: &mut Vec<String>, found: &mut Vec<Vec<String>>) {
    found.push(at.clone());
    let children: Vec<(String, &Value)> = match value {
        Value::Object(object) => object.iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        Value::Array(items) => items.iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
        _ => Vec::new(),
    };
    for (key, child) in children {
        at.push(key);
        paths(child, at, found);
        at.pop();
    }
}

/// `value` with the value at `path` replaced.
pub fn replaced(value: &Value, path: &[String], with: &Value) -> Value {
    let Some((key, rest)) = path.split_first() else { return with.clone() };
    match value {
        Value::Object(object) => {
            let mut copy = Object::new();
            for (k, v) in object.iter() {
                copy.insert(k, if k == key { replaced(v, rest, with) } else { v.clone() });
            }
            Value::Object(copy)
        }
        Value::Array(items) => {
            let index: usize = key.parse().expect("an index");
            let item = |(i, v): (usize, &Value)| if i == index { replaced(v, rest, with) } else { v.clone() };
            Value::Array(items.iter().enumerate().map(item).collect())
        }
        _ => unreachable!("a path goes through objects and arrays"),
    }
}

/// Every damage of `value`: each of its values replaced by each hostile one,
/// with where and by what.
pub fn damages(value: &Value) -> Vec<(String, Value)> {
    let mut found = Vec::new();
    paths(value, &mut Vec::new(), &mut found);
    let hostile = hostile_values();
    found
        .iter()
        .flat_map(|path| {
            hostile
                .iter()
                .map(move |with| (format!("{} replaced by {with}", path.join(".")), replaced(value, path, with)))
        })
        .collect()
}
