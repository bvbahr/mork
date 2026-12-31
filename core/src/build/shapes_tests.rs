//! Placing and breaking the shapes: which way they lie, what they go against, and what the look says of them.

use super::tests::faceted::TestGround;
use super::*;
use crate::content::tests_support::{shaped_blocks, test_block, test_habitus};

/// The ground's surface, in voxels.
const FLOOR: i32 = 2;

fn habitus() -> MorkHabitus {
    MorkHabitus { reach: 4.0, ..test_habitus() }
}

fn faced(block: MorkBlockId, way: [i32; 3]) -> Voxel {
    let facing = Facing::all().find(|facing| facing.offset() == way).expect("a level way");
    Voxel::new(block, RampMode::Faced(facing)).expect("it fits")
}

/// Flat natural ground up to `FLOOR`, and the ids of the slant, the post and the panel.
struct Scene {
    ground: TestGround,
    table: MorkBlockTable,
    slant: MorkBlockId,
    post: MorkBlockId,
    panel: MorkBlockId,
    stone: MorkBlockId,
    actor: ActorState,
}

impl Scene {
    fn new() -> Self {
        let (table, [slant, post, panel]) = shaped_blocks();
        let stone = test_block("stone");
        let mut ground = TestGround::new(&table);
        for (y, z, x) in (-1..=1).flat_map(|y| (-1..=1).flat_map(move |z| (-1..=1).map(move |x| (y, z, x)))) {
            ground.add_chunk(ChunkPos::new(x, y, z), stone, |_, y, _| 256 * (FLOOR - y));
        }
        Self { ground, table, slant, post, panel, stone, actor: ActorState::default() }
    }

    fn set(&mut self, at: [i32; 3], word: Voxel) {
        self.ground.set_voxel(VoxelPos::new(at[0], at[1], at[2]), word);
    }

    fn cube(&mut self, at: [i32; 3]) {
        self.set(at, Voxel::new(self.stone, PLAYER_WORK).expect("it fits"));
    }

    /// Puts the actor's eyes at `from` and turns them to `to`, both in voxels.
    fn look(&mut self, from: [f32; 3], to: [f32; 3]) -> Look {
        let habitus = habitus();
        let metres = [0, 1, 2].map(|i| from[i] * VOXEL_METRES - if i == 1 { habitus.eye_height } else { 0.0 });
        self.actor.position = MorkPosition::default().moved(metres).expect("near");
        Look::along([0, 1, 2].map(|i| to[i] - from[i])).expect("apart")
    }

    fn aim(&self, look: Look) -> Aim {
        aim_faceted(&habitus(), &self.table, &self.actor.position, habitus().eye_height, look, &self.ground, |at| {
            self.ground.voxel(at)
        })
        .expect("something is looked at")
    }

    fn plan(&self, build: Build) -> Result<EditPlan, Denied> {
        let habitus = habitus();
        let actors = std::iter::once((&habitus, &self.actor));
        plan_faceted(&habitus, &self.table, build, &self.actor, &self.ground, |at| self.ground.voxel(at), actors)
    }

    /// Places `block` where the look says one would go: the voxel and the word there, all words being legal.
    fn place(&self, block: MorkBlockId, look: Look) -> Result<([i32; 3], Voxel), Denied> {
        let aim = self.aim(look);
        let build = aim.placing(block).expect("room for a block");
        let plan = self.plan(build)?;
        for edit in plan.iter() {
            assert!(edit.voxel.legal(&self.table, true), "{edit:?}");
        }
        let first = plan.iter().next().expect("an edit");
        assert_eq!(Some(first.at), aim.before, "the aim says where the block goes");
        Ok(([first.at.x, first.at.y, first.at.z], first.voxel))
    }
}

#[test]
fn a_shape_is_placed_on_faceted_ground_alone() {
    let (table, shapes) = shaped_blocks();
    let stone = test_block("stone");
    for (faceted, shaped) in [(false, false), (true, true)] {
        for block in shapes {
            assert_eq!(may_place(&table, block, faceted), shaped, "block {block}, faceted: {faceted}");
        }
        assert!(may_place(&table, stone, faceted));
        assert!(!may_place(&table, AIR, faceted));
    }
    // On the old ground the judge refuses it, where a cube goes.
    let actor = ActorState { position: MorkPosition::of_voxel_centre([4, 4, 4]), ..ActorState::default() };
    let habitus = habitus();
    let look = Look::along([1.0, -1.0, 0.0]).expect("a way");
    let block = |at: VoxelPos| Some(if at.y < 4 { stone } else { AIR });
    let aim = aim_from(&habitus, &table, &actor.position, habitus.eye_height, look, block).expect("the floor");
    let judged = |id| {
        let build = aim.placing(id).expect("room");
        judge(&habitus, &table, build, &actor, block, std::iter::empty())
    };
    assert_eq!(judged(stone), Ok(stone));
    for id in shapes {
        assert_eq!(judged(id), Err(Denied::Unplaceable));
    }
}

