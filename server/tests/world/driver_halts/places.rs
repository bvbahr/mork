//! Where the bench's players stand and go: fixed places of the map kilometres apart, and the height of the land
//! along each mover's way, read before the run so that a mover can follow the ground.

use std::collections::BTreeSet;
use std::sync::Arc;

use mork_core::actors::position::MorkPosition;
use mork_core::movement::{FULL_INPUT, MoveInput, wish_direction};
use mork_core::world::coords::VOXEL_METRES;
use mork_core::world::ground::TestSquares;
use mork_core::world::light::NO_TOP;
use mork_core::world::map::square_of_voxel;
use mork_core::world::store::ChunkStore;

use crate::support;

/// Metres between two readings of the land along a way.
const EVERY_M: f32 = 1.0;
/// Where the movers start, in metres along x and z, and their heading in degrees from +z toward +x. No heading is
/// along an axis, so that a way crosses borders of both, and no two ways come within 2 km of each other.
const MOVERS: [([f32; 2], f32); 8] = [
    ([-3000.0, 500.0], 20.0),
    ([3000.0, -500.0], 250.0),
    ([500.0, 4000.0], 110.0),
    ([-500.0, -4000.0], 290.0),
    ([-4500.0, -3500.0], 65.0),
    ([4500.0, 3500.0], 200.0),
    ([-4000.0, 4500.0], 155.0),
    ([4000.0, -4500.0], 335.0),
];
/// Where the returning players stood, in metres along x and z: each 2 km and more from every other and from
/// every way, so that no chunk of theirs is held when they come back.
pub(super) const JOINERS: usize = 12;
const JOINER_RING_M: f32 = 9000.0;

/// One mover's straight way over the ground.
pub(super) struct Way {
    pub(super) start: [f32; 2],
    pub(super) yaw: u16,
    pub(super) along: [f32; 2],
    /// The height a mover's feet are to be at, in metres, every `EVERY_M` from the start.
    feet: Vec<f32>,
}

impl Way {
    /// How far along the way the point `[x, z]` is, and how far off it, in metres.
    pub(super) fn measure(&self, [x, z]: [f32; 2]) -> (f32, f32) {
        let [dx, dz] = [x - self.start[0], z - self.start[1]];
        let along = dx * self.along[0] + dz * self.along[1];
        (along, (dx * self.along[1] - dz * self.along[0]).abs())
    }

    /// How far the way's land has been read, in metres.
    pub(super) fn length(&self) -> f32 {
        #[allow(clippy::cast_precision_loss)] // a few thousand readings
        let readings = self.feet.len() as f32;
        readings * EVERY_M
    }

    /// The height of the feet `along` metres from the start.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a way of a few kilometres at most
    pub(super) fn feet_at(&self, along: f32) -> f32 {
        let at = (along / EVERY_M).max(0.0) as usize;
        self.feet[at.min(self.feet.len() - 1)]
    }

    /// The lowest and highest the land along the first `metres` of the way is.
    pub(super) fn heights(&self, metres: f32) -> (f32, f32) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a way of a few kilometres at most
        let read = self.feet.iter().take((metres / EVERY_M) as usize + 1);
        read.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), &y| (low.min(y), high.max(y)))
    }
}

/// The voxel of the map over the point `[x, z]` given in metres.
#[allow(clippy::cast_possible_truncation)] // a place a few kilometres from the origin
fn voxel_of([x, z]: [f32; 2]) -> [i32; 2] {
    [x, z].map(|metres| (metres / VOXEL_METRES).floor() as i32)
}

fn store_over(points: &[[f32; 2]]) -> ChunkStore {
    let content = support::server_content();
    let (seed, shared) = (content.world.terrain_seed, support::shared());
    let squares = TestSquares::new(Arc::new(shared.map().expect("the set has a map")), seed);
    let mut ground = ChunkStore::new(seed, shared.worldgen(), &shared.table(), 1);
    let read: BTreeSet<_> = points.iter().map(|&at| voxel_of(at)).map(|[x, z]| square_of_voxel(x, z)).collect();
    squares.attach(&mut ground, &read.into_iter().collect::<Vec<_>>());
    ground
}

/// The first voxel over the land at the point `[x, z]`, in metres, whose square `ground` holds.
fn over_land(ground: &ChunkStore, at: [f32; 2]) -> i32 {
    let table = support::shared().table();
    let [x, z] = voxel_of(at);
    let top = ground.land_top(x, z, |block| table.solid(block));
    assert!(top != NO_TOP, "no land at ({x}, {z})");
    top + 1
}

/// The first `count` movers' ways, each `metres` long.
pub(super) fn ways(count: usize, metres: f32) -> Vec<Way> {
    MOVERS[..count]
        .iter()
        .map(|&(start, degrees)| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a heading under a full turn
            let yaw = (degrees / 360.0 * 65536.0) as u16;
            let along = wish_direction(MoveInput { forward: FULL_INPUT, yaw, ..MoveInput::default() });
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a few kilometres
            let readings = (metres / EVERY_M) as u32 + 1;
            #[allow(clippy::cast_precision_loss)] // a few thousand readings
            let points: Vec<[f32; 2]> = (0..readings)
                .map(|n| n as f32 * EVERY_M)
                .map(|far| [start[0] + along[0] * far, start[1] + along[1] * far])
                .collect();
            let ground = store_over(&points);
            #[allow(clippy::cast_precision_loss)] // a height within the world's
            let feet = points.iter().map(|&at| over_land(&ground, at) as f32 * VOXEL_METRES).collect();
            Way { start, yaw, along, feet }
        })
        .collect()
}

/// The voxel a character is stood at to start at the point `[x, z]`: just over the land.
pub(super) fn standing(at: [f32; 2]) -> [i32; 3] {
    let [x, z] = voxel_of(at);
    [x, over_land(&store_over(&[at]), at), z]
}

/// Where returning player `n` stood.
pub(super) fn joiner_place(n: usize) -> [f32; 2] {
    #[allow(clippy::cast_precision_loss)] // few
    let turn = n as f32 / JOINERS as f32 * std::f32::consts::TAU;
    [JOINER_RING_M * turn.cos(), JOINER_RING_M * turn.sin()]
}

/// A position's x and z, in metres from the world's origin.
pub(super) fn flat(position: &MorkPosition) -> [f32; 2] {
    let [x, _, z] = MorkPosition::default().to(position);
    [x, z]
}
