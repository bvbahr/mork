use std::collections::BTreeMap;

use serde::Deserialize;

use super::{
    ActorsContent, BlocksContent, Content, CrowdBandsContent, ExtentContent, KEPT_RING_METRES, KEY_NAMES, LocalFile,
    MAX_INPUT_LEAD_TICKS, MAX_KIT_SLOTS, MAX_THREADS, MIN_RENDERED_VIEW_METRES, MORK_MAX_ACTOR_KINDS, MorkHeldKey,
    SharedContent, at_least, between, columns_lighting, held_key, key_code, reach_chunks, validate_entry_key, within,
};
use crate::build::may_place;
use crate::movement::MorkMovementMode;
use crate::replica::MORK_COARSE_LEVELS;
use crate::replica::{MorkViewDistance, MorkViewDistanceMetres};
use crate::session::{CONE_SLOT_RESERVE, MAX_MESH_PAGES, MorkSessionSpec};
use crate::world::ChunkPos;
use crate::world::block::MorkBlockId;
use crate::world::mesh::COARSE_LEVELS;

/// The core's workers: past this a single queue stops serving them better (B-JYU2O6CFKXEM5CLF).
pub const MAX_WORKER_THREADS: u32 = 8;

/// The largest window edge, in pixels, that a graphics API takes.
pub const MAX_WINDOW_EDGE: u32 = 16384;

/// The most slots a session block holds, resident and spare together: the engine's bound on the view
/// distance content may ask for, not the view distance a machine holds. The frame is budgeted at
/// 128 m by 48 m each way (D-CBCY4M2MH23FPM7A); a stronger machine sees farther, as far as the view
/// trial measures it can (slice/limits), up to 256 m by 48 m, 58357 chunks with the ring a session
/// keeps around them. A session block is sized from its content's view distance, not from this, so
/// the bound costs nothing until content asks for it, and the workers' queues are sized apart from
/// it (`workers::MAX_QUEUED_TASKS`).
pub const MAX_SLOTS: u32 = 1 << 16;

/// What the blocks a client lends the core may add up to: the larger of a floor and a share of the
/// machine's memory (D-CBCY4M2MH23FPM7A).
#[repr(C)]
#[derive(Clone, Copy, Debug, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MorkMemoryBudget {
    pub floor_mib: u32,
    pub system_share: f32,
}

/// The fewest entries the content cache keeps: room for the client's own content and those of a few
/// servers.
pub const MIN_CONTENT_CACHE_ENTRIES: u32 = 4;

/// The most entries the content cache keeps: a bound of the mechanism, which a pruning scan holds in
/// its heap (`content::cache`), each entry at most `MAX_SHARED_CONTENT_BYTES` on disk.
pub const MAX_CONTENT_CACHE_ENTRIES: u32 = 4096;

/// The most actors a client draws at once. The actor budget is set for a horde of 300
/// (D-CBCY4M2MH23FPM7A); this leaves content room to try far past it.
pub const MAX_DRAWN_ACTORS: u32 = 4096;

/// The most builds the client keeps an account of at once, sent and not yet settled: a bound of the
/// predictor's table, which a replay asks at every voxel it reads, so that it stays small
/// (`predict::builds`). Content says how many its client keeps, at most this.
pub const MAX_PREDICTED_BUILDS: u32 = 64;

/// The window the client opens, in pixels. The world renders at a resolution of its own; this is
/// the surface the UI draws on at native size.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WindowContent {
    pub width: u32,
    pub height: u32,
}

/// What a visit to a server is made of, until there is a game to play.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct VisitContent {
    /// Server ticks a visit listens to before it leaves.
    pub ticks: u32,
    /// How long a visit may wait, beyond the time its ticks take to come, before it is given up as
    /// hung: a visit asked for more ticks is not more likely to hang. A client opened to play, once
    /// joined, waits this long for each chunk taken in, not for the whole view (`client/src/visit.c`).
    pub timeout_ms: u32,
    /// The chunk a visit looks from, in chunk coordinates, until its camera is elsewhere.
    pub centre: [i32; 3],
}

/// The most view distances content may offer: a bound of the mechanism, so that what holds them is of one size.
pub const MORK_MAX_VIEW_OFFERS: usize = 8;

/// The most coarse options content may offer, bounded as the view distances are.
pub const MORK_MAX_COARSE_OPTIONS: usize = 4;

/// Where each step of coarser terrain begins, nearest first, as shares of the view distance on the ground.
pub type CoarseShares = [f64; MORK_COARSE_LEVELS];

/// The most options content may offer for where the fog begins, bounded as the view distances are.
pub const MORK_MAX_FOG_OPTIONS: usize = 4;

/// The view distances a player may have: how far the client sees (D-CBCY4M2MH23FPM7A), a box of whole chunks around
/// the chunk it looks from, and where in it terrain is meshed coarser. Everything the session holds of the world is
/// sized from the one in use.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ViewDistanceContent {
    /// The view distances offered, each farther than the one before.
    pub offers: Vec<ExtentContent>,
    /// The offer a player who has chosen none has.
    pub default: ExtentContent,
    /// The coarse options offered: how much of a view distance at full detail the GPU draws within its budget is for
    /// each player to trade. Each starts its steps farther out than the one before, so that the last is the finest,
    /// which a session is sized for: a change between options then needs no new session.
    pub coarse: Vec<CoarseShares>,
    /// The option a player who has chosen none has.
    pub default_coarse: CoarseShares,
    /// Where the fog may begin, each a share in [0, 1) of the view distance in use on the ground, at which it hides
    /// everything, so that it shortens and lengthens with what is seen; each farther out than the one before.
    pub fog_starts: Vec<f32>,
    /// The option a player who has chosen none has.
    pub default_fog_start: f32,
}

impl ViewDistanceContent {
    /// The one view distance `view`, its coarse steps beginning at `coarse_beyond_m` metres and its fog at the share
    /// `fog_start`.
    pub fn held(view: ExtentContent, coarse_beyond_m: [u32; COARSE_LEVELS], fog_start: f32) -> Self {
        let shares = coarse_beyond_m.map(|metres| f64::from(metres) / f64::from(view.horizontal_m));
        Self {
            offers: vec![view],
            default: view,
            coarse: vec![shares],
            default_coarse: shares,
            fog_starts: vec![fog_start],
            default_fog_start: fog_start,
        }
    }

    /// `view` with its coarse steps where `shares` of its distance on the ground put them, in whole metres, rounded
    /// up.
    pub fn at(view: ExtentContent, shares: CoarseShares) -> MorkViewDistanceMetres {
        // A share that states metres of its view distance comes back to them though its quotient is not exact.
        const QUOTIENT_ERROR_METRES: f64 = 1e-6;
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a float cast saturates")]
        let coarse_beyond =
            shares.map(|share| (share * f64::from(view.horizontal_m) - QUOTIENT_ERROR_METRES).ceil() as u32);
        MorkViewDistanceMetres { horizontal: view.horizontal_m, vertical: view.vertical_m, coarse_beyond }
    }

    /// The view distance of a player who has chosen none.
    pub fn default_view(&self) -> MorkViewDistanceMetres {
        Self::at(self.default, self.default_coarse)
    }

    /// The lists are few and ordered, the defaults are among them, and every share is one.
    fn validate(&self) -> Result<(), String> {
        between("the view distances of offers", self.offers.len(), 1, MORK_MAX_VIEW_OFFERS)?;
        between("the options of coarse", self.coarse.len(), 1, MORK_MAX_COARSE_OPTIONS)?;
        between("the options of fog_starts", self.fog_starts.len(), 1, MORK_MAX_FOG_OPTIONS)?;
        for (at, view) in self.offers.iter().enumerate() {
            view.validate().map_err(|why| format!("offers[{at}].{why}"))?;
            at_least("offers[].horizontal_m", view.horizontal_m, MIN_RENDERED_VIEW_METRES)?;
        }
        if let Some(at) = self
            .offers
            .windows(2)
            .position(|pair| pair[1].horizontal_m <= pair[0].horizontal_m || pair[1].vertical_m < pair[0].vertical_m)
        {
            return Err(format!(
                "offers[{}] does not grow: each view distance reaches farther on the ground than the one before, and no \
                 less far up and down",
                at + 1
            ));
        }
        for (at, shares) in self.coarse.iter().enumerate() {
            if !shares.iter().all(|share| share.is_finite() && *share >= 0.0) || !shares.is_sorted() {
                return Err(format!(
                    "coarse[{at}] {shares:?} is not shares of 0 or more that grow: each step coarser starts farther out"
                ));
            }
        }
        let farther_out = |before: CoarseShares, shares: CoarseShares| {
            let steps = || before.into_iter().zip(shares);
            steps().all(|(before, share)| share >= before) && steps().any(|(before, share)| share > before)
        };
        if let Some(at) = self.coarse.windows(2).position(|pair| !farther_out(pair[0], pair[1])) {
            return Err(format!(
                "coarse[{}] does not start farther out than the option before, so the last would not be the finest",
                at + 1
            ));
        }
        if let Some(at) = self.fog_starts.iter().position(|start| !(0.0..1.0).contains(start)) {
            return Err(format!(
                "fog_starts[{at}] {} is a share outside [0, 1): the fog divides by the span between its start and its \
                 end, the view distance in use",
                self.fog_starts[at]
            ));
        }
        if let Some(at) = self.fog_starts.windows(2).position(|pair| pair[1] <= pair[0]) {
            return Err(format!("fog_starts[{}] does not start farther out than the option before", at + 1));
        }
        if !self.offers.contains(&self.default) {
            let ExtentContent { horizontal_m, vertical_m } = self.default;
            return Err(format!("default, {horizontal_m} m by {vertical_m} m, is not one of offers"));
        }
        if !self.coarse.contains(&self.default_coarse) {
            return Err(format!("default_coarse {:?} is not one of coarse", self.default_coarse));
        }
        if !self.fog_starts.contains(&self.default_fog_start) {
            return Err(format!("default_fog_start {} is not one of fog_starts", self.default_fog_start));
        }
        Ok(())
    }
}

impl MorkViewDistanceMetres {
    /// The view distance in chunks, as the core follows it.
    pub fn in_chunks(&self) -> MorkViewDistance {
        MorkViewDistance {
            horizontal: reach_chunks(self.horizontal),
            vertical: reach_chunks(self.vertical),
            coarse_beyond: self.coarse_beyond.map(reach_chunks),
        }
    }

    /// The chunks of the view distance and the ring kept around it, which are all a session holds: the server follows
    /// no more for a client (`ServerWorldContent::max_subscriptions`).
    pub fn resident_chunks(&self) -> u32 {
        ExtentContent { horizontal_m: self.horizontal, vertical_m: self.vertical }.followed_chunks()
    }

    /// The chunk columns whose tops the client keeps, where sky light starts: every column of the
    /// chunks it keeps and the ring around them, which the outermost are lit from.
    pub fn columns(&self) -> u32 {
        columns_lighting(self.horizontal.saturating_add(KEPT_RING_METRES))
    }

    /// Whether every chunk of the view distance lies inside the world when it is looked at from
    /// `centre`: whether its two far corners do.
    fn in_world_from(&self, centre: [i32; 3]) -> bool {
        let chunks = self.in_chunks();
        let reach = [chunks.horizontal, chunks.vertical, chunks.horizontal];
        let corner = |sign: i64| {
            let at = |axis: usize| i32::try_from(i64::from(centre[axis]) + sign * i64::from(reach[axis])).ok();
            matches!((at(0), at(1), at(2)), (Some(x), Some(y), Some(z)) if ChunkPos::new(x, y, z).in_world())
        };
        corner(-1) && corner(1)
    }
}

/// The most levels an actor's mesh is derived at beside the full one (`ClientWorldContent::actor_lod`).
pub const MAX_ACTOR_LOD_LEVELS: usize = 3;

/// One level of an actor's mesh derived beside the full one (D-R37EWRSJYI4E3JIJ).
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ActorLodLevel {
    /// The distance, in metres, from which an actor is drawn at this level.
    pub from_m: u32,
    /// The share of the full mesh's triangles this level keeps, above 0 and below 1.
    pub keeps: f64,
}

/// The most pumps apart a far actor's poses may be (`ActorPoseRate::every`).
pub const MAX_ACTOR_POSE_EVERY: u32 = 16;

/// How often an actor is posed, by its distance from the camera: one beyond `far_from_m` is posed once in `every`
/// pumps, staggered by a stable phase assigned on entering the far population, and drawn as last posed between.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActorPoseRate {
    /// The distance, in metres, from which an actor is posed less often.
    pub far_from_m: u32,
    /// How many pumps pass between a far actor's poses, from 1 (posed every pump) to `MAX_ACTOR_POSE_EVERY`.
    pub every: u32,
}

