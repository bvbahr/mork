//! The place a square holds as it is drawn, before its neighbours and its region have their say.

use super::noise::{self, MIDDLE, Source};
use super::{MARGIN, Map, Places, SQUARE, Spot, Square};

/// The place of a square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub square: Square,
    pub at: Spot,
    /// The land at `at`, in 256ths of a voxel.
    pub height: i64,
    /// How settled its country is, in 256ths of 0..=255.
    pub settled: i64,
    /// Its kind, by its index in `Places::kinds`; `None` is a crossroads.
    pub kind: Option<usize>,
}

impl Places {
    /// How far the level ground of a place of `kind` reaches, in voxels; `None` is a crossroads.
    pub(super) fn level_radius(&self, kind: Option<usize>) -> i64 {
        kind.map_or(self.crossroads.level_radius, |kind| self.kinds[kind].level_radius)
    }

    /// The road a place of `kind` wants to its neighbours.
    pub(super) fn asks(&self, kind: Option<usize>) -> Option<usize> {
        kind.map_or(self.crossroads.asks, |kind| self.kinds[kind].asks)
    }

    /// How far off the next place is at the least, in voxels, from a place at `at`: a district's own.
    pub(super) fn room_with(&self, src: &mut impl Source, seed: u64, at: Spot) -> i64 {
        let spacing = self.spacing;
        // Such a noise is seldom at its ends, so its middle part is stretched over the whole.
        let district =
            ((src.district(seed, at[0], at[1]) - MIDDLE) * spacing.stretch / 4 + MIDDLE).clamp(0, 2 * MIDDLE);
        spacing.least + spacing.more * district / (2 * MIDDLE)
    }
}

impl Map {
    /// The best of four drawn spots of a square, level and where people settle, and what is drawn there.
    pub(super) fn drawn_with(&self, src: &mut impl Source, seed: u64, square: Square) -> Place {
        let room = (SQUARE - 2 * MARGIN) as u64;
        let (at, mix) = (0..4)
            .map(|spot| {
                let h = noise::draw(seed, noise::SPOT + spot, square);
                let at = [
                    square[0] * SQUARE + MARGIN + (h % room) as i64,
                    square[1] * SQUARE + MARGIN + ((h >> 32) % room) as i64,
                ];
                let mix = self.place_mix_with(src, seed, at[0], at[1]);
                // The lean across 32 m, against how readily one settles.
                let mut land = |dx, dz| self.land_with(src, seed, at[0] + dx, at[1] + dz);
                let lean = (land(32, 0) - land(-32, 0)).abs() + (land(0, 32) - land(0, -32)).abs();
                (4 * lean - mix.settled, at, mix)
            })
            .min_by_key(|&(score, ..)| score)
            .map(|(_, at, mix)| (at, mix))
            .expect("four spots");
        let mut drawn = (noise::draw(seed, noise::DRAW, square) & 0xff) as u16;
        let kind = self.countries[mix.nearest].odds.iter().position(|&odds| {
            let here = drawn < odds;
            drawn = drawn.saturating_sub(odds);
            here
        });
        let height = Self::land_from_parts(src, mix.base, mix.octaves, seed, at[0], at[1]);
        Place { square, at, height, settled: mix.settled, kind }
    }
}
