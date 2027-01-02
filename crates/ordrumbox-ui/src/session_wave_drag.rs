//! The handles of a sample's waveform, in the kit editor and in the track
//! editor's sample bar: a press near the start, the end, a loop point or the
//! end of the decay, dragged sideways, moves it. The start, the end and the
//! loop's points land on the nearest zero crossing, so that they do not
//! click (`kit_editor/wave_drag.rs`). Kit edits, as the knobs: not undo steps.

use super::Session;
use crate::kit_editor::{Wave, WaveDrag};
use crate::panel::Kind;
use crate::panel::hardware::screen_inside;
use crate::scale::Scale;

impl Session {
    /// The waveform at `(x, y)`: the kit editor's, else the track editor's.
    fn wave_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<Wave> {
        if let Some(sample) = self.kit_editor.sample().filter(|_| self.is_kit_table_shown()) {
            let screen = self.kit_layout(size).envelope_rect();
            if screen.contains(x, y) {
                return Some(Wave::new(self.kit_index, sample, screen_inside(screen, size.2)));
            }
        }
        if self.missing_instrument().is_some() {
            // The track editor is greyed out.
            return None;
        }
        let (width, height, scale) = size;
        let layout = self.panel_layout(width, height, scale);
        let item = layout.items.iter().find(|i| matches!(i.kind, Kind::Envelope { .. }) && i.rect.contains(x, y))?;
        let (kit, sample) = self.editor_track().and_then(|t| self.track_kit_sample(t))?;
        Some(Wave::new(kit, sample, item.wave_rect(scale)))
    }

    /// The handle at `(x, y)`, as a press there holds it.
    fn wave_handle_at(&self, size: (i32, i32, Scale), x: i32, y: i32) -> Option<WaveDrag> {
        self.wave_at(size, x, y)?.handle_at(&self.kits, x, size.2)
    }

    /// A handle is under the pointer: the pointer shows a sideways drag.
    pub(super) fn is_over_wave_handle(&self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        self.wave_handle_at(size, x, y).is_some()
    }

    /// A press at `(x, y)`: on a handle, the drag of it starts. Whether it was one.
    pub(super) fn press_wave_handle(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let Some(drag) = self.wave_handle_at(size, x, y) else { return false };
        self.kit_editor.hold_wave(drag);
        true
    }

    /// The mouse at `x` with a handle held: the handle there, its point on
    /// the nearest zero crossing; whether to redraw.
    pub(super) fn wave_drag_move(&mut self, x: i32) -> bool {
        let Some(drag) = self.kit_editor.wave_drag() else { return false };
        let Some((field, value)) = drag.value_at(&self.kits, x) else { return false };
        let (kit, sample) = drag.sample();
        self.set_kit_sample_value(kit, sample, field, value);
        true
    }

    /// A handle is held.
    pub(super) fn is_wave_dragging(&self) -> bool {
        self.kit_editor.wave_drag().is_some()
    }

