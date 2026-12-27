//! Painting JAM: the pads and the surface, which have files of their own.

use ordrumbox_core::Stutter;
use ordrumbox_engine::Surface;

use super::{JamLayout, PADS, PadState, pads, surface};
use crate::canvas::Canvas;

/// What JAM shows.
#[derive(Debug)]
pub struct JamView {
    pub triggers: [PadState; PADS.len()],
    pub stutters: [PadState; Stutter::ALL.len()],
    /// The pads play nothing now (the song mode): they are greyed out.
    pub is_greyed: bool,
    pub surface: Surface,
    pub is_surface_held: bool,
}

/// Paint JAM under the scene.
pub fn draw(canvas: &mut Canvas, view: &JamView, layout: &JamLayout) {
    pads::draw(canvas, layout, view);
    surface::draw(canvas, &layout.surface, view.surface, view.is_surface_held, layout.scale);
}