/// A view distance's metres on the ground and up and down, as it crosses the C API (`ExtentContent`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MorkExtent {
    pub horizontal_m: u32,
    pub vertical_m: u32,
}

/// What content offers a player of their view (`ViewDistanceContent`), in a size of its own, for a holder that plans
/// sessions and keeps a choice without allocating. Each list is in content's order, its first `_count` entries.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MorkViewOffers {
    pub distances: [MorkExtent; MORK_MAX_VIEW_OFFERS],
    pub coarse: [[f64; MORK_COARSE_LEVELS]; MORK_MAX_COARSE_OPTIONS],
    pub fog_starts: [f32; MORK_MAX_FOG_OPTIONS],
    pub distance_count: u32,
    pub coarse_count: u32,
    pub fog_count: u32,
    /// The place in each list of the offer a player who has chosen none has.
    pub default_distance: u32,
    pub default_coarse: u32,
    pub default_fog: u32,
}

impl MorkViewOffers {
    /// What `content`, which has passed the load, offers.
    #[expect(clippy::float_cmp, reason = "the load holds each default to one of its list's own values")]
    pub fn of(content: &ViewDistanceContent) -> Self {
        let place = |found: Option<usize>| {
            u32::try_from(found.expect("validated as one of its list")).expect("a list of a few")
        };
        let mut offers = Self {
            distances: [MorkExtent::default(); MORK_MAX_VIEW_OFFERS],
            coarse: [[0.0; MORK_COARSE_LEVELS]; MORK_MAX_COARSE_OPTIONS],
            fog_starts: [0.0; MORK_MAX_FOG_OPTIONS],
            distance_count: u32::try_from(content.offers.len()).expect("a list of a few"),
            coarse_count: u32::try_from(content.coarse.len()).expect("a list of a few"),
            fog_count: u32::try_from(content.fog_starts.len()).expect("a list of a few"),
            default_distance: place(content.offers.iter().position(|offer| *offer == content.default)),
            default_coarse: place(content.coarse.iter().position(|shares| *shares == content.default_coarse)),
            default_fog: place(content.fog_starts.iter().position(|start| *start == content.default_fog_start)),
        };
        for (to, from) in offers.distances.iter_mut().zip(&content.offers) {
            *to = MorkExtent { horizontal_m: from.horizontal_m, vertical_m: from.vertical_m };
        }
        offers.coarse[..content.coarse.len()].copy_from_slice(&content.coarse);
        offers.fog_starts[..content.fog_starts.len()].copy_from_slice(&content.fog_starts);
        offers
    }

    /// What these offer, as content states it: for counts and default places that `validate` has found in bounds.
    fn stated(&self) -> ViewDistanceContent {
        let distances: Vec<_> = self.distances().collect();
        ViewDistanceContent {
            default: distances[self.default_distance as usize],
            offers: distances,
            coarse: self.coarse().to_vec(),
            default_coarse: self.coarse()[self.default_coarse as usize],
            fog_starts: self.fog_starts().to_vec(),
            default_fog_start: self.fog_starts()[self.default_fog as usize],
        }
    }

    /// Fails with the reason when these, handed back by a caller, are not offers content could state: held to the
    /// load's own checks.
    pub fn validate(&self) -> Result<(), String> {
        let count = |name: &str, count: u32, most: usize| {
            between(name, count, 1, u32::try_from(most).expect("a list of a few"))
        };
        count("distance_count", self.distance_count, MORK_MAX_VIEW_OFFERS)?;
        count("coarse_count", self.coarse_count, MORK_MAX_COARSE_OPTIONS)?;
        count("fog_count", self.fog_count, MORK_MAX_FOG_OPTIONS)?;
        between("default_distance", self.default_distance, 0, self.distance_count - 1)?;
        between("default_coarse", self.default_coarse, 0, self.coarse_count - 1)?;
        between("default_fog", self.default_fog, 0, self.fog_count - 1)?;
        self.stated().validate()
    }

    /// The view distances offered, nearest first.
    pub fn distances(&self) -> impl DoubleEndedIterator<Item = ExtentContent> + ExactSizeIterator + '_ {
        self.distances[..self.distance_count as usize]
            .iter()
            .map(|&MorkExtent { horizontal_m, vertical_m }| ExtentContent { horizontal_m, vertical_m })
    }

    /// The coarse options offered, the finest last.
    pub fn coarse(&self) -> &[CoarseShares] {
        &self.coarse[..self.coarse_count as usize]
    }

    /// Where the fog may begin, nearest first.
    pub fn fog_starts(&self) -> &[f32] {
        &self.fog_starts[..self.fog_count as usize]
    }

    /// The option a session is sized for, so that every other fits its block.
    pub fn finest_coarse(&self) -> CoarseShares {
        *self.coarse().last().expect("validated as at least one")
    }
}

/// What the client lends a session apart from the view distance.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkSessionTuning {
    /// `ClientWorldContent`'s fields of the same names.
    pub spare_slots: u32,
    pub actors: u32,
    pub remote_actors: u32,
    pub predicted_builds: u32,
    pub predicted_slots: u32,
    pub mesh_pages_per_column: [u32; crate::replica::MORK_MESH_LEVELS],
}

/// What the client holds of the world: its session block is sized from these and the server's
/// announcement.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ClientWorldContent {
    pub view_distance: ViewDistanceContent,
    /// The levels each actor kind's mesh is derived at when its content loads, nearest first, beside the full mesh
    /// that is drawn up to the first level's distance. Each starts farther out and keeps fewer triangles than the one
    /// before. Levels are the client's own tuning: they reach no sim, wire or content digest.
    pub actor_lod: Vec<ActorLodLevel>,
    /// How much less often the actors far from the camera are posed. The client's own tuning, as the levels are.
    pub actor_pose: ActorPoseRate,
    /// The most vertices a kind's own mesh may have for its actors to be drawn depth first where they are drawn by
    /// that mesh, the light laid on what is seen of them alone (`MorkActorMesh::depth_first`); 0 draws none so. The
    /// client's own tuning, as the levels are.
    pub actor_depth_first_vertices: u32,
    /// Slots beyond the view distance's chunks, in which a chunk's next version is built while its
    /// current one is still in use.
    pub spare_slots: u32,
    /// How many actors of the client's own crowd it draws, which a bench or trial stands and play does not; the table
    /// that draws them is part of the session block.
    pub actors: u32,
    /// The kind every one of `actors` is, keyed as in `actors.json`; null mixes the kinds. A
    /// scenario that shows one kind names it.
    pub actor_kind: Option<String>,
    /// How many of `actors` are of each kind, keyed as in `actors.json`, when the crowd's mix is stated by kind
    /// rather than drawn: the counts then add up to `actors`, and no `actor_kind` is named. Empty for a crowd of one
    /// kind or a uniform mix.
    pub actor_counts: BTreeMap<String, u32>,
    /// Where `actors` stand by distance, for a bench of a crowd around the player, instead of the grid. The client's
    /// own tuning, as the levels are.
    pub crowd_bands: CrowdBandsContent,
    /// The most of the server's actors the client draws, the player's own among them, beside `actors`: 0 draws none.
    /// The table holds as many as the server announces slots for, up to this, and a server announcing more is declined
    /// before the session, so the client never knows an actor it leaves undrawn (the declines' `too_many_actors`).
    pub remote_actors: u32,
    /// How the players' actors follow the server, the client's own too unless it is seen from its eyes,
    /// and how its own, seen from them, rises up a step.
    pub remote_easing: MorkRemoteEasing,
    /// Pages of quads (`session::PAGE_QUADS` a page) the meshes of one chunk column of the view
    /// distance fill at each level of detail, voxel by voxel first: measured on the base world,
    /// with room to spare, since what a mesh takes is known only once it is built
    /// (D-VJ4AJBXXRDPTBKNA).
    pub mesh_pages_per_column: [u32; COARSE_LEVELS + 1],
    /// How many of the player's own builds the client keeps an account of at once, sent and not yet
    /// settled by the server, to show them at once and take them back if the server says otherwise;
    /// 0 predicts none. A build sent past it is shown when the server's edit comes back.
    pub predicted_builds: u32,
    /// Shown slots in the session block for drawing chunks with predicted builds; 0 sends every
    /// build unpredicted for want of a slot.
    pub predicted_slots: u32,
}

impl ClientWorldContent {
    /// What the client lends a session whatever the view distance.
    pub fn tuning(&self) -> MorkSessionTuning {
        MorkSessionTuning {
            spare_slots: self.spare_slots,
            actors: self.actors,
            remote_actors: self.remote_actors,
            predicted_builds: self.predicted_builds,
            predicted_slots: self.predicted_slots,
            mesh_pages_per_column: self.mesh_pages_per_column,
        }
    }

    /// What the client asks of a session of `view`.
    pub fn session(&self, view: &MorkViewDistanceMetres) -> MorkSessionSpec {
        self.tuning().session(view)
    }

    /// Every offered view distance, at the finest coarse option, is one a session can hold, so that a plan which
    /// only ever shortens one stays within the core's bounds, and none is left out without a word.
    fn validate_offers(&self, centre: [i32; 3]) -> Result<(), String> {
        let views = &self.view_distance;
        views.validate().map_err(|why| format!("world.view_distance.{why}"))?;
        for pages in self.mesh_pages_per_column {
            within("world.mesh_pages_per_column", pages, MAX_MESH_PAGES)?;
        }
        if !self.mesh_pages_per_column.is_sorted_by(|finer, coarser| finer >= coarser) {
            return Err(format!(
                "world.mesh_pages_per_column {:?} grows: a coarser level meshes the same column from fewer voxels",
                self.mesh_pages_per_column
            ));
        }
        for (&offer, at) in views.offers.iter().zip(0..) {
            let finest = *views.coarse.last().expect("validated as at least one");
            let view = ViewDistanceContent::at(offer, finest);
            self.validate_view(&view, centre).map_err(|why| format!("world.view_distance.offers[{at}]: {why}"))?;
        }
        Ok(())
    }

    /// A session of `view` stays within the core's bounds and, looked at from `centre`, inside the world.
    fn validate_view(&self, view: &MorkViewDistanceMetres, centre: [i32; 3]) -> Result<(), String> {
        let resident = view.resident_chunks();
        within(
            "the view distance's chunks and the ring kept around them",
            resident,
            MAX_SLOTS - CONE_SLOT_RESERVE - 1,
        )?;
        within("world.spare_slots", self.spare_slots, MAX_SLOTS - CONE_SLOT_RESERVE - resident)?;
        between(
            "world.predicted_slots",
            self.predicted_slots,
            0,
            MAX_SLOTS - CONE_SLOT_RESERVE - resident - self.spare_slots,
        )?;
        within("the columns the view distance is lit from", view.columns(), MAX_SLOTS)?;
        within("the view distance's mesh pages", self.tuning().mesh_pages(view), MAX_MESH_PAGES)?;
        if !view.in_world_from(centre) {
            return Err(format!(
                "the view distance of {} m by {} m around visit.centre {centre:?} reaches out of the world",
                view.horizontal, view.vertical
            ));
        }
        Ok(())
    }

    /// The levels are few, start farther out each, and keep a share of the triangles that falls.
    fn validate_actor_lod(&self) -> Result<(), String> {
        between("the levels of world.actor_lod", self.actor_lod.len(), 0, MAX_ACTOR_LOD_LEVELS)?;
        let mut before = ActorLodLevel { from_m: 0, keeps: 1.0 };
        for (at, level) in self.actor_lod.iter().enumerate() {
            if !(level.keeps > 0.0 && level.keeps < 1.0) {
                return Err(format!("world.actor_lod[{at}].keeps {} is not above 0 and below 1", level.keeps));
            }
            if level.from_m <= before.from_m {
                return Err(format!(
                    "world.actor_lod[{at}].from_m {} does not grow: each level starts farther out than the last",
                    level.from_m
                ));
            }
            if level.keeps >= before.keeps {
                return Err(format!(
                    "world.actor_lod[{at}].keeps {} does not fall: each level keeps fewer triangles than the last",
                    level.keeps
                ));
            }
            before = *level;
        }
        Ok(())
    }

    /// The far distance is past the camera, and the poses are no further apart than a held pose may look right.
    fn validate_actor_pose(&self) -> Result<(), String> {
        let ActorPoseRate { far_from_m, every } = self.actor_pose;
        at_least("world.actor_pose.far_from_m", far_from_m, 1)?;
        between("world.actor_pose.every", every, 1, MAX_ACTOR_POSE_EVERY)
    }

