//! A lane's points moved along it, as measures of the song are inserted,
//! deleted or repeated (`song/arrange.rs`).

use super::{AutomationLane, AutomationPoint};

impl AutomationLane {
    /// `count` steps inserted at step `at`: the points from there on move
    /// after them, and the lane holds in them what it set just before.
    pub(crate) fn insert_steps(&mut self, at: u32, count: u32) {
        for point in self.points.iter_mut().filter(|point| point.step >= at) {
            point.step = point.step.saturating_add(count);
        }
    }

    /// Steps `from..end` taken out: from `from` on, the lane sets what it set
    /// from `end` on.
    pub(crate) fn remove_steps(&mut self, from: u32, end: u32) {
        let resume = self.value_at(end);
        self.points.retain(|point| point.step < from || point.step > end);
        for point in self.points.iter_mut().filter(|point| point.step > end) {
            point.step -= end - from;
        }
        self.set_point(from, resume);
        self.drop_repeats();
    }

    /// What `source` sets over `from..end` set from step `to` on, over as
    /// many steps; after them the lane sets what `source` set from `end` on.
    pub(crate) fn copy_steps(&mut self, source: &Self, from: u32, end: u32, to: u32) {
        let stop = to.saturating_add(end - from);
        self.points.retain(|point| point.step < to || point.step > stop);
        self.set_point(to, source.value_at(from));
        for point in source.points.iter().filter(|point| point.step > from && point.step < end) {
            self.set_point(to.saturating_add(point.step - from), point.value);
        }
        self.set_point(stop, source.value_at(end));
        self.drop_repeats();
    }

    /// A point at `step` setting `value`, in place of the one there.
    fn set_point(&mut self, step: u32, value: Option<f64>) {
        match self.points.binary_search_by_key(&step, |point| point.step) {
            Ok(i) => self.points[i].value = value,
            Err(i) => self.points.insert(i, AutomationPoint { step, value }),
        }
    }

    /// No point left that repeats the value before it.
    fn drop_repeats(&mut self) {
        let mut previous = None;
        self.points.retain(|point| {
            let is_kept = point.value != previous;
            previous = point.value;
            is_kept
        });
    }
}