#[test]
fn a_slant_rises_the_way_the_actor_looks_and_a_post_has_no_way() {
    let mut scene = Scene::new();
    let ways = [
        ([0.2, 3.0], [0, 0, 1]),
        ([3.0, -0.2], [1, 0, 0]),
        ([-0.2, -3.0], [0, 0, -1]),
        ([-3.0, 0.2], [-1, 0, 0]),
        // As far along both: along z.
        ([-2.0, 2.0], [0, 0, 1]),
    ];
    for ([x, z], way) in ways {
        let look = scene.look([0.5, 5.5, 0.5], [0.5 + x, 2.0, 0.5 + z]);
        let (at, word) = scene.place(scene.slant, look).expect("on the ground");
        assert_eq!(word, faced(scene.slant, way), "looking to {x}, {z}");
        assert_eq!(at[1], FLOOR);
        let (_, word) = scene.place(scene.post, look).expect("on the ground");
        assert_eq!(Voxel::new(scene.post, PLAYER_WORK), Some(word));
    }
    // The ground it is put on is made whole, of its own block.
    let look = scene.look([0.5, 5.5, 0.5], [3.5, 2.0, 0.5]);
    let build = scene.aim(look).placing(scene.slant).expect("room");
    let plan = scene.plan(build).expect("placed");
    let under = plan.iter().find(|edit| edit.at == VoxelPos::new(3, FLOOR - 1, 0)).expect("the ground under it");
    assert_eq!(Some(under.voxel), Voxel::new(scene.stone, PLAYER_WORK));
}

#[test]
fn a_panel_goes_against_the_upright_side_of_a_cube_or_a_slants_back() {
    for toward in Facing::all().map(Facing::offset) {
        let mut scene = Scene::new();
        let hit = [4 * toward[0], 4, 4 * toward[2]];
        let from = [0.5, 4.5, 0.5];
        let to = [0, 1, 2].map(|i| hit_middle(hit)[i] + if i == 1 { -0.25 } else { 0.0 });
        let away = toward.map(|part| -part);
        let before = [3 * toward[0], 4, 3 * toward[2]];
        // A slant that rises toward the eyes shows them its back; one that rises away its slope.
        let cases = [
            ("a cube", Voxel::new(scene.stone, PLAYER_WORK).expect("it fits"), true),
            ("a slant's back", faced(scene.slant, away), true),
            ("a slant's slope", faced(scene.slant, toward), false),
            ("a slant's side", faced(scene.slant, [toward[2], 0, toward[0]]), false),
            ("a post", Voxel::new(scene.post, PLAYER_WORK).expect("it fits"), false),
            ("a panel", faced(scene.panel, away), false),
        ];
        for (name, word, goes) in cases {
            scene.set(hit, word);
            let look = scene.look(from, to);
            let placed = scene.place(scene.panel, look);
            let expected = if goes { Ok((before, faced(scene.panel, toward))) } else { Err(Denied::Floating) };
            assert_eq!(placed, expected, "{name}, toward {toward:?}");
            assert!(scene.place(scene.slant, look).is_ok(), "{name}: a slant goes there");
        }
    }
}

fn hit_middle(voxel: [i32; 3]) -> [f32; 3] {
    #[allow(clippy::cast_precision_loss, reason = "a few voxels")]
    voxel.map(|c| c as f32 + 0.5)
}

#[test]
fn a_panel_goes_on_no_floor_no_ceiling_and_no_natural_ground() {
    let mut scene = Scene::new();
    // On the natural floor, a cube's top and its bottom.
    let floor = scene.look([0.5, 5.5, 0.5], [3.5, 2.0, 0.5]);
    assert_eq!(scene.place(scene.panel, floor), Err(Denied::Floating));
    scene.cube([3, 3, 0]);
    let top = scene.look([0.5, 6.5, 0.5], [3.5, 4.0, 0.5]);
    assert_eq!(scene.place(scene.panel, top), Err(Denied::Floating));
    scene.cube([3, 7, 0]);
    let bottom = scene.look([0.5, 5.5, 0.5], [3.5, 7.0, 0.5]);
    assert_eq!(scene.place(scene.panel, bottom), Err(Denied::Floating));
    // The upright side of a pit in natural ground, which a slant and a cube go against.
    let mut scene = Scene::new();
    for (x, y) in (0..4).flat_map(|x| (-4..FLOOR).map(move |y| (x, y))) {
        for z in 0..2 {
            scene.set([x, y, z], Voxel::CLEARED);
        }
    }
    let side = scene.look([0.5, 0.5, 0.5], [4.0, -0.5, 0.5]);
    assert_eq!(scene.aim(side).side, Some([-1, 0, 0]));
    assert_eq!(scene.place(scene.panel, side), Err(Denied::Floating));
    assert!(scene.place(scene.stone, side).is_ok() && scene.place(scene.slant, side).is_ok());
}

