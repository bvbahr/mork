//! The client's own squares of the map (task/client-squares): four slots by parity, one for each square the view
//! touches. Every wait here is for a state the pump compares each time, not for an event, so none is missed: a job
//! is submitted only while its square is there, and what waits is found by what it is still owed.

use std::sync::Arc;

use super::{Life, Replica, SQUARE_CHUNKS, Word};
use crate::clock;
#[cfg(debug_assertions)]
use crate::session::{ColumnMode, JobKind};
use crate::session::{SQUARE_SLOTS, SlotState, SquareSource, Task, square_slot};
use crate::world::ChunkPos;
use crate::world::buildings::trim::TrimLibrary;
use crate::world::ground::SquareView;
use crate::world::map::{Map, Square, square_of};

/// The microseconds since `then_ns` on the client's clock.
fn micros_since(then_ns: u64) -> u32 {
    u32::try_from(clock::now_ns().saturating_sub(then_ns) / 1000).unwrap_or(u32::MAX)
}

/// What a slot knows of its square, the API thread's alone.
#[derive(Clone, Copy, Default)]
pub(super) struct SquareRecord {
    /// The view's square of this slot's parity, by the last look; `None` where the view touches none.
    pub(super) wanted: Option<Square>,
    /// The square whole in the slot.
    pub(super) holds: Option<Square>,
    /// The square handed out to a worker, from the hand-out to its completion, whatever the view does meanwhile.
    pub(super) making: Option<Square>,
    /// The jobs out that read the slot.
    pub(super) readers: u32,
    /// Those who waited for `wanted` have been told that it is there.
    pub(super) woken: bool,
    /// The first drawn chunk of the square held has been told.
    pub(super) told: bool,
    /// When the view touched `wanted`, a square whose first drawn chunk is still to be told, on the client's clock;
    /// 0 once it is told.
    pub(super) touched_ns: u64,
    /// When the view distance itself first reached that square; 0 until it has.
    pub(super) reached_ns: u64,
    /// How long after the touch it was whole, in microseconds; 0 until it is, and for one whole at the touch.
    pub(super) whole_us: u32,
}

/// The records of a replica's slots.
pub(super) type SquareRecords = [SquareRecord; SQUARE_SLOTS as usize];

/// The squares a mesh job of the chunk at `pos` reads, each once: its own, and those of the columns beside it, whose
/// trees and rocks reach into it.
fn mesh_squares(pos: ChunkPos) -> impl Iterator<Item = Square> {
    let sides = [pos.x, pos.z].map(|at| {
        let [low, high] = [-1, 1].map(|by| (i64::from(at) + by).div_euclid(SQUARE_CHUNKS));
        low..=high
    });
    let [x, z] = sides;
    x.flat_map(move |x| z.clone().map(move |z| [x, z]))
}

impl Replica {
    /// Says what map the session's squares are made of, by the welcome's terrain seed, and the `trim` compiled of
    /// its buildings; without it no square is made. Nothing on old ground.
    pub fn attach_map(&mut self, map: Arc<Map>, trim: Arc<TrimLibrary>) {
        if !self.is_faceted() {
            return;
        }
        let source = SquareSource { map, trim, seed: self.terrain_seed };
        self.api.attach_squares(source.clone());
        self.map = Some(source);
    }

    /// Lets the map go, once no worker holds the session.
    pub(super) fn detach_map(&mut self) {
        self.api.detach_squares();
        self.map = None;
    }

