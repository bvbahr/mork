//! Which country a spot lies in, and the land: the ground's height before places and roads.

use super::noise::{self, MIDDLE, Recip, Source, Uncached};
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

/// The country fields needed to evaluate a ground column's land and bumps/push (never `settled`).
#[derive(Clone, Copy)]
pub(super) struct FootMix {
    pub base: i64,
    pub octaves: [i64; 4],
    pub push: i64,
}

/// The country fields needed to draw a place (never `octaves[3]` or `push`).
#[derive(Clone, Copy)]
pub(super) struct PlaceMix {
    pub base: i64,
    pub octaves: [i64; 3],
    pub settled: i64,
    pub nearest: usize,
}

impl Map {
    /// The two slow fields at a spot, how rugged and how broken up, in 256ths of 0..=255, and near the
    /// world's start those of the country content names for it.
    pub fn climate(&self, seed: u64, x: i64, z: i64) -> [i64; 2] {
        self.climate_with(&mut Uncached, seed, x, z)
    }

    #[inline]
    pub(super) fn climate_with(&self, src: &mut impl Source, seed: u64, x: i64, z: i64) -> [i64; 2] {
        let mut at = src.climate_pair(seed, x, z);
        let Some(start) = self.start else {
            return at;
        };
        // Beyond the box round the fade nothing is squared: the square of the world's farthest voxel, in
        // 256ths, does not fit.
        if x.abs().max(z.abs()) >= start.fade {
            return at;
        }
        let away = noise::isqrt((x * x + z * z) * Q * Q) - start.calm * Q;
        let denom = (start.fade - start.calm) * Q;
        let pull = if away <= 0 {
            0
        } else if away >= denom {
            return at;
        } else {
            src.fade_recip(denom as u64).div_u64((away * 65536) as u64) as i64
        };
        let home = self.countries[start.country].home;
        for (field, home) in at.iter_mut().zip(home) {
            *field = (home * Q * (65536 - pull) + *field * pull) >> 16;
        }
        at
    }

    #[inline]
    pub(super) fn nearest_and_away(
        &self,
        src: &mut impl Source,
        seed: u64,
        x: i64,
        z: i64,
    ) -> ([i64; MAX_COUNTRIES], usize) {
        let at = self.climate_with(src, seed, x, z);
        let mut away = [0i64; MAX_COUNTRIES];
        let mut nearest = 0;
        for (i, country) in self.countries.iter().enumerate() {
            let [a, b] = [at[0] - country.home[0] * Q, at[1] - country.home[1] * Q];
            // `|a|, |b| <= 255 * 256 = 65_280`, so `a*a + b*b <= 8_522_956_800 < 2^34 << 2^52`.
            away[i] = noise::isqrt_small(a * a + b * b);
            if away[i] < away[nearest] {
                nearest = i;
            }
        }
        (away, nearest)
    }

    #[inline]
    fn shares_with(&self, src: &mut impl Source, seed: u64, x: i64, z: i64) -> ([i64; MAX_COUNTRIES], i64, usize) {
        let (away, nearest) = self.nearest_and_away(src, seed, x, z);
        let mut share = [0i64; MAX_COUNTRIES];
        let mut whole = 0;
        let cut = self.blend * Q + away[nearest];
        for (slot, &d) in share.iter_mut().zip(&away[..self.countries.len()]) {
            let s = (cut - d).max(0);
            *slot = s;
            whole += s;
        }
        (share, whole, nearest)
    }

    /// Each country's blend share, their sum, and the index of the nearest country (lowest index wins
    /// ties) at `(x, z)` in voxels.
    pub fn shares(&self, seed: u64, x: i64, z: i64) -> ([i64; MAX_COUNTRIES], i64, usize) {
        self.shares_with(&mut Uncached, seed, x, z)
    }

    /// Index of the nearest country at `(x, z)` in voxels (lowest index wins ties).
    pub fn nearest_country(&self, seed: u64, x: i64, z: i64) -> usize {
        self.nearest_country_with(&mut Uncached, seed, x, z)
    }

