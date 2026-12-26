//! The beams as the C client draws them (D-ZS43UVPNS5JBWJAV): for each light
//! slot whose actor wields a cone light, its pose this pump and its opacity box, borrowed from the
//! session block. A slot's box is published anew only when the slot is among `MorkLightSlots`'
//! changes, which the client takes for both together.

use mork_core::replica::Replica;
use mork_core::session::LIGHT_SLOTS;
use mork_core::world::cone::{
    BEAM_BLOCK, BEAM_BLOCKS_A_SIDE, BEAM_BOX_SIDE, BEAM_BOX_WORDS, BEAM_EDGE_PER_MILLE, BEAM_REACH, BEAM_VOXEL_WORDS,
    beam_box_origin,
};

use crate::lights::MORK_LIGHT_SLOTS;
use crate::settings::srgb;

/// The words of a beam's box: its voxel bits, then its coarse level's.
pub const MORK_BEAM_BOX_WORDS: u32 = 18812;
/// The box's side in voxels, and how far it reaches from its centre voxel on each axis.
pub const MORK_BEAM_BOX_SIDE: u32 = 84;
pub const MORK_BEAM_REACH: u32 = 41;
/// The edge of a block of the coarse level, in voxels, and the box's side in blocks. A 4-voxel
/// block's 64 bits are held as eight 2-voxel sub-blocks of one byte each (blocks x fastest, then
/// z, then y; sub-blocks and voxels within them likewise).
pub const MORK_BEAM_BLOCK: u32 = 4;
pub const MORK_BEAM_BLOCKS_A_SIDE: u32 = 21;
/// Where the coarse level starts among the box's words: a bit a block, set where any of its voxels
/// is opaque, blocks numbered as above.
pub const MORK_BEAM_VOXEL_WORDS: u32 = 18522;
/// Cosine width of a beam's soft outer edge in thousandths, shared by the shader and the core's
/// widened actor-shade test.
pub const MORK_BEAM_EDGE_PER_MILLE: u32 = 60;

#[allow(clippy::cast_possible_truncation)] // small constants, compared whole
const _: () = {
    assert!(MORK_BEAM_BOX_WORDS as usize == BEAM_BOX_WORDS);
    assert!(MORK_BEAM_BOX_SIDE as usize == BEAM_BOX_SIDE && MORK_BEAM_REACH as usize == BEAM_REACH);
    assert!(MORK_BEAM_BLOCK as usize == BEAM_BLOCK && MORK_BEAM_BLOCKS_A_SIDE as usize == BEAM_BLOCKS_A_SIDE);
    assert!(MORK_BEAM_VOXEL_WORDS as usize == BEAM_VOXEL_WORDS);
    assert!(MORK_BEAM_EDGE_PER_MILLE == BEAM_EDGE_PER_MILLE);
    assert!(MORK_LIGHT_SLOTS == LIGHT_SLOTS);
};

/// One light slot's beam. A slot that holds none is all zero, its words null.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkBeam {
    /// The actor that wields it, as the actors frame numbers it, and its incarnation.
    pub actor: u32,
    pub incarnation: u32,
    /// The level at its eye, `1..=15`.
    pub level: u32,
    /// Its colour, sRGB from 0 to 1, of full value: its brightest channel is 1.
    pub colour: [f32; 3],
    /// The world chunk whose lowest corner the eye is counted from, and the eye, in voxels from there.
    pub frame: [i32; 3],
    pub eye: [f32; 3],
    /// The look, of unit length.
    pub look: [f32; 3],
    /// The cosine of the cone's half angle, and its range in voxels, where its level reaches 0.
    pub cos_half_angle: f32,
    pub range: f32,
    /// The world voxel of the box's lowest corner, `MORK_BEAM_REACH` short of its centre on each axis,
    /// which the eye is in.
    pub origin: [i32; 3],
    /// Its `MORK_BEAM_BOX_WORDS` words, borrowed from the session block until the next pump.
    pub words: *const u32,
}

impl MorkBeam {
    const NONE: Self = Self {
        actor: 0,
        incarnation: 0,
        level: 0,
        colour: [0.0; 3],
        frame: [0; 3],
        eye: [0.0; 3],
        look: [0.0; 3],
        cos_half_angle: 0.0,
        range: 0.0,
        origin: [0; 3],
        words: std::ptr::null(),
    };
}

/// The beams, valid until the next pump (`mork_core_beams`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkBeams {
    /// By light slot.
    pub beams: [MorkBeam; MORK_LIGHT_SLOTS as usize],
    /// A bit for each slot that holds a beam.
    pub live: u64,
}

impl MorkBeams {
    pub fn of(replica: &Replica) -> Self {
        let mut out = Self { beams: [MorkBeam::NONE; MORK_LIGHT_SLOTS as usize], live: 0 };
        for view in replica.beams() {
            let (beam, origin) = (view.pose.beam, beam_box_origin(view.held.centre));
            out.beams[view.slot as usize] = MorkBeam {
                actor: u32::from(view.id),
                incarnation: u32::from(view.incarnation),
                level: u32::from(beam.level),
                colour: srgb(view.pose.colour),
                frame: [beam.frame.x, beam.frame.y, beam.frame.z],
                eye: beam.eye,
                look: beam.look,
                cos_half_angle: beam.cos_half_angle,
                range: beam.range,
                origin: [origin.x, origin.y, origin.z],
                words: view.words,
            };
            out.live |= 1 << view.slot;
        }
        out
    }
}
