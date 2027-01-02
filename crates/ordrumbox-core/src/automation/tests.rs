use super::*;
use crate::json;

const ON: Option<f64> = Some(1.0);
const OFF: Option<f64> = Some(0.0);

fn lane(points: &[(u32, Option<f64>)]) -> AutomationLane {
    let mut lane = AutomationLane::new("KICK", AutomationTarget::Mute);
    lane.points = points.iter().map(|&(step, value)| AutomationPoint { step, value }).collect();
    lane
}

fn steps(lane: &AutomationLane) -> Vec<(u32, Option<f64>)> {
    lane.points.iter().map(|p| (p.step, p.value)).collect()
}

fn fill(value: Option<f64>) -> AutomationStroke {
    AutomationStroke::Fill(value)
}

#[test]
fn a_bypassed_lane_leaves_the_control_to_the_pattern() {
    let mut mute = lane(&[(0, ON)]);
    mute.set_bypassed(true);
    let lanes = [mute];
    assert_eq!(lanes_value_at(&lanes, "KICK", AutomationTarget::Mute, 0), None);
    assert_eq!(lanes_value_at_position(&lanes, "KICK", AutomationTarget::Mute, 0.5), None);
    assert_eq!(lanes[0].value_at(0), ON, "its points stay");
    let read = AutomationLane::from_json(&lanes[0].to_json(), "a", &mut Vec::new()).unwrap();
    assert_eq!(read, lanes[0]);
}

#[test]
fn a_point_holds_until_the_next_one() {
    let lane = lane(&[(4, ON), (8, Some(0.2))]);
    let values: Vec<_> = [0, 3, 4, 7, 8, 100].map(|s| lane.is_on_at(s)).into();
    assert_eq!(values, [None, None, Some(true), Some(true), Some(false), Some(false)]);
    assert_eq!(lane.value_at(9), Some(0.2));
}

#[test]
fn a_painted_zone_is_set_and_the_lane_goes_back_after_it() {
    let mut lane = lane(&[]);
    lane.paint(7, 4, fill(ON));
    assert_eq!(steps(&lane), [(4, ON), (8, None)], "either way round, no further, then the pattern's");
    lane.paint(5, 5, fill(OFF));
    assert_eq!(steps(&lane), [(4, ON), (5, OFF), (6, ON), (8, None)], "one step off inside");
    lane.paint(5, 5, fill(ON));
    assert_eq!(steps(&lane), [(4, ON), (8, None)], "and on again");
    lane.paint(6, 12, fill(ON));
    assert_eq!(steps(&lane), [(4, ON), (13, None)], "joined to the zone before");
    lane.paint(8, 9, fill(OFF));
    assert_eq!(steps(&lane), [(4, ON), (8, OFF), (10, ON), (13, None)]);
    lane.paint(0, 20, fill(OFF));
    assert_eq!(steps(&lane), [(0, OFF), (21, None)]);
    lane.paint(u32::MAX - 1, u32::MAX, fill(ON));
    assert_eq!(steps(&lane), [(0, OFF), (21, None), (u32::MAX - 1, ON)]);
    lane.clear();
    assert!(lane.points.is_empty());
}

#[test]
fn a_segment_runs_from_its_point_to_the_next() {
    let lane = lane(&[(4, ON), (8, OFF)]);
    assert_eq!([0, 4, 6, 8, 20].map(|s| lane.segment_at(s, 32)), [(0, 3), (4, 7), (4, 7), (8, 31), (8, 31)]);
    assert_eq!(lane.segment_at(40, 32), (8, 40), "past the song's end: the step itself at least");
}

#[test]
fn an_erased_zone_goes_back_to_the_pattern() {
    let mut lane = lane(&[(0, ON), (8, OFF)]);
    lane.paint(2, 5, fill(None));
    assert_eq!(steps(&lane), [(0, ON), (2, None), (6, ON), (8, OFF)]);
    assert_eq!([1, 2, 5, 6].map(|s| lane.is_on_at(s)), [Some(true), None, None, Some(true)]);
    lane.paint(0, 7, fill(None));
    assert_eq!(steps(&lane), [(8, OFF)], "nothing left to repeat the pattern's");
    lane.paint(8, 100, fill(None));
    assert_eq!(steps(&lane), [(101, OFF)], "the off held on resumes after the zone");
    lane.paint(0, u32::MAX, fill(None));
    assert!(lane.points.is_empty(), "erased whole");
}