    /// Index of the nearest country at `(x, z)`, skipping blend sums and divisions.
    #[inline]
    pub(super) fn nearest_country_with(&self, src: &mut impl Source, seed: u64, x: i64, z: i64) -> usize {
        self.nearest_and_away(src, seed, x, z).1
    }

    /// The country at a spot: each country's share by how much farther than the nearest its home lies.
    pub fn country(&self, seed: u64, x: i64, z: i64) -> Mix {
        self.country_with(&mut Uncached, seed, x, z)
    }

    pub(super) fn country_with(&self, src: &mut impl Source, seed: u64, x: i64, z: i64) -> Mix {
        let (share, whole, nearest) = self.shares_with(src, seed, x, z);
        if whole == self.blend * Q {
            let c = &self.countries[nearest];
            return Mix {
                base: c.base * Q,
                octaves: c.octaves.map(|o| o * Q),
                push: c.push,
                settled: c.settled * Q,
                nearest,
            };
        }
        let mut mix = Mix { base: 0, octaves: [0; 4], push: 0, settled: 0, nearest };
        for (s, country) in share.into_iter().zip(&self.countries) {
            mix.base += s * country.base;
            for (sum, octave) in mix.octaves.iter_mut().zip(country.octaves) {
                *sum += s * octave;
            }
            mix.push += s * country.push;
            mix.settled += s * country.settled;
        }
        let inv = Recip::new(whole as u64);
        mix.base = inv.div_euclid_i64(mix.base * Q);
        mix.octaves = mix.octaves.map(|sum| inv.div_i64(sum * Q));
        mix.push = inv.div_i64(mix.push);
        mix.settled = inv.div_i64(mix.settled * Q);
        mix
    }

    /// Blended country fields for `places::drawn` (skips `octaves[3]` and `push`).
    #[inline]
    pub(super) fn place_mix_with(&self, src: &mut impl Source, seed: u64, x: i64, z: i64) -> PlaceMix {
        let (share, whole, nearest) = self.shares_with(src, seed, x, z);
        if whole == self.blend * Q {
            let c = &self.countries[nearest];
            return PlaceMix {
                base: c.base * Q,
                octaves: [c.octaves[0] * Q, c.octaves[1] * Q, c.octaves[2] * Q],
                settled: c.settled * Q,
                nearest,
            };
        }
        let (mut base, mut octaves, mut settled) = (0i64, [0i64; 3], 0i64);
        for (s, country) in share.into_iter().zip(&self.countries) {
            base += s * country.base;
            octaves[0] += s * country.octaves[0];
            octaves[1] += s * country.octaves[1];
            octaves[2] += s * country.octaves[2];
            settled += s * country.settled;
        }
        let inv = Recip::new(whole as u64);
        PlaceMix {
            base: inv.div_euclid_i64(base * Q),
            octaves: octaves.map(|sum| inv.div_i64(sum * Q)),
            settled: inv.div_i64(settled * Q),
            nearest,
        }
    }

    /// Blended country fields for `ground::foot` when `rough > 0` (skips `settled`).
    #[inline]
    pub(super) fn foot_mix_with(&self, src: &mut impl Source, seed: u64, x: i64, z: i64) -> FootMix {
        let (share, whole, nearest) = self.shares_with(src, seed, x, z);
        if whole == self.blend * Q {
            let c = &self.countries[nearest];
            return FootMix { base: c.base * Q, octaves: c.octaves.map(|o| o * Q), push: c.push };
        }
        let (mut base, mut octaves, mut push) = (0i64, [0i64; 4], 0i64);
        for (s, country) in share.into_iter().zip(&self.countries) {
            base += s * country.base;
            for (sum, octave) in octaves.iter_mut().zip(country.octaves) {
                *sum += s * octave;
            }
            push += s * country.push;
        }
        let inv = Recip::new(whole as u64);
        FootMix {
            base: inv.div_euclid_i64(base * Q),
            octaves: octaves.map(|sum| inv.div_i64(sum * Q)),
            push: inv.div_i64(push),
        }
    }

    /// The land's height without its small bumps and the push, in 256ths of a voxel.
    pub fn land(&self, seed: u64, x: i64, z: i64) -> i64 {
        self.land_with(&mut Uncached, seed, x, z)
    }

