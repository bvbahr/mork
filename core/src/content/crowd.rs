//! The client's own crowd framed by distance, which a bench of a crowd around the player states: shares of the
//! crowd in each band between the distances the actor levels and pose rate change at, so that moving a level
//! moves the framing.

use serde::Deserialize;

use super::{ActorLodLevel, ActorPoseRate, MAX_ACTOR_LOD_LEVELS, between};

/// The most bands a crowd is framed in: one past each level's start and the far pose's, and one before them all.
pub const MAX_CROWD_BANDS: usize = MAX_ACTOR_LOD_LEVELS + 2;

/// Metres an actor of the crowd may come to stand from where it was placed, its walk's circle and the eye's height
/// above the crowd included: a band is left this much short at each end, so that no actor crosses into the next.
pub const CROWD_WALK_REACH_M: f32 = 2.5;

/// `world.crowd_bands`, as client.json states it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CrowdBandsContent {
    /// The share of the crowd in each band, nearest first, adding up to 100. Empty stands the crowd on its grid.
    pub percent: Vec<u32>,
    /// Metres from where the crowd is stood to the nearest band's start.
    pub nearest_m: u32,
    /// Metres the farthest band reaches past the last distance.
    pub depth_m: u32,
    /// The share of each band standing in front, toward +z, within `front_degrees`; the rest stand behind. A walker
    /// stands where its circle's centre is, and strays from it by the circle's radius, under `CROWD_WALK_REACH_M`,
    /// which keeps it in its band but may take it out of its arc.
    pub front_percent: u32,
    /// The width of the arc in front.
    pub front_degrees: u32,
}

/// A crowd's framing, resolved against the client's levels and far pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrowdFraming {
    /// The metres the bands run between: band `i` from `edges_m[i]` to `edges_m[i + 1]`.
    edges_m: [u32; MAX_CROWD_BANDS + 1],
    percent: [u32; MAX_CROWD_BANDS],
    bands: usize,
    pub front_percent: u32,
    pub front_degrees: u32,
}

/// One band of a framing: where its actors stand, and how many of the crowd it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrowdBand {
    pub from_m: u32,
    pub to_m: u32,
    pub count: u32,
}

impl CrowdBandsContent {
    /// The framing over the distances `lods` and `pose` change at, or `None` for an empty `percent`.
    pub fn framing(&self, lods: &[ActorLodLevel], pose: ActorPoseRate) -> Result<Option<CrowdFraming>, String> {
        if self.percent.is_empty() {
            return Ok(None);
        }
        between("world.crowd_bands.front_percent", self.front_percent, 0, 100)?;
        between("world.crowd_bands.front_degrees", self.front_degrees, 1, 180)?;
        let far = (pose.every > 1).then_some(pose.far_from_m);
        let mut distances: Vec<u32> = lods.iter().map(|level| level.from_m).chain(far).collect();
        distances.sort_unstable();
        distances.dedup();
        let bands = distances.len() + 1;
        if self.percent.len() != bands {
            return Err(format!(
                "world.crowd_bands.percent has {} shares, but the levels and far pose change at {distances:?} m, which \
                 makes {bands} bands",
                self.percent.len()
            ));
        }
        for &share in &self.percent {
            between("a share of world.crowd_bands.percent", share, 0, 100)?;
        }
        let total: u32 = self.percent.iter().sum();
        if total != 100 {
            return Err(format!("world.crowd_bands.percent adds up to {total}, not 100"));
        }
        let mut framing = CrowdFraming {
            edges_m: [0; MAX_CROWD_BANDS + 1],
            percent: [0; MAX_CROWD_BANDS],
            bands,
            front_percent: self.front_percent,
            front_degrees: self.front_degrees,
        };
        framing.percent[..bands].copy_from_slice(&self.percent);
        framing.edges_m[0] = self.nearest_m;
        framing.edges_m[1..bands].copy_from_slice(&distances);
        framing.edges_m[bands] = distances.last().copied().unwrap_or(0).saturating_add(self.depth_m);
        for band in framing.edges_m[..=bands].windows(2) {
            #[allow(clippy::cast_precision_loss)] // metres of a crowd
            let width = band[1].saturating_sub(band[0]) as f32;
            if width < 2.0 * CROWD_WALK_REACH_M {
                return Err(format!(
                    "world.crowd_bands makes a band from {} to {} m, narrower than the {} m its actors need",
                    band[0],
                    band[1],
                    2.0 * CROWD_WALK_REACH_M
                ));
            }
        }
        Ok(Some(framing))
    }
}

