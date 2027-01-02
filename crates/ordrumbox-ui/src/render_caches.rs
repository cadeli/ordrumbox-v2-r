//! What drawing keeps from one frame to the next, so as not to make it
//! again: no state of the session, which is drawn the same without it. The
//! window's [`crate::Ui`] holds it and hands it to each frame.

use crate::image::{FaceCache, ScaledCache};
use crate::song_view::GroundCache;

/// The pictures and the grounds kept between two frames.
#[derive(Debug, Default)]
pub(crate) struct RenderCaches {
    /// The faces, at the sizes they are drawn at (Orbit, the family of a preset).
    pub(crate) faces: FaceCache,
    /// The logo and the musicians, at the heights they are drawn at.
    pub(crate) images: ScaledCache,
    /// The song panel's ground while the song plays (`song_view/ground_cache.rs`).
    pub(crate) song_ground: GroundCache,
}