    /// `f` of `square` and what it was made from, if a slot holds it whole, wanted by the view or not. Never
    /// waits, and asks for nothing.
    pub fn read_square<R>(&self, square: Square, f: impl FnOnce(SquareView<'_>, &SquareSource) -> R) -> Option<R> {
        let source = self.map.as_ref()?;
        self.api.squares()?.read(square_slot(square), square, |built| f(built, source))
    }

    /// Whether a job that reads `square` may be submitted: whole in its slot, wanted, and none being made there.
    fn square_there(&self, square: Square) -> bool {
        let record = &self.squares[square_slot(square)];
        record.making.is_none() && record.holds == Some(square) && record.wanted == Some(square)
    }

    /// `square_there` of the square the chunk at `pos` lies in; true on old ground, which has none.
    pub(super) fn ground_there(&self, pos: ChunkPos) -> bool {
        !self.is_faceted() || self.square_there(square_of(pos))
    }

    /// Counts a job submitted that reads the square of the chunk at `pos`.
    pub(super) fn read_begins(&mut self, pos: ChunkPos) {
        if self.is_faceted() {
            self.squares[square_slot(square_of(pos))].readers += 1;
        }
    }

    /// Counts it done, by the job's own record: also a job orphaned, failed or cancelled.
    pub(super) fn read_ends(&mut self, pos: ChunkPos) {
        if self.is_faceted() {
            self.squares[square_slot(square_of(pos))].readers -= 1;
        }
    }

    /// `ground_there` for a mesh job of the chunk at `pos`, which reads the squares of its nine columns.
    pub(super) fn mesh_ground_there(&self, pos: ChunkPos) -> bool {
        !self.is_faceted() || mesh_squares(pos).all(|square| self.square_there(square))
    }

    /// Counts a mesh job submitted of the chunk at `pos`.
    pub(super) fn mesh_read_begins(&mut self, pos: ChunkPos) {
        if self.is_faceted() {
            mesh_squares(pos).for_each(|square| self.squares[square_slot(square)].readers += 1);
        }
    }

    /// Counts it done, as `read_ends`.
    pub(super) fn mesh_read_ends(&mut self, pos: ChunkPos) {
        if self.is_faceted() {
            mesh_squares(pos).for_each(|square| self.squares[square_slot(square)].readers -= 1);
        }
    }

    /// Sets each slot's wanted square to the one of its parity that the view now touches.
    pub(super) fn want_squares(&mut self) {
        let Some(within) = self.within.filter(|_| self.is_faceted()) else { return };
        let sides = within
            .held_ground()
            .map(|side| [side.start().div_euclid(SQUARE_CHUNKS), side.end().div_euclid(SQUARE_CHUNKS)]);
        let mut wanted = [None; SQUARE_SLOTS as usize];
        for x in sides[0] {
            for z in sides[1] {
                wanted[square_slot([x, z])] = Some([x, z]);
            }
        }
        for (record, wanted) in self.squares.iter_mut().zip(wanted) {
            if record.wanted != wanted {
                (record.wanted, record.woken) = (wanted, false);
                // A square made and then left before the view reached it is held, and still to be told.
                let to_be_told = wanted.is_some() && (record.holds != wanted || !record.told);
                record.touched_ns = if to_be_told { clock::now_ns() } else { 0 };
                (record.reached_ns, record.whole_us) = (0, 0);
            }
            if record.touched_ns != 0 && record.reached_ns == 0 && wanted.is_some_and(|of| within.view_reaches(of)) {
                record.reached_ns = clock::now_ns();
            }
        }
    }

    /// The pump's two points for the slots: wakes what waited for a square that is there, and hands the nearest
    /// square wanted and not there to a worker, if no other is being made and no job reads its slot.
    pub(super) fn follow_squares(&mut self) {
        let Some(within) = self.within.filter(|_| self.map.is_some()) else { return };
        for slot in 0..self.squares.len() {
            let record = self.squares[slot];
            if let Some(square) = record.wanted
                && !record.woken
                && self.square_there(square)
            {
                let begun = clock::now_ns();
                self.wake_square(square);
                let took = u32::try_from(clock::now_ns().saturating_sub(begun)).unwrap_or(u32::MAX);
                self.squares[slot].woken = true;
                self.stats.squares.wakes[slot] += 1;
                self.stats.squares.wake_ns[slot] = took;
            }
        }
        if self.squares.iter().any(|record| record.making.is_some()) {
            return;
        }
        let from_centre = |square: Square| {
            let centre = [i64::from(within.centre.x), i64::from(within.centre.z)];
            let [x, z] = [0, 1].map(|axis| {
                let low = square[axis] * SQUARE_CHUNKS;
                (low - centre[axis]).max(centre[axis] - (low + SQUARE_CHUNKS - 1)).max(0)
            });
            x.max(z)
        };
        let next = (0_u32..)
            .zip(&self.squares)
            .filter_map(|(slot, record)| {
                let square = record.wanted?;
                (record.holds != Some(square) && record.readers == 0).then(|| (from_centre(square), slot, square))
            })
            .min();
        if let Some((_, slot, square)) = next {
            self.hand_out(slot, square);
        }
    }

    /// Closes the slot and submits the making of `square` in it; where the queue is full all is as it was, and
    /// the next pump finds the same state.
    fn hand_out(&mut self, slot: u32, square: Square) {
        let Some(slots) = self.api.squares() else { return };
        slots.close(slot as usize);
        let task = Task::Square(slot);
        if !(self.api.request_square(slot, square, clock::now_ns()) && self.pool.submit(task)) {
            self.api.unrequest(task);
            // The square it held is still whole.
            slots.open(slot as usize);
            return;
        }
        let record = &mut self.squares[slot as usize];
        (record.holds, record.making, record.woken, record.told) = (None, Some(square), false, false);
    }

    pub(super) fn complete_square(&mut self, slot: u32) {
        let task = Task::Square(slot);
        self.api.delivered(task);
        let ready = self.api.state(task) == SlotState::Ready;
        assert!(self.api.release(task), "a making given back had its completion delivered");
        let record = &mut self.squares[slot as usize];
        record.holds = record.making.take().filter(|_| ready);
        if record.touched_ns != 0 && record.holds.is_some() && record.holds == record.wanted {
            record.whole_us = micros_since(record.touched_ns);
        }
    }

    /// Notes that a chunk at `pos` is drawn, the first of its square's where that is still to be told.
    pub(super) fn square_drawn(&mut self, pos: ChunkPos) {
        if !self.is_faceted() {
            return;
        }
        let square = square_of(pos);
        let slot = square_slot(square);
        let record = &mut self.squares[slot];
        if record.reached_ns == 0 || record.wanted != Some(square) {
            return;
        }
        let (took, whole) = (micros_since(record.reached_ns), record.whole_us);
        (record.touched_ns, record.reached_ns, record.told) = (0, 0, true);
        self.stats.squares.drawn[slot] += 1;
        self.stats.squares.drawn_us[slot] = took;
        self.stats.squares.whole_us[slot] = whole;
    }

    /// Lists what waits for `square`, on the lists that are there already: one pass over the columns and over the
    /// entries' places, which reaches into an entry only where its square matches.
    pub(super) fn wake_square(&mut self, square: Square) {
        for (column, record) in (0_u32..).zip(self.tables.columns.iter()) {
            if matches!(record.life, Life::Wanted | Life::Leaving)
                && record.pending.is_some()
                && square_of(ChunkPos::new(record.pos.x, 0, record.pos.z)) == square
            {
                self.tables.retry_columns.put(column);
            }
        }
        // The chunks whose mesh reads it, as `mesh_squares` has it: its own and those a column beside it.
        let [reads_x, reads_z] = square.map(|at| at * SQUARE_CHUNKS - 1..=(at + 1) * SQUARE_CHUNKS);
        for index in 0..self.tables.places.len() {
            let Some(pos) = self.tables.places[index] else { continue };
            if !(reads_x.contains(&i64::from(pos.x)) && reads_z.contains(&i64::from(pos.z))) {
                continue;
            }
            let entry = &self.tables.entries[index];
            // Queued edits don't count: a chunk they would bring up to the word is listed once too many.
            let behind = entry.parcel.is_some()
                || entry
                    .server
                    .is_some_and(|server| entry.resident.is_none_or(|held| Word::from(held.state) != server));
            let meshes = entry.drawing.due && entry.drawing.job.is_none();
            let index = u32::try_from(index).expect("the held volume is small");
            if entry.refused.is_none() && behind && square_of(pos) == square {
                self.tables.retry_entries.put(index);
            }
            if meshes {
                self.list(index);
            }
        }
    }

    /// Whether every square the view touches is there and its waiters woken, and none is being made.
    pub(super) fn squares_at_rest(&self) -> bool {
        self.squares.iter().all(|record| {
            record.making.is_none() && record.wanted.is_none_or(|square| record.holds == Some(square) && record.woken)
        })
    }

    /// Holds the four counts of readers to the jobs out.
    #[cfg(debug_assertions)]
    pub(super) fn check_readers(&self) {
        if !self.is_faceted() {
            return;
        }
        let mut out = [0; SQUARE_SLOTS as usize];
        let mut read = |square: Square| out[square_slot(square)] += 1;
        for slot in 0..self.api.slot_count() {
            if self.api.is_requested(Task::Chunk(slot)) {
                let job = self.api.job(slot);
                if matches!(job.kind, JobKind::Generate | JobKind::Install) {
                    read(square_of(job.pos));
                }
            }
            if self.api.is_requested(Task::Mesh(slot)) {
                mesh_squares(self.api.mesh_job(slot).pos).for_each(&mut read);
            }
        }
        for column in 0..self.api.column_count() {
            if self.api.is_requested(Task::Column(column)) {
                let job = self.api.column_job(column);
                if job.mode != ColumnMode::Edit {
                    read(square_of(ChunkPos::new(job.x, 0, job.z)));
                }
            }
        }
        let counted = self.squares.map(|record| record.readers);
        assert_eq!(counted, out, "the readers counted are the jobs out that read a square");
    }
}
