//! Which country a spot lies in, and the land: the ground's height before places and roads.

use super::noise::{self, MIDDLE};
use super::{MAX_COUNTRIES, Map, NODE, Q};

/// The numbers of the country at a spot, blended from its countries' shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mix {
    /// In 256ths of a voxel, as are the octaves.
    pub base: i64,
    pub octaves: [i64; 4],
    /// In 256ths of a voxel.
    pub push: i64,
    /// How settled the country is, in 256ths of 0..=255.
    pub settled: i64,
    /// The country nearest in the slow fields, by its index.
    pub nearest: usize,
}

impl Map {
    /// The two slow fields at a spot, how rugged and how broken up, in 256ths of 0..=255, and near the
    /// world's start those of the country content names for it.
    pub fn climate(&self, seed: u64, x: i64, z: i64) -> [i64; 2] {
        let field = |salt| (2 * noise::value(seed, salt, x, z, 12) + noise::value(seed, salt + 1, x, z, 11)) / 3;
        let mut at = noise::CLIMATE.map(field);
        let Some(start) = self.start else {
            return at;
        };
        // Beyond the box round the fade nothing is squared: the square of the world's farthest voxel, in
        // 256ths, does not fit.
        let pull = if x.abs().max(z.abs()) >= start.fade {
            65536
        } else {
            let away = ((x * x + z * z) * Q * Q).isqrt() - start.calm * Q;
            (away * 65536 / ((start.fade - start.calm) * Q)).clamp(0, 65536)
        };
        if pull < 65536 {
            let home = self.countries[start.country].home;
            for (field, home) in at.iter_mut().zip(home) {
                *field = (home * Q * (65536 - pull) + *field * pull) >> 16;
            }
        }
        at
    }

    /// The country at a spot: each country's share by how much farther than the nearest its home lies.
    pub fn country(&self, seed: u64, x: i64, z: i64) -> Mix {
        let (shares, whole, nearest) = self.shares(seed, x, z);
        let mut mix = Mix { base: 0, octaves: [0; 4], push: 0, settled: 0, nearest };
        for (country, share) in self.countries.iter().zip(shares) {
            mix.base += share * country.base * Q;
            for (sum, octave) in mix.octaves.iter_mut().zip(country.octaves) {
                *sum += share * octave * Q;
            }
            mix.push += share * country.push;
            mix.settled += share * country.settled * Q;
        }
        mix.base = mix.base.div_euclid(whole);
        mix.octaves = mix.octaves.map(|sum| sum / whole);
        mix.push /= whole;
        mix.settled /= whole;
        mix
    }

    /// The nearest country at a spot, by its index, without computing blend shares (one climate draw).
    pub(super) fn nearest_country(&self, seed: u64, x: i64, z: i64) -> usize {
        let at = self.climate(seed, x, z);
        let mut nearest = 0;
        let mut best = i64::MAX;
        for (i, country) in self.countries.iter().enumerate() {
            let [a, b] = [at[0] - country.home[0] * Q, at[1] - country.home[1] * Q];
            let away = (a * a + b * b).isqrt();
            if away < best {
                best = away;
                nearest = i;
            }
        }
        nearest
    }

    /// Each country's share at a spot, by the countries' index, the sum of the shares and the nearest one.
    pub(super) fn shares(&self, seed: u64, x: i64, z: i64) -> ([i64; MAX_COUNTRIES], i64, usize) {
        let at = self.climate(seed, x, z);
        let mut away = [0i64; MAX_COUNTRIES];
        let mut nearest = 0;
        for (i, country) in self.countries.iter().enumerate() {
            let [a, b] = [at[0] - country.home[0] * Q, at[1] - country.home[1] * Q];
            away[i] = (a * a + b * b).isqrt();
            if away[i] < away[nearest] {
                nearest = i;
            }
        }
        let mut shares = [0i64; MAX_COUNTRIES];
        for (share, &away_i) in shares.iter_mut().zip(&away).take(self.countries.len()) {
            *share = (self.blend * Q - (away_i - away[nearest])).max(0);
        }
        (shares, shares.iter().sum(), nearest)
    }

    /// The land's height without its small bumps and the push, in 256ths of a voxel.
    pub fn land(&self, seed: u64, x: i64, z: i64) -> i64 {
        Self::land_in(&self.country(seed, x, z), seed, x, z)
    }

    /// The small bumps and the push at a spot of the country `mix`, in 256ths of a voxel: what the land
    /// leaves out, and what fades to nothing on a road. The push is drawn at the nodes.
    pub(super) fn small(mix: &Mix, seed: u64, x: i64, z: i64) -> i64 {
        let bumps = (mix.octaves[3] * (noise::value(seed, noise::LAND + 3, x, z, 3) - MIDDLE)) >> 15;
        let node = [x.div_euclid(NODE), z.div_euclid(NODE)];
        let drawn = (noise::draw(seed, noise::PUSH, node) & 1023) as i64;
        bumps + mix.push * (drawn * 2 - 1023) / 1023
    }

    /// `land`, of the country `mix` at the spot.
    pub(super) fn land_in(mix: &Mix, seed: u64, x: i64, z: i64) -> i64 {
        // The ground is the same noises everywhere, with their strengths blended.
        let octave = |i: usize, shift| {
            (mix.octaves[i] * (noise::value(seed, noise::LAND + i as u64, x, z, shift) - MIDDLE)) >> 15
        };
        mix.base + octave(0, 10) + octave(1, 8) + octave(2, 6)
    }
}
