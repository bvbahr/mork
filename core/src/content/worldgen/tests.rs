use super::*;
use crate::content::Content;
use crate::content::tests_support::base_shared;
use crate::world::worldgen::{MORK_MAX_WALLS, MorkWorldgen};

#[test]
fn every_role_names_a_block_and_every_shape_is_bounded() {
    let shared = base_shared();
    let (blocks, base) = (&shared.blocks, &shared.worldgen);
    let resolved = base.resolve(blocks).expect("the base roles name blocks");
    assert_eq!(resolved.validate_against_blocks(&blocks.table()), Ok(()));
    let mut unknown = base.clone();
    unknown.roles.window = "mork.test:nothing".to_owned();
    assert!(unknown.validate().is_ok() && unknown.resolve(blocks).is_err(), "a well-formed name of no block");
    let mut cube = base.clone();
    cube.roles.ladder = base.roles.slab.clone();
    assert!(cube.validate().is_ok() && cube.resolve(blocks).is_err(), "a role of a ladder that names a cube");
    let mut unqualified = base.clone();
    unqualified.roles.rock = "stone".to_owned();
    assert!(unqualified.validate().is_err());
    for walls in [vec![], vec![base.roles.slab.clone(); MORK_MAX_WALLS + 1]] {
        let count = walls.len();
        let roles = RolesContent { walls, ..base.roles.clone() };
        let outside = format!("roles.walls {count} is outside 1..={MORK_MAX_WALLS}");
        assert_eq!(WorldgenContent { roles, ..base.clone() }.validate(), Err(outside));
    }
    let low = WorldgenContent { shape: MorkShape { storey: 6, ..base.shape }, ..base.clone() };
    assert_eq!(low.validate(), Err("shape.storey 6 is outside 7..=32".to_owned()), "too low for its windows and lamp");
    let storey = base.shape.storey;
    let through = WorldgenContent { shape: MorkShape { door_height: storey, ..base.shape }, ..base.clone() };
    let ceiling = format!("shape.door_height {storey} is outside 1..={}", storey - 1);
    assert_eq!(through.validate(), Err(ceiling), "a door through the ground floor's ceiling");
    let step = WorldgenContent { shape: MorkShape { roof_wall_rise: 1, ..base.shape }, ..base.clone() };
    assert_eq!(
        step.validate(),
        Err("shape.roof_wall_rise 1 is outside 2..=16".to_owned()),
        "a wall of one voxel is a step the climber walks off"
    );
    let open = WorldgenContent { shape: MorkShape { cave_skin: -1, ..base.shape }, ..base.clone() };
    assert!(open.validate().is_err_and(|why| why.starts_with("shape.cave_skin -1 ")));
    let not_a_ladder = MorkWorldgen { ladder: resolved.slab, ..resolved };
    assert_eq!(
        not_a_ladder.validate_against_blocks(&blocks.table()),
        Err(format!("block {} is not a ladder facing +z", resolved.slab))
    );
    let walled = |wall_kinds| MorkWorldgen { wall_kinds, ..resolved }.validate_against_blocks(&blocks.table());
    assert_eq!(walled(0), Err(format!("wall_kinds 0 is outside 1..={MORK_MAX_WALLS}")));
}