    /// The counts by kind add up to the crowd, and name no kind beside them.
    fn validate_actor_counts(&self) -> Result<(), String> {
        if self.actor_counts.is_empty() {
            return Ok(());
        }
        for key in self.actor_counts.keys() {
            validate_entry_key("world.actor_counts", key)?;
        }
        if self.actor_kind.is_some() {
            return Err("world.actor_counts and world.actor_kind both say what kind the crowd is".to_owned());
        }
        let total: u64 = self.actor_counts.values().map(|&count| u64::from(count)).sum();
        if total != u64::from(self.actors) {
            return Err(format!("world.actor_counts add up to {total}, not to world.actors {}", self.actors));
        }
        Ok(())
    }
}

impl MorkSessionTuning {
    /// What the client asks of a session of `view`: all it holds of the world follows from the view distance, so none
    /// of that can be stated beside the view distance and disagree with it.
    pub fn session(&self, view: &MorkViewDistanceMetres) -> MorkSessionSpec {
        MorkSessionSpec {
            resident_chunks: view.resident_chunks(),
            spare_slots: self.spare_slots,
            actors: self.actors,
            remote_actors: self.remote_actors,
            columns: view.columns(),
            mesh_pages: self.mesh_pages(view),
            predicted_builds: self.predicted_builds,
            predicted_slots: self.predicted_slots,
            // The map's to say (`MorkSessionSpec::with_squares_of`), which tuning doesn't hold.
            squares: 0,
            square_buildings: 0,
            square_doors: 0,
        }
    }

    /// The pages the meshes of the chunks kept of `view` fill: each column's at the level its distance on
    /// the ground gives it, as none of its chunks is meshed finer than that, give or take the
    /// chunk a level is kept past its border.
    pub fn mesh_pages(&self, view: &MorkViewDistanceMetres) -> u32 {
        let chunks = view.in_chunks();
        let kept = chunks.horizontal + reach_chunks(KEPT_RING_METRES);
        let outer_edges = chunks.coarse_beyond.map(|edge| edge.saturating_add(1)).into_iter().chain([kept]);
        let (mut nearer, mut pages) = (0_u64, 0_u64);
        for (edge, per_column) in outer_edges.zip(self.mesh_pages_per_column) {
            let across = 2 * u64::from(edge.min(kept)) + 1;
            let columns = (across * across).max(nearer);
            pages += (columns - nearer) * u64::from(per_column);
            nearer = columns;
        }
        u32::try_from(pages).unwrap_or(u32::MAX)
    }
}

/// Content gives its times in milliseconds; the client works in seconds.
pub const MS_PER_SECOND: u32 = 1000;

/// The fastest the players' actors may be eased: past it a frame closes the whole gap.
const MAX_REMOTE_BLEND_PER_S: u32 = 1000;
/// The most of its gap another actor told in turn may still have when its next word is due, in
/// percent: at 0 every word is a jump, at 100 the gap never closes.
const MAX_TURN_LEFT_PERCENT: u32 = 99;
/// The longest the own actor may take to rise up a step, in milliseconds: past it the view lags a walk up stairs by
/// more than a step.
const MAX_STEP_EASE_MS: u32 = 1000;
/// The farthest behind what it is told that a silent actor may be drawn and still be eased there, in metres.
const MAX_REMOTE_SNAP_M: u32 = 1000;

/// How the players' actors follow the server, as the client draws them, its own too unless it is seen from its
/// eyes, and how its own, seen from them, rises up a step: values that only mean something together, so one record,
/// as `MorkPumpLimits` and `MorkHabitus` are. The client hands the core its content's (`MorkSettings::remote_easing`
/// into `MorkConfig::remote_easing`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MorkRemoteEasing {
    /// How fast actors told often, and any walker in the air even when told in turn, close on where the server has
    /// them, as the whole number of times a second would close the gap if it were alone: higher follows the server
    /// more closely and shows its steps more, lower is smoother and lags more.
    pub blend_per_s: u32,
    /// The share of its gap, in percent (1 to 99), another actor told in turn (less often than every half floor
    /// interval) still has left when its next word is due: lower follows the word sooner and shows the turn as a
    /// tug, higher is evener and leaves a body off its way for longer.
    pub turn_left_percent: u32,
    /// How long, in milliseconds, the player's own actor seen from its eyes, and the eye with it,
    /// take to rise up a step the sim lifted it up at once (D-4DJW22T654YXHX4K): quick at first,
    /// settling at the end. The others are eased by `blend_per_s` or `turn_left_percent` already.
    pub step_ms: u32,
    /// How far, in metres, another actor whose words lie two floor intervals or more apart may be drawn from where
    /// the new word puts it and still be eased there: farther, it is drawn there at once. A teleport, a step longer
    /// than the actor can have moved, is drawn there at once too, whatever the gap. Every other word is eased however
    /// far it puts the actor, the punctual one that follows a late word at once included.
    pub snap_m: u32,
}

impl MorkRemoteEasing {
    /// Fails with the reason when a value is outside what content allows, for the core to hold what
    /// a client hands it to the same bounds as the content it came from.
    pub fn validate(&self) -> Result<(), String> {
        within("blend_per_s", self.blend_per_s, MAX_REMOTE_BLEND_PER_S)?;
        within("turn_left_percent", self.turn_left_percent, MAX_TURN_LEFT_PERCENT)?;
        within("step_ms", self.step_ms, MAX_STEP_EASE_MS)?;
        within("snap_m", self.snap_m, MAX_REMOTE_SNAP_M)
    }
}

/// How the player steers the client's camera.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ControlsContent {
    /// How long a held turn key takes to turn the player once around, in milliseconds.
    pub full_turn_ms: u32,
    /// How long a key that pairs a press with a hold is held for the hold to fire, in milliseconds: a
    /// release sooner is the press.
    pub hold_ms: u32,
    /// The block the player places, by its key among the world's (`ClientContent::place_block`).
    pub place_block: String,
    /// The key that takes each slot of the kit into the hand, by name (`key_code`), slot by slot from
    /// the first: at most `MAX_KIT_SLOTS` and no key twice. A slot past them, or past the kit of the
    /// world played, no key chooses. They are bound up to the most slots any kit has, not the kit's
    /// own: they are this client's, and the kit is each world's, which the client learns only as it
    /// joins one.
    pub kit_slot_keys: Vec<String>,
    /// The key that steps the windowed client's debug text through its levels (`MorkDebugLevel`), by
    /// name (`key_code`).
    pub debug_text_key: String,
    /// The key that writes a profile of the recent frames to the player's folder, by name.
    pub profile_key: String,
    /// The key that opens and closes the devtools panel, by name, while `devtools.enabled`.
    pub devtools_key: String,
    /// The key that opens and closes the view settings pane, by name.
    pub view_settings_key: String,
    /// How the mouse turns the player while the window holds the pointer.
    pub mouse: MouseContent,
}

/// How the mouse turns the player, sideways and up and down alike, in the counts its movement is
/// reported in while the window holds the pointer: a platform's raw input, not the screen's pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MouseContent {
    /// How many counts turn the player once around: more is slower.
    pub full_turn_counts: u32,
    /// Whether moving the mouse away pitches the view down rather than up.
    pub invert_pitch: bool,
}

/// The fewest and the most counts a full turn may take: a degree a count is as coarse as aiming at a
/// block allows, and past the most a count is less than any mouse moves.
pub const MIN_MOUSE_FULL_TURN_COUNTS: u32 = 360;
pub const MAX_MOUSE_FULL_TURN_COUNTS: u32 = 1_000_000;

impl ControlsContent {
    /// Each slot's key code, 0 for a slot no key chooses.
    pub fn kit_slot_key_codes(&self) -> [u32; MAX_KIT_SLOTS] {
        let mut codes = [0; MAX_KIT_SLOTS];
        for (code, name) in codes.iter_mut().zip(&self.kit_slot_keys) {
            *code = key_code(name).expect("the content check named only keys");
        }
        codes
    }

    /// The code of the key that steps the debug text.
    pub fn debug_text_key_code(&self) -> u32 {
        key_code(&self.debug_text_key).expect("the content check named only keys")
    }

    /// The code of the key that writes a profile.
    pub fn profile_key_code(&self) -> u32 {
        key_code(&self.profile_key).expect("the content check named only keys")
    }

    /// The code of the key that opens and closes the devtools panel.
    pub fn devtools_key_code(&self) -> u32 {
        key_code(&self.devtools_key).expect("the content check named only keys")
    }

    /// The code of the key that opens and closes the view settings pane.
    pub fn view_settings_key_code(&self) -> u32 {
        key_code(&self.view_settings_key).expect("the content check named only keys")
    }

    /// Every global control key that stays live alongside the devtools panel, by its content field
    /// name and key name: one source for `validate_keys` and `DevtoolsContent::validate`
    /// (D-UHPSJ722ZYLIDYK3). Destructuring without `..` forces any new `ControlsContent` field to
    /// be weighed here.
    fn global_keys(&self) -> [(&'static str, &str); 4] {
        let Self {
            debug_text_key,
            profile_key,
            devtools_key,
            view_settings_key,
            full_turn_ms: _,
            hold_ms: _,
            place_block: _,
            kit_slot_keys: _,
            mouse: _,
        } = self;
        [
            ("controls.debug_text_key", debug_text_key.as_str()),
            ("controls.profile_key", profile_key.as_str()),
            ("controls.devtools_key", devtools_key.as_str()),
            ("controls.view_settings_key", view_settings_key.as_str()),
        ]
    }

    /// Every key is a key, none of these controls shares one and none is one the client holds for the
    /// walk or the pointer (`HELD_KEYS`): no two bindings that can act at the same time share a key
    /// (D-UHPSJ722ZYLIDYK3). A devtools tool's key is the exception, judged by `DevtoolsContent`.
    fn validate_keys(&self) -> Result<(), String> {
        let keys = &self.kit_slot_keys;
        between("the keys of controls.kit_slot_keys", keys.len(), 0, MAX_KIT_SLOTS)?;
        let slots =
            keys.iter().enumerate().map(|(slot, name)| (format!("controls.kit_slot_keys[{slot}]"), name.as_str()));
        let controls = self.global_keys().into_iter().map(|(control, name)| (control.to_owned(), name));
        let named: Vec<(String, &str)> = slots.chain(controls).collect();
        for (at, (control, name)) in named.iter().enumerate() {
            let Some(code) = key_code(name) else {
                return Err(format!("{control} {name:?} is no key: a key is {KEY_NAMES}"));
            };
            if let Some(held) = held_key(code) {
                return Err(format!("{control} {name:?} is {} already", held.holder()));
            }
            if let Some((earlier, _)) = named[..at].iter().find(|(_, earlier)| *earlier == *name) {
                return Err(format!("{control} {name:?} is {earlier}'s already"));
            }
        }
        Ok(())
    }
}

/// The quickest and the slowest a full turn may take, in milliseconds.
const MIN_FULL_TURN_MS: u32 = 100;
const MAX_FULL_TURN_MS: u32 = 60_000;

/// The shortest and the longest a hold may take, in milliseconds: a hold shorter than a tap's own
/// length is no hold to tell from a press, and one longer is a wait the player gives up on.
const MIN_HOLD_MS: u32 = 100;
const MAX_HOLD_MS: u32 = 2_000;

/// How much of each kind of work the client's core does in one pump, on the thread that draws:
/// each bound keeps a pump within its share of a frame (D-CBCY4M2MH23FPM7A), and what is past it
/// waits for the next pump.
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MorkPumpLimits {
    /// Events of the session's stream taken.
    pub events: u32,
    /// Jobs the workers finished, taken.
    pub completions: u32,
    /// Chunks wanted or let go in a pump: as the held volume follows the view distance, and, of what that leaves, as
    /// chunks off the view's squares are let go.
    pub held_changes: u32,
    /// Chunks within the view distance checked, whether wanted then or found held. Once the held
    /// volume is centred anew, the walk from its centre goes past what a walk before it was given,
    /// which counts as no check.
    pub view_distance_checks: u32,
    /// Chunks held checked again once the held volume is centred anew, for the level each is
    /// meshed at and for whether it is within the view distance.
    pub held_checks: u32,
    /// Chunks checked for a mesh.
    pub mesh_checks: u32,
    /// Chunks and columns whose work found no room or no pages before, tried again.
    pub retries: u32,
}

/// The most chunks a pump may let go, which it picks from all those held in one scan: they are
/// kept in order on the stack while it does.
pub const MAX_HELD_CHANGES_PER_PUMP: u32 = 1024;
/// The most of any other kind of work a pump may do, past which a pump is a frame.
const MAX_PUMP_WORK: u32 = 1 << 16;

impl MorkPumpLimits {
    /// Fails with the reason when a limit is outside what content allows, for the core to hold what
    /// a client hands it to the same bounds as the content it came from. Each must let a pump do
    /// some work.
    pub fn validate(&self) -> Result<(), String> {
        within("events", self.events, MAX_PUMP_WORK)?;
        within("completions", self.completions, MAX_PUMP_WORK)?;
        within("held_changes", self.held_changes, MAX_HELD_CHANGES_PER_PUMP)?;
        within("view_distance_checks", self.view_distance_checks, MAX_PUMP_WORK)?;
        within("held_checks", self.held_checks, MAX_PUMP_WORK)?;
        within("mesh_checks", self.mesh_checks, MAX_PUMP_WORK)?;
        within("retries", self.retries, MAX_PUMP_WORK)
    }
}

/// The most frames the core keeps a row of: some eighteen minutes at 60 frames a second, past which
/// a profile is no longer of a stutter just felt but a recording. It holds the rows, which the
/// process block is sized to, to some 15 MB, and a profile's file to about as much.
pub const MAX_FRAMES_KEPT: u32 = 1 << 16;
/// The longest window the debug text's figures are over, in milliseconds: past it a figure answers
/// for a minute of play and no longer for what the player just saw.
const MAX_FIGURES_WINDOW_MS: u32 = 60_000;
/// The most profiles the player's folder keeps.
const MAX_PROFILES_KEPT: u32 = 1000;

/// What the client keeps of its recent frames and how it shows and writes them: the rows of the
/// frames' timings the core keeps in the process block, the window the debug text's figures are
/// over, and the profiles of them the player's folder keeps. The client hands the core its content's
/// (`MorkSettings::profiling` into `MorkConfig::profiling`), as it does `MorkPumpLimits`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MorkProfiling {
    /// The newest frames the core keeps a row of, what a profile holds: one of them is the frame
    /// under way, so at least two.
    pub frames_kept: u32,
    /// How far back from the frame under way the debug text's figures reach, in milliseconds.
    pub window_ms: u32,
    /// The newest profiles the player's folder keeps: the core removes the oldest as it writes one.
    pub profiles_kept: u32,
}

