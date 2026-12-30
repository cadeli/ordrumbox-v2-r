//! The filter and the echo played by hand on the whole mix.

use super::*;

fn played(surface: Surface) -> HostMix {
    HostMix { surface, ..HostMix::default() }
}

/// The furthest the signal goes from one sample to the next: its treble.
fn treble(signal: &[f32]) -> f32 {
    signal.windows(2).map(|pair| (pair[1] - pair[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn the_filter_takes_the_treble_away_and_gives_it_back_bit_for_bit() {
    let signal = |surface: Surface| {
        let mut engine = engine();
        engine.set_host_mix(played(surface));
        engine.play(pass(0, &[0, 4_000, 8_000], 48_000));
        render(&mut engine, 12_000)
    };
    let as_written = signal(Surface::REST);
    let dark = signal(Surface { filter: 0.2, ..Surface::REST });
    assert!(treble(&dark[4_000..]) < 0.2 * treble(&as_written[4_000..]));

    // Moved then let go: once the ramp is over, the mix of an engine never touched.
    let mut engine = engine();
    engine.set_host_mix(played(Surface { filter: 0.2, ..Surface::REST }));
    render(&mut engine, 4_096);
    engine.set_host_mix(HostMix::default());
    render(&mut engine, 48_000);
    assert_eq!(engine.surface, Surface::REST);
    let mut untouched = super::engine();
    render(&mut untouched, 48_000 + 4_096);
    for engine in [&mut engine, &mut untouched] {
        engine.play(pass(0, &[0], 48_000));
    }
    assert_eq!(render(&mut engine, 2_000), render(&mut untouched, 2_000));
}

#[test]
fn the_mix_thrown_into_the_echo_repeats_after_the_surface_is_let_go() {
    let tail = |echo: f32| {
        let mut engine = engine();
        engine.set_host_mix(played(Surface { echo, ..Surface::REST }));
        // The surface's ramp over, before the hit.
        render(&mut engine, 8_192);
        engine.play(echo_pass(0.0));
        let mut signal = render(&mut engine, 1_024);
        engine.set_host_mix(HostMix::default());
        signal.extend(render(&mut engine, 4_700 - 1_024));
        peak(&signal[ECHO_WINDOW])
    };
    assert!(tail(0.0) < 1e-4, "no echo by itself: {}", tail(0.0));
    assert!(tail(1.0) > 1e-2, "{}", tail(1.0));
}

#[test]
fn a_surface_moves_part_of_the_way_then_settles_on_its_target() {
    let target = Surface { filter: 0.5, echo: 1.0 };
    let mut surface = Surface { filter: 0.25, echo: 0.0 };
    surface.approach(&target, 0.5);
    assert_eq!(surface, Surface { filter: 0.375, echo: 0.5 });
    for _ in 0..20 {
        surface.approach(&target, 0.5);
    }
    assert_eq!(surface, target);
}
