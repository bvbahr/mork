//! The bytes a client is told in a tick (D-PLHL4VJV6T22U665): what the server's content asks for (the others told
//! every tick, K, and the bytes a tick, B), what the wire then makes of it (the parts a tick takes, the bytes the
//! every-tick records reserve, and the class budget the rest of B leaves), and how a tick's records lie in its parts.
//! The server derives it once, at load, and refuses content whose bytes cannot keep the schedule's guarantees; its
//! sender and the load's checks share the one packer (`Budget::layout`).
//!
//! Each part is charged its encoded bytes and the datagram's envelope. A tick's mandatory sends are the own actor and
//! the K others (the reservation R) and the served class's floor records and departures (at most the class budget
//! Q = B - R), so a tick's mandatory bytes never pass B.

use std::fmt;

use super::floor_interval;
use crate::protocol::{
    ACTOR_BYTES, ACTORS_HEADER_BYTES, ACTORS_PART_HEADER_BYTES, DATAGRAM_ENVELOPE_BYTES, DEPARTURE_BYTES, MAX_ACTORS,
    MAX_DATAGRAM_BYTES, MAX_PARTS,
};

/// The most records of one kind a part carries: a count is a byte.
const RECORDS_PER_PART: usize = u8::MAX as usize;

/// Why a budget is refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BudgetFault {
    /// The tick rate gives no floor interval.
    NoFloorInterval { tick_hz: u32 },
    /// Part 0 holds the own actor and the others told every tick.
    TooManyEvery { others: u32, most: usize },
    /// The bytes do not cover the every-tick records and the parts' headers, even in one part.
    BytesBelowReservation { bytes: u32, reservation: usize },
    /// No part count up to the wire's holds a full class.
    NoLayout { bytes: u32 },
    /// A class budget too small for the departures a K member's leaving can leave pending.
    EveryNotKept { capacity: u32, interval: usize, class_bytes: usize },
}

impl fmt::Display for BudgetFault {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFloorInterval { tick_hz } => {
                write!(out, "a floor interval of at least 1 tick needs a tick rate of at least 2 Hz, not {tick_hz} Hz")
            }
            Self::TooManyEvery { others, most } => {
                write!(
                    out,
                    "{others} others told every tick is past the {most} that ride beside the own actor in part 0"
                )
            }
            Self::BytesBelowReservation { bytes, reservation } => {
                write!(out, "{bytes} bytes a tick do not cover the {reservation} the every-tick records reserve")
            }
            Self::NoLayout { bytes } => {
                write!(out, "{bytes} bytes a tick cannot be laid out in {MAX_PARTS} parts, the most a tick has")
            }
            Self::EveryNotKept { capacity, interval, class_bytes } => write!(
                out,
                "a class budget of {class_bytes} bytes cannot hold the departures of a table of {capacity} slots over \
                 {interval} classes beside a floor record, so a departing every-tick actor could find no room"
            ),
        }
    }
}

/// How many records of a tick one part holds.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct PartFill {
    pub actors: usize,
    pub departures: usize,
}

/// A tick's records laid in parts, and the bytes the parts take with their envelopes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Layout {
    pub parts: [PartFill; MAX_PARTS],
    /// How many parts the tick has, which is at least one.
    pub used: usize,
    /// The bytes the parts are charged against the budget.
    pub bytes: usize,
}

/// What the content's K and B come to on this server.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Budget {
    /// K: the others told every tick, besides the own actor.
    others: usize,
    /// B: the bytes of a client's tick, each part charged its envelope.
    bytes: usize,
    /// N: the classes, which a class's turn comes round in.
    interval: usize,
    /// The parts a tick may take, which the reservation counts the headers of.
    parts: usize,
    /// Q: what B leaves of a tick for a class.
    class_bytes: usize,
}

/// The bytes a part is charged beyond its records.
const fn charged_header(part: usize) -> usize {
    (if part == 0 { ACTORS_HEADER_BYTES } else { ACTORS_PART_HEADER_BYTES }) + DATAGRAM_ENVELOPE_BYTES
}

/// The bytes of a part's datagram its records may take.
const fn room(part: usize) -> usize {
    MAX_DATAGRAM_BYTES - if part == 0 { ACTORS_HEADER_BYTES } else { ACTORS_PART_HEADER_BYTES }
}