impl MorkProfiling {
    /// Fails with the reason when a value is outside what content allows, for the core to hold what
    /// a client hands it to the same bounds as the content it came from.
    pub fn validate(&self) -> Result<(), String> {
        between("frames_kept", self.frames_kept, 2, MAX_FRAMES_KEPT)?;
        between("window_ms", self.window_ms, 1, MAX_FIGURES_WINDOW_MS)?;
        between("profiles_kept", self.profiles_kept, 1, MAX_PROFILES_KEPT)
    }
}

/// What the windowed client's debug text shows at a level: the state lines, the figures in their
/// compact lines or their table, both or nothing. Whatever it shows, the frames' rows are kept, a
/// failed visit is said, and so is a profile just written. Content names the levels its key steps
/// through (`DebugTextContent::cycle`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum MorkDebugLevel {
    /// The visit's state lines and its log, without the figures: a scripted run's text, so that its
    /// shots hold still.
    State = 0,
    /// The state lines, the recent window's figures in two compact lines, and the log: play's.
    StateAndFigures = 1,
    /// The state lines and the figures' table, a row a system, the log giving way to it.
    StateAndTable = 2,
    /// The two compact lines alone, the view left free.
    Figures = 3,
    /// Nothing but what is always said.
    Hidden = 4,
    /// The figures' table alone: a closer look.
    Table = 5,
}

/// How many levels there are, the longest a cycle of them may be.
pub const MORK_DEBUG_LEVELS: usize = 6;

/// The longest a redraw of the debug text's figures may wait, and a written profile's path stay on
/// screen, in milliseconds: past them the figures are no longer of what was just seen.
const MAX_DEBUG_TEXT_MS: u32 = 60_000;

/// How the windowed client's debug text starts, steps and how often its figures are drawn anew,
/// as content has it; the client takes it as `MorkDebugText`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DebugTextContent {
    /// The levels the key steps through, in order and round again, each once. A level outside them,
    /// as a scripted run's may be, steps to the first.
    pub cycle: Vec<MorkDebugLevel>,
    /// The level a run for play starts at, one of the cycle's.
    pub play_start: MorkDebugLevel,
    /// The level any other run starts at: a scenario's, whose shots are compared, and a measured
    /// run's, which two content sets show and hide the figures in.
    pub scripted_start: MorkDebugLevel,
    /// How often the figures are summed up and formatted anew, in milliseconds: between two, the
    /// same lines are drawn again, so that their digits hold still long enough to read. At most the
    /// figures' window (`MorkProfiling::window_ms`), or a window would pass between two readings of
    /// the resident bytes and its change would read nothing.
    pub redraw_ms: u32,
    /// How long the path of a profile just written stays in the text, in milliseconds.
    pub profile_shown_ms: u32,
}

impl DebugTextContent {
    fn validate(&self, window_ms: u32) -> Result<(), String> {
        between("the levels of cycle", self.cycle.len(), 1, MORK_DEBUG_LEVELS)?;
        for (at, level) in self.cycle.iter().enumerate() {
            if self.cycle[..at].contains(level) {
                return Err(format!("cycle[{at}] {level:?} is in the cycle already"));
            }
        }
        if !self.cycle.contains(&self.play_start) {
            return Err(format!(
                "play_start {:?} is not in the cycle, so play would never come back to it",
                self.play_start
            ));
        }
        between("redraw_ms", self.redraw_ms, 1, window_ms)?;
        within("profile_shown_ms", self.profile_shown_ms, MAX_DEBUG_TEXT_MS)
    }

    /// The client's form: the cycle in a fixed array, its places past its length `Hidden`.
    pub fn settings(&self) -> MorkDebugText {
        let mut cycle = [MorkDebugLevel::Hidden; MORK_DEBUG_LEVELS];
        cycle[..self.cycle.len()].copy_from_slice(&self.cycle);
        MorkDebugText {
            cycle,
            cycle_length: u32::try_from(self.cycle.len()).expect("the content check bounds the cycle"),
            play_start: self.play_start,
            scripted_start: self.scripted_start,
            redraw_ms: self.redraw_ms,
            profile_shown_ms: self.profile_shown_ms,
        }
    }
}

/// The debug text as the client takes it (`DebugTextContent`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkDebugText {
    /// The levels the key steps through, the first `cycle_length` of them.
    pub cycle: [MorkDebugLevel; MORK_DEBUG_LEVELS],
    pub cycle_length: u32,
    pub play_start: MorkDebugLevel,
    pub scripted_start: MorkDebugLevel,
    pub redraw_ms: u32,
    pub profile_shown_ms: u32,
}

/// The most tools the devtools panel lists: the client keeps a fixed table of them in its view model.
pub const MAX_DEVTOOLS: usize = 16;
/// The room the client keeps for a tool's id, its NUL included.
pub const MORK_DEVTOOL_ID_BYTES: usize = 32;

/// What a devtool drives: a mechanism the engine has, which the server admits or denies. The game's
/// words for it are the tool's.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DevtoolMechanism {
    /// The `fly` movement mode.
    Fly,
    /// The `fly_through` movement mode.
    FlyThrough,
}

impl DevtoolMechanism {
    /// The movement mode the tool asks for while it is on.
    pub fn mode(self) -> MorkMovementMode {
        match self {
            Self::Fly => MorkMovementMode::Fly,
            Self::FlyThrough => MorkMovementMode::FlyThrough,
        }
    }
}

/// The name of the key that frees the pointer, which the client holds (`MorkHeldKey::Escape`) though
/// content cannot name it: a devtools tool naming it is refused as the pointer's.
const ESCAPE: &str = "Escape";

/// A tool of the devtools panel.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DevtoolContent {
    /// How the UI script names the tool in its intent: lowercase letters, digits and underscores.
    pub id: String,
    /// The text id for the panel's label.
    pub words: String,
    /// The key that toggles the tool while the panel is open, by name (`key_code`).
    pub key: String,
    pub mechanism: DevtoolMechanism,
}

impl DevtoolContent {
    /// The code of the key that toggles the tool while the panel is open.
    pub fn key_code(&self) -> u32 {
        key_code(&self.key).expect("the content check named only keys")
    }
}

/// The devtools panel: whether its key opens it, and the tools it lists, in its order. Showing the
/// panel grants nothing: the server admits each mechanism or not (`devtools.grant` in its content).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DevtoolsContent {
    pub enabled: bool,
    pub tools: Vec<DevtoolContent>,
}

impl DevtoolsContent {
    fn validate(&self, controls: &ControlsContent) -> Result<(), String> {
        between("the tools of devtools.tools", self.tools.len(), 0, MAX_DEVTOOLS)?;
        // The reserved keys (D-UHPSJ722ZYLIDYK3): the client takes them before or alongside the open
        // panel, or another tool has them, so a tool bound to one would never be reached or would
        // fight it. Play's keys (the walk, the kit) are not reserved: a tool's key is live only while
        // the open panel takes the press.
        let mut reserved: Vec<(String, &str)> = controls
            .global_keys()
            .into_iter()
            .map(|(control, name)| (format!("{control}'s"), name))
            .chain([(MorkHeldKey::Escape.holder().to_owned(), ESCAPE)])
            .collect();
        for (at, tool) in self.tools.iter().enumerate() {
            let id = &tool.id;
            let id_char = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
            if id.is_empty() || id.len() >= MORK_DEVTOOL_ID_BYTES || !id.chars().all(id_char) {
                return Err(format!(
                    "devtools.tools[{at}].id {id:?} is not 1..{MORK_DEVTOOL_ID_BYTES} bytes of lowercase letters, \
                     digits and underscores"
                ));
            }
            if let Some(earlier) = self.tools[..at].iter().position(|earlier| earlier.id == *id) {
                return Err(format!("devtools.tools[{at}].id {id:?} is devtools.tools[{earlier}]'s already"));
            }
            validate_entry_key(&format!("devtools.tools[{at}].words"), &tool.words)?;
            // Escape is no key content names, yet a tool naming it is told whose it is.
            if let Some((holder, _)) = reserved.iter().find(|(_, name)| *name == tool.key) {
                return Err(format!("devtools.tools[{at}].key {:?} is {holder} already", tool.key));
            }
            if key_code(&tool.key).is_none() {
                return Err(format!("devtools.tools[{at}].key {:?} is no key: a key is {KEY_NAMES}", tool.key));
            }
            reserved.push((format!("devtools.tools[{at}]'s"), &tool.key));
        }
        Ok(())
    }
}

/// `client.json`: how this client runs (threads, window, what a visit asks for). Local: no server
/// depends on it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ClientContent {
    /// Threads of the core's async runtime, the client's networking.
    pub net_threads: u32,
    /// Threads of the core's workers, which generate and rebuild chunks.
    pub worker_threads: u32,
    pub window: WindowContent,
    pub visit: VisitContent,
    pub world: ClientWorldContent,
    /// Ticks added to the lead of every input beyond what the round trip asks (`predict::lead_ticks`), which the
    /// server's allowance still cuts: room for a retransmit of the input stream's lost bytes before the input falls
    /// due. 0 stamps by the round trip alone.
    pub input_lead_margin_ticks: u32,
    pub controls: ControlsContent,
    pub pump: MorkPumpLimits,
    pub profiling: MorkProfiling,
    pub debug_text: DebugTextContent,
    pub devtools: DevtoolsContent,
    pub memory_budget: MorkMemoryBudget,
    /// The most entries the content cache keeps, of every owner together (`content::cache`): the
    /// least recently loaded go first.
    pub content_cache_entries: u32,
}

impl Content for ClientContent {
    const FILE: &'static str = "client.json";
    type Kind = LocalFile;

    fn validate(&self) -> Result<(), String> {
        within("net_threads", self.net_threads, MAX_THREADS)?;
        within("worker_threads", self.worker_threads, MAX_WORKER_THREADS)?;
        between("memory_budget.system_share", self.memory_budget.system_share, 0.0, 1.0)?;
        between("input_lead_margin_ticks", self.input_lead_margin_ticks, 0, MAX_INPUT_LEAD_TICKS)?;
        between(
            "content_cache_entries",
            self.content_cache_entries,
            MIN_CONTENT_CACHE_ENTRIES,
            MAX_CONTENT_CACHE_ENTRIES,
        )?;
        self.world.validate_offers(self.visit.centre)?;
        between("world.actors", self.world.actors, 0, MAX_DRAWN_ACTORS)?;
        between("world.predicted_builds", self.world.predicted_builds, 0, MAX_PREDICTED_BUILDS)?;
        between("world.remote_actors", self.world.remote_actors, 0, MAX_DRAWN_ACTORS - self.world.actors)?;
        self.world.remote_easing.validate().map_err(|why| format!("world.remote_easing.{why}"))?;
        self.pump.validate().map_err(|why| format!("pump.{why}"))?;
        self.profiling.validate().map_err(|why| format!("profiling.{why}"))?;
        self.debug_text.validate(self.profiling.window_ms).map_err(|why| format!("debug_text.{why}"))?;
        between("controls.full_turn_ms", self.controls.full_turn_ms, MIN_FULL_TURN_MS, MAX_FULL_TURN_MS)?;
        between("controls.hold_ms", self.controls.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS)?;
        between(
            "controls.mouse.full_turn_counts",
            self.controls.mouse.full_turn_counts,
            MIN_MOUSE_FULL_TURN_COUNTS,
            MAX_MOUSE_FULL_TURN_COUNTS,
        )?;
        validate_entry_key("controls.place_block", &self.controls.place_block)?;
        self.controls.validate_keys()?;
        self.devtools.validate(&self.controls)?;
        if let Some(kind) = &self.world.actor_kind {
            validate_entry_key("world.actor_kind", kind)?;
        }
        self.world.validate_actor_counts()?;
        self.world.validate_actor_lod()?;
        self.world.validate_actor_pose()?;
        self.world.crowd_bands.framing(&self.world.actor_lod, self.world.actor_pose)?;
        within("window.width", self.window.width, MAX_WINDOW_EDGE)?;
        within("window.height", self.window.height, MAX_WINDOW_EDGE)?;
        at_least("visit.ticks", self.visit.ticks, 1)?;
        at_least("visit.timeout_ms", self.visit.timeout_ms, 1)?;
        Ok(())
    }
}

