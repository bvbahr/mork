//! Which squares of the map are asked for, being built and there (task/square-table, DESIGN.md points 1
//! and 2). Everything here follows from the ticks that run and from where the bodies stand, never from how
//! fast the squares are built, so a replay has the same squares at the same ticks on any host.

use std::cmp::Reverse;

use mork_core::content::ServerConfig;
use mork_core::world::ChunkPos;
use mork_core::world::coords::{CHUNK_EDGE_METRES, VOXELS_PER_METRE};
use mork_core::world::map::{SQUARE, Square};
use mork_core::world::table::PosTable;

/// One square is handed out every `P` ticks, and is there `K` ticks after it was: the pace (task/map-squares).
pub(crate) const P: u64 = 2;
pub(crate) const K: u64 = 6;
/// The most squares that are being built at once: hand-outs lie `P` ticks apart or more.
#[allow(clippy::cast_possible_truncation, reason = "a handful of ticks")]
pub(crate) const IN_FLIGHT: usize = K.div_ceil(P) as usize;
/// The threads that make squares: two, so that each square has `2P` ticks of a thread and one that takes long
/// holds up no other (task/map-squares, DESIGN.md "Measuring").
pub(crate) const MAKERS: usize = 2;
/// The squares a body asks at once: its box is no wider than a square, so it touches two along each axis.
const CORNERS: usize = 4;
/// No slot.
const NONE: u16 = u16::MAX;
/// The most slots the table's index can number.
const MOST_SLOTS: usize = NONE as usize;

/// How far past what a player sees or the sim holds round it a player asks, in metres.
pub(crate) const PLAYER_MARGIN_M: u32 = 184;
/// How far past where it asks a player lets go, in metres: one who turns back and forth at a border
/// does not ask anew each time.
const PLAYER_GAP_M: u32 = 32;
/// How far a mob asks and lets go, in metres.
pub(crate) const MOB_ASK_M: u32 = 48;
const MOB_GAP_M: u32 = 16;
/// How far along x or z from where a far mob stands as its turn begins that turn may read, in metres: a way ends
/// short of it. Less than a mob asks for, so that no turn walks on squares only another one asked for.
pub(crate) const FAR_READ_M: u32 = 16;
const _: () = assert!(FAR_READ_M < MOB_ASK_M);

/// The distances a body asks and lets go at, in voxels.
#[derive(Clone, Copy)]
struct Reach {
    ask: i64,
    keep: i64,
}

impl Reach {
    fn of(ask_m: u32, gap_m: u32) -> Self {
        let voxels = |metres: u32| i64::from(metres) * i64::from(VOXELS_PER_METRE);
        Self { ask: voxels(ask_m), keep: voxels(ask_m) + voxels(gap_m) }
    }
}

/// The farther of what a player sees and what the sim holds round one, in metres: the sim holds whole chunks.
fn player_base_m(content: &ServerConfig) -> (u32, u32) {
    let chunks = u32::try_from(content.world.sim_reach_chunks().0).expect("a reach is not negative");
    (content.world.view_distance.horizontal_m, chunks * CHUNK_EDGE_METRES)
}

fn player_reach(content: &ServerConfig) -> Reach {
    let (view, held) = player_base_m(content);
    Reach::of(view.max(held).saturating_add(PLAYER_MARGIN_M), PLAYER_GAP_M)
}

/// The slots a table for `actors` needs: each asker asks `CORNERS` squares at most, and beside those only the
/// squares still being built hold one when nobody wants them. The seats ask too while held, yet `actors` askers
/// are the most there are at once: a held seat's player has no actor, the seats held and the seats played are
/// together no more than `capacity.players`, and the mobs have the other `actors - players` at most.
pub(crate) const fn slots(actors: usize) -> usize {
    CORNERS * actors + IN_FLIGHT
}

/// The spawn's squares: all that a player standing at any seat's spawn asks for. The start makes them and asks
/// for them for good, so that a new player stands on squares that are there.
pub(crate) fn spawn_squares(content: &ServerConfig) -> Vec<[i32; 2]> {
    let (players, reach) = (&content.players, player_reach(content));
    let mut squares = Vec::new();
    for seat in 0..content.capacity.players {
        let x = i64::from(players.spawn_x) + i64::from(seat) * i64::from(players.spawn_spacing_voxels);
        for square in Corners::of([x, players.spawn_z.into()], reach.ask).squares() {
            if !squares.contains(&square) {
                squares.push(square);
            }
        }
    }
    squares
}