    /// Let go of the handle held.
    pub(super) fn release_wave_handle(&mut self) {
        self.kit_editor.release_wave();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::Canvas;
    use crate::test_support::SIZE;
    use crate::ui_input::{Button, PointerShape};
    use crate::{theme, view};
    use ordrumbox_core::Library;
    use ordrumbox_dsp::SampleBuffer;
    use ordrumbox_engine::kit::edit::SampleField;
    use ordrumbox_engine::kit::{BankSample, Kit, KitSample, SampleBank};
    use ordrumbox_system::kits::KitSet;
    use std::sync::Arc;

    /// A kit of one 1 s sample, a square wave at 50 Hz (a zero crossing every 10 ms),
    /// on the track editor's track; the kit editor open.
    fn session() -> Session {
        let (library, _) = Library::parse(r#"{"patterns":[{"name":"p","tracks":[{"name":"KICK"}]}]}"#).unwrap();
        let sample = KitSample { key: Some("KICK".into()), path: "k/kick.wav".into(), ..KitSample::default() };
        let kit = Kit { name: "k".into(), samples: vec![sample], ..Kit::default() };
        let square: Vec<f32> = (0..1000).map(|i| if (i / 10) % 2 == 0 { 0.5 } else { -0.5 }).collect();
        let buffer = Arc::new(SampleBuffer::mono(square, 1000));
        let bank =
            SampleBank::from_samples(vec![BankSample { kit: "k".into(), sample: kit.samples[0].clone(), buffer }]);
        let mut s = Session::new(library, KitSet::new(vec![kit], &bank, None, None, None), Vec::new());
        s.set_size(SIZE);
        s.kits_changed("kits loaded".into());
        s.toggle_kit_editor();
        s
    }

    /// The x of `fraction` of the kit editor's waveform, and its middle's y.
    fn at(s: &Session, fraction: f64) -> (i32, i32) {
        let r = screen_inside(s.kit_layout(SIZE).envelope_rect(), SIZE.2);
        (r.x + (fraction * f64::from(r.w - 1)).round() as i32, r.y + r.h / 2)
    }

    #[test]
    fn a_handle_dragged_moves_its_point_onto_a_zero_crossing() {
        let mut s = session();
        let (x, y) = at(&s, 1.0);
        assert_eq!(s.pointer_shape(SIZE, x, y), PointerShape::ResizeHorizontal, "over the end");
        assert!(s.mouse_down(SIZE, x, y, Button::Left, false));
        assert_eq!(s.pointer_shape(SIZE, 0, 0), PointerShape::ResizeHorizontal, "held");
        let (x, _) = at(&s, 0.62);
        s.mouse_move(SIZE, x, y, false);
        s.mouse_up();
        assert_eq!(s.kits.sample(0, 0).unwrap().end_ms, Some(620.0), "on the crossing at 620 ms");
        assert!(s.kit_editor.wave_drag().is_none());
    }

    #[test]
    fn a_handle_is_where_its_line_is_drawn_in_both_editors() {
        for (scheme, scale) in [(1, Scale::ONE), (1, Scale::whole(2)), (theme::CARTOON, Scale::ONE)] {
            assert!(theme::set_scheme(scheme));
            let (w, h) = view::min_window_size(scale, view::Shown::all());
            let size = (w, h, scale);
            let mut s = session();
            s.set_size(size);
            s.chrome.color_scheme = scheme;
            let item = s.panel_layout(w, h, scale).items.into_iter().find(|i| matches!(i.kind, Kind::Envelope { .. }));
            let mut pixels = vec![0; (w * h) as usize];
            s.draw(&mut Canvas::new(&mut pixels, w as usize, h as usize), scale);
            for screen in [s.kit_layout(size).envelope_rect(), item.expect("the track editor's waveform").rect] {
                // The lines of the start and of the end, near the foot of the screen, under the marks.
                let y = screen.bottom() - 4 * scale;
                let is_line = |x: &i32| pixels[(y * w + x) as usize] == theme::ACCENT;
                let start = (screen.x..screen.right()).find(is_line).expect("the start's line");
                // The first column of a line a pixel of the scale wide.
                let end = (screen.x..screen.right()).rev().find(is_line).expect("the end's line") - scale.px() + 1;
                let wave = s.wave_at(size, start, y).expect("a waveform");
                assert_eq!(
                    (wave.fraction(start), wave.fraction(end)),
                    (0.0, 1.0),
                    "scheme {scheme}, scale {scale}: {screen:?}"
                );
            }
        }
    }

    #[test]
    fn the_loop_points_have_handles_only_while_it_loops() {
        let mut s = session();
        s.set_kit_sample_value(0, 0, SampleField::LoopStart, 300.0);
        let (x, y) = at(&s, 0.3);
        assert!(!s.is_over_wave_handle(SIZE, x, y), "no loop");
        s.set_kit_sample_value(0, 0, SampleField::Loop, 1.0);
        assert!(s.is_over_wave_handle(SIZE, x, y));
        assert!(s.mouse_down(SIZE, x, y, Button::Left, false));
        let (x, _) = at(&s, 0.41);
        s.mouse_move(SIZE, x, y, false);
        s.mouse_up();
        assert_eq!(s.kits.sample(0, 0).unwrap().loop_start_ms, Some(410.0), "on the crossing at 410 ms");
    }

    #[test]
    fn a_press_away_from_the_handles_is_no_drag() {
        let mut s = session();
        // Between the end of the decay (at 505 ms) and the end of the sample.
        let (x, y) = at(&s, 0.75);
        assert!(!s.press_wave_handle(SIZE, x, y));
        assert_eq!(s.pointer_shape(SIZE, x, y), PointerShape::Arrow);
    }
}
