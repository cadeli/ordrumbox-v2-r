//! The JSON writer: compact or indented text of a [`Value`], byte for byte
//! as `JSON.stringify` writes it (numbers, escapes, key order: `json.rs`).

use super::Value;
use crate::num::non_negative;

/// Where a value is written: the spaces of one level of indentation (0:
/// compact), and how many levels deep it is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Depth {
    pub(super) indent: usize,
    pub(super) level: usize,
}

impl Depth {
    /// One level deeper.
    fn deeper(self) -> Self {
        Self { level: self.level + 1, ..self }
    }

    /// A line break and the spaces of this level, when indenting.
    fn new_line(self, out: &mut String) {
        if self.indent > 0 {
            out.push('\n');
            push_repeated(out, ' ', self.indent * self.level);
        }
    }
}

/// `value` as JSON text at `depth`, added to `out`.
pub(super) fn write_value(out: &mut String, value: &Value, depth: Depth) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => write_number(out, *n),
        Value::String(s) => write_string(out, s),
        Value::Array(items) => {
            write_container(out, ('[', ']'), items.iter(), depth, |out, item| {
                write_value(out, item, depth.deeper());
            });
        }
        Value::Object(object) => {
            let separator = if depth.indent > 0 { ": " } else { ":" };
            write_container(out, ('{', '}'), object.iter(), depth, |out, (key, item)| {
                write_string(out, key);
                out.push_str(separator);
                write_value(out, item, depth.deeper());
            });
        }
    }
}

/// An array or an object at `depth`: its `items` between the opening and
/// the closing `brackets`, each written by `write_item`.
fn write_container<T>(
    out: &mut String,
    (open, close): (char, char),
    items: impl Iterator<Item = T>,
    depth: Depth,
    mut write_item: impl FnMut(&mut String, T),
) {
    out.push(open);
    let mut empty = true;
    for item in items {
        if !empty {
            out.push(',');
        }
        empty = false;
        depth.deeper().new_line(out);
        write_item(out, item);
    }
    // JSON.stringify writes an empty container as "[]"/"{}" even when indenting.
    if !empty {
        depth.new_line(out);
    }
    out.push(close);
}

/// `c` added `count` times to `out`.
fn push_repeated(out: &mut String, c: char, count: usize) {
    out.extend(std::iter::repeat_n(c, count));
}

/// `s` as a JSON string, quoted and escaped.
fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                // `\u00xx`: a control character is under 0x20, two hex digits.
                let code = u32::from(c);
                out.push_str("\\u00");
                out.extend([code >> 4, code & 0xf].into_iter().filter_map(|digit| char::from_digit(digit, 16)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// ECMAScript `Number#toString(10)`, as `JSON.stringify` writes numbers
/// (non-finite numbers are written `null`).
#[expect(clippy::expect_used, reason = "`{:e}` of a finite number: its digits, an `e` and the exponent")]
pub(super) fn write_number(out: &mut String, n: f64) {
    if !n.is_finite() {
        out.push_str("null");
        return;
    }
    if n == 0.0 {
        out.push('0'); // also -0
        return;
    }
    if n < 0.0 {
        out.push('-');
    }
    // `{:e}` gives the shortest round-trip digits: "1.2345e2".
    let sci = format!("{:e}", n.abs());
    let (mantissa, exp) = sci.split_once('e').expect("`{:e}` writes an exponent");
    let digits: String = mantissa.chars().filter(|&c| c != '.').collect();
    // At most 17 significant digits.
    let k = i32::try_from(digits.len()).expect("a few digits");
    let point = exp.parse::<i32>().expect("a whole exponent") + 1; // decimal point position (ES `n`)

    if k <= point && point <= 21 {
        out.push_str(&digits);
        push_repeated(out, '0', non_negative(point - k));
    } else if 0 < point && point <= 21 {
        let (int_part, frac_part) = digits.split_at(non_negative(point));
        out.push_str(int_part);
        out.push('.');
        out.push_str(frac_part);
    } else if -6 < point && point <= 0 {
        out.push_str("0.");
        push_repeated(out, '0', non_negative(-point));
        out.push_str(&digits);
    } else {
        let (first, rest) = digits.split_at(1);
        out.push_str(first);
        if !rest.is_empty() {
            out.push('.');
            out.push_str(rest);
        }
        let e = point - 1;
        out.push('e');
        out.push(if e < 0 { '-' } else { '+' });
        out.push_str(&e.abs().to_string());
    }
}
