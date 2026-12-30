//! The table of how far a box is open: what it says of plain boxes, and its fill against one that leaves nothing out.

use super::random::{Dice, made_up};
use super::shader::shader_ahead;
use super::*;
use crate::world::cone::ahead::{Grown, OPEN, Tiles};

fn tiles_of(words: &[u32]) -> Vec<u8> {
    words[BEAM_AHEAD_AT..].iter().flat_map(|word| word.to_le_bytes()).collect()
}

#[test]
fn an_open_box_is_open_all_its_reach_and_one_shut_at_the_eye_nowhere() {
    let centre = VoxelPos::new(3, 20, -7);
    assert!(tiles_of(&built_of(centre, |_| false)).iter().all(|&tile| tile == OPEN));
    assert!(tiles_of(&built_of(centre, |v| v == centre)).iter().all(|&tile| tile == 0));
}

#[test]
fn a_wall_shuts_the_ways_toward_it_and_no_other() {
    let centre = VoxelPos::new(3, 20, -7);
    let at = [centre.x, centre.y, centre.z];
    for axis in 0..3 {
        for sign in [1, -1] {
            let words = built_of(centre, |v| [v.x, v.y, v.z][axis] == at[axis] + 10 * sign);
            let toward = |sign: i32| std::array::from_fn(|k| if k == axis { sign as f32 } else { 0.0 });
            // Its near face is 9.5 from the middle of the eye's voxel; the rest is what a voxel is grown by, in quarters.
            assert_eq!(shader_ahead(&words, 0, toward(sign)), 8.75, "axis {axis} sign {sign}");
            assert_eq!(shader_ahead(&words, 0, toward(-sign)), BEAM_REACH as f32, "axis {axis} sign {sign}");
        }
    }
}

/// The fill passes over what cannot matter: here each shut voxel with an open one beside it toward the middle is laid,
/// found through the box's own addressing, in no order.
#[test]
fn the_fill_leaves_out_nothing_that_counts() {
    let mut dice = Dice(41);
    for round in 0..24 {
        let centre = VoxelPos::new(round * 5 - 60, 9 - round, round * 3);
        let words = made_up(&mut dice, centre).words;
        let held = OpacityBox { words: &words, centre };
        let mut tiles: Tiles = [[OPEN; _]; 6];
        for i in 0..BEAM_BOX_SIDE.pow(3) {
            let voxel = [i % BEAM_BOX_SIDE, i / BEAM_BOX_SIDE.pow(2), i / BEAM_BOX_SIDE % BEAM_BOX_SIDE];
            let entered = (0..3).any(|axis| {
                let beside = |at: usize| {
                    let mut beside = voxel;
                    beside[axis] = at;
                    !held.opaque(beside)
                };
                let level = voxel[axis] / BEAM_BLOCK == BEAM_REACH / BEAM_BLOCK;
                (voxel[axis] > BEAM_REACH || level) && beside(voxel[axis] - 1)
                    || (voxel[axis] < BEAM_REACH || level) && beside(voxel[axis] + 1)
            });
            if held.opaque(voxel) && (voxel == [BEAM_REACH; 3] || entered) {
                let grown = Grown::new(voxel, 1);
                let near = if voxel == [BEAM_REACH; 3] { 0 } else { grown.near() };
                grown.tiles(|face, tile| tiles[face][tile].iter_mut().for_each(|held| *held = near.min(*held)));
            }
        }
        assert_eq!(tiles_of(&words), tiles.as_flattened(), "round {round}");
    }
}