    /// `land` through `src`, skipping `octaves[3]`, `push` and `settled` and zero-weight octaves.
    #[inline]
    pub(super) fn land_with(&self, src: &mut impl Source, seed: u64, x: i64, z: i64) -> i64 {
        let (share, whole, nearest) = self.shares_with(src, seed, x, z);
        let (base, octaves) = if whole == self.blend * Q {
            let c = &self.countries[nearest];
            (c.base * Q, [c.octaves[0] * Q, c.octaves[1] * Q, c.octaves[2] * Q])
        } else {
            let (mut base, mut o0, mut o1, mut o2) = (0i64, 0i64, 0i64, 0i64);
            for (s, country) in share.into_iter().zip(&self.countries) {
                base += s * country.base;
                o0 += s * country.octaves[0];
                o1 += s * country.octaves[1];
                o2 += s * country.octaves[2];
            }
            let inv = Recip::new(whole as u64);
            (inv.div_euclid_i64(base * Q), [inv.div_i64(o0 * Q), inv.div_i64(o1 * Q), inv.div_i64(o2 * Q)])
        };
        Self::land_from_parts(src, base, octaves, seed, x, z)
    }

    #[inline]
    pub(super) fn land_from_parts(
        src: &mut impl Source,
        base: i64,
        octaves: [i64; 3],
        seed: u64,
        x: i64,
        z: i64,
    ) -> i64 {
        let mut height = base;
        if octaves[0] != 0 {
            height += (octaves[0] * (src.land_oct(seed, 0, x, z, 10) - MIDDLE)) >> 15;
        }
        if octaves[1] != 0 {
            height += (octaves[1] * (src.land_oct(seed, 1, x, z, 8) - MIDDLE)) >> 15;
        }
        if octaves[2] != 0 {
            height += (octaves[2] * (src.land_oct(seed, 2, x, z, 6) - MIDDLE)) >> 15;
        }
        height
    }

    /// The small bumps and the push at a spot, in 256ths of a voxel.
    #[inline]
    pub(super) fn small_with(src: &mut impl Source, oct3: i64, push: i64, seed: u64, x: i64, z: i64) -> i64 {
        let bumps = if oct3 != 0 { (oct3 * (src.land_oct(seed, 3, x, z, 3) - MIDDLE)) >> 15 } else { 0 };
        if push == 0 {
            return bumps;
        }
        let node = [x.div_euclid(NODE), z.div_euclid(NODE)];
        let drawn = (noise::draw(seed, noise::PUSH, node) & 1023) as i64;
        bumps + push * (drawn * 2 - 1023) / 1023
    }

