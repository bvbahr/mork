//! The carried lights as the C client mirrors them (D-KVS3DS6QHWFJRKUP): a light
//! slot for each actor the server's last frame told of, its published grid borrowed from the
//! session block, and which slots changed since the client last said it had copied them. Lights of
//! one colour that fit one grid are drawn as one (D-DM4OXZNMGQ7R2LQA): the slot that draws
//! them holds their merged grid and says which it draws, and the others are not live.

use mork_core::replica::{
    ACTOR_SAMPLE, COARSE_SAMPLE, GROUND_LEANS, PLANT_SAMPLE, Replica, SLANT_SAMPLE, SLOPE_SAMPLE, TRIM_FACING,
    TRIM_SAMPLE,
};
use mork_core::session::LIGHT_SLOTS;
use mork_core::world::light::{
    CARRIED_BLOCKS_SIDE, CARRIED_GRID_SIDE, CARRIED_LIGHT_BYTES, POOLED_EDGES, POOLED_OFFSETS, pooled_side,
};

use crate::settings::srgb;

/// The light slots a session holds: the nearest lit actors of the told set hold them, the rest of the
/// set take the slotless fallback (D-KVS3DS6QHWFJRKUP).
pub const MORK_LIGHT_SLOTS: u32 = 31;
/// The side of a carried light's grid in voxels, its source at the centre.
pub const MORK_CARRIED_GRID_SIDE: u32 = 29;
/// A carried light's bytes: its grid, packed, then each of its copies pooled for a coarse mesh step, a
/// level a byte, x fastest, then z, then y. The packed grid is of blocks, a little-endian 32-bit word
/// each, of the levels of 2x2x2 voxels, 4 bits each. Blocks and the levels in them go x fastest, then z,
/// then y; there are as many a side as the first pooled copy has cells, and they are the same cells.
/// The voxels of a block outside the grid are 0.
pub const MORK_CARRIED_LIGHT_BYTES: u32 = 17388;
/// The edge in voxels of the cells of the copy pooled for the first and the second coarse step,
/// how many cells a side it has, and where it starts in the light's bytes. Its first cell on each
/// axis is the one the grid's lowest corner is in, cells starting where the world's voxels do.
pub const MORK_POOLED_EDGE_1: u32 = 2;
pub const MORK_POOLED_SIDE_1: u32 = 15;
pub const MORK_POOLED_OFFSET_1: u32 = 13500;
pub const MORK_POOLED_EDGE_2: u32 = 4;
pub const MORK_POOLED_SIDE_2: u32 = 8;
pub const MORK_POOLED_OFFSET_2: u32 = 16875;
/// What an actor's fragment stage writes to the never-darker check's target beside its brightness,
/// to mark a surface inside a voxel (`MorkLightSample::surface`).
pub const MORK_LIGHT_SAMPLE_ACTOR: u32 = 2;
/// What terrain's fragment stage writes there where the face is meshed coarse (`MorkLightSample`).
pub const MORK_LIGHT_SAMPLE_COARSE: u32 = 4;
/// What terrain's fragment stage writes there where the pixel is of a slope inside its voxel
/// (`MorkLightSample`).
pub const MORK_LIGHT_SAMPLE_SLOPE: u32 = 6;
/// What terrain's fragment stage writes there where the pixel is of a slant's slope that rises toward +z,
/// two more for each quarter turn (`MorkLightSample`).
pub const MORK_LIGHT_SAMPLE_SLANT: u32 = 8;
/// What the plants' fragment stage writes there, for a tree's or a rock's surface (`MorkLightSample`).
pub const MORK_LIGHT_SAMPLE_PLANT: u32 = 16;
/// What terrain's writes there for a building's trim (`MorkLightSample`).
pub const MORK_LIGHT_SAMPLE_TRIM: u32 = 18;
/// The steps from 0 to 1 that a trim pixel's direction is told in (`MorkLightSample`).
pub const MORK_LIGHT_SAMPLE_FACING: u32 = 32768;
/// What it adds to what it says of natural ground where that leans out (`MorkLightSample`).
pub const MORK_LIGHT_SAMPLE_LEANS: u32 = 64;