/// The client's references resolved in the shared content it runs with: what `client.json` names by
/// key, as the numbers that content gives the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientReferences {
    /// The block the player places (`ClientContent::place_block`).
    pub place_block: MorkBlockId,
    /// The kind the client's crowd is, `None` for a mix (`ClientContent::actor_kind`).
    pub actor_kind: Option<u8>,
    /// How many of the client's crowd are of each kind, by kind number, when the crowd's mix is stated by kind
    /// (`ClientContent::actor_counts`); all zero otherwise.
    pub actor_counts: [u32; MORK_MAX_ACTOR_KINDS],
}

impl ClientContent {
    /// The client's references in `shared`; fails naming one that `shared` lacks, which makes
    /// `shared` content this client cannot run.
    pub fn resolve(&self, shared: &SharedContent) -> Result<ClientReferences, String> {
        let place_block = self.place_block(shared.blocks())?;
        if !may_place(&shared.table(), place_block, shared.worldgen().is_faceted()) {
            return Err(format!("controls.place_block {} lies only on faceted ground", self.controls.place_block));
        }
        Ok(ClientReferences {
            place_block,
            actor_kind: self.actor_kind(shared.actors())?,
            actor_counts: self.actor_counts(shared.actors())?,
        })
    }

    /// The id of the block the player places among `blocks`, which the client's content is
    /// checked against when both are loaded: a block it names must be one a player can place.
    pub fn place_block(&self, blocks: &BlocksContent) -> Result<MorkBlockId, String> {
        let name = &self.controls.place_block;
        blocks
            .id(name)
            .filter(|&id| blocks.table().placeable(id))
            .ok_or_else(|| format!("controls.place_block {name} is no block a player can place"))
    }

    /// The number of the kind the client's actors are among `actors`, which the client's content is
    /// checked against when both are loaded; `None` for a mix of the kinds.
    pub fn actor_kind(&self, actors: &ActorsContent) -> Result<Option<u8>, String> {
        self.world
            .actor_kind
            .as_deref()
            .map(|key| {
                actors.kind_number(key).ok_or_else(|| format!("world.actor_kind {key} is not one of the actor kinds"))
            })
            .transpose()
    }

    /// How many of the client's crowd are of each kind of `actors`, by kind number; all zero when the mix is not
    /// stated by kind.
    pub fn actor_counts(&self, actors: &ActorsContent) -> Result<[u32; MORK_MAX_ACTOR_KINDS], String> {
        let mut counts = [0; MORK_MAX_ACTOR_KINDS];
        for (key, &count) in &self.world.actor_counts {
            let kind = actors
                .kind_number(key)
                .ok_or_else(|| format!("world.actor_counts {key} is not one of the actor kinds"))?;
            counts[usize::from(kind)] = count;
        }
        Ok(counts)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests_support::base;
    use super::super::{BlockContent, BlockShape, Local, MorkHeldKey};
    use super::*;
    use crate::world::coords::WORLD_HEIGHT_METRES;

    /// A client that looks from `centre` and sees `view_distance` metres on the ground and up and
    /// down.
    fn client_with(width: u32, centre: &str, view_distance: (u32, u32), spare: u32) -> Result<ClientContent, String> {
        let (horizontal, vertical) = view_distance;
        // Its one view distance, coarse from 48 m and again from 96 m.
        let view = format!(r#"{{"horizontal_m": {horizontal}, "vertical_m": {vertical}}}"#);
        let shares = format!("{:?}", [48.0, 96.0].map(|metres| metres / f64::from(horizontal)));
        ClientContent::parse(&format!(
            r#"{{"net_threads": 1, "worker_threads": 2, "window": {{"width": {width}, "height": 720}},
                "visit": {{"ticks": 20, "timeout_ms": 30000, "centre": {centre}}},
                "world": {{"view_distance": {{"offers": [{view}], "default": {view},
                                     "coarse": [{shares}], "default_coarse": {shares},
                                     "fog_starts": [0.625], "default_fog_start": 0.625}},
                           "actor_lod": [], "actor_pose": {{"far_from_m": 35, "every": 2}}, "actor_depth_first_vertices": 0, "spare_slots": {spare}, "actors": 0, "actor_kind": null, "actor_counts": {{}},
                           "crowd_bands": {{"percent": [], "nearest_m": 2, "depth_m": 15, "front_percent": 80, "front_degrees": 90}},
                           "remote_actors": 0,
                           "remote_easing": {{"blend_per_s": 12, "turn_left_percent": 5, "step_ms": 200, "snap_m": 3}},
                           "mesh_pages_per_column": [4, 2, 1], "predicted_builds": 8, "predicted_slots": 0}},
                "input_lead_margin_ticks": 0,
                "controls": {{"full_turn_ms": 2850, "hold_ms": 500, "place_block": "t:brick", "kit_slot_keys": ["1", "2"],
                              "debug_text_key": "F3", "profile_key": "F9", "devtools_key": "F12",
                              "view_settings_key": "F8",
                              "mouse": {{"full_turn_counts": 3600, "invert_pitch": false}}}},
                "pump": {{"events": 1, "completions": 1, "held_changes": 1, "view_distance_checks": 1, "held_checks": 1,
                          "mesh_checks": 1, "retries": 1}},
                "profiling": {{"frames_kept": 2, "window_ms": 1000, "profiles_kept": 1}},
                "debug_text": {{"cycle": ["state-and-figures", "hidden"], "play_start": "state-and-figures",
                                "scripted_start": "state", "redraw_ms": 250, "profile_shown_ms": 5000}},
                "devtools": {{"enabled": true, "tools": []}},
                "memory_budget": {{"floor_mib": 64, "system_share": 0.125}}, "content_cache_entries": 4}}"#
        ))
    }

    #[test]
    fn the_session_is_sized_from_the_view_distance() {
        let world = client_with(1280, "[0, 1, 0]", (128, 48), 8).expect("a client").world;
        // 128 m is 16 chunks out and 48 m is 6, so 33 by 33 by 13 chunks, and a ring kept around them,
        // lit from 37 by 37 columns. Coarser past 6 and 12 chunks, a chunk later where a level is
        // kept: 15 by 15 columns voxel by voxel, then out to 27 by 27, then the rest.
        let view = world.view_distance.default_view();
        let spec = world.session(&view);
        let pages = 15 * 15 * 4 + (27 * 27 - 15 * 15) * 2 + (35 * 35 - 27 * 27);
        assert_eq!((spec.resident_chunks, spec.columns, spec.mesh_pages), (35 * 35 * 13, 37 * 37, pages));
        assert_eq!(view.in_chunks(), MorkViewDistance { horizontal: 16, vertical: 6, coarse_beyond: [6, 12] });
        // No offer is this short, but a server may let a caller that draws nothing see no farther.
        let near = world.session(&MorkViewDistanceMetres { horizontal: 0, vertical: 0, ..view });
        assert_eq!(
            (near.resident_chunks, near.columns, near.mesh_pages),
            (9, 25, 9 * 4),
            "the chunk looked from and the ring kept around it"
        );
        let fine = world.session(&MorkViewDistanceMetres { horizontal: 40, vertical: 8, ..view });
        assert_eq!(fine.mesh_pages, 13 * 13 * 4, "a view distance that ends before it is coarser is voxel by voxel");
    }

    #[test]
    fn coarse_steps_are_shares_of_the_view_distance_in_use_rounded_up_to_whole_metres() {
        let at = |horizontal_m, shares| {
            ViewDistanceContent::at(ExtentContent { horizontal_m, vertical_m: 96 }, shares).coarse_beyond
        };
        assert_eq!(at(128, [9.0 / 16.0, 3.0 / 4.0]), [72, 96]);
        assert_eq!(at(64, [9.0 / 16.0, 3.0 / 4.0]), [36, 48], "the same option at half the distance");
        assert_eq!(at(184, [9.0 / 16.0, 3.0 / 4.0]), [104, 138], "103.5 m rounds up");
        assert_eq!(at(100, [0.07, 1.5]), [7, 150], "7.000000000000001 m is 7 m, and a step may start past the view");
        let view = ExtentContent { horizontal_m: 24, vertical_m: 16 };
        let held = ViewDistanceContent::held(view, [32, 64], 0.5);
        assert_eq!(
            held.default_view(),
            MorkViewDistanceMetres { horizontal: 24, vertical: 16, coarse_beyond: [32, 64] }
        );
    }

