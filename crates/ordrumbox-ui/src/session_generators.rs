//! What the generators read and draw from: the scales and styles of the
//! assets, what the library's tags teach, the style chosen, the random draws.

use ordrumbox_core::{Rng, Scales, Styles};
use ordrumbox_logic::Editor;
use ordrumbox_logic::tools::LearnedStyles;

/// The session's generation sources.
#[derive(Debug)]
pub(super) struct Generators {
    /// What the generators and the arpeggios read (`scales.json`).
    pub(super) scales: Scales,
    /// The styles of `styles.json`.
    pub(super) styles: Styles,
    /// Those styles with what the library's tags teach.
    pub(super) learned_styles: LearnedStyles,
    /// The style B and D generate in (Generate menu); `None`: the pattern's, else a drawn one.
    pub(super) style: Option<String>,
    /// Random draws of the generators.
    pub(super) rng: Rng,
}

impl Default for Generators {
    fn default() -> Self {
        Self {
            scales: Scales::default(),
            styles: Styles::default(),
            learned_styles: LearnedStyles::default(),
            style: None,
            rng: Rng::from_time(),
        }
    }
}

impl Generators {
    /// Generate from `scales` and `styles` (`scales.json`, `styles.json`).
    pub(super) fn set_sources(&mut self, scales: Scales, styles: Styles) {
        self.scales = scales;
        self.styles = styles;
    }

    /// The styles the generation follows now: `styles.json` with what the
    /// library's tags teach, learned again when the library changed.
    pub(super) fn learn(&mut self, editor: &Editor) -> &Styles {
        self.learned_styles.update(&self.styles, editor)
    }

    /// The styles the header and the Generate tab show: what the library taught,
    /// else (before the first frame learned it) the written ones.
    pub(super) fn shown_styles(&self) -> &Styles {
        self.learned_styles.learned().unwrap_or(&self.styles)
    }

    /// The loop start of pattern `p` (loop `pass` of the playback): new lines for
    /// its tracks in auto mode, in the styles the library teaches; whether any changed.
    pub(super) fn auto_loop(&mut self, editor: &mut Editor, p: usize, pass: u64) -> bool {
        let styles = self.learn(editor).clone();
        let rng = &mut self.rng;
        editor.auto_loop(p, pass, &self.scales, &styles, rng)
    }
}