impl Budget {
    /// The budget of `others` told every tick and `bytes` a tick, for a table of `capacity` slots at `tick_hz`: the
    /// fewest parts that hold a full class, or why there are none.
    pub fn derive(tick_hz: u32, capacity: u32, others: u32, bytes: u32) -> Result<Self, BudgetFault> {
        let interval = usize::try_from(floor_interval(tick_hz)).expect("a tick rate's half fits");
        if interval == 0 {
            return Err(BudgetFault::NoFloorInterval { tick_hz });
        }
        let most = MAX_ACTORS - 1;
        let every = usize::try_from(others).ok().filter(|every| *every <= most);
        let others_usize = every.ok_or(BudgetFault::TooManyEvery { others, most })?;
        let bytes_usize = usize::try_from(bytes).expect("a u32 fits");
        for parts in 1..=MAX_PARTS {
            let reservation = Self::reservation_of(parts, others_usize);
            let Some(class_bytes) = bytes_usize.checked_sub(reservation) else {
                return Err(if parts == 1 {
                    BudgetFault::BytesBelowReservation { bytes, reservation }
                } else {
                    BudgetFault::NoLayout { bytes }
                });
            };
            let budget = Self { others: others_usize, bytes: bytes_usize, interval, parts, class_bytes };
            if budget.holds_a_full_class() {
                return budget.keeps_every(capacity);
            }
        }
        Err(BudgetFault::NoLayout { bytes })
    }

    /// R for `parts`: every part's header and envelope, and the own actor and K others, whether seated or not.
    pub fn reservation_of(parts: usize, others: usize) -> usize {
        (0..parts).map(charged_header).sum::<usize>() + ACTOR_BYTES * (1 + others)
    }

    /// Whether every class the class budget allows, a full class of floor records and departures, lies in `parts`
    /// parts beside the own actor and K others. Fewer every-tick records or fewer of either kind only leave more
    /// room, so the fullest pair of each count of floor records is the one to try.
    fn holds_a_full_class(&self) -> bool {
        let first = 1 + self.others;
        (0..=self.class_bytes / ACTOR_BYTES).all(|floor| {
            let departures = (self.class_bytes - floor * ACTOR_BYTES) / DEPARTURE_BYTES;
            self.layout(first, first + floor, departures).is_some()
        })
    }

    /// Whether a departing every-tick actor always finds room: once every floor member is shed, every class holds
    /// departures only, at most one for each slot but one, and the least-charged still has room for a floor record.
    fn keeps_every(self, capacity: u32) -> Result<Self, BudgetFault> {
        let pending = usize::try_from(capacity.saturating_sub(1)).expect("a u32 fits");
        let least = DEPARTURE_BYTES * (pending / self.interval);
        if least + ACTOR_BYTES > self.class_bytes {
            return Err(BudgetFault::EveryNotKept { capacity, interval: self.interval, class_bytes: self.class_bytes });
        }
        Ok(self)
    }

    /// K: the others told every tick.
    pub const fn others(&self) -> usize {
        self.others
    }

    /// B: the bytes of a client's tick.
    pub const fn bytes(&self) -> usize {
        self.bytes
    }

    /// N: the classes, and the ticks a floor member waits between sends.
    pub const fn interval(&self) -> usize {
        self.interval
    }

    /// The most parts a tick takes.
    pub const fn parts(&self) -> usize {
        self.parts
    }

    /// Q: the bytes a class may charge.
    pub const fn class_bytes(&self) -> usize {
        self.class_bytes
    }

    /// Lays out a tick of `actors` records, the first `first` of them part 0's (the own actor and K others), and
    /// `departures`, or `None` if they do not lie in the parts a tick takes. Departures take the parts from the first
    /// up, each as many as its count and bytes hold, then the rest of the actors, whole records, the same way.
    pub fn layout(&self, first: usize, actors: usize, departures: usize) -> Option<Layout> {
        let mut parts = [PartFill::default(); MAX_PARTS];
        let mut left = [0; MAX_PARTS];
        for (part, room_left) in left.iter_mut().enumerate().take(self.parts) {
            *room_left = room(part);
        }
        left[0] = left[0].checked_sub(first * ACTOR_BYTES)?;
        parts[0].actors = first;
        let mut pending = departures;
        for (fill, room_left) in parts.iter_mut().zip(&mut left) {
            let take = pending.min(*room_left / DEPARTURE_BYTES).min(RECORDS_PER_PART);
            (fill.departures, pending, *room_left) = (take, pending - take, *room_left - take * DEPARTURE_BYTES);
        }
        let mut pending = actors.checked_sub(first)?;
        for (fill, room_left) in parts.iter_mut().zip(&mut left) {
            let take = pending.min(*room_left / ACTOR_BYTES).min(RECORDS_PER_PART - fill.actors);
            (fill.actors, pending, *room_left) = (fill.actors + take, pending - take, *room_left - take * ACTOR_BYTES);
        }
        if departures_left(departures, &parts) > 0 || pending > 0 {
            return None;
        }
        let used = parts.iter().rposition(|fill| fill.actors + fill.departures > 0).map_or(1, |last| last + 1);
        let records = actors * ACTOR_BYTES + departures * DEPARTURE_BYTES;
        let bytes = (0..used).map(charged_header).sum::<usize>() + records;
        Some(Layout { parts, used, bytes })
    }
}

