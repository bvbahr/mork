//! Where two houses, or a house and a door's steps, claim one voxel, a chunk's column has what each voxel asked by
//! itself has. No village lays houses so close, so these are put down by hand.

use super::porch_tests::{HOUSE, access, slate_set};
use super::*;

/// How the voxels of a column were claimed.
#[derive(Debug, Default)]
struct Claimed {
    /// By two houses' blocks.
    twice: usize,
    /// First by a house's air, then by another's block.
    air_then_block: usize,
    /// By a house's own air and the slab or fill of its steps, which then has no say.
    own_air_over_steps: usize,
    /// By one house's air and the slab or fill of another's steps, which stands.
    air_then_steps: usize,
}

/// What stands at `[x, y, z]` by the rule as it is told: house by house in their order, each house before its own doors, the
/// first voxel that is not cleared, and a cleared one where none has more to say.
fn told(
    lib: &CompiledLibrary,
    houses: &[(PlacedBuilding, Vec<EntranceAccess>)],
    [x, y, z]: [i32; 3],
    level: i32,
    claimed: &mut Claimed,
) -> Option<Voxel> {
    let mut says = Vec::new();
    for (placed, accesses) in houses {
        let own = lib.sample_voxel(placed, x, y, z, level);
        let steps = accesses.iter().filter_map(|access| access.sample(x, y, z, level));
        let steps: Vec<_> = steps
            .map(|block| if block == AIR { Voxel::CLEARED } else { Voxel::square(block).expect("fits") })
            .collect();
        let has_steps = steps.iter().any(|&step| step != Voxel::CLEARED);
        claimed.own_air_over_steps += usize::from(own == Some(Voxel::CLEARED) && has_steps);
        if own.is_some() {
            says.push((own, false));
        } else {
            says.extend(steps.into_iter().map(|step| (Some(step), true)));
        }
    }
    let blocks = says.iter().filter(|(say, _)| *say != Some(Voxel::CLEARED)).count();
    let air_first = says.first().is_some_and(|(say, _)| *say == Some(Voxel::CLEARED));
    let first = says.iter().find(|(say, _)| *say != Some(Voxel::CLEARED));
    claimed.twice += usize::from(blocks > 1);
    claimed.air_then_block += usize::from(air_first && first.is_some_and(|(_, is_step)| !is_step));
    claimed.air_then_steps += usize::from(air_first && first.is_some_and(|(_, is_step)| *is_step));
    first.or(says.first()).and_then(|(say, _)| *say)
}

/// `door` with two steps up from its first strip, so that those of a porch's door lie in the air over its deck.
fn dug_in(mut door: EntranceAccess) -> EntranceAccess {
    (door.landing, door.strip_count) = (1, 3);
    door.strip_walk_y[..3].copy_from_slice(&[door.floor_y, door.floor_y + 1, door.floor_y + 2]);
    door
}

/// The second house stands partly in the first and its front steps partly in either, in every turn and in both orders
/// of the list, with its floor over the ground and with doors that steps go up from.
#[test]
fn a_column_has_what_each_of_its_voxels_has_where_houses_and_steps_lie_on_one_another() {
    let set = slate_set();
    let lib = CompiledLibrary::compile(set.buildings(), set.blocks());
    let plan = lib.plan_index(HOUSE).expect("the slate house");
    let repeats: Vec<i32> = crate::world::buildings::enumerate_stretches(&set.buildings().plans[HOUSE])[0]
        .iter()
        .map(|choice| choice.repeats)
        .collect();
    let mut square = BuiltSquare { list: List::new(), past: Past::default(), buildings: Vec::new(), doors: Vec::new() };
    let mut claimed = Claimed::default();
    for turn in 0..4 {
        for (shift, drop) in [([8, 0, 4], 0), ([-4, 2, 12], 2), ([2, -4, -14], 1)] {
            let mut houses = [([40, 36, 40], 0, 1), ([40 + shift[0], 36 + shift[1], 40 + shift[2]], turn, drop)].map(
                |(origin, turn, drop)| {
                    let spec = lib.build_variant(plan, 0, 0, &repeats, false, turn);
                    let doors = spec.entrances.iter().map(|e| access(&lib, &spec, origin, e, drop));
                    let accesses: Vec<_> = doors.map(|door| if drop == 0 { dug_in(door) } else { door }).collect();
                    (lib.place(&spec, origin), accesses)
                },
            );
            for _ in 0..2 {
                square.doors.clear();
                square.buildings = houses
                    .iter()
                    .map(|(placed, accesses)| BuiltBuilding::new(*placed, accesses, &mut square.doors))
                    .collect();
                compare(&lib, &square, &houses, &mut claimed);
                houses.reverse();
            }
        }
    }
    let Claimed { twice, air_then_block, own_air_over_steps, air_then_steps } = claimed;
    let counts = [twice, air_then_block, own_air_over_steps, air_then_steps];
    assert!(counts.iter().all(|&count| count > 20), "{claimed:?}");
}

fn compare(
    lib: &CompiledLibrary,
    square: &BuiltSquare,
    houses: &[(PlacedBuilding, Vec<EntranceAccess>)],
    claimed: &mut Claimed,
) {
    const LEVEL: i32 = 35;
    let sq = square.view();
    for pos in (1..5).flat_map(|y| (1..5).flat_map(move |z| (1..5).map(move |x| ChunkPos::new(x, y, z)))) {
        let near = ChunkBuildings::collect(sq.buildings, pos);
        let low = pos.voxel(0);
        for (x, z) in (0..EDGE as i32).flat_map(|z| (0..EDGE as i32).map(move |x| (low.x + x, low.z + z))) {
            let column = near.column(&sq, lib, [x, low.y, z], LEVEL);
            for (row, y) in (low.y..low.y + EDGE as i32).enumerate() {
                let want = told(lib, houses, [x, y, z], LEVEL, claimed);
                assert_eq!(column.and_then(|rows| rows[row]), want, "the column at {:?}", [x, y, z]);
                assert_eq!(sample_buildings_at(&sq, lib, x, y, z, LEVEL), want, "the voxel at {:?}", [x, y, z]);
            }
        }
    }
}
