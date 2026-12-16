//! What the client has heard of the player's own actor, held apart from what it has shown. An actors
//! frame is a header and then its actors, and a pump can end between them; the header's word on the
//! player's inputs is of the own actor's state in that frame, so it is staged and committed with
//! the actor, never beside an older pose.
//!
//! A header of a newer placement generation (the server put the actor somewhere, or faced it) bars
//! input at once: what is made for the generation before is dropped by the server, and what the
//! player's controls hold (an action, a script's gate, a turn) is of a place it is no longer in. The
//! bar stays until the frame's own actor arrives with the generation's own word, which commits
//! together with a reset, once, before any acknowledgement of the new generation is heard. A frame
//! of an older generation than the newest heard is ignored whole, and so is one of an older tick of the generation:
//! the parts of a tick may come out of order, and the own state is never rolled back to an older word.

use mork_core::protocol::ActorsHeader;

/// What a header of an actors frame is to the own actor's publication.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    /// A generation the client has heard the end of: the frame is let go.
    Superseded,
    /// The newest generation heard, which the frame's own actor commits.
    Current,
}

/// What the own actor's arrival publishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Commit {
    pub header: ActorsHeader,
    /// Whether the placement generation changed: the player's pending action and choices are of
    /// a place it has left, and the publication is as of a fresh start.
    pub reset: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Own {
    /// The generation the published own state is of, which each input is made for.
    committed: u32,
    /// The newest generation any header has told.
    heard: u32,
    /// The newest tick any header of the generation heard has told: a frame of an older tick of it came out of
    /// order, and is let go.
    tick: u64,
    /// The current frame's header, until its own actor commits it or the next header takes its place.
    staged: Option<ActorsHeader>,
    /// How many times a commit changed the generation this session.
    resets: u32,
}

impl Own {
    /// A header of an actors frame is heard.
    pub fn hear_header(&mut self, header: ActorsHeader) -> Frame {
        if header.placement < self.heard || (header.placement == self.heard && header.tick < self.tick) {
            self.staged = None;
            return Frame::Superseded;
        }
        self.tick = if header.placement == self.heard { self.tick.max(header.tick) } else { header.tick };
        self.heard = header.placement;
        self.staged = Some(header);
        Frame::Current
    }

    /// The current frame's own actor is heard: what to publish with it, once.
    pub fn commit(&mut self) -> Option<Commit> {
        let header = self.staged.take()?;
        let reset = header.placement != self.committed;
        if reset {
            self.committed = header.placement;
            self.resets = self.resets.saturating_add(1);
        }
        Some(Commit { header, reset })
    }

    /// Whether a newer generation than the published one has been heard, so that the player's
    /// inputs, aim and gates wait for it.
    pub const fn barred(&self) -> bool {
        self.heard != self.committed
    }

    /// The generation the published own state is of.
    pub const fn placement(&self) -> u32 {
        self.committed
    }

    /// How many times the generation changed at a commit this session.
    pub const fn resets(&self) -> u32 {
        self.resets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(placement: u32, applied_seq: u32) -> ActorsHeader {
        ActorsHeader { tick: u64::from(applied_seq) + 10, applied_seq, placement, ..ActorsHeader::default() }
    }

    #[test]
    fn a_frame_of_the_published_generation_commits_with_its_own_actor_and_resets_nothing() {
        let mut own = Own::default();
        assert_eq!(own.hear_header(header(0, 3)), Frame::Current);
        assert!(!own.barred());
        assert_eq!(own.commit(), Some(Commit { header: header(0, 3), reset: false }));
        assert_eq!(own.commit(), None, "one frame, one commit");
        assert_eq!((own.placement(), own.resets()), (0, 0));
    }

    #[test]
    fn a_newer_generation_bars_at_its_header_and_resets_once_at_its_own_actor() {
        let mut own = Own::default();
        own.hear_header(header(0, 3));
        own.commit();
        assert_eq!(own.hear_header(header(1, 0)), Frame::Current);
        assert!(own.barred(), "from the header, before any actor of the frame");
        assert_eq!(own.placement(), 0, "the publication is the old one, inert");
        assert_eq!(own.commit(), Some(Commit { header: header(1, 0), reset: true }));
        assert!(!own.barred());
        assert_eq!((own.placement(), own.resets()), (1, 1));
        own.hear_header(header(1, 2));
        assert_eq!(own.commit(), Some(Commit { header: header(1, 2), reset: false }), "the generation's next frame");
        assert_eq!(own.resets(), 1);
    }

    #[test]
    fn a_frame_of_an_older_generation_than_one_heard_is_let_go_whole() {
        let mut own = Own::default();
        own.hear_header(header(1, 0));
        assert_eq!(own.hear_header(header(0, 9)), Frame::Superseded, "reordered, while barred");
        assert_eq!(own.commit(), None, "and it stages nothing, the newer frame's header gone with it");
        assert!(own.barred(), "the bar stays until a complete current frame");
        own.hear_header(header(1, 1));
        assert_eq!(own.commit(), Some(Commit { header: header(1, 1), reset: true }));
        assert_eq!(own.hear_header(header(0, 9)), Frame::Superseded, "reordered, once committed");
        assert_eq!((own.placement(), own.barred()), (1, false));
    }

    #[test]
    fn a_frame_of_an_older_tick_of_the_generation_is_let_go_and_never_rolls_the_own_state_back() {
        let mut own = Own::default();
        let at = |tick, applied_seq| ActorsHeader { tick, ..header(0, applied_seq) };
        assert_eq!(own.hear_header(at(101, 7)), Frame::Current);
        assert_eq!(own.commit(), Some(Commit { header: at(101, 7), reset: false }));
        assert_eq!(own.hear_header(at(100, 6)), Frame::Superseded, "reordered behind the newer tick");
        assert_eq!(own.commit(), None, "nothing of it is published");
        assert_eq!(own.hear_header(at(101, 7)), Frame::Current, "the same tick is not older");
        // A new generation starts its ticks over from its own header: the older tick it comes with is not stale.
        assert_eq!(own.hear_header(ActorsHeader { tick: 90, ..header(1, 0) }), Frame::Current);
        assert_eq!(own.hear_header(at(120, 9)), Frame::Superseded, "of the generation before, whatever its tick");
    }

    #[test]
    fn a_frame_without_the_own_actor_keeps_the_bar_and_the_next_header_takes_its_place() {
        let mut own = Own::default();
        own.hear_header(header(0, 3));
        own.commit();
        own.hear_header(header(1, 0));
        // The frame named other actors only; the next header arrives with nothing committed.
        own.hear_header(header(1, 5));
        assert!(own.barred() && own.resets() == 0);
        assert_eq!(own.commit(), Some(Commit { header: header(1, 5), reset: true }), "the pair of the next frame");
        assert_eq!(own.resets(), 1, "one reset, however many frames lacked the actor");
    }

    #[test]
    fn a_generation_skipped_by_lost_frames_is_one_reset() {
        let mut own = Own::default();
        own.hear_header(header(0, 3));
        own.commit();
        own.hear_header(header(4, 0));
        assert_eq!(own.commit(), Some(Commit { header: header(4, 0), reset: true }));
        assert_eq!((own.placement(), own.resets()), (4, 1));
    }

    #[test]
    fn a_new_session_starts_unbarred_at_the_first_generation() {
        let mut own = Own::default();
        own.hear_header(header(7, 0));
        own.commit();
        own = Own::default();
        assert_eq!((own.placement(), own.resets(), own.barred(), own.commit()), (0, 0, false, None));
    }
}