/// What is placed against a shape goes to the voxel the look came from, by the shape's open side too.
#[test]
fn a_block_against_a_shape_goes_where_the_look_came_from() {
    let mut scene = Scene::new();
    let at = [3, 4, 0];
    let cases = [
        (
            "a slope from its low side",
            faced(scene.slant, [1, 0, 0]),
            [0.5, 4.5, 0.5],
            [3.5, 4.5, 0.5],
            [2, 4, 0],
            [0, 1, 0],
        ),
        ("a slope from over it", faced(scene.slant, [1, 0, 0]), [0.5, 9.0, 0.5], [3.4, 4.4, 0.5], [3, 5, 0], [0, 1, 0]),
        ("a post through its voxel's top", post_word(&scene), [0.5, 8.0, 0.5], [3.4, 4.6, 0.5], [3, 5, 0], [-1, 0, 0]),
        ("a post", post_word(&scene), [0.5, 4.5, 0.5], [3.4, 4.5, 0.5], [2, 4, 0], [-1, 0, 0]),
    ];
    for (name, word, from, to, goes, side) in cases {
        scene.set(at, word);
        let look = scene.look(from, to);
        let aim = scene.aim(look);
        assert_eq!(aim.hit, VoxelPos::new(at[0], at[1], at[2]), "{name}");
        assert_eq!(aim.shape, SolidShape::of(word, &scene.table), "{name}");
        assert_eq!(aim.side, Some(side), "{name}: the side looked at");
        assert!(!aim.mark_over, "{name}: a shape is drawn as one, so what hides it hides its mark");
        for block in [scene.stone, scene.slant, scene.post] {
            assert_eq!(scene.place(block, look).map(|(at, _)| at), Ok(goes), "{name}, block {block}");
        }
        // A break takes the shape and nothing else.
        let plan = scene.plan(aim.breaking()).expect("broken");
        assert_eq!(plan.iter().map(|edit| (edit.at, edit.voxel)).collect::<Vec<_>>(), [(aim.hit, Voxel::CLEARED)]);
    }
    // Past the open part of a slant to a cube behind it: the place is the slant's own, and taken.
    scene.set(at, faced(scene.slant, [0, 0, 1]));
    scene.cube([4, 4, 0]);
    let look = scene.look([0.5, 4.75, 0.25], [4.5, 4.75, 0.25]);
    let aim = scene.aim(look);
    assert_eq!((aim.hit, aim.before), (VoxelPos::new(4, 4, 0), None));
    let build = Build::Place { at: VoxelPos::new(at[0], at[1], at[2]), block: scene.stone, look };
    assert_eq!(scene.plan(build).err(), Some(Denied::Taken));
}

fn post_word(scene: &Scene) -> Voxel {
    Voxel::new(scene.post, PLAYER_WORK).expect("it fits")
}

/// Ground that a placing makes whole and that has no solid block of its own takes the block placed; a shape would leave
/// it part empty, so it is refused.
#[test]
fn a_shape_never_stands_in_for_ground_made_whole() {
    let mut scene = Scene::new();
    let under = [3, FLOOR - 1, 0];
    scene.set(under, Voxel::bare(AIR).expect("air"));
    let look = scene.look([0.5, 5.5, 0.5], [3.5, 2.0, 0.5]);
    let build = |block| scene.aim(look).placing(block).expect("room");
    let plan = scene.plan(build(scene.stone)).expect("a cube stands in");
    assert!(plan.iter().any(|edit| edit.at == VoxelPos::new(under[0], under[1], under[2])));
    for block in [scene.slant, scene.post] {
        assert_eq!(scene.plan(build(block)).err(), Some(Denied::Unplaceable), "block {block}");
    }
}

