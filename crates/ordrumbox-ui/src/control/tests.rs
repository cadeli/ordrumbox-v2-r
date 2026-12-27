//! Tests of the controls: drags, keys, typed values and the texts shown, by
//! tables (`data.rs`) and by properties over every range.

use super::*;

mod data;
use data::*;

/// Whether `value` is on the grid of `step` from the minimum, or at an end of the range.
fn on_grid(spec: &Spec, value: f64, step: f64) -> bool {
    let units = (value - spec.min) / step;
    (units - units.round()).abs() < 1e-6 || value == spec.min || value == spec.max
}

/// Starts and drags swept by the properties.
fn starts(spec: &Spec) -> [f64; 4] {
    [spec.min, spec.max, (spec.min + spec.max) / 2.0, spec.min + 0.137 * (spec.max - spec.min)]
}

/// Drags swept by the properties, pixels (up is negative).
const DYS: [f64; 13] = [-250.0, -120.0, -37.0, -5.0, -1.0, 0.0, 1.0, 3.0, 7.0, 50.0, 133.0, 250.0, 400.0];

#[test]
fn a_drag_gives_its_value() {
    for &(spec, start, dy, fine, value) in DRAGS {
        assert_eq!(
            spec.drag(start, dy, Stride::held(fine, false)),
            value,
            "{spec:?} from {start} by {dy} (fine: {fine})"
        );
    }
}

/// A drag stays in range, on the (fine) step grid, and goes further the
/// further the pointer goes.
#[test]
fn a_drag_is_in_range_on_the_grid_and_monotonic() {
    for spec in SPECS {
        for start in starts(&spec) {
            for fine in [false, true] {
                let step = if fine { spec.step * 0.1 } else { spec.step };
                let values = DYS.map(|dy| spec.drag(start, dy, Stride::held(fine, false)));
                for (dy, v) in DYS.iter().zip(values) {
                    assert!((spec.min..=spec.max).contains(&v), "{spec:?} from {start} by {dy}: {v}");
                    assert!(on_grid(&spec, v, step), "{spec:?} from {start} by {dy}: {v} off the grid");
                }
                assert!(values.is_sorted(), "{spec:?} from {start} (fine: {fine}): {values:?}");
            }
        }
    }
}

#[test]
fn a_key_gives_its_value() {
    for &(spec, value, up, stride, knob, slider) in ARROW_KEYS {
        let row = format!("{spec:?} {value} up: {up} {stride:?}");
        assert_eq!(spec.nudge(value, up, stride), knob, "knob {row}");
        let slider_spec = Spec { style: Style::Slider, ..spec };
        assert_eq!(slider_spec.nudge(value, up, stride), slider, "slider {row}");
    }
}

/// A key moves the value its way, in range, Ctrl at least as far as no
/// modifier; a knob keeps to its step grid.
#[test]
fn a_key_moves_its_way() {
    for spec in SPECS {
        let slider = Spec { style: Style::Slider, ..spec };
        for start in starts(&spec) {
            for up in [true, false] {
                let way = |v: f64| if up { v >= start } else { v <= start };
                for s in [spec, slider] {
                    let [plain, fine, coarse] = [(false, false), (true, false), (false, true)]
                        .map(|(f, c)| s.nudge(start, up, Stride::held(f, c)));
                    for v in [plain, fine, coarse] {
                        assert!(way(v) && (s.min..=s.max).contains(&v), "{s:?} from {start} (up: {up}): {v}");
                    }
                    assert!((coarse - start).abs() >= (plain - start).abs(), "{s:?} from {start} (up: {up})");
                    if s.style == Style::Knob {
                        assert!(on_grid(&s, plain, s.step) && on_grid(&s, coarse, s.step), "{s:?} from {start}");
                    }
                }
            }
        }
    }
}

/// A stepper counts in whole steps: a key (Shift or not) or a typed
/// number lands on its grid, in range.
#[test]
fn a_stepper_keeps_to_whole_steps() {
    let s = Spec::stepper(1.0, 16.0, 1.0, 1.0);
    assert_eq!([false, true].map(|fine| s.nudge(4.0, true, Stride::held(fine, false))), [5.0, 5.0]);
    assert_eq!(s.nudge(1.0, false, Stride::Normal), 1.0);
    assert_eq!(s.nudge(10.0, true, Stride::Coarse), 16.0);
    assert_eq!([3.4, 0.0, 20.0].map(|n| s.typed(n)), [3.0, 1.0, 16.0]);
}

#[test]
fn a_typed_number_gives_its_value() {
    for (spec, (knob, slider)) in SPECS.iter().zip(TYPED_VALUES) {
        let slider_spec = Spec { style: Style::Slider, ..*spec };
        assert_eq!(TYPED.map(|n| spec.typed(n)), knob, "knob {spec:?}");
        assert_eq!(TYPED.map(|n| slider_spec.typed(n)), slider, "slider {spec:?}");
    }
}

/// The knob's arc: 0 at the minimum, 1 at the maximum, growing in
/// between; a logarithmic range is half way at its geometric middle.
#[test]
fn the_arc_grows_from_min_to_max() {
    for spec in SPECS {
        assert_eq!((spec.fraction(spec.min), spec.fraction(spec.max)), (0.0, 1.0), "{spec:?}");
        assert_eq!((spec.fraction(spec.min - 1.0), spec.fraction(spec.max + 1.0)), (0.0, 1.0), "{spec:?}");
        let sweep: Vec<f64> =
            (0..=40).map(|i| spec.fraction(spec.min + f64::from(i) / 40.0 * (spec.max - spec.min))).collect();
        assert!(sweep.is_sorted(), "{spec:?}");
    }
    assert!((DECAY.fraction((20.0_f64 * 5000.0).sqrt()) - 0.5).abs() < 1e-12);
    assert!((DECAY.fraction(510.0) - 0.586_561_872_001_496_5).abs() < 1e-12);
    assert_eq!(LINEAR_LOG.fraction(2.5), 0.25);
}

