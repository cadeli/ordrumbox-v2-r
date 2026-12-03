//! Which lines of the matrix are in use and which are free: those the editor
//! lists, then one free line to start a new route on, and the line a control
//! that switches a route on takes.

use ordrumbox_core::json::Object;

use super::{MATRIX_SIZE, text};
use crate::synth_preset::{MATRIX_SOURCE_OFF, MATRIX_TARGET_OFF, MatrixField};

/// Whether line `n` (1 to [`MATRIX_SIZE`]) of the matrix of `draft` is in
/// use: it has a source or a target (an absent key is none).
#[must_use]
pub fn is_matrix_line_used(draft: &Object, n: usize) -> bool {
    let source = text(draft, &MatrixField::Source.path(n)).unwrap_or(MATRIX_SOURCE_OFF);
    let target = text(draft, &MatrixField::Target.path(n)).unwrap_or(MATRIX_TARGET_OFF);
    source != MATRIX_SOURCE_OFF || target != MATRIX_TARGET_OFF
}

/// The first line of the matrix of `draft` that is not in use, if any.
#[must_use]
pub fn first_free_line(draft: &Object) -> Option<usize> {
    (1..=MATRIX_SIZE).find(|&n| !is_matrix_line_used(draft, n))
}

/// The lines of the matrix of `draft` the editor lists, in order (1 to
/// [`MATRIX_SIZE`]): every line in use, then the first free one, if any.
#[must_use]
pub fn matrix_lines_listed(draft: &Object) -> Vec<usize> {
    let mut lines: Vec<usize> = (1..=MATRIX_SIZE).filter(|&n| is_matrix_line_used(draft, n)).collect();
    lines.extend(first_free_line(draft));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth_model::{defaults, implicit_enable, set};
    use ordrumbox_core::json::Value;

    #[test]
    fn the_lines_in_use_then_the_first_free_one() {
        let mut draft = defaults();
        assert_eq!(matrix_lines_listed(&draft), [1]);
        set(&mut draft, "matrix.source3", Value::from("lfo1"));
        set(&mut draft, "matrix.target5", Value::from("filter.freq"));
        assert_eq!(matrix_lines_listed(&draft), [3, 5, 1]);
        for n in 1..=MATRIX_SIZE {
            set(&mut draft, &format!("matrix.source{n}"), Value::from("env"));
        }
        assert_eq!(matrix_lines_listed(&draft), (1..=MATRIX_SIZE).collect::<Vec<_>>(), "no free line left");
    }

    #[test]
    fn a_route_switched_on_takes_the_line_the_editor_lists_as_free() {
        let mut draft = defaults();
        // A target chosen on the free line, its source still off: the line is in use.
        set(&mut draft, "matrix.target1", Value::from("vco1.gain"));
        assert_eq!(matrix_lines_listed(&draft), [1, 2]);
        implicit_enable(&mut draft, "lfo.wave");
        assert_eq!(text(&draft, "matrix.target1"), Some("vco1.gain"), "the chosen target is kept");
        assert_eq!(text(&draft, "matrix.source2"), Some("lfo1"));
        // A line without keys is free, for the list and for a new route alike.
        let Some(Value::Object(matrix)) = draft.get_mut("matrix") else { unreachable!() };
        matrix.remove("source3");
        matrix.remove("target3");
        assert_eq!(first_free_line(&draft), Some(3));
        implicit_enable(&mut draft, "lfo2.wave");
        assert_eq!(text(&draft, "matrix.source3"), Some("lfo2"));
    }
}
