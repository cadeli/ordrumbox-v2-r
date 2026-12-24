//! "Shake it up": three quick rearrangements of the song shown (two parts
//! swapped, a surprise break, a bigger finish), from the ARRANGE card or the
//! Song menu, each one undo step whose message says where it is.

use super::Session;
use super::session_song_arrange::measure_span;

impl Session {
    /// Two different parts, drawn at random, in each other's place.
    pub(super) fn swap_song_parts(&mut self) {
        let swapped = self.editor.swap_song_parts(None, &mut self.generators.rng);
        self.song_edit_result(match swapped {
            Ok(Some([first, second])) => {
                let (first, second) = (measure_span(first.start, first.end), measure_span(second.start, second.end));
                Ok(format!("swapped {first} and {second}"))
            }
            Ok(None) => Err("the song needs two different parts to swap".into()),
            Err(refused) => Err(refused),
        });
    }

    /// A break before a part drawn at random.
    pub(super) fn add_song_break(&mut self) {
        let added = self.editor.add_song_break(None, &mut self.generators.rng);
        self.song_edit_result(match added {
            Ok(Some(measures)) => Ok(format!("a break at {}", measure_span(measures.start, measures.end))),
            Ok(None) => Err("no room left for a break".into()),
            Err(refused) => Err(refused),
        });
    }

    /// The end of the song climbing to the wildest energy.
    pub(super) fn build_song_finish(&mut self) {
        let climbing = self.editor.build_song_finish(None);
        self.song_edit_result(match climbing {
            Ok(Some(measures)) => Ok(format!("a bigger finish over {}", measure_span(measures.start, measures.end))),
            Ok(None) if self.song().is_none_or(|song| song.clips.is_empty()) => {
                Err("no clip to build a finish from".into())
            }
            Ok(None) => Err("the finish is as big as it gets".into()),
            Err(refused) => Err(refused),
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::command::Command;
    use crate::menu_action::SongAction;
    use crate::session::session_song::tests::{clips, session};
    use crate::song_button::SongButton;

    #[test]
    fn two_parts_swap_in_one_undo_step() {
        let mut s = session();
        s.song_button(SongButton::SwapParts);
        assert_eq!(s.message, "the song needs two different parts to swap");
        s.song_menu_pick(SongAction::Add { measure: 2, pattern_id: "a".into() });
        let written = clips(&s);
        s.song_button(SongButton::SwapParts);
        assert!(s.message.starts_with("swapped measures 1-2 and measure"), "{}", s.message);
        assert_ne!(clips(&s), written);
        s.undo();
        assert_eq!(clips(&s), written);
    }

    #[test]
    fn the_finish_climbs_until_it_cannot_and_a_break_finds_its_room() {
        let mut s = session();
        s.run(Command::BiggerFinish);
        assert_eq!(s.message, "a bigger finish over measure 2");
        s.run(Command::BiggerFinish);
        assert_eq!(s.message, "the finish is as big as it gets");
        s.run(Command::SurpriseBreak);
        assert_eq!(s.message, "no room left for a break", "a single short part");
        s.song_menu_pick(SongAction::Add { measure: 2, pattern_id: "a".into() });
        s.run(Command::SurpriseBreak);
        assert_eq!(s.message, "a break at measure 2");
    }
}
