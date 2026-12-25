//! Generating one voxel at a time, for whatever reads a few voxels of ground nobody holds. It gives `block_at`'s
//! block: what it adds is that it keeps the noise cells and the plot of its last read, which the reads beside it share.

use super::{
    Building, CAVERN_SHIFT, MorkWorldgen, OVERHANG_SHIFT, PLOT_SHIFT, SALT_CAVERN, SALT_OVERHANG, SALT_TUNNEL_A,
    SALT_TUNNEL_B, TUNNEL_SHIFT, blend2, blend3, corners2, corners3, plot_building, surface_of, terrain,
};
use crate::world::block::MorkBlockId;
use crate::world::coords::VoxelPos;
use crate::world::ground::{MapSquares, map_block_at};

/// The octaves of noise a column's surface height is made of, each with a cell of its own.
const SURFACE_OCTAVES: usize = 4;

/// The corners of one noise field's cell, and which cell that is.
type Kept<const AXES: usize, const CORNERS: usize> = Option<([i32; AXES], [u32; CORNERS])>;

/// Reads the generated world of one terrain seed, a voxel at a time, allocating nothing.
pub struct PointReader {
    worldgen: MorkWorldgen,
    seed: u64,
    squares: Option<MapSquares>,
    surface: [Kept<2, 4>; SURFACE_OCTAVES],
    overhang: Kept<3, 8>,
    /// The two tunnel fields and the cavern's, in that order.
    caves: [Kept<3, 8>; 3],
    plot: Option<([i32; 2], Option<Building>)>,
}

impl PointReader {
    #[must_use]
    pub fn new(worldgen: MorkWorldgen, seed: u64) -> Self {
        Self {
            worldgen,
            seed,
            squares: None,
            surface: [None; SURFACE_OCTAVES],
            overhang: None,
            caves: [None; 3],
            plot: None,
        }
    }

    /// A reader backed by `squares` for map-driven faceted worlds (using `squares.seed()`).
    /// Nonblocking reads go through [`Self::try_block`].
    #[must_use]
    pub fn with_squares(worldgen: MorkWorldgen, squares: MapSquares) -> Self {
        let seed = squares.seed();
        Self {
            worldgen,
            seed,
            squares: Some(squares),
            surface: [None; SURFACE_OCTAVES],
            overhang: None,
            caves: [None; 3],
            plot: None,
        }
    }

    /// Nonblocking read of the generated block at `v`.
    ///
    /// On a faceted world, returns `None` immediately (never builds synchronously, and queues the
    /// square for a worker) when `v`'s map square is not yet built. On non-faceted worlds always
    /// returns `Some(self.block(v))`.
    pub fn try_block(&mut self, v: VoxelPos) -> Option<MorkBlockId> {
        if self.worldgen.is_faceted() {
            let squares = self.squares.as_ref()?;
            let sq = MapSquares::square_of_voxel(v.x, v.z);
            return squares
                .with_square(sq, |built| map_block_at(&self.worldgen, squares.map(), built, squares.seed(), v));
        }
        Some(self.block(v))
    }

