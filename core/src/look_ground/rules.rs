//! What a dig and a placed block mark (the design's "The ground"). Every scene goes through `World::apply`.

use super::{Place, SIDES, World, add};

/// What a whole voxel is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stuff {
    /// The natural block of its place.
    Ground,
    Slab,
    Window,
    Lamp,
    /// One of the walls' blocks.
    Wall(u8),
}

/// A voxel marked `off` the field: a whole cube, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    Nothing,
    Whole(Stuff),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Digs the voxel aimed at.
    Dig(Place),
    /// Places a block against the voxel aimed at: on the side the ground's plane faces most.
    Place(Place, Stuff),
    /// The same against a side of a whole cube.
    Against(Place, Place, Stuff),
}

impl World {
    /// Whether the voxel is an unmarked sliver: ground in it, but not at its middle.
    fn sliver(&self, v: Place) -> bool {
        self.mark(v).is_none() && self.field.sliver(v)
    }

    pub fn apply(&mut self, act: &Act) -> Result<(), String> {
        match *act {
            Act::Dig(aimed) => self.dig(aimed),
            Act::Place(aimed, stuff) => {
                if self.sliver(aimed) {
                    // The block takes the sliver's own voxel, and the owner becomes the whole cube.
                    return self.place(aimed, self.field.owner(aimed), stuff);
                }
                self.place(add(aimed, self.field.faces(aimed)), aimed, stuff)
            }
            Act::Against(aimed, side, stuff) => self.place(add(aimed, side), aimed, stuff),
        }
    }

    /// Marks the voxel dug and every unmarked sliver it owns. Aimed at a sliver it digs the owner, or the sliver
    /// itself where the owner is gone or it has none.
    fn dig(&mut self, aimed: Place) -> Result<(), String> {
        let mut dug = aimed;
        if self.sliver(aimed) {
            let owner = self.field.owner(aimed);
            dug = if self.solid(owner) { owner } else { aimed };
        } else if !self.solid(aimed) {
            return Err("nothing to dig".into());
        }
        let owned: Vec<Place> =
            SIDES.iter().map(|&s| add(dug, s)).filter(|&n| self.sliver(n) && self.field.owner(n) == dug).collect();
        for v in owned.into_iter().chain([dug]) {
            self.marks.insert(v, Mark::Nothing);
        }
        Ok(())
    }

    /// Puts the block at `at` and makes whole cubes of the natural ground aimed at and under it, where the field
    /// fills their middles.
    fn place(&mut self, at: Place, aimed: Place, stuff: Stuff) -> Result<(), String> {
        if self.solid(at) {
            return Err(format!("{at:?} is taken"));
        }
        if !SIDES.iter().any(|&s| self.solid(add(at, s))) {
            return Err(format!("no solid voxel beside {at:?}"));
        }
        for v in [aimed, add(at, [0, -1, 0])] {
            if self.mark(v).is_none() && self.field.filled(v) {
                self.marks.insert(v, Mark::Whole(Stuff::Ground));
            }
        }
        self.marks.insert(at, Mark::Whole(stuff));
        Ok(())
    }
}