/// A shape's whole voxel has to be free of bodies, its open part too, as a cube's has.
#[test]
fn a_body_that_touches_the_voxel_refuses_a_shape() {
    let mut scene = Scene::new();
    scene.cube([1, 4, 0]);
    let look = scene.look([0.6, 4.5, 0.5], [1.5, 4.4, 0.5]);
    let aim = scene.aim(look);
    assert_eq!(aim.before, None, "the actor stands there itself");
    for block in [scene.slant, scene.post, scene.panel] {
        let build = Build::Place { at: VoxelPos::new(0, 4, 0), block, look };
        assert_eq!(scene.plan(build).err(), Some(Denied::Occupied), "block {block}");
    }
}

/// The mark's corners are the shape's own: a post's and a panel's box, and a slant with its slope 0.1 m out.
#[test]
fn the_mark_frames_the_shape_and_lies_clear_of_a_slope() {
    // The height of its top at each corner of its box, and the box.
    let top = |mark: MarkBox, x: f32, z: f32| mark.low[1] + mark.size[1] + x * mark.lean[0] + z * mark.lean[1];
    for uphill in Facing::all() {
        let mark = MarkBox::of(Some(SolidShape::Slant(uphill)));
        assert_eq!((mark.low, mark.size[0], mark.size[2]), ([0.0; 3], VOXEL_METRES, VOXEL_METRES));
        let [x, _, z] = uphill.offset();
        for (at_x, at_z) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            // How far up the slope the corner is, from 0 to 1.
            let up = match (x, z) {
                (1, _) => at_x,
                (-1, _) => 1.0 - at_x,
                (_, 1) => at_z,
                _ => 1.0 - at_z,
            };
            let over = top(mark, at_x, at_z) - up * VOXEL_METRES;
            // Square to a slope of 45 degrees it is that over the root of two.
            assert!((over / 2.0_f32.sqrt() - 0.1).abs() < 1e-6, "{uphill:?} at {at_x}, {at_z}: {over} over the slope");
        }
    }
    let post = MarkBox { low: [0.156_25, 0.0, 0.156_25], size: [0.1875, 0.5, 0.1875], lean: [0.0; 2] };
    assert_eq!(MarkBox::of(Some(SolidShape::Post)), post);
    let panels = [
        ([0, 0, 1], [0.0, 0.0, 0.4375], [0.5, 0.5, 0.0625]),
        ([1, 0, 0], [0.4375, 0.0, 0.0], [0.0625, 0.5, 0.5]),
        ([0, 0, -1], [0.0; 3], [0.5, 0.5, 0.0625]),
        ([-1, 0, 0], [0.0; 3], [0.0625, 0.5, 0.5]),
    ];
    for (backing, low, size) in panels {
        let panel = MarkBox::of(Some(SolidShape::Panel(Facing::nearest(backing))));
        assert_eq!(panel, MarkBox { low, size, lean: [0.0; 2] }, "against {backing:?}");
    }
    assert_eq!(MarkBox::of(None), MarkBox { low: [0.0; 3], size: [0.5; 3], lean: [0.0; 2] });
}

/// Ground of `depth` in the chunks round the origin's, without those `gone`.
fn ground_of(depth: impl Fn(i32, i32, i32) -> i32, gone: &[ChunkPos]) -> Scene {
    let mut scene = Scene::new();
    for (y, z, x) in (-1..=1).flat_map(|y| (-1..=1).flat_map(move |z| (-1..=1).map(move |x| (y, z, x)))) {
        scene.ground.add_chunk(ChunkPos::new(x, y, z), scene.stone, &depth);
    }
    for &chunk in gone {
        scene.ground.drop_chunk(chunk);
    }
    scene
}

/// What the aim made of the looks swept over a scene: the places offered, and among them those against a shape.
#[derive(Default)]
struct Offered {
    places: u32,
    at_shape: [u32; 3],
}

/// Looks every way from eyes over `feet`, and holds that where the aim says a block would go, the plan takes a
/// cube there.
fn every_place_offered_is_taken(scene: &mut Scene, feet: [f32; 3], offered: &mut Offered) {
    let eye = [feet[0], feet[1] + 3.0, feet[2]];
    for (ix, iy, iz) in (-6..=6_i16).flat_map(|x| (-9..=3_i16).flat_map(move |y| (-6..=6_i16).map(move |z| (x, y, z))))
    {
        if (ix, iz) == (0, 0) {
            continue;
        }
        let look = scene.look(eye, [eye[0] + f32::from(ix), eye[1] + f32::from(iy), eye[2] + f32::from(iz)]);
        let habitus = habitus();
        let at = |p| scene.ground.voxel(p);
        let Some(aim) =
            aim_faceted(&habitus, &scene.table, &scene.actor.position, habitus.eye_height, look, &scene.ground, at)
        else {
            continue;
        };
        let Some(build) = aim.placing(scene.stone) else { continue };
        let plan = scene.plan(build);
        assert!(plan.is_ok(), "offered {:?} from {feet:?}, against {:?}: {plan:?}", aim.before, aim.hit);
        offered.places += 1;
        let hit = scene.ground.voxel(aim.hit).map(Voxel::block);
        for (count, shape) in offered.at_shape.iter_mut().zip([scene.slant, scene.post, scene.panel]) {
            *count += u32::from(hit == Some(shape));
        }
    }
}