    /// The generated block at `v`, `block_at`'s.
    pub fn block(&mut self, v: VoxelPos) -> MorkBlockId {
        let Self { worldgen, seed, squares: _, surface, overhang, caves, plot } = self;
        let (worldgen, seed) = (&*worldgen, *seed);
        if worldgen.stepped.fills(v) {
            return worldgen.slab;
        }
        let at = [v.x >> PLOT_SHIFT, v.z >> PLOT_SHIFT];
        let building = match *plot {
            Some((kept, building)) if kept == at => building,
            _ => {
                let building = plot_building(worldgen, seed, at[0], at[1]);
                *plot = Some((at, building));
                building
            }
        };
        if let Some(block) = building.filter(|b| b.contains_column(v.x, v.z)).and_then(|b| b.block(worldgen, seed, v)) {
            return block;
        }
        // Each octave of the surface has its own cell size, so its own slot, taken in the order they are asked in.
        let mut octave = 0;
        let height = surface_of(|salt, shift| {
            let cell = [v.x >> shift, v.z >> shift];
            let corners = kept(&mut surface[octave], cell, || corners2(seed, salt, cell));
            octave += 1;
            blend2(corners, v.x, v.z, shift)
        });
        let field = |slot: &mut Kept<3, 8>, salt, shift| {
            let cell = [v.x >> shift, v.y >> shift, v.z >> shift];
            blend3(kept(slot, cell, || corners3(seed, salt, cell)), v, shift)
        };
        terrain(
            worldgen,
            v,
            height,
            || field(overhang, SALT_OVERHANG, OVERHANG_SHIFT),
            || {
                let [a, b, cavern] = caves;
                (
                    field(a, SALT_TUNNEL_A, TUNNEL_SHIFT),
                    field(b, SALT_TUNNEL_B, TUNNEL_SHIFT),
                    field(cavern, SALT_CAVERN, CAVERN_SHIFT),
                )
            },
        )
    }
}

/// The corners of `cell`, from `slot` where it holds that cell's, else from `make` and kept there.
fn kept<const AXES: usize, const CORNERS: usize>(
    slot: &mut Kept<AXES, CORNERS>,
    cell: [i32; AXES],
    make: impl FnOnce() -> [u32; CORNERS],
) -> [u32; CORNERS] {
    match *slot {
        Some((kept, corners)) if kept == cell => corners,
        _ => {
            let corners = make();
            *slot = Some((cell, corners));
            corners
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::tests_support::base_shared;
    use crate::world::coords::{MAX_Y, MIN_Y};
    use crate::world::worldgen::{block_at, building_at, mix};

    /// The `n`th of a run of numbers in `0..below`, the same on every host.
    fn drawn(n: u64, what: i32, below: i32) -> i32 {
        i32::try_from(mix(5, 0x7e57, i32::try_from(n).unwrap(), what, 0) % u64::try_from(below).unwrap()).unwrap()
    }

    /// Walks of single voxel steps, so that reads share cells and cross their edges and the plots', each started
    /// somewhere else, so that a reader also comes from far away. Half are started in a building.
    #[test]
    fn a_reader_gives_block_at_s_block_across_the_edges_of_cells_and_plots() {
        let worldgen = base_shared().worldgen();
        let seed = 11;
        let mut reader = PointReader::new(worldgen, seed);
        let (mut n, mut in_buildings, mut crossed_plots) = (0u64, 0, 0);
        for walk in 0..600u64 {
            let mut x = drawn(walk, 1, 4000) - 2000;
            let mut z = drawn(walk, 2, 4000) - 2000;
            if walk % 2 == 0 {
                (x, z) = (0..4000)
                    .map(|off| (x + off, z + off))
                    .find(|&(x, z)| building_at(&worldgen, seed, x, z).is_some())
                    .expect("a building within reach");
            }
            let mut v = VoxelPos::new(
                x,
                surface_of(|salt, shift| blend2(corners2(seed, salt, [x >> shift, z >> shift]), x, z, shift))
                    + drawn(walk, 3, 40)
                    - 24,
                z,
            );
            for _ in 0..200 {
                n += 1;
                let before = v;
                let by = if drawn(n, 4, 2) == 0 { -1 } else { 1 };
                match drawn(n, 5, 3) {
                    0 => v.x += by,
                    1 => v.y = (v.y + by).clamp(MIN_Y, MAX_Y - 1),
                    _ => v.z += by,
                }
                crossed_plots += i32::from(
                    (before.x >> PLOT_SHIFT, before.z >> PLOT_SHIFT) != (v.x >> PLOT_SHIFT, v.z >> PLOT_SHIFT),
                );
                in_buildings += i32::from(building_at(&worldgen, seed, v.x, v.z).is_some());
                assert_eq!(reader.block(v), block_at(&worldgen, seed, v), "at {v:?}");
            }
        }
        assert!(in_buildings > 1000 && crossed_plots > 100, "{in_buildings} in buildings, {crossed_plots} crossings");
    }
}