impl CrowdFraming {
    /// The bands of a crowd of `count`, nearest first, each share rounded down of the shares so far, so that the
    /// counts add up to `count`.
    pub fn bands(&self, count: u32) -> impl Iterator<Item = CrowdBand> {
        let framing = *self;
        let mut percent = 0;
        let mut before = 0;
        (0..framing.bands).map(move |at| {
            percent += framing.percent[at];
            #[allow(clippy::cast_possible_truncation)] // at most `count`, the shares adding up to 100
            let upto = (u64::from(count) * u64::from(percent) / 100) as u32;
            let band = CrowdBand { from_m: framing.edges_m[at], to_m: framing.edges_m[at + 1], count: upto - before };
            before = upto;
            band
        })
    }

    /// Metres from where the crowd is stood to the far end of the farthest band.
    pub fn reach_m(&self) -> u32 {
        self.edges_m[self.bands]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lod(from_m: u32) -> ActorLodLevel {
        ActorLodLevel { from_m, keeps: 0.5 }
    }

    fn stated(percent: &[u32]) -> CrowdBandsContent {
        CrowdBandsContent { percent: percent.to_vec(), nearest_m: 2, depth_m: 15, front_percent: 80, front_degrees: 90 }
    }

    const POSE: ActorPoseRate = ActorPoseRate { far_from_m: 35, every: 2 };

    #[test]
    fn a_framing_s_bands_run_between_the_distances_the_levels_and_far_pose_change_at() {
        let bands = |lods: &[ActorLodLevel], pose, percent: &[u32]| {
            let framing = stated(percent).framing(lods, pose).expect("in bounds").expect("framed");
            framing.bands(255).map(|band| (band.from_m, band.to_m, band.count)).collect::<Vec<_>>()
        };
        assert_eq!(bands(&[lod(20), lod(35)], POSE, &[50, 30, 20]), [(2, 20, 127), (20, 35, 77), (35, 50, 51)]);
        assert_eq!(bands(&[lod(25)], POSE, &[50, 30, 20]), [(2, 25, 127), (25, 35, 77), (35, 50, 51)]);
        assert_eq!(
            bands(&[lod(20)], ActorPoseRate { far_from_m: 35, every: 1 }, &[60, 40]),
            [(2, 20, 153), (20, 35, 102)],
            "a pose every pump changes nothing at its distance"
        );
        assert_eq!(stated(&[]).framing(&[lod(20)], POSE), Ok(None), "no shares, the grid");
    }

    #[test]
    fn a_framing_that_does_not_fit_the_distances_is_refused() {
        let lods = [lod(20), lod(35)];
        let refused = |stated: CrowdBandsContent| stated.framing(&lods, POSE).expect_err("refused");
        assert!(refused(stated(&[50, 50])).contains("makes 3 bands"));
        assert!(refused(stated(&[50, 30, 30])).contains("adds up to 110, not 100"));
        assert!(refused(CrowdBandsContent { nearest_m: 18, ..stated(&[50, 30, 20]) }).contains("narrower"));
        assert!(refused(CrowdBandsContent { depth_m: 4, ..stated(&[50, 30, 20]) }).contains("narrower"));
        assert!(refused(CrowdBandsContent { front_percent: 101, ..stated(&[50, 30, 20]) }).contains("front_percent"));
        assert!(refused(CrowdBandsContent { front_degrees: 181, ..stated(&[50, 30, 20]) }).contains("front_degrees"));
    }
}