/// The squares a mob standing at `at` asks for.
pub(crate) fn mob_squares(at: [i64; 2]) -> impl Iterator<Item = [i32; 2]> {
    Corners::of(at, Reach::of(MOB_ASK_M, MOB_GAP_M).ask).squares()
}

/// The slots of `content`'s table: its actors' ([`slots`]), and one for each of the spawn's squares.
pub(crate) fn slots_of(content: &ServerConfig) -> usize {
    slots(content.capacity.actors as usize) + spawn_squares(content).len()
}

/// Why `content` cannot have a table, if it cannot.
pub(crate) fn check(content: &ServerConfig) -> Result<(), String> {
    let reach = player_reach(content);
    if 2 * reach.keep > SQUARE {
        let metres = |voxels: i64| voxels / i64::from(VOXELS_PER_METRE);
        let (view, held) = player_base_m(content);
        return Err(format!(
            "squares of the map: a player lets go {} m from where it stands, and a box that wide each way is \
             more than a square of {} m: world.view_distance is {view} m and world.sim_reach holds {held} m, \
             and neither may pass {} m",
            metres(reach.keep),
            metres(SQUARE),
            metres(SQUARE) / 2 - i64::from(PLAYER_MARGIN_M + PLAYER_GAP_M),
        ));
    }
    let actors = content.capacity.actors as usize;
    if slots_of(content) > MOST_SLOTS {
        return Err(format!(
            "squares of the map: capacity.actors = {actors} takes a table of {} slots, and its index numbers \
             {MOST_SLOTS} at most",
            slots_of(content)
        ));
    }
    check_waits(content)
}

/// The fastest a new ground may tick: a square is handed out every `P` ticks and is there `K` after, and the pace
/// that was measured gives a square 66.67 ms at this rate.
const MOST_TICK_HZ: u32 = 30;

/// Why someone who comes back could not wait for their squares at the gate, under `content`.
fn check_waits(content: &ServerConfig) -> Result<(), String> {
    let (tick_hz, capacity) = (content.tick_hz, &content.capacity);
    if tick_hz > MOST_TICK_HZ {
        return Err(format!(
            "squares of the map: tick_hz = {tick_hz}, and it would have to be {MOST_TICK_HZ} at most: the squares' \
             pace is in ticks"
        ));
    }
    if capacity.pending_joins < capacity.joins_in_flight {
        return Err(format!(
            "squares of the map: capacity.pending_joins = {}, and it would have to be at least {} \
             (capacity.joins_in_flight), so that no join spends its patience waiting for a gate",
            capacity.pending_joins, capacity.joins_in_flight
        ));
    }
    // A square a player asks for is there within 4 x players x P + K ticks. From then on nobody who knocks later
    // goes first, and there is a slot for every held seat, each free or held back for `expiry_ticks + 1` more at the
    // most. So at the full tick rate a join waits for the two one after the other in the worst order of events, which
    // twice the longer covers.
    //
    // That holds for every join, as of one player's waiting joins only the newest waits on (`Sim::take_knocks`), with
    // a patience of its own, begun when it asked. A join whose character nobody plays waits for the squares, and
    // after them at most once for a slot. A join that ends a playing session waits for the slot that session had,
    // the squares there already, as the held seat asks for them from the tick the session ends.
    //
    // The sim does not end that session itself. It asks for the end, and the network's side of the session closes the
    // connection and says that the client has left (`until_superseded` in session.rs). The two ticks more in `slot`
    // are one for that and one for the sim to see the client gone, so they take for granted that the network's side
    // is done within a tick. A network runtime held up for longer adds its delay to the join's wait, whatever the
    // sim's rate, and this check does not cover that.
    //
    // All of it counts ticks at the full rate. On a host at half its rate a tick lasts twice as long and the
    // patience, a wall time, may end first: the join is then told that the server is full.
    let squares = CORNERS as u64 * u64::from(capacity.players) * P + K;
    let slot = u64::from(content.expiry_ticks()) + 2;
    let least_ms = (2 * squares.max(slot) * 1000).div_ceil(u64::from(tick_hz));
    if u64::from(content.join_patience_ms) < least_ms {
        return Err(format!(
            "squares of the map: join_patience_ms = {}, and it would have to be at least {least_ms}: twice the \
             longer of {squares} ticks for the squares of {} players and {slot} ticks for an actor's slot to come free",
            content.join_patience_ms, capacity.players
        ));
    }
    Ok(())
}

