//! A handle of a sample's waveform held by the mouse: where it is on
//! screen, and the setting its drag gives.

use ordrumbox_core::num::MS_PER_SECOND;
use ordrumbox_engine::kit::edit::SampleField;

use crate::rect::Rect;
use crate::sample_overlay::{Handle, Overlay, Shape};
use crate::scale::Scale;
use ordrumbox_system::kits::KitSet;

/// How far from a handle a press still takes it, px at scale 1.
const HANDLE_REACH: i32 = 5;
/// How far a point looks for a zero crossing, seconds either side.
const SNAP_SECONDS: f64 = 0.003;

/// A handle of a waveform held by the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WaveDrag {
    wave: Wave,
    handle: Handle,
}

/// A sample's waveform on screen: which sample, and where it is drawn, inside its screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wave {
    kit: usize,
    sample: usize,
    rect: Rect,
}

impl Wave {
    /// The waveform of sample `sample` of kit `kit`, drawn in `rect`.
    pub(crate) fn new(kit: usize, sample: usize, rect: Rect) -> Self {
        Self { kit, sample, rect }
    }

    /// The handle at `x`, `scale` the window's, if a press there takes one.
    pub(crate) fn handle_at(self, kits: &KitSet, x: i32, scale: Scale) -> Option<WaveDrag> {
        let overlay = Overlay::new(&self.shape(kits)?)?;
        let reach = f64::from(HANDLE_REACH * scale) / self.span();
        let handle = overlay.handle_at(self.fraction(x), reach)?;
        Some(WaveDrag { wave: self, handle })
    }

    /// The playback settings of its sample, its length known.
    fn shape(&self, kits: &KitSet) -> Option<Shape> {
        let instrument = kits.sample(self.kit, self.sample)?;
        let duration_ms = kits.buffer(&instrument.path)?.seconds() * MS_PER_SECOND;
        Some(Shape::of(instrument, duration_ms)).filter(|shape| shape.duration_ms > 0.0)
    }

    /// The pixels from its first column to its last, at least one.
    fn span(&self) -> f64 {
        f64::from((self.rect.w - 1).max(1))
    }

    /// Where `x` is along it, a fraction of the sample.
    pub(crate) fn fraction(&self, x: i32) -> f64 {
        f64::from(x - self.rect.x) / self.span()
    }
}

impl Handle {
    /// The setting it moves.
    const fn field(self) -> SampleField {
        match self {
            Self::Start => SampleField::Start,
            Self::End => SampleField::End,
            Self::LoopStart => SampleField::LoopStart,
            Self::LoopEnd => SampleField::LoopEnd,
            Self::DecayEnd => SampleField::Decay,
        }
    }
}

impl WaveDrag {
    /// The sample it is on: its kit, its index there.
    pub(crate) fn sample(&self) -> (usize, usize) {
        (self.wave.kit, self.wave.sample)
    }

    /// The setting it moves, and its value with the mouse at `x`: a point of
    /// the sound on the nearest zero crossing. `None` when the sample is gone.
    pub(crate) fn value_at(&self, kits: &KitSet, x: i32) -> Option<(SampleField, f64)> {
        let Self { wave, handle } = *self;
        let shape = wave.shape(kits)?;
        let value = shape.dragged(handle, wave.fraction(x));
        // The decay is a time in whole ms, not a point of the sound: no zero crossing.
        if handle == Handle::DecayEnd {
            return Some((handle.field(), value.round()));
        }
        let Some(buffer) = kits.sample(wave.kit, wave.sample).and_then(|s| kits.buffer(&s.path)) else {
            return Some((handle.field(), value));
        };
        let snapped = buffer.nearest_zero_crossing(value / MS_PER_SECOND, SNAP_SECONDS) * MS_PER_SECOND;
        // Snapped, then kept within its bounds again.
        Some((handle.field(), shape.dragged(handle, snapped / shape.duration_ms)))
    }
}
