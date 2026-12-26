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
    /// The mouse over the grid, Orbit or the stage: the step or the track name it is on, for its tooltip; whether it changed.
    pub fn grid_hover(&mut self, size: (i32, i32, Scale), x: i32, y: i32) -> bool {
        let is_held = self.chrome.widgets.is_held()
            || matches!(
                self.chrome.grid_hold,
                Some(
                    GridHold::Track(_)
                        | GridHold::Zone(_)
                        | GridHold::Cell(_)
                        | GridHold::Stage(_)
                        | GridHold::Chord(_)
                )
            );
        let spot = self
            .grid_spot_at(size, x, y)
            .or_else(|| self.orbit_spot_at(size, x, y))
            .or_else(|| self.stage_hover_at(size, x, y));
        let hover = match spot {
            spot @ Some(Spot::Cell { .. } | Spot::Name(_)) if !is_held => spot,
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
        let under = if self.chrome.widgets.is_held() || self.chrome.is_covered() {
            None
        } else {
            let layout = self.panel_layout(width, height, scale);
            panel::item_at(&layout.items, x, y).and_then(|item| Some((item.id?, item.rect)))
        };
        let hovered = under.map(|(id, _)| id);
        let is_face_changed =
            self.breed_hover(hovered) | self.sound_map_hover(hovered) | self.chord_hover(under, (x, y), scale);
        let hover = under
            .map(|(id, rect)| self.fx_mark_hover(size, id, (x, y)).unwrap_or((id, rect)))
            .filter(|(id, _)| self.control_tip(*id).is_some());
        let changed = hover != self.chrome.control_hover;
        self.chrome.control_hover = hover;
        changed || is_face_changed
    }

    /// Over a track's volume slider, the mark of an effect under its handle
    /// that the mouse is on, which has a tooltip of its own: the effect's.
    fn fx_mark_hover(&self, size: (i32, i32, Scale), id: Id, (x, y): (i32, i32)) -> Option<(Id, Rect)> {
        let Id::TrackVolume(t) = id else { return None };
        let (effect, mark) = self.grid_layout(size)?.fx_mark_at(t, x, y)?;
        Some((Id::TrackFx(t, u8::try_from(effect).ok()?), mark))
    }

    /// What a control is, said in its tooltip.
    pub(super) fn control_tip(&self, id: Id) -> Option<[Cow<'static, str>; 2]> {
        if let Id::SynthField(field) = id {
            return self.synth_field_tip(field).map(|lines| lines.map(Into::into));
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
        let Id::SynthField(field) = id else { return None };
        let lines = self.synth_field_tip(field)?.map(Into::into);
        let layout = self.panel_layout(size.0, size.1, scale);
        Some((lines, panel::find(&layout.items, id)?.rect))
    }

    /// The tooltip of the note under the mouse (the first of its step); over
    /// a control, what it is.
    pub(super) fn draw_tooltip(&self, canvas: &mut Canvas, scale: Scale) {
        if let Some((lines, rect)) = self.held_control_tip(scale, (canvas.width(), canvas.height())) {
            return view::draw_tooltip_lines(canvas, &lines, rect, scale);
        }
        if matches!(self.chrome.grid_hold, Some(GridHold::Character(_))) {
            // It would hide the characters beside the one dragged.
            return;
        }
        if let Some((id, rect)) = self.chrome.control_hover.filter(|_| !self.chrome.is_covered())
            && let Some(lines) = self.control_tip(id)
        {
            return view::draw_tooltip_lines(canvas, &lines, rect, scale);
        }
        if self.draw_lane_tooltip(canvas, scale) {
            return;
        }
        if self.is_song_view_open() {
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
        if let Some(orbit) = self.orbit_layout(size) {
            return self.draw_orbit_tooltip(canvas, &orbit);
        }
        if let (Some(stage), Spot::Name(t)) = (self.stage_layout(size), hover) {
            return self.draw_stage_tooltip(canvas, &stage, t);
        }
        let (Some(pattern), Some(layout)) = (self.pattern(), self.grid_layout(size)) else { return };
        match hover {
            Spot::Cell { track: t, beat, step } => {
                let Some(track) = pattern.tracks.get(t) else { return };
                let x = self.chrome.widgets.pointer.0;
                let note = self.grid_note_under(size, (t, beat, step), x).and_then(|n| track.notes.get(n));
                let Some(note) = note else { return };
                let Some(cell) = layout.cell_rect(t, beat, step, track) else { return };
                view::draw_tooltip(canvas, &editors::note_tooltip(note, track.transpose), cell, scale);
            }
            Spot::Name(t) => {
                let Some(track) = pattern.tracks.get(t) else { return };
                let lines = editors::track_tooltip(track, &self.track_sound_label(t));
                view::draw_tooltip_lines(canvas, &lines, layout.name_rect(t), scale);
            }
            Spot::Mute(_) | Spot::Solo(_) | Spot::Auto(_) | Spot::Lock(_) | Spot::Row(_) | Spot::AddTrack => {}
        }
    }
}