/// The departures of `departures` that no part took.
fn departures_left(departures: usize, parts: &[PartFill]) -> usize {
    departures - parts.iter().map(|fill| fill.departures).sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The content's defaults: 30 Hz, a table of 136, K 16 and 1,536 bytes a tick.
    fn defaults() -> Budget {
        Budget::derive(30, 136, 16, 1536).expect("the defaults are a budget")
    }

    #[test]
    fn the_defaults_take_two_parts_reserve_790_bytes_and_leave_a_class_746() {
        let budget = defaults();
        assert_eq!((budget.interval(), budget.parts(), budget.others(), budget.bytes()), (15, 2, 16, 1536));
        assert_eq!(budget.class_bytes(), 746, "B less 116 + 62 of headers and envelopes and 17 records");
        assert_eq!(Budget::reservation_of(1, 16), 116 + 17 * 36, "one part cannot hold a full class (728)");
    }

    #[test]
    fn a_tick_of_every_feasible_pair_at_the_defaults_lies_in_two_parts_and_within_the_budget() {
        let budget = defaults();
        let first = 1 + budget.others();
        for others in 0..=budget.others() {
            for floor in 0..=budget.class_bytes() / ACTOR_BYTES {
                for departures in 0..=(budget.class_bytes() - floor * ACTOR_BYTES) / DEPARTURE_BYTES {
                    let seated = 1 + others;
                    let layout = budget
                        .layout(seated, seated + floor, departures)
                        .unwrap_or_else(|| panic!("{others} others, {floor} floor, {departures} departures"));
                    assert!(layout.used <= 2 && layout.bytes <= budget.bytes(), "{layout:?}");
                }
            }
        }
        let fullest = budget.layout(first, first + 20, 8).expect("lies in the parts");
        assert_eq!(fullest.bytes, 116 + 62 + 17 * 36 + 20 * 36 + 24, "a full class: 20 records and 8 departures");
        assert!(fullest.bytes <= budget.bytes(), "and the tick is within the budget");
    }

    #[test]
    fn departures_take_the_parts_before_the_floor_records_and_a_part_holds_actors_before_departures() {
        let budget = defaults();
        let layout = budget.layout(17, 17 + 5, 198).expect("lies in two parts");
        // Part 0 holds 1,108 - 636 = 472 bytes beside the 17: 157 departures, and no room for a floor record.
        assert_eq!(layout.parts[0], PartFill { actors: 17, departures: 157 });
        assert_eq!(layout.parts[1], PartFill { actors: 5, departures: 41 });
        assert_eq!(layout.used, 2);
        assert_eq!(budget.layout(1, 1, 0).map(|one| (one.used, one.bytes)), Some((1, 116 + 36)), "an own actor alone");
        assert_eq!(budget.layout(17, 17, 0).map(|one| one.used), Some(1), "a part a record lies in is the only one");
    }

    #[test]
    fn a_tick_that_does_not_lie_in_the_parts_is_none() {
        let budget = defaults();
        assert!(budget.layout(17, 17 + 60, 0).is_none(), "60 floor records need three parts");
        assert!(budget.layout(17, 17, 600).is_none(), "600 departures are 1,800 bytes, past two parts");
        assert!(budget.layout(40, 40, 0).is_none(), "40 every-tick records do not fit part 0");
    }

    #[test]
    fn a_budget_that_one_part_cannot_hold_takes_more_and_one_past_the_wire_s_parts_is_refused() {
        let more = Budget::derive(30, 136, 16, 4000).expect("a bigger budget");
        assert!(more.parts() > 2 && more.parts() <= MAX_PARTS, "{more:?}");
        assert_eq!(more.class_bytes(), 4000 - Budget::reservation_of(more.parts(), 16));
        assert_eq!(Budget::derive(30, 136, 16, 100_000), Err(BudgetFault::NoLayout { bytes: 100_000 }));
        assert!(Budget::derive(30, 136, 0, 240).is_ok(), "the own actor alone, and a class of two floor records");
        let tiny = Budget::derive(30, 136, 16, 600);
        assert_eq!(tiny, Err(BudgetFault::BytesBelowReservation { bytes: 600, reservation: 116 + 17 * 36 }));
    }

    #[test]
    fn the_others_every_tick_ride_in_part_zero_and_are_refused_past_what_it_holds() {
        assert!(Budget::derive(30, 136, 29, 2000).is_ok());
        assert_eq!(Budget::derive(30, 136, 30, 2000), Err(BudgetFault::TooManyEvery { others: 30, most: 29 }));
    }

    #[test]
    fn a_departing_every_tick_actor_finds_room_up_to_a_table_of_3555_slots_at_the_defaults() {
        assert!(Budget::derive(30, 3555, 16, 1536).is_ok(), "3 x floor(3554 / 15) = 708 <= 710");
        assert_eq!(
            Budget::derive(30, 3556, 16, 1536),
            Err(BudgetFault::EveryNotKept { capacity: 3556, interval: 15, class_bytes: 746 }),
            "3 x floor(3555 / 15) = 711"
        );
    }

    #[test]
    fn a_tick_rate_with_no_floor_interval_is_refused() {
        assert_eq!(Budget::derive(1, 136, 16, 1536), Err(BudgetFault::NoFloorInterval { tick_hz: 1 }));
    }
}