#[test]
fn a_place_is_offered_only_where_the_ground_takes_it_over_slivers_and_slopes() {
    // Thin ground of many kinds: a floor with slivers over it, slopes, blades and specks between the nodes.
    let depths: [fn(i32, i32, i32) -> i32; 5] = [
        |_, y, _| 256 * (FLOOR - y) + 51,
        |x, y, z| 256 * (FLOOR - y) + 128 * x + 64 * z,
        |x, y, z| 256 * (FLOOR - y) + 700 * x - 300 * z,
        |x, y, _| if x.rem_euclid(8) == 4 { 256 * (FLOOR + 3 - y) } else { -700 },
        |x, y, z| if (x.rem_euclid(8), y.rem_euclid(8), z.rem_euclid(8)) == (4, 4, 4) { 90 } else { -100 },
    ];
    let mut offered = Offered::default();
    for depth in depths {
        let mut scene = ground_of(depth, &[]);
        for feet in [[0.5, 3.0, 0.5], [2.5, 4.0, 5.5], [5.5, 6.0, 2.5]] {
            every_place_offered_is_taken(&mut scene, feet, &mut offered);
        }
    }
    assert!(offered.places > 500, "{} places offered", offered.places);
}

#[test]
fn a_place_is_offered_against_and_beside_each_shape_only_where_the_ground_takes_it() {
    let mut scene = Scene::new();
    // Each shape on the floor and alone in the air, with a cube to hold up what is beside it and none.
    let shapes = [faced(scene.slant, [1, 0, 0]), Voxel::new(scene.post, PLAYER_WORK).expect("it fits")];
    for (x, word) in [(3, shapes[0]), (-3, shapes[1]), (0, faced(scene.panel, [0, 0, 1]))] {
        scene.set([x, FLOOR, 4], word);
        scene.set([x, FLOOR + 3, 3], word);
        scene.set([x, FLOOR + 1, -4], word);
        scene.cube([x, FLOOR, -4]);
    }
    let mut offered = Offered::default();
    for feet in [[0.5, 2.0, 0.5], [3.5, 4.0, 1.5], [-2.5, 4.0, 1.5], [0.5, 3.0, -1.5]] {
        every_place_offered_is_taken(&mut scene, feet, &mut offered);
    }
    let [slant, post, panel] = offered.at_shape;
    assert!(slant > 0 && post > 0 && panel > 0, "{slant} against slants, {post} posts, {panel} panels");
}

#[test]
fn a_place_is_offered_at_the_edge_of_the_held_chunks_only_where_the_plan_can_read_all_it_asks() {
    // Gone: the chunk beside that looked into along each level way, over it, and under it, where the ground made whole
    // lies. The floor is over the chunks' edge or under it, so that a block in the air has no ground there to read.
    let gone = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0], [0, -1, 0]];
    let mut offered = Offered::default();
    for ([x, y, z], floor) in gone.into_iter().flat_map(|gone| [(gone, FLOOR), (gone, -3)]) {
        let depth = |x: i32, y: i32, z: i32| 256 * (floor - y) + 4 * x + 2 * z;
        let mut scene = ground_of(depth, &[ChunkPos::new(x, y, z)]);
        // A cube high up at the corner of four chunks, whose sides look into the chunks that are gone.
        for y in [0, 1, 15] {
            scene.cube([0, y, 0]);
            scene.cube([15, y, 15]);
        }
        // Over the floor, level with the low cubes' sides, and over the high ones.
        for feet in [[2.5, 3.0, 2.5], [2.5, -1.0, 2.5], [3.5, -1.5, 0.5], [13.5, 6.0, 13.5], [2.5, 16.0, 2.5]] {
            every_place_offered_is_taken(&mut scene, feet, &mut offered);
        }
    }
    assert!(offered.places > 500, "{} places offered", offered.places);
}
