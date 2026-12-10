//! The never-darker check on the GPU (slice/night DESIGN part 5, D-DN5S2O3ILYK6OQWP): a check
//! run's picture, read back pixel by pixel as the light each pixel's colour is built from and the
//! point it shows, judged against the sim's light there. The sim's light is found afresh from the
//! replica, never from what the picture drew: each chunk's neighbourhood flooded again, each
//! carried light's grid flooded again from its carrier, so a picture darkened however its inputs
//! were made fails. The replica must be what the frame drew, so only a settled frame is judged.

// Voxel coordinates of points a view distance from the eye are a few thousand, and a grid's side a
// few dozen: every cast between them, floats and indices is exact, and an index is checked
// non-negative before it is cast.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use crate::actors::position::{MAX_MOVE_METRES, MorkPosition};
use crate::session::{LIGHT_SLOTS, NO_SLOT, OPEN_TOPS};
use crate::world::coords::{EDGE, VOXELS_PER_METRE};
use crate::world::light::{
    ActorBox, CARRIED_GRID_SIDE, CARRIED_LIGHT_BYTES, ColumnTops, LightVolume, MAX_LIGHT, SkyLevels, carried_corner,
    grid_index, perceived_with,
};
use crate::world::{ChunkPos, VoxelPos};

use super::{NO_ENTRY, Replica};

/// How far below the sim's level a pixel may be drawn and pass: float noise between the shader's
/// level and the sim's whole one, as the spike's check allowed.
pub const LEVEL_TOLERANCE: f32 = 0.02;

/// How near a voxel's side, in voxels, a point is too near to say which voxel it shows; and how near
/// a side's plane the eye is to see that side edge-on.
pub const EDGE_MARGIN: f64 = 0.01;

/// One pixel of a check run's picture: the brightest channel of the light its colour is built
/// from, before the shading by facing, linear, under the frame's light curve; and the point it
/// shows, in metres from the eye.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkLightSample {
    pub brightness: f32,
    pub seen: [f32; 3],
}

/// The frame a check run's picture was drawn from: where the eye was, the view's `settle_epoch`
/// and `clock_tick`, and the exponent of the light curve the shaders drew by.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkLightFrame {
    pub eye: MorkPosition,
    pub settle_epoch: u64,
    pub clock_tick: u64,
    pub light_exponent: f32,
}

/// What the check found. Unless `settled`, the frame was not judged and the rest is 0.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkLightCheck {
    pub settled: u8,
    /// Pixels judged, and of those, ones the sim lights.
    pub judged: u32,
    pub lit: u32,
    /// Pixels too near a voxel's edge to say which voxel they show, or showing none that is open.
    pub skipped: u32,
    /// Pixels in a chunk the client does not hold.
    pub outside: u32,
    /// Pixels drawn darker than the sim by more than `LEVEL_TOLERANCE`.
    pub darker: u32,
    /// The most levels a pixel was drawn below the sim, and the voxel it showed.
    pub worst: f32,
    pub worst_voxel: [i32; 3],
}

/// A sample's place in the check's order: by chunk, so that each neighbourhood is flooded once.
#[derive(Clone, Copy, Debug, Default)]
struct Order {
    chunk: [i32; 3],
    index: u32,
}

/// A frame the check cannot judge: a sample that is no pixel of a picture the core can read, or
/// more of them than the check was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadSamples;

/// What the check keeps, made once when the core is started for checks, for at most `pixels`
/// samples a frame.
pub struct LightCheck {
    order: Vec<Order>,
    volume: LightVolume,
    actor_box: ActorBox,
    /// The carried lights' grids, flooded afresh, and their lowest corners.
    grids: Vec<u8>,
    corners: Vec<VoxelPos>,
}

impl LightCheck {
    pub fn new(pixels: u32) -> Self {
        Self {
            order: Vec::with_capacity(pixels as usize),
            volume: LightVolume::new(),
            actor_box: ActorBox::new(),
            grids: vec![0; LIGHT_SLOTS as usize * CARRIED_LIGHT_BYTES],
            corners: Vec::with_capacity(LIGHT_SLOTS as usize),
        }
    }

    /// The bytes it keeps.
    pub fn bytes(pixels: u32) -> usize {
        pixels as usize * size_of::<Order>() + LIGHT_SLOTS as usize * CARRIED_LIGHT_BYTES
    }

    /// The carried level at `v`: the brightest of the grids there.
    fn carried(&self, v: VoxelPos) -> u8 {
        let side = CARRIED_GRID_SIDE as i32;
        self.corners.iter().enumerate().fold(0, |most, (at, corner)| {
            let [x, y, z] = [v.x - corner.x, v.y - corner.y, v.z - corner.z];
            if [x, y, z].iter().all(|&d| (0..side).contains(&d)) {
                let grid = &self.grids[at * CARRIED_LIGHT_BYTES..];
                most.max(grid[grid_index(x as usize, y as usize, z as usize)])
            } else {
                most
            }
        })
    }
}