#[test]
fn a_format_gives_its_text() {
    for (format, unit, texts) in FORMATS {
        assert_eq!(SHOWN.map(|v| format.value(v, unit)), *texts, "{format:?}");
    }
    for &(steps_per_beat, step, text) in LOOP_POINTS {
        assert_eq!(Format::LoopSteps(steps_per_beat).value(step, ""), text, "{steps_per_beat} {step}");
    }
}

#[test]
fn each_format_writes_its_value() {
    assert_eq!(Format::TwoDecimals.text(0.505), "0.51");
    assert_eq!(Format::TwoDecimals.text(1.0), "1");
    assert_eq!(Format::Freq.text(999.4), "999Hz");
    assert_eq!(Format::Freq.text(12_345.0), "12.3k");
    assert_eq!(Format::LoopSteps(4).text(5.0), "2.1");
    assert_eq!(Format::LoopSteps(4).text(0.0), "0.4", "the step before the first stays in its beat");
    assert_eq!(Format::Density.text(-1.0), "Form");
    assert_eq!(Format::Millis.value(5000.0, ""), "5000 ms");
    assert_eq!(Format::Plain.value(0.333_333, "x"), "0.333333 x");
    assert_eq!(Format::Plain.value(0.123_456_789, ""), "0.123457", "rounded, not cut");
    assert_eq!(Format::Plain.value(123_456_789.0, ""), "123456789", "a whole number keeps its digits");
    assert_eq!(Format::SignedPlain.value(-0.333_333_3, ""), "-0.33333");
    assert_eq!(Format::SignedFixed1.text(-0.04), "0.0");
}

#[test]
fn knob_drag_and_keys() {
    let pan = Spec::knob(-1.0, 1.0, 0.01, 0.0);
    assert_eq!(pan.drag(0.0, 100.0, Stride::Normal), 1.0);
    assert_eq!(pan.drag(0.0, 10.0, Stride::Fine), 0.01);
    assert_eq!(pan.nudge(0.5, false, Stride::Coarse), 0.4);
    let decay = Spec::knob(20.0, 5000.0, 10.0, 500.0).log();
    assert!((decay.fraction(20.0)).abs() < 1e-12 && (decay.fraction(5000.0) - 1.0).abs() < 1e-12);
    assert_eq!(decay.drag(500.0, -1000.0, Stride::Normal), 20.0);
    let linear = Spec::knob(0.0, 10.0, 1.0, 0.0).log();
    assert_eq!(linear.fraction(5.0), 0.5); // log needs min > 0
}

#[test]
fn slider_grid() {
    let s = Spec::slider(1.0, 8.0, 1.0, 4.0);
    assert_eq!(s.slider_at(0.0), 1.0);
    assert_eq!(s.slider_at(0.5), 5.0);
    assert_eq!(s.slider_at(2.0), 8.0);
    assert_eq!(s.nudge(8.0, true, Stride::Normal), 8.0);
    assert_eq!(s.nudge(4.0, true, Stride::Fine), 4.1);
    assert_eq!(s.typed(99.0), 8.0);
    assert_eq!(s.slider_fine(4.0, 0.6), 4.4);
    // One grid from the minimum, whatever the gesture: 0.707, 0.717...
    let q_slider = Spec { style: Style::Slider, ..Q };
    assert_eq!(q_slider.slider_at(0.013 / 18.0), 0.717);
    assert_eq!(
        [Q.typed(0.72), Q.drag(0.707, 1.0, Stride::Normal), Q.nudge(0.707, true, Stride::Normal)],
        [0.717, 0.797, 0.717]
    );
}

#[test]
fn log_slider() {
    let s = Spec::slider(10.0, 1000.0, 1.0, 10.0).log();
    assert_eq!(s.slider_at(0.0), 10.0);
    assert_eq!(s.slider_at(0.5), 100.0);
    assert_eq!(s.slider_at(1.0), 1000.0);
    assert!((s.fraction(100.0) - 0.5).abs() < 1e-12);
    assert_eq!(s.slider_fine(100.0, 1.0), 158.5);
}

#[test]
fn chances_and_fractions_read_and_type_as_percentages() {
    assert_eq!(Format::Chance.value(35.0, ""), "35 %");
    assert_eq!(Format::Percent.value(0.57, ""), "57 %");
    assert_eq!([-1.0, -0.2, 0.004, 0.2].map(|pan| Format::Pan.value(pan, "")), ["L 100", "L 20", "center", "R 20"]);
    assert_eq!(Format::Plain.value(0.57, ""), "0.57");
    let spec = Spec::slider(0.0, 1.0, 0.01, 1.0).percent();
    assert_eq!((spec.shown(0.57), spec.shown_unit()), (57.0, Some("%")));
    assert_eq!(spec.typed(spec.typed_shown(50.0)), 0.5);
    let plain = Spec::slider(0.0, 1.0, 0.01, 1.0);
    assert_eq!((plain.shown(0.57), plain.typed_shown(0.5), plain.shown_unit()), (0.57, 0.5, None));
}