/// Whoever stands in the world, by its number, and where, in voxels along x and z.
#[derive(Clone, Copy)]
pub(crate) struct Asker {
    pub(crate) number: usize,
    pub(crate) player: bool,
    pub(crate) at: [i64; 2],
}

/// The squares from `low` to `high`, both among them: at most two along each axis.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Corners {
    low: [i32; 2],
    high: [i32; 2],
}

impl Corners {
    /// The squares the box reaching `distance` from `at` touches.
    fn of(at: [i64; 2], distance: i64) -> Self {
        let square = |voxel: i64| i32::try_from(voxel.div_euclid(SQUARE)).expect("the world's squares are few");
        Self { low: at.map(|at| square(at - distance)), high: at.map(|at| square(at + distance)) }
    }

    /// The squares asked by a body that asks those of `ask`, keeps those of `keep` and asked these before:
    /// what it asks now, and what it asked before and still keeps. Each axis is judged by itself.
    fn moved(self, ask: Self, keep: Self) -> Self {
        let mut moved = ask;
        for i in 0..2 {
            let (low, high) = (self.low[i].max(keep.low[i]), self.high[i].min(keep.high[i]));
            if low <= high {
                (moved.low[i], moved.high[i]) = (ask.low[i].min(low), ask.high[i].max(high));
            }
        }
        moved
    }

    fn holds(&self, [x, z]: [i32; 2]) -> bool {
        (self.low[0]..=self.high[0]).contains(&x) && (self.low[1]..=self.high[1]).contains(&z)
    }

    /// Where `square`, one of these, is among a body's slots.
    fn corner(&self, [x, z]: [i32; 2]) -> usize {
        usize::from(x != self.low[0]) + 2 * usize::from(z != self.low[1])
    }

    fn squares(self) -> impl Iterator<Item = [i32; 2]> {
        (self.low[1]..=self.high[1]).flat_map(move |z| (self.low[0]..=self.high[0]).map(move |x| [x, z]))
    }
}

/// What a body asks.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Body {
    player: bool,
    corners: Corners,
    /// The table's slot of each of `corners`.
    slots: [u16; CORNERS],
}

impl Body {
    fn asks(&self, player: bool, square: [i32; 2]) -> bool {
        self.player == player && self.corners.holds(square)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum State {
    #[default]
    Free,
    Waiting,
    Building,
    There,
}

#[derive(Clone, Copy, Default)]
struct Entry {
    square: [i32; 2],
    state: State,
    /// The players and the mobs that ask it.
    players: u16,
    mobs: u16,
    /// The tick it was first asked, without a break since.
    since: u64,
    /// The tick a player first asked it, without a break since; of no meaning while no player asks.
    player_since: u64,
}

impl Entry {
    fn wanted(&self) -> bool {
        self.players > 0 || self.mobs > 0
    }

    /// What comes first at a hand-out: what a player wants now, the longest wanted in front, then what only
    /// mobs want, by age, and among equals the square's numbers.
    fn turn(&self) -> (Reverse<bool>, u64, [i32; 2]) {
        let player = self.players > 0;
        (Reverse(player), if player { self.player_since } else { self.since }, self.square)
    }
}

/// A square the table holds, as a test sees it.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) slot: usize,
    pub(crate) square: Square,
    pub(crate) there: bool,
    pub(crate) players: u16,
    pub(crate) mobs: u16,
    pub(crate) building: bool,
    /// The tick it is due, while it is being built.
    pub(crate) due: Option<u64>,
    /// The ticks from which it has been asked, and by a player where one does.
    pub(crate) since: u64,
    pub(crate) player_since: Option<u64>,
}

/// A square that was being built and is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Due {
    pub(crate) slot: usize,
    pub(crate) square: Square,
    /// Somebody still wants it, so it is there; else it is let go.
    pub(crate) wanted: bool,
    /// How many ticks a player has waited for it, where one wants it.
    pub(crate) player_waited: Option<u64>,
}

/// The sim's table of squares. It knows bodies by number and place alone.
pub(crate) struct Table {
    player: Reach,
    mob: Reach,
    entries: Box<[Entry]>,
    index: PosTable<u16>,
    /// The slots no square has, the first `free_len`.
    free: Box<[u16]>,
    free_len: usize,
    /// By an asker's number: what it asks, and, within `settle`, what it is to ask.
    bodies: Box<[Option<Body>]>,
    next: Box<[Option<Body>]>,
    /// The slots being built and the tick each is due, the oldest first.
    flight: [Option<(u16, u64)>; IN_FLIGHT],
    /// The tick of the last hand-out.
    handed: Option<u64>,
    waiting: u32,
    there: u32,
    /// Whether which squares are there has changed since [`Self::take_changed`] last said.
    changed: bool,
    /// Whether a square that was there has been let go since [`Self::take_dropped`] last said.
    dropped: bool,
    /// The askers it has been settled for, one by one: what a settling costs.
    #[cfg(test)]
    settled: u64,
}