/// The point a sample shows, in world voxels.
fn voxel_point(eye: &MorkPosition, seen: [f32; 3]) -> [f64; 3] {
    let per_metre = f64::from(VOXELS_PER_METRE);
    std::array::from_fn(|axis| {
        f64::from(eye.chunk[axis]) * EDGE as f64 + (f64::from(eye.offset[axis]) + f64::from(seen[axis])) * per_metre
    })
}

/// The level a pixel of linear brightness `brightness` was drawn at, under a light curve of `exponent`.
fn drawn_level(brightness: f32, exponent: f32) -> f32 {
    f32::from(MAX_LIGHT) * brightness.powf(1.0 / exponent)
}

impl Replica {
    /// Judges `samples`, a picture drawn from `frame`, under the sky the sim perceives by at its
    /// tick, `sky`. A frame is judged only while the replica is settled at the epoch it was drawn
    /// at: every change to what a frame draws moves the epoch, so the replica is then what it drew.
    pub fn check_light(
        &self,
        check: &mut LightCheck,
        frame: &MorkLightFrame,
        samples: &[MorkLightSample],
        sky: SkyLevels,
    ) -> Result<MorkLightCheck, BadSamples> {
        let exponent = frame.light_exponent;
        let fits = samples.len() <= check.order.capacity() && exponent.is_finite() && exponent > 0.0;
        if !fits || !frame.eye.is_valid() || !samples.iter().all(|sample| self.within_view(&frame.eye, sample)) {
            return Err(BadSamples);
        }
        if self.ending || !self.settled() || frame.settle_epoch != self.settle_epoch {
            return Ok(MorkLightCheck::default());
        }
        let mut out = MorkLightCheck { settled: 1, ..MorkLightCheck::default() };
        if !self.flood_carried(check) {
            // A carrier's box is not all held: its light cannot be found afresh.
            return Ok(MorkLightCheck::default());
        }
        check.order.clear();
        check.order.extend(samples.iter().enumerate().map(|(index, sample)| {
            let point = voxel_point(&frame.eye, sample.seen);
            let chunk = point.map(|at| (at.floor() as i32).div_euclid(EDGE as i32));
            Order { chunk, index: index as u32 }
        }));
        check.order.sort_unstable_by_key(|order| order.chunk);
        let mut from = 0;
        while from < check.order.len() {
            let chunk = check.order[from].chunk;
            let to = from + check.order[from..].iter().take_while(|order| order.chunk == chunk).count();
            if self.flood_neighbourhood(&mut check.volume, ChunkPos::new(chunk[0], chunk[1], chunk[2])) {
                for at in from..to {
                    let sample = samples[check.order[at].index as usize];
                    judge(check, &mut out, &frame.eye, sample, sky, exponent);
                }
            } else {
                out.outside += (to - from) as u32;
            }
            from = to;
        }
        Ok(out)
    }

    /// Whether `sample` is a pixel the check can read: a brightness of 0 to 1, a point within the
    /// view distance of the eye's chunk, one chunk over for the held volume's centre lagging it.
    fn within_view(&self, eye: &MorkPosition, sample: &MorkLightSample) -> bool {
        let brightness = sample.brightness;
        if !(0.0..=1.0).contains(&brightness)
            || !sample.seen.iter().all(|d| d.is_finite() && d.abs() <= MAX_MOVE_METRES)
        {
            return false;
        }
        let Some(within) = self.within else { return true };
        let point = voxel_point(eye, sample.seen);
        let chunks: [i32; 3] = std::array::from_fn(|axis| {
            let at = (point[axis].floor() as i32).div_euclid(EDGE as i32);
            (at - eye.chunk[axis]).abs()
        });
        chunks[0] <= within.horizontal + 1 && chunks[2] <= within.horizontal + 1 && chunks[1] <= within.vertical + 1
    }

    /// Floods every published carried light's grid afresh from its carrier, as held; false when one
    /// carrier's box is not all held.
    fn flood_carried(&self, check: &mut LightCheck) -> bool {
        let (table, width) = (self.api.table(), self.api.width());
        check.corners.clear();
        for job in self.carriers() {
            let Some(job) = job else { return false };
            let tops = job.columns.map(|column| if column == NO_SLOT { &OPEN_TOPS } else { self.settled_tops(column) });
            check.actor_box.begin(job.body, tops);
            for (n, source) in job.sources.into_iter().enumerate().filter(|(_, source)| *source != NO_SLOT) {
                let Some(bytes) = self.api.held_chunk(source) else { return false };
                check.actor_box.lay(n, |index| width.block(bytes, index), table);
            }
            let at = check.corners.len() * CARRIED_LIGHT_BYTES;
            check.actor_box.carried(job.eye, job.level, &mut check.grids[at..at + CARRIED_LIGHT_BYTES]);
            check.corners.push(carried_corner(job.eye));
        }
        true
    }

