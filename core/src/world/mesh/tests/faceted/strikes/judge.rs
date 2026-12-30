//! Our own ground, which judges: whether a place is in the solid.

use std::collections::BTreeMap;

use super::geom::V;
use super::*;
use crate::movement::facets::{Aabb, CELL, Cells, Gathered, Limit, METRE};

/// The chunks' ground, as a store holds it.
pub(super) struct Held(pub(super) BTreeMap<ChunkPos, ChunkGround>);

impl Ground for Held {
    fn chunk(&self, at: ChunkPos) -> Option<&ChunkGround> {
        self.0.get(&at)
    }
}

/// Cells gathered round the place last asked about.
pub(super) struct Judge<'a> {
    ground: &'a Held,
    cells: Cells,
    held: Option<Aabb>,
}

impl<'a> Judge<'a> {
    pub(super) fn new(ground: &'a Held) -> Self {
        Self { ground, cells: Cells::new(Limit::FIFTY_DEGREES), held: None }
    }

    /// The box in position units round `low..high` in metres.
    fn units(low: V, high: V) -> Aabb {
        let to = |m: f64| (m * f64::from(METRE)).floor() as i32;
        Aabb { low: low.map(to), high: high.map(|m| to(m) + 1) }
    }

    /// Whether the box shares volume with the ground. `None` where it takes more cells than one gathering holds.
    pub(super) fn overlaps(&mut self, low: V, high: V) -> Option<bool> {
        self.asked(Self::units(low, high))
    }

    /// Whether the place is in the ground: a box one position unit wide round it.
    pub(super) fn solid(&mut self, p: V) -> bool {
        let at = p.map(|m| (m * f64::from(METRE)).floor() as i32);
        let unit = Aabb { low: at, high: at.map(|c| c + 1) };
        self.asked(unit).expect("a unit fits one gathering")
    }

    fn asked(&mut self, body: Aabb) -> Option<bool> {
        let within = |held: &Aabb| (0..3).all(|i| held.low[i] <= body.low[i] && body.high[i] <= held.high[i]);
        if !self.held.as_ref().is_some_and(within) {
            // Four cells a side, the most one gathering takes, with the box in the middle where it is small.
            let first = [0, 1, 2].map(|i| {
                let (low, high) = (body.low[i].div_euclid(CELL), (body.high[i] - 1).div_euclid(CELL));
                (high - low < 4).then(|| low - (3 - (high - low)) / 2)
            });
            let [Some(x), Some(y), Some(z)] = first else { return None };
            let low = [x, y, z].map(|c| c * CELL);
            let bounds = Aabb { low, high: low.map(|c| c + 4 * CELL) };
            let got = self.cells.gather(self.ground, ChunkPos::new(0, 0, 0), &bounds);
            assert_eq!(got, Ok(Gathered::Whole), "the judge's ground is held at {bounds:?}");
            self.held = Some(bounds);
        }
        let out = self.cells.overlaps_ground(&body);
        assert_eq!(self.cells.outside(), 0, "the judge read outside what it gathered");
        Some(out)
    }
}