impl Table {
    /// A table for askers numbered below `content`'s actors and seats together, which `check` passed.
    pub(crate) fn new(content: &ServerConfig) -> Self {
        let actors = content.capacity.actors as usize;
        let askers = actors + content.capacity.players as usize;
        let slots = slots_of(content);
        assert!(slots <= MOST_SLOTS, "the start refused a table that its index cannot number");
        Self {
            player: player_reach(content),
            mob: Reach::of(MOB_ASK_M, MOB_GAP_M),
            entries: vec![Entry::default(); slots].into_boxed_slice(),
            index: PosTable::new(slots),
            free: (0..NONE).take(slots).rev().collect(),
            free_len: slots,
            bodies: vec![None; askers].into_boxed_slice(),
            next: vec![None; askers].into_boxed_slice(),
            flight: [None; IN_FLIGHT],
            handed: None,
            waiting: 0,
            there: 0,
            changed: false,
            dropped: false,
            #[cfg(test)]
            settled: 0,
        }
    }

    /// The bytes `new` takes from the heap for `content`.
    pub(crate) fn bytes(content: &ServerConfig) -> usize {
        let (actors, seats) = (content.capacity.actors as usize, content.capacity.players as usize);
        let slots = slots_of(content);
        slots * (size_of::<Entry>() + size_of::<u16>())
            + PosTable::<u16>::bytes(slots)
            + 2 * (actors + seats) * size_of::<Option<Body>>()
    }

    /// The askers [`Self::settle`] has taken in, over all its calls.
    #[cfg(test)]
    pub(crate) fn settled(&self) -> u64 {
        self.settled
    }

    /// Whether which squares are there has changed since this last said so.
    pub(crate) fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Whether a square that was there has been let go since this last said so: what is held of it is to be
    /// given up.
    pub(crate) fn take_dropped(&mut self) -> bool {
        std::mem::take(&mut self.dropped)
    }

    /// Each square that is there, with its slot.
    pub(crate) fn there_squares(&self) -> impl Iterator<Item = (Square, u16)> {
        let entries = (0..).zip(self.entries.iter());
        entries
            .filter(|(_, entry)| entry.state == State::There)
            .map(|(slot, entry)| (entry.square.map(i64::from), slot))
    }

    /// Before the first tick: counts `square` as there, and gives the slot the caller is to make it in, at once,
    /// where it was not.
    pub(crate) fn hold_at_start(&mut self, square: [i32; 2]) -> Option<usize> {
        let slot = match self.index.get(key(square)) {
            Some(slot) if self.entries[usize::from(slot)].state == State::There => return None,
            Some(slot) => slot,
            None => self.claim(square, 0),
        };
        // No tick has run, so nothing is being built: it waits.
        self.entries[usize::from(slot)].state = State::There;
        (self.waiting, self.there, self.changed) = (self.waiting - 1, self.there + 1, true);
        Some(slot.into())
    }

    /// Asks for `square`, which is held, as a player and for good.
    pub(crate) fn pin(&mut self, square: [i32; 2]) {
        let slot = self.index.get(key(square)).expect("a pinned square is held");
        self.ask(slot.into(), true, 0);
    }

    /// Before the first tick: settles one who has just come to stand, as [`Self::settle`] would: nobody else
    /// has moved, so nobody else's asks change.
    pub(crate) fn join_at_start(&mut self, asker: Asker) {
        #[cfg(test)]
        {
            self.settled += 1;
        }
        let reach = if asker.player { self.player } else { self.mob };
        let mut body = Body { player: asker.player, corners: Corners::of(asker.at, reach.ask), slots: [NONE; CORNERS] };
        for square in body.corners.squares() {
            let slot = self.index.get(key(square)).unwrap_or_else(|| self.claim(square, 0));
            body.slots[body.corners.corner(square)] = slot;
            self.ask(usize::from(slot), asker.player, 0);
        }
        let before = self.bodies[asker.number].replace(body);
        debug_assert!(before.is_none(), "one that has just come asked nothing");
    }