const _: () = {
    assert!(MORK_LIGHT_SAMPLE_ACTOR == ACTOR_SAMPLE);
    assert!(MORK_LIGHT_SAMPLE_COARSE == COARSE_SAMPLE);
    assert!(MORK_LIGHT_SAMPLE_SLOPE == SLOPE_SAMPLE);
    assert!(MORK_LIGHT_SAMPLE_SLANT == SLANT_SAMPLE);
    assert!(MORK_LIGHT_SAMPLE_PLANT == PLANT_SAMPLE);
    assert!(MORK_LIGHT_SAMPLE_TRIM == TRIM_SAMPLE);
    assert!(MORK_LIGHT_SAMPLE_FACING == TRIM_FACING);
    assert!(MORK_LIGHT_SAMPLE_LEANS == GROUND_LEANS);
    assert!(MORK_LIGHT_SLOTS == LIGHT_SLOTS);
    assert!(MORK_LIGHT_SLOTS as usize <= u64::BITS as usize, "a slot is a bit of the masks");
    assert!(MORK_CARRIED_GRID_SIDE as usize == CARRIED_GRID_SIDE);
    assert!(MORK_CARRIED_LIGHT_BYTES as usize == CARRIED_LIGHT_BYTES);
    assert!(MORK_POOLED_EDGE_1 as usize == POOLED_EDGES[0] && MORK_POOLED_EDGE_2 as usize == POOLED_EDGES[1]);
    assert!(MORK_POOLED_SIDE_1 as usize == pooled_side(POOLED_EDGES[0]));
    assert!(MORK_POOLED_SIDE_1 as usize == CARRIED_BLOCKS_SIDE);
    assert!(MORK_POOLED_SIDE_2 as usize == pooled_side(POOLED_EDGES[1]));
    assert!(MORK_POOLED_OFFSET_1 as usize == POOLED_OFFSETS[0] && MORK_POOLED_OFFSET_2 as usize == POOLED_OFFSETS[1]);
};

/// One light slot's published carried light. A slot that holds none is all zero, its bytes null.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkLightSlot {
    /// The actor that carries it, as the actors frame numbers it, and its incarnation.
    pub actor: u32,
    pub incarnation: u32,
    /// The level at its source, `1..=15`.
    pub level: u32,
    /// Its colour, sRGB from 0 to 1, of full value: its brightest channel is 1.
    pub colour: [f32; 3],
    /// The world voxel of its grid's lowest corner, as a page header's chunk is a world chunk.
    pub corner: [i32; 3],
    /// Its `MORK_CARRIED_LIGHT_BYTES` bytes, borrowed from the session block until the next pump.
    pub bytes: *const u8,
    /// The other slots whose lights its bytes hold too, merged, a bit each; 0 for its own alone.
    pub merges: u64,
}

impl MorkLightSlot {
    const NONE: Self = Self {
        actor: 0,
        incarnation: 0,
        level: 0,
        colour: [0.0; 3],
        corner: [0; 3],
        bytes: std::ptr::null(),
        merges: 0,
    };
}

/// The light slots, valid until the next pump (`mork_core_light_slots`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkLightSlots {
    /// By slot number.
    pub slots: [MorkLightSlot; MORK_LIGHT_SLOTS as usize],
    /// A bit for each slot that holds a published light the client draws: not one merged into another's.
    pub live: u64,
    /// A bit for each slot whose light or beam's box was published or withdrawn since the changes
    /// the client took (`mork_core_light_slots_taken`), through `sequence`; `mork_core_beams`'s
    /// boxes are new by it too.
    pub changed: u64,
    /// How many times a light or a beam's box was published or withdrawn in the session: what the
    /// client says it has copied through.
    pub sequence: u64,
}

impl MorkLightSlots {
    pub fn of(replica: &Replica) -> Self {
        let mut out =
            Self { slots: [MorkLightSlot::NONE; MORK_LIGHT_SLOTS as usize], live: 0, changed: 0, sequence: 0 };
        for view in replica.drawn_lights() {
            let carried = view.carried;
            out.slots[view.slot as usize] = MorkLightSlot {
                actor: u32::from(view.id),
                incarnation: u32::from(view.incarnation),
                level: u32::from(carried.level),
                colour: srgb(carried.colour),
                corner: [carried.corner.x, carried.corner.y, carried.corner.z],
                bytes: view.bytes,
                merges: view.merges,
            };
            out.live |= 1 << view.slot;
        }
        (out.sequence, out.changed) = replica.light_changes();
        out
    }
}
