//! The tooltips of the session's views: what the mouse is over that has
//! one (a control, a note, a track name), and drawing it.

use std::borrow::Cow;

use super::Session;
use super::session_chrome::GridHold;
use crate::canvas::Canvas;
use crate::control_help;
use crate::editors;
use crate::panel::{self, Id, Rect};
use crate::scale::Scale;
use crate::view::{self, Spot};

impl Session {
    /// The mouse over the grid: the step or the track name it is on, for its tooltip; whether it changed.
    pub fn grid_hover(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let is_held = self.chrome.widgets.is_held()
            || matches!(self.chrome.grid_hold, Some(GridHold::Track(_) | GridHold::Zone(_) | GridHold::Cell(_)));
        let hover = match self.grid_spot_at(size, x, y) {
            spot @ Some(view::Spot::Cell { .. } | view::Spot::Name(_)) if !is_held => spot,
            _ => None,
        };
        let changed = hover != self.chrome.hover;
        self.chrome.hover = hover;
        changed
    }

    /// The mouse over the panels: the control under it that has a tooltip
    /// (none while a control is dragged); whether it changed.
    pub fn control_hover(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let (width, height, scale) = size;
        let hover = if self.chrome.widgets.is_held() || self.chrome.is_covered() {
            None
        } else {
            let layout = self.panel_layout(width, height, scale);
            panel::item_at(&layout.items, x, y)
                .and_then(|item| Some((item.id?, item.rect)))
                .filter(|(id, _)| self.control_tip(*id).is_some())
        };
        let changed = hover != self.chrome.control_hover;
        self.chrome.control_hover = hover;
        changed
    }

    /// What a control is, said in its tooltip.
    pub(super) fn control_tip(&self, id: Id) -> Option<[Cow<'static, str>; 2]> {
        if let Id::SynthField(fi) = id {
            return self.synth_field_tip(fi).map(|lines| lines.map(Into::into));
        }
        if id == Id::KitSampleFile {
            return self.kit_file_tip().map(|path| [Cow::Borrowed("File"), Cow::Owned(path)]);
        }
        control_help::tip(id)
    }

    /// The control of the synth editor held, whose tooltip says its value:
    /// its tooltip stays while it is dragged.
    fn held_control_tip(&self, scale: Scale, size: (i32, i32)) -> Option<([Cow<'static, str>; 2], Rect)> {
        let id = self.chrome.widgets.drag?.id;
        let Id::SynthField(fi) = id else { return None };
        let lines = self.synth_field_tip(fi)?.map(Into::into);
        let layout = self.panel_layout(size.0, size.1, scale);
        Some((lines, panel::find(&layout.items, id)?.rect))
    }

    /// The tooltip of the note under the mouse (the first of its step); over
    /// a control, what it is.
    pub(super) fn draw_tooltip(&self, canvas: &mut Canvas, scale: Scale) {
        if let Some((lines, rect)) = self.held_control_tip(scale, (canvas.width(), canvas.height())) {
            return view::draw_tooltip_lines(canvas, &lines, rect, scale);
        }
        if let Some((id, rect)) = self.chrome.control_hover.filter(|_| !self.chrome.is_covered())
            && let Some(lines) = self.control_tip(id)
        {
            return view::draw_tooltip_lines(canvas, &lines, rect, scale);
        }
        if self.draw_lane_tooltip(canvas, scale) {
            return;
        }
        if self.song_view_open() {
            return self.draw_song_tooltip(canvas, scale);
        }
        if self.piano_roll_open() {
            return self.draw_roll_tooltip(canvas, scale);
        }
        let Some(hover) = self.chrome.hover else { return };
        if self.chrome.is_covered() || self.kit_editor.is_open() {
            return;
        }
        let size = (canvas.width(), canvas.height(), scale);
        let (Some(pattern), Some(layout)) = (self.pattern(), self.grid_layout(size)) else { return };
        match hover {
            view::Spot::Cell { track: t, beat, step } => {
                let Some(track) = pattern.tracks.get(t) else { return };
                let x = self.chrome.widgets.pointer.0;
                let note = self.grid_note_under(size, (t, beat, step), x).and_then(|n| track.notes.get(n));
                let Some(note) = note else { return };
                let Some(cell) = layout.cell_rect(t, beat, step, track) else { return };
                view::draw_tooltip(canvas, &editors::note_tooltip(note, track.transpose), cell, scale);
            }
            view::Spot::Name(t) => {
                let Some(track) = pattern.tracks.get(t) else { return };
                let lines = editors::track_tooltip(track, &self.track_sound_label(t));
                view::draw_tooltip_lines(canvas, &lines, layout.name_rect(t), scale);
            }
            Spot::Mute(_) | Spot::Solo(_) | Spot::Auto(_) | Spot::Lock(_) | Spot::AddTrack => {}
        }
    }
}