    /// Before the first tick: forgets `square` if nobody asks for it; whether it did.
    pub(crate) fn let_go_at_start(&mut self, square: [i32; 2]) -> bool {
        let slot = self.index.get(key(square)).expect("the start lets go what it holds");
        let unasked = !self.entries[usize::from(slot)].wanted();
        if unasked {
            (self.there, self.changed, self.dropped) = (self.there - 1, true, true);
            self.release(slot.into());
        }
        unasked
    }

    pub(crate) fn waiting(&self) -> u32 {
        self.waiting
    }

    pub(crate) fn there(&self) -> u32 {
        self.there
    }

    /// Whether every square a player standing at `at` asks for is there.
    pub(crate) fn has_a_player_s_squares(&self, at: [i64; 2]) -> bool {
        Corners::of(at, self.player.ask).squares().all(|square| {
            self.index.get(key(square)).is_some_and(|slot| self.entries[usize::from(slot)].state == State::There)
        })
    }

    /// Whether `square` is among those a player standing at `at` asks for, held or not.
    pub(crate) fn a_player_asks(&self, at: [i64; 2], square: Square) -> bool {
        Corners::of(at, self.player.ask).holds(numbers(square))
    }

    /// The slot `square` is there in, where it is.
    pub(crate) fn there_slot(&self, square: Square) -> Option<u16> {
        let slot = self.index.get(key(numbers(square)))?;
        (self.entries[usize::from(slot)].state == State::There).then_some(slot)
    }

    /// The squares somebody asks for, there or not: those it holds but for the ones being built that nobody
    /// asks for any more.
    pub(crate) fn wanted(&self) -> u32 {
        let abandoned = self.flight.iter().flatten().filter(|(slot, _)| !self.entries[usize::from(*slot)].wanted());
        u32::try_from(self.entries.len() - self.free_len - abandoned.count()).expect("the index numbers every slot")
    }

    /// Every square it holds, in the slots' order.
    #[cfg(test)]
    pub(crate) fn held(&self) -> Vec<Held> {
        let held = self.entries.iter().enumerate().filter(|(_, entry)| entry.state != State::Free);
        held.map(|(slot, entry)| Held {
            slot,
            square: entry.square.map(i64::from),
            there: entry.state == State::There,
            players: entry.players,
            mobs: entry.mobs,
            building: entry.state == State::Building,
            due: self.flight.iter().flatten().find(|&&(at, _)| usize::from(at) == slot).map(|&(_, due)| due),
            since: entry.since,
            player_since: (entry.players > 0).then_some(entry.player_since),
        })
        .collect()
    }

    /// The next square that is due at `tick`, taken in: it is there, or let go where nobody wants it.
    pub(crate) fn take_due(&mut self, tick: u64) -> Option<Due> {
        let (slot, _) = self.flight[0].filter(|&(_, due)| due <= tick)?;
        self.flight.rotate_left(1);
        self.flight[IN_FLIGHT - 1] = None;
        let slot = usize::from(slot);
        let entry = self.entries[slot];
        let wanted = entry.wanted();
        if wanted {
            self.entries[slot].state = State::There;
            (self.there, self.changed) = (self.there + 1, true);
        } else {
            self.release(slot);
        }
        let player_waited = (entry.players > 0).then(|| tick - entry.player_since);
        Some(Due { slot, square: entry.square.map(i64::from), wanted, player_waited })
    }

