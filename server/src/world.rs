//! The world the server serves: the chunk store, who is subscribed to which chunks, and the three
//! things told about them. A chunk's state is answered whole on the control stream when asked for;
//! an edit is sent at once as a datagram; and each tick a few chunk digests are sent round-robin,
//! which is how a client that lost a datagram finds out (D-X64KZJS6PXJEYSZI).

use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bytes::BytesMut;
use mork_core::content::ServerWorldContent;
use mork_core::metrics::{Distribution, Histogram};
use mork_core::net::server::{Ticker, Traffic};
use mork_core::protocol::{ChunkDigest, MAX_DIGESTS, Message, Refusal, encode_digests};
use mork_core::world::block::BlockId;
use mork_core::world::hash::chunk_hash;
use mork_core::world::store::{ChunkState, ChunkStore, EditError, EditEvent, generated_chunk};
use mork_core::world::{ChunkPos, VoxelPos, codec};

struct Subscription {
    pos: ChunkPos,
    /// The hash of the chunk as generated, once known: the state of the chunk until it is edited.
    base_hash: Option<u64>,
}

struct Peer {
    id: u64,
    ticker: Ticker,
    subscriptions: Vec<Subscription>,
    /// Where each subscribed chunk is in `subscriptions`.
    subscribed: HashMap<ChunkPos, usize>,
    /// Where the next digests start, so every subscription gets its turn.
    cursor: usize,
}

impl Peer {
    /// Replaces `digests` with those due this tick, at most `count`.
    fn next_digests(&mut self, count: usize, edited: &HashMap<ChunkPos, ChunkState>, digests: &mut Vec<ChunkDigest>) {
        digests.clear();
        let total = self.subscriptions.len();
        for _ in 0..count.min(total) {
            let subscription = &self.subscriptions[self.cursor % total];
            self.cursor = (self.cursor + 1) % total;
            let state = edited
                .get(&subscription.pos)
                .copied()
                .or_else(|| subscription.base_hash.map(|hash| ChunkState { version: 0, hash }));
            digests.extend(state.map(|state| ChunkDigest { pos: subscription.pos, state }));
        }
    }
}

/// The connected clients, with what the tick and the edits encode their datagrams into: kept
/// between uses, so telling everyone of something does not allocate for each.
struct Peers {
    list: Vec<Peer>,
    wire: BytesMut,
    digests: Vec<ChunkDigest>,
}

pub(crate) struct World {
    content: ServerWorldContent,
    /// Held for as long as an edit takes, which is a generation the first time a chunk is edited.
    store: Mutex<ChunkStore>,
    /// The states of the edited chunks, which the tick reads: it must never wait on an edit.
    edited_states: Mutex<HashMap<ChunkPos, ChunkState>>,
    /// Lock order: peers, then edited states; the store is taken alone, or before the edited states.
    peers: Mutex<Peers>,
    next_peer: AtomicU64,
    /// How long the world's work off the tick takes: generating an answer, and the scans a
    /// subscription and an edit make.
    work: Arc<Histogram>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().expect("no task panics while holding the lock")
}

impl World {
    pub(crate) fn new(content: ServerWorldContent) -> Self {
        Self {
            content,
            store: Mutex::new(ChunkStore::new(content.terrain_seed, content.max_edited_chunks as usize)),
            edited_states: Mutex::new(HashMap::new()),
            peers: Mutex::new(Peers {
                list: Vec::new(),
                wire: BytesMut::with_capacity(MAX_WIRE),
                digests: Vec::with_capacity(MAX_DIGESTS),
            }),
            next_peer: AtomicU64::new(0),
            work: Arc::default(),
        }
    }

    pub(crate) fn terrain_seed(&self) -> u64 {
        self.content.terrain_seed
    }

    pub(crate) fn work(&self) -> Distribution {
        self.work.snapshot()
    }

    /// Makes the client's ticker known to the tick loop and reads the tick it joins on, both under
    /// the lock the loop holds while it counts a tick and sends it: so the join tick is the last
    /// one sent without this client, and the next is its first.
    pub(crate) fn join(&self, ticker: Ticker, tick: &AtomicU64) -> (u64, u64) {
        let mut peers = lock(&self.peers);
        let id = self.next_peer.fetch_add(1, Relaxed);
        peers.list.push(Peer { id, ticker, subscriptions: Vec::new(), subscribed: HashMap::new(), cursor: 0 });
        (id, tick.load(Relaxed))
    }

    pub(crate) fn leave(&self, id: u64) {
        lock(&self.peers).list.retain(|peer| peer.id != id);
    }

    /// Counts the tick and tells every client of it, with its share of digests. A client whose
    /// connection is gone is forgotten.
    pub(crate) fn tick(&self, tick: &AtomicU64) {
        let mut peers = lock(&self.peers);
        let Peers { list, wire, digests } = &mut *peers;
        let tick = tick.fetch_add(1, Relaxed) + 1;
        let edited = lock(&self.edited_states);
        let per_tick = (self.content.digests_per_tick as usize).min(MAX_DIGESTS);
        Message::Tick { tick }.encode_into(wire);
        let datagram = wire.split().freeze();
        list.retain_mut(|peer| {
            peer.next_digests(per_tick, &edited, digests);
            let told = peer.ticker.send(datagram.clone());
            if digests.is_empty() {
                return told;
            }
            encode_digests(wire, digests);
            peer.ticker.send(wire.split().freeze()) && told
        });
    }

