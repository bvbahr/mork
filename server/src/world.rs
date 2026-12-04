//! The world the server serves: the chunk store, who is subscribed to which chunks, and the three
//! things told about them. A chunk's state is answered whole on the control stream when asked for;
//! an edit is sent at once as a datagram; and each tick a few chunk digests are sent round-robin,
//! which is how a client that lost a datagram finds out (D-X64KZJS6PXJEYSZI).

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;

use mork_core::content::ServerWorldContent;
use mork_core::net::server::{Ticker, Traffic};
use mork_core::protocol::{ChunkDigest, MAX_DIGESTS, Message};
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
    /// Where the next digests start, so every subscription gets its turn.
    cursor: usize,
}

impl Peer {
    /// The digests due this tick, at most `count`.
    fn next_digests(&mut self, count: usize, edited: &HashMap<ChunkPos, ChunkState>) -> Vec<ChunkDigest> {
        let mut digests = Vec::with_capacity(count);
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
        digests
    }
}

pub(crate) struct World {
    content: ServerWorldContent,
    /// Held for as long as an edit takes, which is a generation the first time a chunk is edited.
    store: Mutex<ChunkStore>,
    /// The states of the edited chunks, which the tick reads: it must never wait on an edit.
    edited_states: Mutex<HashMap<ChunkPos, ChunkState>>,
    /// Lock order: peers, then edited states; the store is taken alone, or before the edited states.
    peers: Mutex<Vec<Peer>>,
    /// The hashes of chunks as generated, which many clients ask for.
    generated_hashes: Mutex<HashMap<ChunkPos, u64>>,
    next_peer: AtomicU64,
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
            peers: Mutex::new(Vec::new()),
            generated_hashes: Mutex::new(HashMap::new()),
            next_peer: AtomicU64::new(0),
        }
    }

    pub(crate) fn terrain_seed(&self) -> u64 {
        self.content.terrain_seed
    }

    /// Makes the client's ticker known to the tick loop and reads the tick it joins on, both under
    /// the lock the loop holds while it counts a tick and sends it: so the join tick is the last
    /// one sent without this client, and the next is its first.
    pub(crate) fn join(&self, ticker: Ticker, tick: &AtomicU64) -> (u64, u64) {
        let mut peers = lock(&self.peers);
        let id = self.next_peer.fetch_add(1, Relaxed);
        peers.push(Peer { id, ticker, subscriptions: Vec::new(), cursor: 0 });
        (id, tick.load(Relaxed))
    }

    pub(crate) fn leave(&self, id: u64) {
        lock(&self.peers).retain(|peer| peer.id != id);
    }

    /// Counts the tick and tells every client of it, with its share of digests. A client whose
    /// connection is gone is forgotten.
    pub(crate) fn tick(&self, tick: &AtomicU64) {
        let mut peers = lock(&self.peers);
        let tick = tick.fetch_add(1, Relaxed) + 1;
        let edited = lock(&self.edited_states);
        let per_tick = (self.content.digests_per_tick as usize).min(MAX_DIGESTS);
        peers.retain_mut(|peer| {
            let digests = peer.next_digests(per_tick, &edited);
            peer.ticker.send(&Message::Tick { tick })
                && (digests.is_empty() || peer.ticker.send(&Message::Digests(digests)))
        });
    }

    pub(crate) fn traffic(&self) -> Vec<Traffic> {
        lock(&self.peers).iter().map(|peer| peer.ticker.traffic()).collect()
    }

    /// Subscribes the client to the chunk; false when that is more chunks than the server allows.
    pub(crate) fn subscribe(&self, id: u64, pos: ChunkPos) -> bool {
        let mut peers = lock(&self.peers);
        let held: usize = peers.iter().map(|peer| peer.subscriptions.len()).sum();
        let Some(peer) = peers.iter_mut().find(|peer| peer.id == id) else { return false };
        if peer.subscriptions.iter().any(|subscription| subscription.pos == pos) {
            return true;
        }
        if held >= self.content.max_subscriptions as usize {
            return false;
        }
        peer.subscriptions.push(Subscription { pos, base_hash: None });
        true
    }

    /// The answer to a `Want`: the chunk's state, and the chunk whole when it was edited or asked
    /// for in full. The generation, which is the slow part, runs off the async workers.
    pub(crate) async fn answer(&self, id: u64, pos: ChunkPos, full: bool) -> Message {
        let edited = {
            let store = lock(&self.store);
            let mut payload = Vec::new();
            store.encode_edited(pos, &mut payload).map(|state| (state, payload))
        };
        if let Some((state, payload)) = edited {
            return Message::ChunkState { pos, state, payload };
        }
        let cached = lock(&self.generated_hashes).get(&pos).copied();
        let seed = self.content.terrain_seed;
        let (hash, payload) = match cached {
            Some(hash) if !full => (hash, Vec::new()),
            _ => tokio::task::spawn_blocking(move || {
                let blocks = generated_chunk(seed, pos);
                let mut payload = Vec::new();
                if full {
                    codec::encode(&blocks, &mut payload);
                }
                (chunk_hash(blocks.iter().copied()), payload)
            })
            .await
            .expect("generating a chunk does not panic"),
        };
        lock(&self.generated_hashes).insert(pos, hash);
        let mut peers = lock(&self.peers);
        if let Some(subscription) = peers
            .iter_mut()
            .find(|peer| peer.id == id)
            .and_then(|peer| peer.subscriptions.iter_mut().find(|subscription| subscription.pos == pos))
        {
            subscription.base_hash = Some(hash);
        }
        Message::ChunkState { pos, state: ChunkState { version: 0, hash }, payload }
    }

    /// Sets a voxel and tells the clients that want its chunk. `Ok(None)` when nothing changed.
    pub(crate) fn edit(&self, at: VoxelPos, block: BlockId) -> Result<Option<EditEvent>, EditError> {
        let edit = {
            let mut store = lock(&self.store);
            let edit = store.edit(at, block)?;
            if let Some(edit) = edit {
                lock(&self.edited_states).insert(edit.pos, ChunkState { version: edit.version, hash: edit.hash });
            }
            edit
        };
        if let Some(edit) = edit {
            let message = Message::Edit(edit);
            for peer in lock(&self.peers).iter() {
                if peer.subscriptions.iter().any(|subscription| subscription.pos == edit.pos) {
                    peer.ticker.send(&message);
                }
            }
        }
        Ok(edit)
    }

    /// The chunk's state as the server holds it; an unedited chunk costs a generation.
    pub(crate) fn chunk_state(&self, pos: ChunkPos) -> ChunkState {
        lock(&self.store).state(pos)
    }
}
