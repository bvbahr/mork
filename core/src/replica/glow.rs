//! What the world's blocks light a standing plant by, joined from the meshes drawn of the chunks it spans
//! (`world::plants::glow`). A plant is drawn again when a mesh drawn in place of another, or let go, says otherwise of it.

use crate::session::ApiSide;
use crate::world::plants::glow::{CHUNK_GLOWS, ChunkGlows, GLOWS, Glow, Glows, PlantVoxels, glow_columns, glow_index};
use crate::world::plants::{CELLS_PER_COLUMN, Plant, PlantId, PlantKind};
use crate::world::{ChunkPos, ColumnPos};

use super::Replica;

impl Replica {
    /// The block light over the plant `id`, which is `plant` of `kind`, as far as the chunks it spans are drawn.
    pub fn plant_glows(&self, id: PlantId, plant: &Plant, kind: &PlantKind) -> Glows {
        let (first, last) = PlantVoxels::of(plant, kind).chunks();
        let chunks = (first.y..=last.y).flat_map(move |y| {
            (first.z..=last.z).flat_map(move |z| (first.x..=last.x).map(move |x| ChunkPos::new(x, y, z)))
        });
        let mut glows = Glows::default();
        for pos in chunks {
            let Some(index) = glow_index(ColumnPos::new(pos.x, pos.z), id) else { continue };
            let entry = self.entry_of(pos).map(|entry| &self.tables.entries[entry]);
            let Some(mesh) = entry.and_then(|entry| entry.drawing.mesh) else { continue };
            let words = self.api.mesh_glows(mesh.slot)[index];
            words.into_iter().filter_map(|word| Glow::unpack(pos, word)).for_each(|glow| glows.add(glow));
        }
        glows
    }

    /// The chunk at `pos` is drawn by the mesh `new` and no longer by `old`: the plants the two differ over are drawn
    /// again.
    pub(super) fn glows_changed(&mut self, pos: ChunkPos, old: Option<u32>, new: Option<u32>) {
        let glows = |api: &ApiSide, mesh: Option<u32>| -> ChunkGlows {
            mesh.map_or([[0; GLOWS]; CHUNK_GLOWS], |mesh| api.mesh_glows(mesh))
        };
        let (old, new) = (glows(&self.api, old), glows(&self.api, new));
        if old == new {
            return;
        }
        let chunk = ColumnPos::new(pos.x, pos.z);
        for column in glow_columns(chunk) {
            let differs = |cell| glow_index(chunk, PlantId::new(column, cell)).is_some_and(|at| old[at] != new[at]);
            if (0u8..).take(CELLS_PER_COLUMN).any(differs) {
                self.redraw_plants(column);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{SPEC, ask_mesh, hold, make_mesh, replica_of};
    use super::*;
    use crate::clock;
    use crate::content::Toughness;
    use crate::session::{MorkSessionSpec, Task};
    use crate::world::VoxelPos;
    use crate::world::plants::PlantShape;

    const TREE: PlantKind = PlantKind {
        shape: PlantShape::PineTall,
        radius_mm: 400,
        height_mm: 11_000,
        tree: true,
        toughness: Toughness { threshold: 0, durability: 1 },
    };

    /// Draws the chunk at `pos` by a mesh that says `glow` of the plant `id`, and returns the columns to draw again.
    #[allow(unsafe_code)]
    fn draw(replica: &mut Replica, pos: ChunkPos, id: PlantId, glow: Option<Glow>) -> Vec<ColumnPos> {
        let mesh = ask_mesh(replica, pos);
        let mut glows = [[0; GLOWS]; CHUNK_GLOWS];
        glows[glow_index(ColumnPos::new(pos.x, pos.z), id).expect("near")][0] = glow.map_or(0, |glow| glow.pack(pos));
        // SAFETY: no worker thread started in `replica_of`.
        unsafe { replica.api.worker_side(Task::Mesh(mesh)) }.store_glows(mesh, &glows);
        make_mesh(replica, mesh, false);
        dirty(replica)
    }

    fn dirty(replica: &mut Replica) -> Vec<ColumnPos> {
        let mut columns = [ColumnPos::new(0, 0); 16];
        let (count, overflow) = replica.drain_dirty_plant_columns(&mut columns);
        assert!(!overflow);
        columns[..count].to_vec()
    }

    /// A lamp set and broken up at a tree's crown, a chunk over its foot and in the next column.
    #[test]
    fn an_edit_in_the_chunk_of_its_crown_alone_draws_a_plant_again() {
        clock::start();
        let mut replica = replica_of(&MorkSessionSpec { mesh_pages: 64, ..SPEC });
        let (foot, crown) = (ChunkPos::new(0, 0, 0), ChunkPos::new(1, 1, 0));
        hold(&mut replica, 0, 0, &[0]);
        hold(&mut replica, 1, 0, &[1]);
        replica.tables.columns.iter_mut().for_each(|column| column.topped = true);
        // In the cell beside the next column.
        let id = PlantId::new(ColumnPos::new(0, 0), 1);
        let plant = Plant { at: [14 * 256, 4 * 256], height: 256, steep: 0, kind: 0, large: true, look: 0 };
        let lamp = Glow { at: VoxelPos::new(17, 18, 4), peak: 14, apex: 14 };
        let owner = vec![id.column];

        dirty(&mut replica);
        assert_eq!(draw(&mut replica, foot, id, None), [], "nothing of a plant no block lights");
        assert_eq!(draw(&mut replica, crown, id, Some(lamp)), owner);
        assert_eq!(replica.plant_glows(id, &plant, &TREE), Glows([Some(lamp), None]));
        assert_eq!(draw(&mut replica, crown, id, Some(lamp)), [], "the same light is no change");
        assert_eq!(draw(&mut replica, crown, id, None), owner);
        assert_eq!(replica.plant_glows(id, &plant, &TREE), Glows::default());

        // And the chunk let go takes its light with it.
        assert_eq!(draw(&mut replica, crown, id, Some(lamp)), owner);
        // `hold` made up its resident slot, which there is nothing to retire.
        let index = replica.entry_of(crown).expect("held");
        replica.tables.entries[index].resident = None;
        replica.unwant(crown).expect("held");
        assert!(dirty(&mut replica).contains(&id.column));
        assert_eq!(replica.plant_glows(id, &plant, &TREE), Glows::default());
    }
}