    pub(crate) fn traffic(&self) -> Vec<Traffic> {
        lock(&self.peers).list.iter().map(|peer| peer.ticker.traffic()).collect()
    }

    /// Subscribes the client to the chunk, or says why not: the chunk is not in the world, or the
    /// client follows as many chunks as it may. A chunk it follows already is subscribed again
    /// at no cost.
    pub(crate) fn subscribe(&self, id: u64, pos: ChunkPos) -> Result<(), Refusal> {
        let started = Instant::now();
        let result = self.subscribe_unmeasured(id, pos);
        self.work.record(started.elapsed());
        result
    }

    fn subscribe_unmeasured(&self, id: u64, pos: ChunkPos) -> Result<(), Refusal> {
        let mut peers = lock(&self.peers);
        // A client the tick loop has forgotten is on its way out, and what it wants no longer matters.
        let Some(peer) = peers.list.iter_mut().find(|peer| peer.id == id) else { return Ok(()) };
        let following = peer.subscribed.contains_key(&pos);
        admit(pos, following, peer.subscriptions.len(), self.content.max_subscriptions as usize)?;
        if following {
            return Ok(());
        }
        peer.subscribed.insert(pos, peer.subscriptions.len());
        peer.subscriptions.push(Subscription { pos, base_hash: None });
        Ok(())
    }

    /// The answer to a `Want`: the chunk's state, and the chunk whole when it was edited or asked
    /// for in full. The generation, which is the slow part, runs on the generation threads and not
    /// on the async workers.
    pub(crate) async fn answer(&self, id: u64, pos: ChunkPos, full: bool) -> Message {
        let edited = {
            let store = lock(&self.store);
            let mut payload = Vec::new();
            store.encode_edited(pos, &mut payload).map(|state| (state, payload))
        };
        if let Some((state, payload)) = edited {
            return Message::ChunkState { pos, state, payload };
        }
        let (seed, work) = (self.content.terrain_seed, self.work.clone());
        let (hash, payload) = tokio::task::spawn_blocking(move || {
            let started = Instant::now();
            let blocks = generated_chunk(seed, pos);
            let mut payload = Vec::new();
            if full {
                codec::encode(&blocks, &mut payload);
            }
            let hash = chunk_hash(blocks.iter().copied());
            work.record(started.elapsed());
            (hash, payload)
        })
        .await
        .expect("generating a chunk does not panic");
        let mut peers = lock(&self.peers);
        if let Some(peer) = peers.list.iter_mut().find(|peer| peer.id == id)
            && let Some(&at) = peer.subscribed.get(&pos)
        {
            peer.subscriptions[at].base_hash = Some(hash);
        }
        Message::ChunkState { pos, state: ChunkState { version: 0, hash }, payload }
    }

    /// Sets a voxel and tells the clients that want its chunk. `Ok(None)` when nothing changed.
    pub(crate) fn edit(&self, at: VoxelPos, block: BlockId) -> Result<Option<EditEvent>, EditError> {
        let started = Instant::now();
        let edit = {
            let mut store = lock(&self.store);
            let edit = store.edit(at, block)?;
            if let Some(edit) = edit {
                lock(&self.edited_states).insert(edit.pos, ChunkState { version: edit.version, hash: edit.hash });
            }
            edit
        };
        if let Some(edit) = edit {
            let mut peers = lock(&self.peers);
            let Peers { list, wire, .. } = &mut *peers;
            Message::Edit(edit).encode_into(wire);
            let datagram = wire.split().freeze();
            for peer in list.iter().filter(|peer| peer.subscribed.contains_key(&edit.pos)) {
                peer.ticker.send(datagram.clone());
            }
        }
        self.work.record(started.elapsed());
        Ok(edit)
    }

    /// The chunk's state as the server holds it; an unedited chunk costs a generation.
    pub(crate) fn chunk_state(&self, pos: ChunkPos) -> ChunkState {
        lock(&self.store).state(pos)
    }
}

/// What the buffer the tick and the edits encode into starts with: a tick's digests are the
/// largest thing it holds.
const MAX_WIRE: usize = 1024;

/// Whether a client following `held` chunks, of the `most` it may, can follow `pos` too. A chunk it
/// follows already costs nothing more; one outside the world is never followed, however few it holds.
fn admit(pos: ChunkPos, following: bool, held: usize, most: usize) -> Result<(), Refusal> {
    if !pos.in_world() {
        Err(Refusal::OutOfWorld)
    } else if !following && held >= most {
        Err(Refusal::TooManyChunks)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_follows_chunks_inside_the_world_up_to_its_limit() {
        let inside = ChunkPos::new(0, 0, 0);
        assert_eq!(admit(inside, false, 0, 2), Ok(()));
        assert_eq!(admit(inside, false, 1, 2), Ok(()));
        assert_eq!(admit(inside, false, 2, 2), Err(Refusal::TooManyChunks));
        assert_eq!(admit(inside, true, 2, 2), Ok(()), "a chunk already followed is not another");
        let beyond_the_top = ChunkPos::new(0, 1 << 20, 0);
        assert_eq!(admit(beyond_the_top, false, 0, 2), Err(Refusal::OutOfWorld));
        assert_eq!(admit(ChunkPos::new(i32::MAX, 0, i32::MIN), false, 0, 2), Err(Refusal::OutOfWorld));
    }
}