    /// Plain reference implementations kept for bit-exact equivalence tests.
    #[cfg(test)]
    pub(super) fn climate_plain(&self, seed: u64, x: i64, z: i64) -> [i64; 2] {
        let field =
            |salt| (2 * noise::value_plain(seed, salt, x, z, 12) + noise::value_plain(seed, salt + 1, x, z, 11)) / 3;
        let mut at = noise::CLIMATE.map(field);
        let Some(start) = self.start else {
            return at;
        };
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

    #[cfg(test)]
    pub(super) fn country_plain(&self, seed: u64, x: i64, z: i64) -> Mix {
        let at = self.climate_plain(seed, x, z);
        let mut away = [0i64; MAX_COUNTRIES];
        let mut nearest = 0;
        for (i, country) in self.countries.iter().enumerate() {
            let [a, b] = [at[0] - country.home[0] * Q, at[1] - country.home[1] * Q];
            away[i] = (a * a + b * b).isqrt();
            if away[i] < away[nearest] {
                nearest = i;
            }
        }
        let mut mix = Mix { base: 0, octaves: [0; 4], push: 0, settled: 0, nearest };
        let mut whole = 0;
        for (i, country) in self.countries.iter().enumerate() {
            let share = (self.blend * Q - (away[i] - away[nearest])).max(0);
            whole += share;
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

    #[cfg(test)]
    pub(super) fn land_plain(&self, seed: u64, x: i64, z: i64) -> i64 {
        let mix = self.country_plain(seed, x, z);
        let octave = |i: usize, shift| {
            (mix.octaves[i] * (noise::value_plain(seed, noise::LAND + i as u64, x, z, shift) - MIDDLE)) >> 15
        };
        mix.base + octave(0, 10) + octave(1, 8) + octave(2, 6)
    }

    #[cfg(test)]
    pub(super) fn small_plain(mix: &Mix, seed: u64, x: i64, z: i64) -> i64 {
        let bumps = (mix.octaves[3] * (noise::value_plain(seed, noise::LAND + 3, x, z, 3) - MIDDLE)) >> 15;
        let node = [x.div_euclid(NODE), z.div_euclid(NODE)];
        let drawn = (noise::draw(seed, noise::PUSH, node) & 1023) as i64;
        bumps + mix.push * (drawn * 2 - 1023) / 1023
    }
}

#[cfg(test)]
mod tests {
    use super::super::costliest::CASES;
    use super::super::ground::{foot_plain, foot_with};
    use super::super::noise::NoiseCache;
    use super::super::{Builder, Country, Layers, List, MAX_BLEND, MAX_FADE, SQUARE, Start};
    use super::*;

    fn test_maps() -> Vec<Map> {
        let countries: Vec<Country> = (0..8_i64)
            .map(|i| Country {
                home: [i * 35, (7 - i) * 33],
                base: -120 + i * 45,
                octaves: [if i == 0 { 0 } else { 40 + i * 9 }, 20 + i * 5, 10 + i * 3, i],
                push: if i == 1 { 0 } else { 30 + i * 12 },
                settled: 20 + i * 25,
                layers: Layers { surface: 1, subsoil: 2 },
                place_layers: Layers { surface: 1, subsoil: 2 },
                odds: Vec::new(),
                lone: Vec::new(),
            })
            .collect();
        let empty_buildings = std::sync::Arc::new(crate::world::buildings::CompiledLibrary::default());
        vec![
            Map {
                countries: countries.clone(),
                blend: MAX_BLEND,
                fray: 0,
                start: Some(Start { country: 0, calm: 1024, fade: MAX_FADE }),
                places: None,
                roads: Vec::new(),
                way: None,
                lone: None,
                buildings: empty_buildings.clone(),
                solid_blocks: [0; 4],
                walk_limit: None,
            },
            Map {
                countries: countries[..1].to_vec(),
                blend: 1,
                fray: 0,
                start: None,
                places: None,
                roads: Vec::new(),
                way: None,
                lone: None,
                buildings: empty_buildings.clone(),
                solid_blocks: [0; 4],
                walk_limit: None,
            },
            Map {
                countries,
                blend: 12,
                fray: 0,
                start: Some(Start { country: 2, calm: 0, fade: 4096 }),
                places: None,
                roads: Vec::new(),
                way: None,
                lone: None,
                buildings: empty_buildings,
                solid_blocks: [0; 4],
                walk_limit: None,
            },
        ]
    }

    #[test]
    fn fast_land_matches_plain() {
        const WORLD_END: i64 = 1 << 30;
        let maps = test_maps();
        let mut cache = NoiseCache::new();

        // Edge coordinates: origin, start fade edges, both signs, world's end, i32::MIN cell edge,
        // node-aligned and unaligned, plus sequential cell neighbours and distant evictions.
        let mut spots: Vec<[i64; 2]> = vec![
            [0, 0],
            [1, -1],
            [-1, 1],
            [1023, 0],
            [1024, 0],
            [1025, 0],
            [4095, 0],
            [4096, 0],
            [-4096, 4095],
            [MAX_FADE - 1, 0],
            [MAX_FADE, 0],
            [0, -MAX_FADE + 1],
            [MAX_FADE - 1, MAX_FADE - 1],
            [WORLD_END, -WORLD_END],
            [-WORLD_END, WORLD_END],
            [-WORLD_END, -WORLD_END],
            [WORLD_END, WORLD_END],
            [i64::from(i32::MIN) << 3, -8],
            [(i64::from(i32::MIN) << 3) + 3, 5],
        ];
        // Cluster of close points to exercise cache hits + 8x8 evictions, plus wide drawn points.
        for dx in -4..=4_i64 {
            for dz in -4..=4_i64 {
                spots.push([200_000 + dx * 64, -150_000 + dz * 64]);
                spots.push([200_000 + dx * 8, -150_000 + dz * 8]);
                spots.push([200_000 + dx * 8 + 3, -150_000 + dz * 8 + 5]);
            }
        }
        for i in 0..1_000_i64 {
            let h = noise::draw(42, 99, [i, -i]);
            let x = i64::from(h as i32).clamp(-WORLD_END, WORLD_END);
            let z = i64::from((h >> 32) as i32).clamp(-WORLD_END, WORLD_END);
            spots.push([x, z]);
            spots.push([x & !7, z & !7]);
        }

        for map in &maps {
            for &seed in &[0u64, 5, 0xdead_beef_cafe_1234] {
                for &[x, z] in &spots {
                    let want_climate = map.climate_plain(seed, x, z);
                    let want_mix = map.country_plain(seed, x, z);
                    let want_land = map.land_plain(seed, x, z);
                    let want_small = Map::small_plain(&want_mix, seed, x, z);

                    // Uncached path.
                    assert_eq!(map.climate(seed, x, z), want_climate);
                    assert_eq!(map.country(seed, x, z), want_mix);
                    assert_eq!(map.land(seed, x, z), want_land);
                    assert_eq!(
                        Map::small_with(&mut Uncached, want_mix.octaves[3], want_mix.push, seed, x, z),
                        want_small
                    );

                    // Cached path (including cross-seed invalidation and eviction).
                    assert_eq!(map.climate_with(&mut cache, seed, x, z), want_climate);
                    assert_eq!(map.country_with(&mut cache, seed, x, z), want_mix);
                    assert_eq!(map.nearest_country_with(&mut cache, seed, x, z), want_mix.nearest);
                    let pm = map.place_mix_with(&mut cache, seed, x, z);
                    assert_eq!(
                        (pm.base, pm.octaves, pm.settled, pm.nearest),
                        (
                            want_mix.base,
                            [want_mix.octaves[0], want_mix.octaves[1], want_mix.octaves[2]],
                            want_mix.settled,
                            want_mix.nearest,
                        )
                    );
                    let fm = map.foot_mix_with(&mut cache, seed, x, z);
                    assert_eq!((fm.base, fm.octaves, fm.push), (want_mix.base, want_mix.octaves, want_mix.push));
                    assert_eq!(map.land_with(&mut cache, seed, x, z), want_land);
                    assert_eq!(Map::small_with(&mut cache, fm.octaves[3], fm.push, seed, x, z), want_small);
                }
            }
        }

        // Value noise shifts and district cache.
        for &[x, z] in spots.iter().take(64) {
            for shift in [3u32, 6, 8, 10, 11, 12, 13] {
                assert_eq!(noise::value(5, 110, x, z, shift), noise::value_plain(5, 110, x, z, shift));
            }
            assert_eq!(cache.district(5, x, z), noise::value_plain(5, noise::DISTRICT, x, z, 13));
        }

        // `foot_with` vs `foot_plain` on a real square with places, open roads and a bored tunnel.
        let case = &CASES[2];
        let map = case.content.map();
        let (mut builder, mut list) = (Builder::new(), List::new());
        builder.build(&map, case.seed, case.square, &mut list);
        let corner = case.square.map(|n| n * SQUARE);
        let (places, roads) = (&list.places[..list.place_count], &list.roads[..list.road_count]);
        assert!(roads.iter().any(|r| r.bored > 0), "case should exercise a tunnel bore");
        cache.reset_seed(case.seed);
        for gx in (0..=SQUARE).step_by(32) {
            for gz in (0..=SQUARE).step_by(32) {
                let world = [corner[0] + gx, corner[1] + gz];
                let spot = [gx * Q, gz * Q];
                let want = foot_plain(&map, case.seed, world, spot, places.iter(), roads);
                assert_eq!(foot_with(&mut cache, &map, case.seed, world, spot, places.iter(), roads), want);
                assert_eq!(foot_with(&mut Uncached, &map, case.seed, world, spot, places.iter(), roads), want);
            }
        }
    }
}