#[test]
fn a_line_sets_a_value_on_each_step_it_crosses() {
    let mut lane = AutomationLane::new("KICK", AutomationTarget::Volume);
    lane.paint(2, 8, AutomationStroke::Line((6, 0.0), (2, 1.0)));
    let expected = [(2, Some(1.0)), (3, Some(0.75)), (4, Some(0.5)), (5, Some(0.25)), (6, Some(0.0)), (9, None)];
    assert_eq!(steps(&lane), expected, "held level past its end, to the zone's");
    lane.paint(3, 3, AutomationStroke::Line((3, 1.0 / 3.0), (3, 1.0 / 3.0)));
    assert_eq!(lane.value_at(3), Some(0.333), "rounded");
    lane.paint(0, u32::MAX, AutomationStroke::Line((0, 2.0), (0, 2.0)));
    assert_eq!(steps(&lane), [(0, Some(1.0))], "kept within 0 to 1, one point for a level zone");
}

#[test]
fn reads_and_writes_lanes() {
    let raw = json::parse(
        r#"{"instrument":" KICK ","target":"solo","points":[{"step":16,"value":0},{"step":4.5,"value":1},
                {"step":-1},{"value":1},{"step":16,"value":1},{"step":20,"value":null},{"step":24,"value":true},
                {"step":28,"on":true},{"step":32,"value":1.5}]}"#,
    )
    .unwrap();
    let mut issues = Vec::new();
    let lane = AutomationLane::from_json(&raw, "a", &mut issues).unwrap();
    assert_eq!((lane.instrument.as_str(), lane.target), ("KICK", AutomationTarget::Solo));
    assert_eq!(steps(&lane), [(4, ON), (16, ON), (20, None), (32, ON)]);
    let at: Vec<_> = issues.iter().map(|i| i.at.as_str()).collect();
    let expected =
        ["a.points[1].step", "a.points[2]", "a.points[3]", "a.points[4]", "a.points[6].value", "a.points[7].value"];
    assert_eq!(at, [&expected[..], &["a.points[8].value"]].concat());
    let again = AutomationLane::from_json(&lane.to_json(), "a", &mut Vec::new()).unwrap();
    assert_eq!(again, lane);
    let mut tall = lane.clone();
    tall.set_row_count(9);
    assert_eq!(tall.row_count(), AutomationLane::MAX_ROWS);
    assert_eq!(AutomationLane::from_json(&tall.to_json(), "a", &mut Vec::new()).unwrap(), tall);
    let mut issues = Vec::new();
    let odd = json::parse(r#"{"instrument":"KICK","target":"mute","rows":2.5}"#).unwrap();
    assert_eq!(AutomationLane::from_json(&odd, "a", &mut issues).unwrap().row_count(), 1);
    assert_eq!(issues.iter().map(|i| i.at.as_str()).collect::<Vec<_>>(), ["a.rows"]);

    let mut issues = Vec::new();
    let bad = json::parse(r#"[{"instrument":"KICK","target":"tilt"},{"target":"mute"},1]"#).unwrap();
    for (i, raw) in bad.as_array().unwrap().iter().enumerate() {
        assert_eq!(AutomationLane::from_json(raw, &format!("l[{i}]"), &mut issues), None);
    }
    let at: Vec<_> = issues.iter().map(|i| i.at.as_str()).collect();
    assert_eq!(at, ["l[0].target", "l[1].instrument", "l[2]"]);
}

#[test]
fn lanes_mute_and_solo_instruments_across_patterns() {
    let track = |name: &str, mute: bool| Track { name: name.into(), mute, ..Track::default() };
    let tracks = [track("KICK", false), track("SNARE", true)];
    let silent = |lanes: &[AutomationLane], step| [0, 1].map(|t| is_silent(&tracks, t, lanes, step));
    assert_eq!(silent(&[], 0), [false, true], "the pattern's own mute");

    let mut mute = AutomationLane::new("KICK", AutomationTarget::Mute);
    mute.paint(4, u32::MAX, fill(ON));
    let mut unmute = AutomationLane::new("SNARE", AutomationTarget::Mute);
    unmute.points = vec![AutomationPoint { step: 0, value: OFF }];
    let lanes = [mute, unmute];
    assert_eq!(silent(&lanes, 0), [false, false]);
    assert_eq!(silent(&lanes, 4), [true, false]);

    // A solo of an instrument this pattern lacks silences all of it.
    let mut solo = AutomationLane::new("HAT", AutomationTarget::Solo);
    solo.paint(8, u32::MAX, fill(ON));
    let lanes = [solo];
    assert_eq!(silent(&lanes, 7), [false, true]);
    assert_eq!(silent(&lanes, 8), [true, true]);
    assert!(is_silent(&tracks, 5, &[], 0), "no such track");
}

#[test]
fn a_volume_is_a_fader_in_decibels() {
    assert_eq!([0.0, 0.5, 1.0].map(volume_db), [None, Some(-15.0), Some(0.0)]);
    assert_eq!((volume_gain(0.0), volume_gain(1.0)), (0.0, 1.0));
    assert!((volume_gain(0.5) - 0.1778).abs() < 1e-4, "-15 dB");
    for level in [0.0, 0.25, 0.5, 1.0] {
        assert!((volume_level(volume_gain(level)) - level).abs() < 1e-9, "{level}");
    }
}

#[test]
fn a_value_and_a_step_are_labelled() {
    let label = |v| AutomationTarget::Volume.value_label(v);
    assert_eq!([label(0.0), label(0.75), label(1.0)], ["0 %", "65 %", "100 %"], "as the track's fader");
    assert_eq!(AutomationTarget::Volume.typed_value("65 %").map(label).as_deref(), Some("65 %"));
    assert_eq!(AutomationTarget::Mute.value_label(0.7), "on");
    assert_eq!(step_label(21), "2.6");
}

#[test]
fn a_drawn_level_glides_to_the_next_step_and_a_held_one_holds() {
    let mut lane = AutomationLane::new("KICK", AutomationTarget::Volume);
    lane.points = vec![
        AutomationPoint { step: 0, value: Some(0.0) },
        AutomationPoint { step: 1, value: Some(1.0) },
        AutomationPoint { step: 4, value: Some(0.5) },
        AutomationPoint { step: 5, value: None },
    ];
    lane.points.insert(2, AutomationPoint { step: 2, value: Some(0.5) });
    assert_eq!(lane.value_at_position(0.25), Some(0.25), "to the next step's point, in a line");
    assert_eq!(lane.value_at_position(1.5), Some(0.75), "on along the line");
    assert_eq!(lane.value_at_position(2.5), Some(0.5), "held: no point on the next step");
    assert_eq!(lane.value_at_position(3.5), Some(0.5), "a jump, not a glide over the hold");
    assert_eq!(lane.value_at_position(4.5), Some(0.5), "no glide into the pattern's");
    let mut click = AutomationLane::new("KICK", AutomationTarget::Volume);
    click.paint(6, 6, fill(Some(1.0)));
    click.paint(0, 5, fill(Some(0.2)));
    assert_eq!(steps(&click), [(0, Some(0.2)), (6, Some(1.0)), (7, None)]);
    click.paint(7, 9, fill(Some(0.2)));
    assert_eq!(click.value_at_position(6.5), Some(1.0), "a step set alone holds for its step");
    let mut mute = lane.clone();
    mute.target = AutomationTarget::Mute;
    assert_eq!(mute.value_at_position(0.75), Some(0.0), "a switch holds");
}

#[test]
fn painting_is_idempotent_and_repainting_a_lane_s_own_values_changes_nothing() {
    let mut base = AutomationLane::new("KICK", AutomationTarget::Volume);
    base.paint(0, 40, fill(Some(0.5)));
    base.paint(8, 12, AutomationStroke::Line((8, 0.0), (12, 1.0)));
    base.paint(20, 23, fill(None));
    let strokes = [
        (4, 30, fill(Some(0.25))),
        (10, 10, fill(None)),
        (0, u32::MAX, fill(Some(1.0))),
        (30, 2, AutomationStroke::Line((30, 0.9), (2, 0.1))),
        (u32::MAX - 3, u32::MAX, AutomationStroke::Line((u32::MAX - 3, 0.0), (u32::MAX, 1.0))),
    ];
    for (from, to, stroke) in strokes {
        let mut once = base.clone();
        once.paint(from, to, stroke);
        let mut twice = once.clone();
        twice.paint(from, to, stroke);
        assert_eq!(twice, once, "painted twice from {from} to {to}: {stroke:?}");
    }
    // Each step painted with the value the lane already has there: the same points.
    for (from, to) in [(0, 40), (9, 11), (19, 25), (0, 100)] {
        let mut same = base.clone();
        for step in from..=to {
            same.paint(step, step, fill(base.value_at(step)));
        }
        assert_eq!(same, base, "its own values repainted from {from} to {to}");
    }
}