    #[test]
    fn the_builds_a_client_keeps_an_account_of_are_the_contents_up_to_the_tables_size_and_the_session_asks_for_them() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let keeping = |predicted_builds: u32| {
            let content =
                ClientContent { world: ClientWorldContent { predicted_builds, ..base.world.clone() }, ..base.clone() };
            content
                .validate()
                .map(|()| content.world.session(&content.world.view_distance.default_view()).predicted_builds)
        };
        assert_eq!(keeping(8), Ok(8));
        assert_eq!(keeping(0), Ok(0), "none predicts no build");
        let most = MAX_PREDICTED_BUILDS;
        assert_eq!(keeping(most), Ok(most));
        assert_eq!(keeping(most + 1), Err(format!("world.predicted_builds {} is outside 0..={most}", most + 1)));
    }

    #[test]
    fn the_input_lead_margin_is_zero_in_the_base_content_and_no_more_than_the_servers_largest_lead() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        assert_eq!(base.input_lead_margin_ticks, 0, "no margin unless a set asks for one");
        let keeping =
            |input_lead_margin_ticks: u32| ClientContent { input_lead_margin_ticks, ..base.clone() }.validate();
        assert_eq!(keeping(4), Ok(()));
        assert_eq!(keeping(MAX_INPUT_LEAD_TICKS), Ok(()));
        assert_eq!(
            keeping(MAX_INPUT_LEAD_TICKS + 1),
            Err(format!("input_lead_margin_ticks {} is outside 0..={MAX_INPUT_LEAD_TICKS}", MAX_INPUT_LEAD_TICKS + 1))
        );
    }

    #[test]
    fn the_shown_slots_a_client_holds_are_validated_and_carried_into_the_session_spec() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let keeping = |predicted_slots: u32| {
            let content =
                ClientContent { world: ClientWorldContent { predicted_slots, ..base.world.clone() }, ..base.clone() };
            content
                .validate()
                .map(|()| content.world.session(&content.world.view_distance.default_view()).predicted_slots)
        };
        assert_eq!(keeping(0), Ok(0), "zero shown slots is allowed");
        assert_eq!(keeping(27), Ok(27));
        // The farthest offer leaves the fewest slots.
        let offers = &base.world.view_distance.offers;
        let farthest = ViewDistanceContent::at(*offers.last().expect("an offer"), [0.0; COARSE_LEVELS]);
        let most = MAX_SLOTS - CONE_SLOT_RESERVE - farthest.resident_chunks() - base.world.spare_slots;
        assert_eq!(keeping(most), Ok(most));
        let past = format!("world.predicted_slots {} is outside 0..={most}", most + 1);
        assert_eq!(keeping(most + 1), Err(format!("world.view_distance.offers[{}]: {past}", offers.len() - 1)));
    }

    #[test]
    fn the_actor_levels_start_farther_out_keep_fewer_triangles_and_are_few() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let level = |from_m, keeps| ActorLodLevel { from_m, keeps };
        let leveled = |levels: &[ActorLodLevel]| {
            let content = ClientContent {
                world: ClientWorldContent { actor_lod: levels.to_vec(), ..base.world.clone() },
                ..base.clone()
            };
            content.validate().map(|()| content.world.actor_lod)
        };
        assert_eq!(leveled(&[level(20, 0.5), level(35, 0.25)]), Ok(vec![level(20, 0.5), level(35, 0.25)]));
        assert_eq!(leveled(&[]), Ok(vec![]), "a client may draw every kind whole");
        let refused = |levels: &[ActorLodLevel]| leveled(levels).expect_err("refused");
        assert!(refused(&[level(35, 0.5), level(20, 0.25)]).contains("from_m 20 does not grow"));
        assert!(refused(&[level(20, 0.5), level(20, 0.25)]).contains("from_m 20 does not grow"));
        assert!(refused(&[level(0, 0.5)]).contains("from_m 0 does not grow"), "level 0 is the full mesh's");
        assert!(refused(&[level(20, 0.25), level(35, 0.5)]).contains("keeps 0.5 does not fall"));
        assert!(refused(&[level(20, 0.5), level(35, 0.5)]).contains("keeps 0.5 does not fall"));
        for keeps in [0.0, 1.0, 1.5, -0.5, f64::NAN] {
            assert!(refused(&[level(20, keeps)]).contains("is not above 0 and below 1"), "{keeps}");
        }
        let four = [level(10, 0.8), level(20, 0.6), level(30, 0.4), level(40, 0.2)];
        assert!(refused(&four).contains("outside 0..=3"), "at most three derived levels");
        assert!(leveled(&four[..3]).is_ok());
    }

    #[test]
    fn the_far_poses_start_past_the_camera_and_are_no_further_apart_than_the_most() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let rated = |far_from_m, every| {
            let content = ClientContent {
                world: ClientWorldContent { actor_pose: ActorPoseRate { far_from_m, every }, ..base.world.clone() },
                ..base.clone()
            };
            content.validate().map(|()| content.world.actor_pose)
        };
        assert_eq!(rated(35, 2), Ok(ActorPoseRate { far_from_m: 35, every: 2 }));
        assert_eq!(rated(1, 1), Ok(ActorPoseRate { far_from_m: 1, every: 1 }), "every pump is a rate");
        assert!(rated(35, MAX_ACTOR_POSE_EVERY).is_ok());
        assert_eq!(
            rated(35, MAX_ACTOR_POSE_EVERY + 1),
            Err(format!("world.actor_pose.every {} is outside 1..={MAX_ACTOR_POSE_EVERY}", MAX_ACTOR_POSE_EVERY + 1))
        );
        assert_eq!(rated(35, 0), Err(format!("world.actor_pose.every 0 is outside 1..={MAX_ACTOR_POSE_EVERY}")));
        assert_eq!(rated(0, 2), Err("world.actor_pose.far_from_m 0 is outside 1..".to_owned()));
    }

    #[test]
    fn the_block_a_player_places_is_one_of_the_worlds_and_solid() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let solid = BlockContent {
            opaque: true,
            emission: 0,
            solid: true,
            shape: BlockShape::Cube,
            colour: [0; 3],
            ramp_length: 0,
            slopes_from: super::super::SlopesFrom::Any,
            toughness: None,
            finish: None,
        };
        let blocks = BlocksContent::try_from(
            [("t:brick", solid), ("t:mist", BlockContent { solid: false, opaque: false, ..solid })]
                .into_iter()
                .map(|(name, block)| (name.to_owned(), block))
                .collect::<BTreeMap<_, _>>(),
        )
        .expect("blocks that collide with none");
        let placing = |name: &str| {
            let content = ClientContent {
                controls: ControlsContent { place_block: name.to_owned(), ..base.controls.clone() },
                ..base.clone()
            };
            content.validate().and_then(|()| content.place_block(&blocks))
        };
        assert_eq!(placing("t:brick"), Ok(1));
        assert!(placing("t:mist").is_err(), "nothing rests against what is not solid");
        assert!(placing("t:gold").is_err(), "the world has no gold");
        assert!(placing("air").is_err(), "placing air would place nothing");
    }

    #[test]
    fn the_kit_slot_keys_are_keys_each_chosen_once_and_no_more_than_a_kit_has_slots() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let keyed = |keys: &[&str]| {
            let kit_slot_keys = keys.iter().map(|&key| key.to_owned()).collect();
            let content =
                ClientContent { controls: ControlsContent { kit_slot_keys, ..base.controls.clone() }, ..base.clone() };
            content.validate().map(|()| content.controls.kit_slot_key_codes())
        };
        assert_eq!(keyed(&["1", "Q"]), Ok([49, 81, 0, 0, 0, 0, 0, 0, 0]), "the slots past the keys have none");
        assert_eq!(keyed(&[]), Ok([0; MAX_KIT_SLOTS]), "a client may choose no slot by key");
        let named = |keys: &[&str]| keyed(keys).expect_err("refused");
        assert_eq!(named(&["1", "f1"]), format!("controls.kit_slot_keys[1] \"f1\" is no key: a key is {KEY_NAMES}"));
        assert_eq!(named(&["1", "2", "1"]), "controls.kit_slot_keys[2] \"1\" is controls.kit_slot_keys[0]'s already");
        assert_eq!(
            named(&["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"]),
            format!("the keys of controls.kit_slot_keys 10 is outside 0..={MAX_KIT_SLOTS}")
        );
    }

    #[test]
    fn the_debug_text_and_profile_keys_are_keys_no_other_control_has() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        assert_eq!((base.controls.debug_text_key_code(), base.controls.profile_key_code()), (292, 298), "F3 and F9");
        let keyed = |debug_text_key: &str, profile_key: &str, kit: &[&str]| {
            let controls = ControlsContent {
                debug_text_key: debug_text_key.to_owned(),
                profile_key: profile_key.to_owned(),
                kit_slot_keys: kit.iter().map(|&key| key.to_owned()).collect(),
                ..base.controls.clone()
            };
            ClientContent { controls, ..base.clone() }.validate()
        };
        assert_eq!(keyed("F3", "F9", &["F1"]), Ok(()), "a kit slot may have a function key");
        assert_eq!(
            keyed("F3", "F3", &[]),
            Err("controls.profile_key \"F3\" is controls.debug_text_key's already".into())
        );
        assert_eq!(
            keyed("1", "F9", &["1"]),
            Err("controls.debug_text_key \"1\" is controls.kit_slot_keys[0]'s already".into())
        );
        assert_eq!(
            keyed("F3", "F13", &[]),
            Err(format!("controls.profile_key \"F13\" is no key: a key is {KEY_NAMES}"))
        );
        for walked in ["W", "A", "S", "D", "C"] {
            assert_eq!(
                keyed(walked, "F9", &[]),
                Err(format!("controls.debug_text_key \"{walked}\" is the walk's already")),
                "the walk would stop on it"
            );
        }
        assert_eq!(keyed("F3", "F9", &["1", "S"]), Err("controls.kit_slot_keys[1] \"S\" is the walk's already".into()));
        // The key that frees the pointer is out of content's reach twice over: it has no name
        // content may use, and a name that came to reach it would be refused as held.
        assert_eq!(
            keyed("F3", "Escape", &[]),
            Err(format!("controls.profile_key \"Escape\" is no key: a key is {KEY_NAMES}"))
        );
        let escape = MorkHeldKey::Escape as u32;
        let names = (b'0'..=b'9').chain(b'A'..=b'Z').map(|byte| char::from(byte).to_string());
        let function_keys = (1..=12).map(|number| format!("F{number}"));
        assert!(names.chain(function_keys).all(|name| key_code(&name) != Some(escape)), "no name is Escape's");
    }

    #[test]
    fn the_view_settings_key_is_a_key_no_other_control_has() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        assert_eq!(base.controls.view_settings_key_code(), 297, "F8");
        let keyed = |view_settings_key: &str| {
            let controls = ControlsContent { view_settings_key: view_settings_key.to_owned(), ..base.controls.clone() };
            ClientContent { controls, ..base.clone() }.validate()
        };
        assert_eq!(keyed("F10"), Ok(()), "a key nothing else has");
        assert_eq!(keyed("F12"), Err("controls.view_settings_key \"F12\" is controls.devtools_key's already".into()));
        assert_eq!(keyed("W"), Err("controls.view_settings_key \"W\" is the walk's already".into()));
    }

    #[test]
    fn the_devtools_key_is_a_key_no_other_control_has() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        assert_eq!(base.controls.devtools_key_code(), 301, "F12");
        let keyed = |devtools_key: &str| {
            let controls = ControlsContent { devtools_key: devtools_key.to_owned(), ..base.controls.clone() };
            ClientContent { controls, ..base.clone() }.validate()
        };
        assert_eq!(keyed("F11"), Ok(()));
        assert_eq!(keyed("F3"), Err("controls.devtools_key \"F3\" is controls.debug_text_key's already".into()));
        assert_eq!(keyed("Space"), Err(format!("controls.devtools_key \"Space\" is no key: a key is {KEY_NAMES}")));
        assert_eq!(keyed("W"), Err("controls.devtools_key \"W\" is the walk's already".into()));
        assert_eq!(keyed("C"), Err("controls.devtools_key \"C\" is the walk's already".into()));
    }

    #[test]
    fn the_devtools_are_a_bounded_list_of_tools_each_named_once_in_words_a_player_reads() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let flight = DevtoolContent {
            id: "flight".into(),
            words: "mork.ui:flight".into(),
            key: "F".into(),
            mechanism: DevtoolMechanism::Fly,
        };
        let noclip = DevtoolContent {
            id: "noclip".into(),
            words: "mork.ui:noclip".into(),
            key: "N".into(),
            mechanism: DevtoolMechanism::FlyThrough,
        };
        assert!(base.devtools.enabled, "on until BETA");
        assert_eq!(base.devtools.tools, [flight.clone(), noclip], "the base's flight and noclip, in their words");
        let through: DevtoolContent =
            serde_json::from_str(r#"{"id": "pass", "words": "Pass", "key": "G", "mechanism": "fly_through"}"#)
                .expect("the fly_through mechanism");
        assert_eq!(through.mechanism.mode(), MorkMovementMode::FlyThrough);
        assert_eq!(DevtoolMechanism::Fly.mode(), MorkMovementMode::Fly);
        let listed = |tools: Vec<DevtoolContent>| {
            ClientContent { devtools: DevtoolsContent { tools, ..base.devtools.clone() }, ..base.clone() }.validate()
        };
        let keyed = |id: &str, key: &str| DevtoolContent { id: id.to_owned(), key: key.to_owned(), ..flight.clone() };
        assert_eq!(listed(vec![]), Ok(()), "a panel may list nothing");
        assert_eq!(listed(vec![keyed("a", "A"), keyed("b_2", "B")]), Ok(()), "two tools may drive one mechanism");
        let tool_at = |at: usize| {
            let letter = char::from(b'A' + u8::try_from(at).expect("at most 16"));
            keyed(&format!("t{at}"), &letter.to_string())
        };
        let ids = (0..MAX_DEVTOOLS).map(tool_at);
        assert_eq!(listed(ids.clone().collect()), Ok(()));
        assert_eq!(
            listed(ids.chain([keyed("past", "Z")]).collect()),
            Err(format!("the tools of devtools.tools 17 is outside 0..={MAX_DEVTOOLS}"))
        );
        assert_eq!(
            listed(vec![keyed("a", "A"), keyed("a", "B")]),
            Err("devtools.tools[1].id \"a\" is devtools.tools[0]'s already".into())
        );
        for id in ["", "Flight", "fly-through", "fly through", &"a".repeat(MORK_DEVTOOL_ID_BYTES)] {
            assert!(
                listed(vec![keyed(id, "F")]).is_err_and(|why| why.starts_with("devtools.tools[0].id")),
                "{id:?} is no tool id"
            );
        }
        assert!(listed(vec![keyed(&"a".repeat(MORK_DEVTOOL_ID_BYTES - 1), "F")]).is_ok());
        let worded = |words: &str| listed(vec![DevtoolContent { words: words.to_owned(), ..flight.clone() }]);
        assert!(worded("Vol libre").is_err());
        assert!(worded("").is_err() && worded("Fl\night").is_err());
        let unknown = r#"{"id": "dig", "words": "Dig", "key": "G", "mechanism": "dig"}"#;
        assert!(serde_json::from_str::<DevtoolContent>(unknown).is_err(), "a mechanism the engine lacks is refused");
    }

    #[test]
    fn each_devtool_has_its_own_key_neither_the_devtools_key_nor_escape_and_may_overlap_play() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        assert!(!base.devtools.tools.is_empty(), "the base set lists its tools");
        assert_eq!(base.devtools.tools[0].key_code(), u32::from(b'F'), "flight is bound to F in the base set");
        let tool = |id: &str, key: &str| DevtoolContent {
            id: id.to_owned(),
            words: format!("test:{id}"),
            key: key.to_owned(),
            mechanism: DevtoolMechanism::Fly,
        };
        let listed = |tools: Vec<DevtoolContent>| {
            ClientContent { devtools: DevtoolsContent { tools, ..base.devtools.clone() }, ..base.clone() }.validate()
        };
        // Play's bindings (the walk, the kit) may overlap: tool keys are live only while the panel holds input.
        for key in ["W", "A", "S", "D", "C", "1", "9", "F", "F1"] {
            assert_eq!(listed(vec![tool("a", key)]), Ok(()), "{key} may bind a devtool");
        }
        for bad in ["", "f", "F13", "Space"] {
            assert_eq!(
                listed(vec![tool("a", bad)]),
                Err(format!("devtools.tools[0].key {bad:?} is no key: a key is {KEY_NAMES}")),
                "{bad:?} is refused"
            );
        }
        // The reserved keys, each refused with its own holder in the message (D-UHPSJ722ZYLIDYK3).
        assert_eq!(
            listed(vec![tool("a", "Escape")]),
            Err("devtools.tools[0].key \"Escape\" is the pointer's already".into())
        );
        assert_eq!(
            listed(vec![tool("a", "F12")]),
            Err("devtools.tools[0].key \"F12\" is controls.devtools_key's already".into())
        );
        assert_eq!(
            listed(vec![tool("a", "F3")]),
            Err("devtools.tools[0].key \"F3\" is controls.debug_text_key's already".into())
        );
        assert_eq!(
            listed(vec![tool("a", "F9")]),
            Err("devtools.tools[0].key \"F9\" is controls.profile_key's already".into())
        );
        assert_eq!(
            listed(vec![tool("a", "F"), tool("b", "F")]),
            Err("devtools.tools[1].key \"F\" is devtools.tools[0]'s already".into())
        );
    }

    #[test]
    fn every_global_control_key_is_held_by_both_controls_and_devtools() {
        let base_dir = base();
        let base = ClientContent::load(&base_dir).expect("the base client content loads");
        let raw: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(base_dir.join(ClientContent::FILE)).expect("base client.json reads"),
        )
        .expect("base client.json parses");
        let controls_obj = raw["controls"].as_object().expect("controls is an object");
        let mut json_keys: Vec<(String, String)> = controls_obj
            .iter()
            .filter(|(field, _)| field.ends_with("_key"))
            .map(|(field, value)| (format!("controls.{field}"), value.as_str().expect("a key string").to_owned()))
            .collect();
        json_keys.sort();
        let mut helper_keys: Vec<(String, String)> =
            base.controls.global_keys().into_iter().map(|(field, key)| (field.to_owned(), key.to_owned())).collect();
        helper_keys.sort();
        assert_eq!(helper_keys, json_keys, "ControlsContent::global_keys names every *_key field of controls");

        for (field, key) in &helper_keys {
            // ControlsContent::validate_keys rejects any kit slot sharing a global control key.
            let controls = ControlsContent { kit_slot_keys: vec![key.clone()], ..base.controls.clone() };
            assert_eq!(
                controls.validate_keys(),
                Err(format!("{field} {key:?} is controls.kit_slot_keys[0]'s already")),
                "validate_keys checks {field}"
            );
            // DevtoolsContent::validate reserves every global control key against tools.
            let tool = DevtoolContent {
                id: "probe".into(),
                words: "test:probe".into(),
                key: key.clone(),
                mechanism: DevtoolMechanism::Fly,
            };
            let devtools = DevtoolsContent { tools: vec![tool], ..base.devtools.clone() };
            assert_eq!(
                devtools.validate(&base.controls),
                Err(format!("devtools.tools[0].key {key:?} is {field}'s already")),
                "DevtoolsContent::validate reserves {field}"
            );
        }
    }

    #[test]
    fn the_debug_text_steps_through_a_cycle_of_its_levels_and_redraws_within_its_window() {
        use MorkDebugLevel::{Figures, Hidden, State, StateAndFigures, StateAndTable, Table};
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let shown = |debug_text: DebugTextContent| ClientContent { debug_text, ..base.clone() }.validate();
        let text = &base.debug_text;
        assert_eq!(text.cycle, [StateAndFigures, StateAndTable, Figures, Hidden], "the owner's four steps");
        assert_eq!(text.play_start, MorkDebugLevel::StateAndFigures, "play starts with the figures");
        assert_eq!(text.scripted_start, MorkDebugLevel::State, "a scripted run keeps its text");
        let cycled = |cycle: &[MorkDebugLevel]| shown(DebugTextContent { cycle: cycle.to_vec(), ..text.clone() });
        assert_eq!(cycled(&[StateAndFigures, Table, Hidden]), Ok(()));
        assert_eq!(cycled(&[StateAndFigures, StateAndTable, Figures, Hidden]), Ok(()));
        assert_eq!(cycled(&[State, StateAndFigures, StateAndTable, Figures, Hidden, Table]), Ok(()), "every level");
        assert_eq!(cycled(&[]), Err(format!("debug_text.the levels of cycle 0 is outside 1..={MORK_DEBUG_LEVELS}")));
        assert_eq!(
            cycled(&[StateAndFigures, Hidden, StateAndFigures]),
            Err("debug_text.cycle[2] StateAndFigures is in the cycle already".into())
        );
        assert_eq!(
            cycled(&[Table, Hidden]),
            Err("debug_text.play_start StateAndFigures is not in the cycle, so play would never come back to it".into())
        );
        let window_ms = base.profiling.window_ms;
        assert!(shown(DebugTextContent { redraw_ms: 0, ..text.clone() }).is_err(), "a redraw a frame is no cadence");
        assert!(shown(DebugTextContent { redraw_ms: window_ms, ..text.clone() }).is_ok());
        assert!(
            shown(DebugTextContent { redraw_ms: window_ms + 1, ..text.clone() }).is_err(),
            "a window would pass between two readings of the resident bytes"
        );
        assert!(shown(DebugTextContent { profile_shown_ms: 0, ..text.clone() }).is_err(), "a path never seen");
        assert!(shown(DebugTextContent { profile_shown_ms: MAX_DEBUG_TEXT_MS, ..text.clone() }).is_ok());
        let settings = DebugTextContent { cycle: vec![StateAndFigures, Table, Hidden], ..text.clone() }.settings();
        assert_eq!(settings.cycle_length, 3);
        assert_eq!(settings.cycle[..3], [StateAndFigures, Table, Hidden]);
        assert_eq!((settings.play_start, settings.redraw_ms), (text.play_start, text.redraw_ms));
    }

    #[test]
    fn a_hold_takes_a_time_a_player_can_tell_from_a_press_and_wait_for() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let held = |hold_ms: u32| {
            ClientContent { controls: ControlsContent { hold_ms, ..base.controls.clone() }, ..base.clone() }.validate()
        };
        assert!(held(MIN_HOLD_MS).is_ok() && held(MAX_HOLD_MS).is_ok());
        let quick = held(MIN_HOLD_MS - 1).expect_err("quicker than a tap");
        assert!(quick.contains("controls.hold_ms 99 is outside 100..=2000"), "{quick}");
        assert!(held(MAX_HOLD_MS + 1).is_err());
    }

    #[test]
    fn a_mouse_turns_the_player_once_around_within_its_bounds_of_counts() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let counted = |full_turn_counts: u32| {
            let mouse = MouseContent { full_turn_counts, ..base.controls.mouse };
            ClientContent { controls: ControlsContent { mouse, ..base.controls.clone() }, ..base.clone() }.validate()
        };
        assert!(counted(MIN_MOUSE_FULL_TURN_COUNTS).is_ok() && counted(MAX_MOUSE_FULL_TURN_COUNTS).is_ok());
        let coarse = counted(MIN_MOUSE_FULL_TURN_COUNTS - 1).expect_err("coarser than a degree a count");
        assert!(coarse.contains("controls.mouse.full_turn_counts 359 is outside 360..=1000000"), "{coarse}");
        assert!(counted(MAX_MOUSE_FULL_TURN_COUNTS + 1).is_err());
    }

    #[test]
    fn the_base_clients_actor_kind_is_one_of_the_actor_kinds_or_none_for_a_mix() {
        let base_client = ClientContent::load(&base()).expect("the base client content loads");
        let actors = super::super::tests_support::base_shared().actors;
        let of_kind = |kind: Option<&str>| {
            let world = ClientWorldContent { actor_kind: kind.map(str::to_owned), ..base_client.world.clone() };
            let content = ClientContent { world, ..base_client.clone() };
            content.validate().and_then(|()| content.actor_kind(&actors))
        };
        assert_eq!(of_kind(None), Ok(None));
        assert_eq!(of_kind(Some(&actors.player)), Ok(Some(actors.player_kind())));
        assert!(of_kind(Some("t:nobody")).is_err(), "no kind is keyed so");
        assert!(of_kind(Some("not a key")).is_err());
    }

    #[test]
    fn the_counts_by_kind_add_up_to_the_crowd_and_are_of_kinds_that_exist() {
        let base_client = ClientContent::load(&base()).expect("the base client content loads");
        let actors = super::super::tests_support::base_shared().actors;
        let player = actors.player.clone();
        let counted = |actors_in_all: u32, kind: Option<&str>, counts: &[(&str, u32)]| {
            let world = ClientWorldContent {
                actors: actors_in_all,
                actor_kind: kind.map(str::to_owned),
                actor_counts: counts.iter().map(|&(key, count)| (key.to_owned(), count)).collect(),
                ..base_client.world.clone()
            };
            let content = ClientContent { world, ..base_client.clone() };
            content.validate().and_then(|()| content.actor_counts(&actors))
        };
        assert_eq!(counted(5, None, &[]), Ok([0; MORK_MAX_ACTOR_KINDS]), "no counts, none by kind");
        let found = counted(5, None, &[(&player, 5)]).expect("a crowd of players");
        assert_eq!(found[usize::from(actors.player_kind())], 5);
        assert_eq!(found.iter().sum::<u32>(), 5);
        assert!(counted(6, None, &[(&player, 5)]).is_err(), "they add up to the crowd");
        assert!(counted(5, Some(&player), &[(&player, 5)]).is_err(), "and name no one kind beside them");
        assert!(counted(5, None, &[("t:nobody", 5)]).is_err(), "no kind is keyed so");
    }

    #[test]
    fn a_view_distance_lies_inside_the_world_and_what_the_session_holds() {
        let view_distance =
            |centre: &str, horizontal: u32, vertical: u32| client_with(1280, centre, (horizontal, vertical), 8);
        assert!(view_distance("[0, 1, 0]", 8, 8).is_ok());
        assert!(view_distance("[0, 1000000, 0]", 8, 8).is_err(), "above the world");
        assert!(view_distance(&format!("[{}, 1, 0]", i32::MAX), 8, 8).is_err(), "past the world's edge");
        assert!(view_distance("[0, 1, 0]", WORLD_HEIGHT_METRES + 1, 8).is_err());
        assert!(
            view_distance("[0, 1, 0]", 256, 48).is_ok(),
            "67 by 67 by 13 chunks with the ring, the view trial's top"
        );
        let slots = view_distance("[0, 1, 0]", 280, 48)
            .expect_err("73 by 73 by 13 chunks, with the ring, are more than a session's slots");
        assert!(slots.contains("the view distance's chunks"), "{slots}");
        let pages = |per_column: u32| {
            let content = view_distance("[0, 1, 0]", 128, 48).expect("a client");
            let world = ClientWorldContent { mesh_pages_per_column: [per_column; COARSE_LEVELS + 1], ..content.world };
            ClientContent { world, ..content }.validate()
        };
        assert!(pages(MAX_MESH_PAGES / (35 * 35)).is_ok());
        assert!(pages(MAX_MESH_PAGES / (35 * 35) + 1).is_err(), "more pages than a session's meshes fill");
        assert!(pages(0).is_err());
    }

    /// `content/local/view_distance.ts`'s shape, stated here so that a tree of another view tests the same.
    fn offering() -> ViewDistanceContent {
        let view = |horizontal_m, vertical_m| ExtentContent { horizontal_m, vertical_m };
        ViewDistanceContent {
            offers: vec![view(64, 48), view(128, 96), view(184, 96)],
            default: view(128, 96),
            coarse: vec![[0.375, 0.625], [0.5625, 0.75], [0.75, 0.875]],
            default_coarse: [0.5625, 0.75],
            fog_starts: vec![0.5, 0.625, 0.75],
            default_fog_start: 0.625,
        }
    }

    /// The base client seeing as `change` has `offering`.
    fn offered(change: impl FnOnce(&mut ViewDistanceContent)) -> Result<(), String> {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let mut view_distance = offering();
        change(&mut view_distance);
        ClientContent { world: ClientWorldContent { view_distance, ..base.world.clone() }, ..base }.validate()
    }

    #[test]
    fn the_view_distances_offered_are_few_grow_and_have_the_default_among_them() {
        let view = |horizontal_m, vertical_m| ExtentContent { horizontal_m, vertical_m };
        let offers =
            |offers: &[ExtentContent]| offered(|views| (views.offers, views.default) = (offers.to_vec(), offers[0]));
        assert_eq!(offered(|_| {}), Ok(()));
        let none = offered(|views| views.offers.clear()).expect_err("nothing to see by");
        assert!(none.contains("the view distances of offers 0 is outside 1..=8"), "{none}");
        let many = |count| (1..=count).map(|step| view(8 * step, 8)).collect::<Vec<_>>();
        assert_eq!(offers(&many(8)), Ok(()));
        assert!(offers(&many(9)).is_err_and(|why| why.contains("9 is outside 1..=8")));
        assert_eq!(offers(&[view(64, 48), view(96, 48)]), Ok(()), "no farther up and down");
        for second in [view(64, 64), view(56, 64), view(96, 40)] {
            let why = offers(&[view(64, 48), second]).expect_err("does not grow");
            assert!(why.contains("offers[1] does not grow"), "{why}");
        }
        assert_eq!(offers(&[view(8, 0)]), Ok(()), "a chunk's edge is the shortest a window draws");
        let short = offers(&[view(7, 8)]).expect_err("the fog would end at the camera");
        assert!(short.contains("offers[].horizontal_m 7 is outside 8.."), "{short}");
        let absent = offered(|views| views.default = view(128, 48)).expect_err("not offered");
        assert!(absent.contains("default, 128 m by 48 m, is not one of offers"), "{absent}");
    }

    #[test]
    fn the_coarse_options_are_few_each_finer_than_the_one_before_and_have_the_default_among_them() {
        let options = |coarse: &[CoarseShares]| {
            offered(|views| (views.coarse, views.default_coarse) = (coarse.to_vec(), coarse[0]))
        };
        let none = offered(|views| views.coarse.clear()).expect_err("no option");
        assert!(none.contains("the options of coarse 0 is outside 1..=4"), "{none}");
        let many = |count: u32| (0..count).map(|step| [f64::from(step), f64::from(step)]).collect::<Vec<_>>();
        assert_eq!(options(&many(4)), Ok(()), "a step may start at the camera or past the view");
        assert!(options(&many(5)).is_err_and(|why| why.contains("5 is outside 1..=4")));
        for shares in [[0.75, 0.5], [-0.25, 0.5], [0.5, f64::NAN], [0.5, f64::INFINITY]] {
            assert!(options(&[shares]).is_err_and(|why| why.contains("coarse[0]")), "{shares:?}");
        }
        for pair in [[[0.5, 0.75], [0.5, 0.75]], [[0.5, 0.75], [0.25, 0.875]], [[0.5, 0.75], [0.625, 0.625]]] {
            assert!(options(&pair).is_err_and(|why| why.contains("coarse[1] does not start farther out")), "{pair:?}");
        }
        assert_eq!(options(&[[0.5, 0.75], [0.5, 0.875]]), Ok(()), "one step may stay where it was");
        let absent = offered(|views| views.default_coarse = [0.5, 0.75]).expect_err("not offered");
        assert!(absent.contains("default_coarse [0.5, 0.75] is not one of coarse"), "{absent}");
    }

    #[test]
    fn the_fog_starts_are_few_shares_short_of_the_views_end_each_farther_out_with_the_default_among_them() {
        let starts = |starts: &[f32]| {
            offered(|views| (views.fog_starts, views.default_fog_start) = (starts.to_vec(), starts[0]))
        };
        let none = offered(|views| views.fog_starts.clear()).expect_err("no option");
        assert!(none.contains("the options of fog_starts 0 is outside 1..=4"), "{none}");
        assert_eq!(starts(&[0.0, 0.25, 0.5, 1.0 - f32::EPSILON]), Ok(()), "from the camera to just short of the end");
        assert!(starts(&[0.0, 0.25, 0.5, 0.75, 0.875]).is_err_and(|why| why.contains("5 is outside 1..=4")));
        for share in [1.0, 1.5, -0.25, f32::NAN, f32::INFINITY] {
            let why = starts(&[0.5, share]).expect_err("not a share the fog can start at");
            assert!(why.contains("fog_starts[1]") && why.contains("divides by the span"), "{share}: {why}");
        }
        for second in [0.5, 0.25] {
            let why = starts(&[0.5, second]).expect_err("does not start farther out");
            assert!(why.contains("fog_starts[1] does not start farther out"), "{why}");
        }
        let absent = offered(|views| views.default_fog_start = 0.375).expect_err("not offered");
        assert!(absent.contains("default_fog_start 0.375 is not one of fog_starts"), "{absent}");
    }

    #[test]
    fn every_view_distance_offered_is_one_a_session_holds_at_the_finest_coarse_option() {
        let view = |horizontal_m, vertical_m| ExtentContent { horizontal_m, vertical_m };
        // 184 by 96 m is 49 by 49 by 25 chunks with the ring, 192 by 96 m 51 by 51 by 25, past a session's slots.
        let past = offered(|views| views.offers.push(view(192, 96))).expect_err("an offer no session holds");
        assert!(past.contains("offers[3]: the view distance's chunks"), "{past}");
        // At the default option the pages stay within a session's, and at the finest they do not.
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let held = |coarse: Vec<CoarseShares>| {
            let view_distance = ViewDistanceContent {
                offers: vec![view(128, 48)],
                default: view(128, 48),
                default_coarse: coarse[0],
                coarse,
                fog_starts: vec![0.625],
                default_fog_start: 0.625,
            };
            let world = ClientWorldContent { view_distance, mesh_pages_per_column: [250, 1, 1], ..base.world.clone() };
            ClientContent { world, ..base.clone() }.validate()
        };
        assert_eq!(held(vec![[0.0, 0.0]]), Ok(()));
        let pages = held(vec![[0.0, 0.0], [1.5, 1.5]]).expect_err("the finest option's pages");
        assert!(pages.contains("offers[0]: the view distance's mesh pages"), "{pages}");
    }

    #[test]
    fn a_coarser_level_fills_no_more_pages_of_a_column() {
        let paged = |mesh_pages_per_column| {
            let base = ClientContent::load(&base()).expect("the base client content loads");
            ClientContent { world: ClientWorldContent { mesh_pages_per_column, ..base.world.clone() }, ..base }
                .validate()
        };
        assert_eq!(paged([8, 8, 8]), Ok(()));
        for grows in [[8, 9, 1], [8, 4, 5]] {
            assert!(paged(grows).is_err_and(|why| why.contains("mesh_pages_per_column")), "{grows:?}");
        }
    }

    #[test]
    fn a_window_must_have_a_size_and_an_edit_a_spare_slot() {
        let client = |width: u32, spare: u32| client_with(width, "[0, 1, 0]", (8, 8), spare);
        assert!(client(1280, 8).is_ok());
        assert!(client(0, 8).is_err());
        assert!(client(1_000_000, 8).is_err());
        let room = MAX_SLOTS - CONE_SLOT_RESERVE;
        assert!(client(1280, room - 75).is_ok(), "5 by 5 by 3 chunks kept");
        assert!(client(1280, room - 74).is_err(), "more slots than a session holds beside the cone jobs' reserve");
        assert!(client(1280, 0).is_err(), "an edit needs a spare slot to be built in");
    }

    #[test]
    fn a_pump_does_some_of_each_work_and_no_more_than_it_can() {
        let base = ClientContent::load(&base()).expect("the base client content loads").pump;
        assert!(base.validate().is_ok());
        assert!(MorkPumpLimits { mesh_checks: 0, ..base }.validate().is_err(), "nothing would be meshed");
        assert!(MorkPumpLimits { held_changes: MAX_HELD_CHANGES_PER_PUMP, ..base }.validate().is_ok());
        assert!(MorkPumpLimits { held_changes: MAX_HELD_CHANGES_PER_PUMP + 1, ..base }.validate().is_err());
        assert!(MorkPumpLimits { events: MAX_PUMP_WORK + 1, ..base }.validate().is_err());
    }

    #[test]
    fn the_content_cache_keeps_from_4_entries_to_its_bound() {
        let entries = |content_cache_entries: u32| {
            let content = client_with(1280, "[0, 1, 0]", (8, 8), 8).expect("a client");
            ClientContent { content_cache_entries, ..content }.validate()
        };
        assert!(entries(MIN_CONTENT_CACHE_ENTRIES).is_ok() && entries(MAX_CONTENT_CACHE_ENTRIES).is_ok());
        let few = entries(MIN_CONTENT_CACHE_ENTRIES - 1).expect_err("fewer than the floor");
        assert!(few.contains("content_cache_entries 3 is outside 4..=4096"), "{few}");
        assert!(entries(MAX_CONTENT_CACHE_ENTRIES + 1).is_err());
    }

    #[test]
    fn profiling_keeps_a_frame_besides_the_one_under_way_a_window_and_a_profile_within_bounds() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        // Redrawn every millisecond, so that the shortest window is one the debug text's cadence fits.
        let debug_text = DebugTextContent { redraw_ms: 1, ..base.debug_text.clone() };
        let profiled = |profiling: MorkProfiling| {
            let content = ClientContent { profiling, debug_text: debug_text.clone(), ..base.clone() };
            content.validate()
        };
        let kept = base.profiling;
        assert!(profiled(kept).is_ok());
        assert!(profiled(MorkProfiling { frames_kept: 2, window_ms: 1, profiles_kept: 1 }).is_ok());
        let one = profiled(MorkProfiling { frames_kept: 1, ..kept }).expect_err("the frame under way alone");
        assert!(one.contains("profiling.frames_kept 1 is outside 2..="), "{one}");
        assert!(profiled(MorkProfiling { frames_kept: MAX_FRAMES_KEPT, ..kept }).is_ok());
        assert!(profiled(MorkProfiling { frames_kept: MAX_FRAMES_KEPT + 1, ..kept }).is_err());
        assert!(profiled(MorkProfiling { window_ms: 0, ..kept }).is_err(), "a window of no time holds no frame");
        assert!(profiled(MorkProfiling { window_ms: MAX_FIGURES_WINDOW_MS + 1, ..kept }).is_err());
        assert!(profiled(MorkProfiling { profiles_kept: 0, ..kept }).is_err(), "the profile just written is kept");
        assert!(profiled(MorkProfiling { profiles_kept: MAX_PROFILES_KEPT + 1, ..kept }).is_err());
    }

    #[test]
    fn remote_easing_holds_each_field_to_its_bounds() {
        let base = ClientContent::load(&base()).expect("the base client content loads");
        let eased = |remote_easing: MorkRemoteEasing| {
            ClientContent { world: ClientWorldContent { remote_easing, ..base.world.clone() }, ..base.clone() }
                .validate()
        };
        let shipped = base.world.remote_easing;
        assert_eq!(shipped.turn_left_percent, 5);
        assert!(eased(shipped).is_ok());
        assert!(eased(MorkRemoteEasing { blend_per_s: 0, ..shipped }).is_err());
        assert!(eased(MorkRemoteEasing { blend_per_s: MAX_REMOTE_BLEND_PER_S, ..shipped }).is_ok());
        assert!(eased(MorkRemoteEasing { blend_per_s: MAX_REMOTE_BLEND_PER_S + 1, ..shipped }).is_err());
        let zero = eased(MorkRemoteEasing { turn_left_percent: 0, ..shipped }).expect_err("a jump at every word");
        assert!(zero.contains("world.remote_easing.turn_left_percent 0 is outside 1..=99"), "{zero}");
        assert!(eased(MorkRemoteEasing { turn_left_percent: 1, ..shipped }).is_ok());
        assert!(eased(MorkRemoteEasing { turn_left_percent: MAX_TURN_LEFT_PERCENT, ..shipped }).is_ok());
        let hundred = eased(MorkRemoteEasing { turn_left_percent: MAX_TURN_LEFT_PERCENT + 1, ..shipped })
            .expect_err("a gap that never closes");
        assert!(hundred.contains("world.remote_easing.turn_left_percent 100 is outside 1..=99"), "{hundred}");
        assert!(eased(MorkRemoteEasing { step_ms: 0, ..shipped }).is_err());
        assert!(eased(MorkRemoteEasing { step_ms: MAX_STEP_EASE_MS, ..shipped }).is_ok());
        assert!(eased(MorkRemoteEasing { step_ms: MAX_STEP_EASE_MS + 1, ..shipped }).is_err());
        assert!(eased(MorkRemoteEasing { snap_m: 0, ..shipped }).is_err());
        assert!(eased(MorkRemoteEasing { snap_m: MAX_REMOTE_SNAP_M, ..shipped }).is_ok());
        assert!(eased(MorkRemoteEasing { snap_m: MAX_REMOTE_SNAP_M + 1, ..shipped }).is_err());
    }
}