    /// Settles who asks what at `tick`, from everyone who stands in the world. In three passes, so that a
    /// square one body leaves as another comes keeps its age, and so that a full table can take bodies that
    /// change all their squares at once: the asks of squares that have a slot, then the ends of asks, then
    /// the squares that need a slot.
    pub(crate) fn settle(&mut self, tick: u64, askers: impl Iterator<Item = Asker>) {
        self.next.fill(None);
        for asker in askers {
            #[cfg(test)]
            {
                self.settled += 1;
            }
            let reach = if asker.player { self.player } else { self.mob };
            let ask = Corners::of(asker.at, reach.ask);
            let held = self.bodies[asker.number].filter(|body| body.player == asker.player);
            let corners = held.map_or(ask, |body| body.corners.moved(ask, Corners::of(asker.at, reach.keep)));
            // One that asks what it asked keeps its slots, and no pass has anything to do for it.
            self.next[asker.number] = match held {
                Some(body) if body.corners == corners => Some(body),
                _ => Some(Body { player: asker.player, corners, slots: [NONE; CORNERS] }),
            };
        }
        for number in 0..self.next.len() {
            let (old, Some(mut new)) = (self.bodies[number], self.next[number]) else { continue };
            if old == Some(new) {
                continue;
            }
            for square in new.corners.squares() {
                let corner = new.corners.corner(square);
                if let Some(old) = old.filter(|old| old.asks(new.player, square)) {
                    new.slots[corner] = old.slots[old.corners.corner(square)];
                } else if let Some(slot) = self.index.get(key(square)) {
                    new.slots[corner] = slot;
                    self.ask(usize::from(slot), new.player, tick);
                }
            }
            self.next[number] = Some(new);
        }
        for number in 0..self.bodies.len() {
            let Some(old) = self.bodies[number] else { continue };
            if self.next[number] == Some(old) {
                continue;
            }
            for square in old.corners.squares() {
                if !self.next[number].is_some_and(|new| new.asks(old.player, square)) {
                    self.unask(usize::from(old.slots[old.corners.corner(square)]), old.player);
                }
            }
        }
        for number in 0..self.next.len() {
            let Some(mut new) = self.next[number] else { continue };
            if self.bodies[number] == Some(new) {
                continue;
            }
            for square in new.corners.squares() {
                let corner = new.corners.corner(square);
                if new.slots[corner] == NONE {
                    let slot = self.index.get(key(square)).unwrap_or_else(|| self.claim(square, tick));
                    new.slots[corner] = slot;
                    self.ask(usize::from(slot), new.player, tick);
                }
            }
            self.next[number] = Some(new);
        }
        std::mem::swap(&mut self.bodies, &mut self.next);
    }

    /// The square handed out at `tick`, if the pace allows one and one waits: its slot and its numbers. Its
    /// class is what its askers make it now.
    pub(crate) fn hand_out(&mut self, tick: u64) -> Option<(usize, Square)> {
        if self.waiting == 0 || self.handed.is_some_and(|last| tick < last + P) {
            return None;
        }
        let (slot, entry) = self
            .entries
            .iter_mut()
            .enumerate()
            .filter(|(_, entry)| entry.state == State::Waiting)
            .min_by_key(|(_, entry)| entry.turn())
            .expect("a square that waits was counted");
        entry.state = State::Building;
        let square = entry.square.map(i64::from);
        self.waiting -= 1;
        self.handed = Some(tick);
        let free = self.flight.iter_mut().find(|flight| flight.is_none()).expect("the pace bounds what is built");
        *free = Some((u16::try_from(slot).expect("the index numbers every slot"), tick + K));
        Some((slot, square))
    }

    fn claim(&mut self, square: [i32; 2], tick: u64) -> u16 {
        self.free_len = self.free_len.checked_sub(1).expect("a slot for every square that can be held");
        let slot = self.free[self.free_len];
        self.entries[usize::from(slot)] = Entry { square, state: State::Waiting, since: tick, ..Entry::default() };
        self.index.insert(key(square), slot).expect("the index holds a square for every slot");
        self.waiting += 1;
        slot
    }

    fn release(&mut self, slot: usize) {
        self.index.remove(key(self.entries[slot].square));
        self.entries[slot].state = State::Free;
        self.free[self.free_len] = u16::try_from(slot).expect("the index numbers every slot");
        self.free_len += 1;
    }

    fn ask(&mut self, slot: usize, player: bool, tick: u64) {
        let entry = &mut self.entries[slot];
        if player {
            if entry.players == 0 {
                entry.player_since = tick;
            }
            entry.players += 1;
        } else {
            entry.mobs += 1;
        }
    }

    /// Ends one ask. A square nobody wants any more gives its slot back, but for one being built, which its
    /// worker writes until it is due.
    fn unask(&mut self, slot: usize, player: bool) {
        let entry = &mut self.entries[slot];
        if player {
            entry.players -= 1;
        } else {
            entry.mobs -= 1;
        }
        if entry.wanted() {
            return;
        }
        match entry.state {
            State::Waiting => self.waiting -= 1,
            State::There => (self.there, self.changed, self.dropped) = (self.there - 1, true, true),
            State::Building => return,
            State::Free => unreachable!("a free slot is asked by nobody"),
        }
        self.release(slot);
    }
}

/// What the index looks a square up by.
/// A square of the map in the table's numbers.
fn numbers(square: Square) -> [i32; 2] {
    square.map(|of| i32::try_from(of).expect("the world's squares are few"))
}

fn key([x, z]: [i32; 2]) -> ChunkPos {
    ChunkPos::new(x, 0, z)
}

#[cfg(test)]
mod tests;
