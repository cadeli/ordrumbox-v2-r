//! The keys of the panels over the window: the menus' search, the file
//! picker, the notices.

use crate::edge::Edge;
use crate::panel::Step;

/// Keys a panel over the window reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKey {
    Escape,
    Enter,
    /// Backspace: the parent folder.
    Back,
    Move(isize),
    /// ← / →: the value of a setting, the one before or after.
    Side(Step),
    /// Home / End.
    Edge(Edge),
    /// A character typed.
    Letter(char),
}
