//! The server's own record of a case (`mork_server::residency_record`) laid out by player: which of the players a
//! seat was on each tick, each mover's steps, and what residency sent for.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use mork_core::actors::position::MorkPosition;
use mork_core::world::ChunkPos;
use mork_server::residency_record::{Event, Why};

use super::places::{Way, flat};

/// How far off its way a player may be and still be taken for that way's mover, in metres.
const ON_ITS_WAY_M: f32 = 100.0;

/// One tick of a mover's: where it was to step from, whether it waited, and what for.
pub(super) struct Row {
    pub(super) tick: u64,
    pub(super) position: MorkPosition,
    pub(super) waited: bool,
    pub(super) missing: Vec<(ChunkPos, Why)>,
}

impl Row {
    pub(super) fn centre(&self) -> ChunkPos {
        let [x, y, z] = self.position.chunk;
        ChunkPos::new(x, y, z)
    }
}

/// Who a player of the record is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Who {
    Mover(usize),
    Returner,
}

#[derive(Clone, Copy)]
pub(super) struct Load {
    pub(super) tick: u64,
    pub(super) who: Who,
    pub(super) column: bool,
}

pub(super) struct Told {
    /// Each mover's ticks in the window, oldest first.
    pub(super) movers: Vec<Vec<Row>>,
    /// What residency sent for in the window.
    pub(super) loads: Vec<Load>,
}

/// Which way's mover stands at `position`, or a returning player, who is far from every way.
fn who_at(ways: &[Arc<Way>], position: &MorkPosition) -> Who {
    let at = flat(position);
    let on = ways.iter().position(|way| {
        let (along, off) = way.measure(at);
        along > -ON_ITS_WAY_M && along < way.length() && off < ON_ITS_WAY_M
    });
    on.map_or(Who::Returner, Who::Mover)
}

/// The record's events of the ticks `window`, by player.
pub(super) fn laid_out(events: &[Event], ways: &[Arc<Way>], window: &Range<u64>) -> Told {
    let mut seats = HashMap::new();
    for event in events {
        if let Event::Step { tick, seat, position, .. } = event {
            seats.insert((*tick, *seat), who_at(ways, position));
        }
    }
    let mut told = Told { movers: ways.iter().map(|_| Vec::new()).collect(), loads: Vec::new() };
    for event in events {
        match *event {
            Event::Step { tick, seat, position, waited } if window.contains(&tick) => {
                if let Who::Mover(n) = seats[&(tick, seat)] {
                    told.movers[n].push(Row { tick, position, waited, missing: Vec::new() });
                }
            }
            Event::Missing { tick, seat, pos, why } if window.contains(&tick) => {
                if let Who::Mover(n) = seats[&(tick, seat)] {
                    told.movers[n].last_mut().expect("its step is noted first").missing.push((pos, why));
                }
            }
            Event::Sent { tick, seat, column, .. } if window.contains(&tick) => {
                // A seat with a load has a step on the tick: residency sends only for seats with a player.
                told.loads.push(Load { tick, who: seats[&(tick, seat)], column });
            }
            _ => {}
        }
    }
    told
}
