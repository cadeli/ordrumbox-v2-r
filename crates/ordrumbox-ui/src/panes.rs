//! Which editors the window shows beside each view: the track editor on the
//! right, the note editor under it. Each view keeps its own, as the mixer and
//! the synth editor want the room the grid can spare. It knows nothing of the
//! session, which says which view is shown.

use ordrumbox_core::json::{Object, Value};

use crate::panel::ViewButton;

/// An editor the window shows or folds beside a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EditorPane {
    /// The track editor, on the right.
    Track,
    /// The note editor, under the views that edit notes.
    Note,
}

impl EditorPane {
    /// Whether `view` has a place for it.
    pub(crate) const fn has_place(self, view: ViewButton) -> bool {
        match self {
            // The list and the pads take it on the stage.
            Self::Track => !matches!(view, ViewButton::Stage),
            Self::Note => matches!(view, ViewButton::Grid | ViewButton::Orbit | ViewButton::PianoRoll),
        }
    }

    /// Whether `view` shows it until the user says otherwise: folded where
    /// the view needs the width, or does not act on a track.
    const fn is_shown_at_first(self, view: ViewButton) -> bool {
        self.has_place(view) && !matches!(view, ViewButton::Mixer | ViewButton::Synth | ViewButton::Song)
    }
}

/// The editors shown beside each view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Panes {
    /// For each view, in the order of [`ViewButton::ALL`].
    track: [bool; ViewButton::ALL.len()],
    note: [bool; ViewButton::ALL.len()],
}

impl Default for Panes {
    fn default() -> Self {
        let at_first = |pane: EditorPane| ViewButton::ALL.map(|view| pane.is_shown_at_first(view));
        Self { track: at_first(EditorPane::Track), note: at_first(EditorPane::Note) }
    }
}

impl Panes {
    /// The simple view: every editor folded, in every view.
    pub(crate) const fn folded() -> Self {
        let none = [false; ViewButton::ALL.len()];
        Self { track: none, note: none }
    }

    /// Whether it is the simple view.
    pub(crate) fn is_simple(self) -> bool {
        self == Self::folded()
    }

    /// The simple view; again, each view with the editors it has at first.
    pub(crate) fn toggle_simple(&mut self) {
        *self = if self.is_simple() { Self::default() } else { Self::folded() };
    }

    /// Whether `view` shows `pane`.
    pub(crate) fn is_shown(self, pane: EditorPane, view: ViewButton) -> bool {
        let shown = match pane {
            EditorPane::Track => self.track,
            EditorPane::Note => self.note,
        };
        ViewButton::ALL.into_iter().zip(shown).any(|(v, is_shown)| v == view && is_shown)
    }

    /// `pane` shown or folded in `view`, if it has a place there.
    pub(crate) fn set_shown(&mut self, pane: EditorPane, view: ViewButton, is_shown: bool) {
        let shown = match pane {
            EditorPane::Track => &mut self.track,
            EditorPane::Note => &mut self.note,
        };
        for (_, place) in ViewButton::ALL.into_iter().zip(shown).filter(|(v, _)| *v == view && pane.has_place(view)) {
            *place = is_shown;
        }
    }

    /// `pane` folded in `view` if shown there, else shown.
    pub(crate) fn toggle(&mut self, pane: EditorPane, view: ViewButton) {
        self.set_shown(pane, view, !self.is_shown(pane, view));
    }

    /// The views that show `pane` and those that fold it, as the settings keep them.
    pub(crate) fn setting(self, pane: EditorPane) -> Value {
        let mut views = Object::new();
        for view in ViewButton::ALL.into_iter().filter(|view| pane.has_place(*view)) {
            views.insert(view.setting(), Value::from(self.is_shown(pane, view)));
        }
        Value::from(views)
    }

    /// `pane` as the settings keep it under `key`: what is wrong is added to
    /// `wrong`, and left as it was. An earlier release kept one `true` or
    /// `false` for every view: folded, it is in all of them; shown, it is
    /// where it is at first.
    pub(crate) fn read_setting(&mut self, pane: EditorPane, (key, value): (&str, &Value), wrong: &mut Vec<String>) {
        if let Some(was_shown) = value.as_bool() {
            for view in ViewButton::ALL {
                self.set_shown(pane, view, was_shown && pane.is_shown_at_first(view));
            }
            return;
        }
        let Some(views) = value.as_object() else {
            wrong.push(format!("{key}: {} is not the views that show it, left as it was", value.to_json()));
            return;
        };
        for (name, value) in views.iter() {
            let view = ViewButton::from_setting(name).filter(|view| pane.has_place(*view));
            match (view, value.as_bool()) {
                (Some(view), Some(is_shown)) => self.set_shown(pane, view, is_shown),
                (None, _) => wrong.push(format!("{key}: \"{name}\" is not a view with a place for it, not used")),
                (_, None) => {
                    wrong.push(format!("{key}: {name}: {} is not true or false, left as it was", value.to_json()));
                }
            }
        }
    }
}