    /// Lays and floods the neighbourhood of the chunk at `pos` as held; false when the chunk is not
    /// held, or a column its light depends on has no tops yet.
    fn flood_neighbourhood(&self, volume: &mut LightVolume, pos: ChunkPos) -> bool {
        let Some(entry) = self.entry_of(pos).map(|index| &self.tables.entries[index]) else { return false };
        if entry.resident.is_none()
            || entry.columns.iter().any(|&column| !self.tables.columns[column as usize].is_lit())
        {
            return false;
        }
        volume.begin(pos, entry.columns.map(|column| self.settled_tops(column)));
        let (table, width) = (self.api.table(), self.api.width());
        for (n, &neighbour) in entry.neighbours.iter().enumerate().filter(|(_, n)| **n != NO_ENTRY) {
            let held = self.tables.entries[neighbour as usize].resident;
            if let Some(bytes) = held.and_then(|held| self.api.held_chunk(held.slot)) {
                volume.lay(n, width.blocks(bytes), table);
            }
        }
        volume.flood(table);
        true
    }

    /// A column record's tops, while the replica is settled.
    #[allow(unsafe_code)] // read on the API thread while no job is out to write them
    fn settled_tops(&self, column: u32) -> &ColumnTops {
        assert!(!self.pool.has_tasks_out(), "the check reads tops only while settled");
        // SAFETY: no job is out, and none is requested while the reference lives, as `self` is borrowed.
        unsafe { self.api.held_tops(column) }
    }
}

/// Judges one pixel, `sample` seen from `eye`, against the sim's light where it is: on a voxel's
/// side, the open voxel in front of it, or the dimmer of two open ones, as a coarse face is drawn
/// from the brightest of the cells on both sides (`Mesher::mesh_coarse`); inside a voxel, as an
/// actor's surface is, that voxel's. A side seen edge-on, its plane through the eye, is skipped: it
/// has no area to draw, and the pixels a rasterizer still gives it carry its corners' values
/// extrapolated, its point and its light alike, anywhere along its line.
fn judge(
    check: &LightCheck,
    out: &mut MorkLightCheck,
    eye: &MorkPosition,
    sample: MorkLightSample,
    sky: SkyLevels,
    exponent: f32,
) {
    let point = voxel_point(eye, sample.seen);
    let near = |at: f64| {
        let part = at - at.floor();
        part < EDGE_MARGIN || part > 1.0 - EDGE_MARGIN
    };
    let on: [bool; 3] = point.map(near);
    let across = on.iter().filter(|&&on| on).count();
    let edge_on =
        (0..3).any(|axis| on[axis] && f64::from(sample.seen[axis]).abs() * f64::from(VOXELS_PER_METRE) < EDGE_MARGIN);
    if across > 1 || edge_on {
        out.skipped += 1;
        return;
    }
    let inside = point.map(|at| at.floor() as i32);
    let candidates: [Option<VoxelPos>; 2] = match on.iter().position(|&on| on) {
        None => [Some(VoxelPos::new(inside[0], inside[1], inside[2])), None],
        Some(axis) => {
            let plane = point[axis].round() as i32;
            let side = |at: i32| {
                let mut voxel = inside;
                voxel[axis] = at;
                Some(VoxelPos::new(voxel[0], voxel[1], voxel[2]))
            };
            [side(plane - 1), side(plane)]
        }
    };
    let sim = candidates
        .into_iter()
        .flatten()
        .filter_map(|voxel| {
            let v = check.volume.index_of(voxel)?;
            (!check.volume.opaque(v)).then(|| (perceived_with(check.volume.light(v), sky, check.carried(voxel)), voxel))
        })
        .min_by_key(|(level, _)| *level);
    let Some((level, voxel)) = sim else {
        out.skipped += 1;
        return;
    };
    out.judged += 1;
    out.lit += u32::from(level > 0);
    let shortfall = f32::from(level) - drawn_level(sample.brightness, exponent);
    if shortfall > LEVEL_TOLERANCE {
        out.darker += 1;
    }
    if shortfall > out.worst {
        out.worst = shortfall;
        out.worst_voxel = [voxel.x, voxel.y, voxel.z];
    }
}
