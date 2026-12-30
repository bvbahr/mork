//! The actor kinds a client can draw, each a figure and its mesh, loaded from skelly-assets' files
//! into the content block: a mob, a humanoid rig with its mesh, or a doll, its parts assembled on its
//! rig. Everything a pump will assume of a kind is checked here, so a pump never meets content it
//! cannot compose.

use std::f64::consts::TAU;

use super::arena::Arena;
use super::assemble::assemble;
use super::doll::Doll;
use super::figure;
use super::files;
use super::glb::Mesh;
use super::lod::{self, Lods};
use super::manifest::{FigureFiles, KindFiles, MobFiles};
use super::rig::{Body, Humanoid, Idle, LoadError, positive};
use super::table::MorkActorMesh;
use crate::content::{ActorLodLevel, ActorPoseRate, within};
use crate::protocol::LONGEST_DEED_CLIP_SECONDS;

/// The most bones a rig may have. A palette row holds as many transforms as the loaded rig with the
/// most bones (`Rigs::max_bones`).
pub const MAX_BONES: usize = 64;

/// Every actor posed every pump, at any distance: what rigs pose by until `Rigs::with_far_pose` says otherwise.
const EVERY_PUMP: ActorPoseRate = ActorPoseRate { far_from_m: u32::MAX, every: 1 };

/// A kind's poser.
#[allow(clippy::large_enum_variant)] // one per kind in the content block: a few hundred bytes in all
#[derive(Clone, Copy)]
pub enum Figure<'a> {
    Mob {
        humanoid: Humanoid<'a>,
        stride_metres: f64,
        /// Distance travelled over one full span of the walk clip (`stride_metres * cycles`).
        clip_distance: f64,
        /// Gait phase over one span of the walk clip; the phase wraps at it, so it never grows coarse.
        gait_period: f64,
    },
    Doll(Doll<'a>),
}

impl<'a> Figure<'a> {
    pub fn body(&self) -> &Body<'a> {
        match self {
            Self::Mob { humanoid, .. } => &humanoid.body,
            Self::Doll(doll) => &doll.rig.body,
        }
    }
}

/// One bone's vertices at rest, across the kind's mesh and every derived LOD level: their bounding
/// box's middle and the furthest distance from it to any of those vertices, or a negative radius
/// when the bone owns no vertices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoneSphere {
    pub centre: [f32; 3],
    pub radius: f32,
}

#[derive(Clone, Copy)]
pub struct Kind<'a> {
    pub name: &'a str,
    pub figure: Figure<'a>,
    pub mesh: Mesh<'a>,
    /// The mesh at each distance level beyond the first, nearest first.
    pub lods: Lods<'a>,
    /// One rest bounding sphere per bone of `figure.body()`, across `mesh` and `lods`.
    pub bone_spheres: &'a [BoneSphere],
}

#[derive(Clone, Copy)]
pub struct Rigs<'a> {
    pub kinds: &'a [Kind<'a>],
    /// The largest rig's bones, which a palette row and the compose scratch are sized for.
    pub max_bones: usize,
    /// The largest rig's extent boxes, which the ground fit's scratch is sized for.
    pub max_extents: usize,
    /// The distance in metres from which an actor is drawn at each level beyond the first, nearest first: one for
    /// each level every kind's `lods` holds.
    lod_from_m: &'a [f64],
    /// How often an actor far from the eye is posed (`with_far_pose`).
    far_pose: ActorPoseRate,
    /// The most vertices of a mesh drawn depth first (`with_depth_first`).
    depth_first_vertices: u32,
}

impl<'a> Kind<'a> {
    fn load(arena: &Arena<'a>, files: &KindFiles, lod_keeps: &[f64]) -> Result<Self, LoadError> {
        match files {
            KindFiles::Mob(files) => Self::load_mob(arena, files, lod_keeps),
            KindFiles::Figure(files) => Self::load_figure(arena, files, lod_keeps),
            KindFiles::Doll { kind, files, doll_content, eye_height } => {
                let doll = Doll::load(arena, files, doll_content)?;
                doll.validate_eye_height(kind, *eye_height)?;
                let mesh = assemble(arena, files, &doll.rig)?;
                let lods = lod::derive(arena, &mesh, lod_keeps).map_err(|e| e.prefixed(doll.name))?;
                let bone_spheres = bone_spheres(arena, doll.rig.body.bones.len(), &mesh, &lods)?;
                Ok(Self { name: doll.name, figure: Figure::Doll(doll), mesh, lods, bone_spheres })
            }
        }
    }

    fn load_mob(arena: &Arena<'a>, files: &MobFiles, lod_keeps: &[f64]) -> Result<Self, LoadError> {
        let name = &files.name;
        let humanoid = Humanoid::from_json(arena, &files::text(&files.body)?, &files::text(&files.clips)?)
            .map_err(|e| LoadError::Broken(format!("{name}: {e}")))?;
        let mesh = Mesh::from_glb(arena, &files::bytes(&files.mesh)?)
            .map_err(|e| LoadError::Broken(format!("{name}: {e}")))?;
        Self::finish_mob(arena, name, &humanoid, mesh, lod_keeps)
    }

    fn load_figure(arena: &Arena<'a>, files: &FigureFiles, lod_keeps: &[f64]) -> Result<Self, LoadError> {
        let name = &files.name;
        let (humanoid, mesh) = figure::load(arena, &files.mesh).map_err(|e| e.prefixed(name))?;
        Self::finish_mob(arena, name, &humanoid, mesh, lod_keeps)
    }

    fn finish_mob(
        arena: &Arena<'a>,
        name: &str,
        humanoid: &Humanoid<'a>,
        mesh: Mesh<'a>,
        lod_keeps: &[f64],
    ) -> Result<Self, LoadError> {
        within("bones", humanoid.body.bones.len(), MAX_BONES)
            .map_err(|why| LoadError::Broken(format!("{name}: {why}")))?;
        if mesh.bones != humanoid.body.names {
            return Err(LoadError::Broken(format!("{name}: the mesh's bones differ from the body's")));
        }
        if let Idle::Loop(idle) = &humanoid.idle {
            if !idle.looping || idle.frames.is_empty() {
                return Err(LoadError::Broken(format!("{name}: the idle is not a non-empty looping clip")));
            }
            positive(format_args!("{name}: the idle's span"), idle.span)?;
        }
        let walk = &humanoid.walk;
        let (Some(stride_metres), Some(cycles), Some(idle_blend_speed)) =
            (walk.stride_metres, walk.cycles, walk.idle_blend_speed)
        else {
            return Err(LoadError::Broken(format!(
                "{name}: the walk states no strideMetres, cycles or idleBlendSpeed"
            )));
        };
        if humanoid.attack.hit_at.is_none() {
            return Err(LoadError::Broken(format!("{name}: the attack states no hitAtSimSeconds")));
        }
        let attack_seconds = humanoid.attack.duration;
        if attack_seconds > LONGEST_DEED_CLIP_SECONDS {
            return Err(LoadError::Broken(format!(
                "{name}: an attack of {attack_seconds} s, longer than the {LONGEST_DEED_CLIP_SECONDS} s a swing's age \
                 is told for at the fastest tick rate"
            )));
        }
        let stride_metres = positive(format_args!("{name}: the walk's strideMetres"), stride_metres)?;
        let cycles = positive(format_args!("{name}: the walk's cycles"), cycles)?;
        positive(format_args!("{name}: the walk's idleBlendSpeed"), idle_blend_speed)?;
        let clip_distance = positive(format_args!("{name}: the walk's clip distance"), stride_metres * cycles)?;
        let gait_period = positive(format_args!("{name}: the walk's gait period"), TAU * cycles)?;
        validate_mob_lower_body(name, humanoid)?;
        let lods = lod::derive(arena, &mesh, lod_keeps).map_err(|e| e.prefixed(name))?;
        let bone_spheres = bone_spheres(arena, humanoid.body.bones.len(), &mesh, &lods)?;
        Ok(Self {
            name: arena.str(name)?,
            figure: Figure::Mob { humanoid: *humanoid, stride_metres, clip_distance, gait_period },
            mesh,
            lods,
            bone_spheres,
        })
    }
}

fn validate_mob_lower_body(name: &str, humanoid: &Humanoid<'_>) -> Result<(), LoadError> {
    let Some(lower) = humanoid.lower_body else {
        return Ok(());
    };
    positive(format_args!("{name}: lower_body yaw_limit"), lower.yaw_limit)?;
    if lower.spine.is_empty() {
        return Err(LoadError::Broken(format!("{name}: lower_body spine must not be empty")));
    }
    let mut prev: Option<usize> = None;
    let mut share_sum = 0.0;
    for share in lower.spine {
        if share.bone >= humanoid.body.bones.len() {
            return Err(LoadError::Broken(format!("{name}: lower_body spine bone {} out of range", share.bone)));
        }
        if humanoid.body.bones[share.bone].parent.is_none() {
            return Err(LoadError::Broken(format!(
                "{name}: lower_body spine bone {} is the root",
                humanoid.body.names[share.bone]
            )));
        }
        if let Some(prev_bone) = prev {
            let mut cur = humanoid.body.bones[share.bone].parent;
            let mut descends = false;
            while let Some(p) = cur {
                if p == prev_bone {
                    descends = true;
                    break;
                }
                cur = humanoid.body.bones[p].parent;
            }
            if !descends {
                return Err(LoadError::Broken(format!(
                    "{name}: lower_body spine bone {} is not a descendant of {}",
                    humanoid.body.names[share.bone], humanoid.body.names[prev_bone]
                )));
            }
        }
        positive(format_args!("{name}: lower_body spine share"), share.share)?;
        if let Some(joint) = &humanoid.body.bones[share.bone].joint {
            let deg = (lower.yaw_limit * share.share).to_degrees();
            if -joint.twist[0] < deg || joint.twist[1] < deg {
                return Err(LoadError::Broken(format!(
                    "{name}: lower_body spine bone {} twists {} to {} degrees, short of ±{deg:.2} degrees",
                    humanoid.body.names[share.bone], joint.twist[0], joint.twist[1]
                )));
            }
        }
        share_sum += share.share;
        prev = Some(share.bone);
    }
    if (share_sum - 1.0).abs() > 1e-4 {
        return Err(LoadError::Broken(format!("{name}: lower_body spine shares sum to {share_sum}, expected 1.0")));
    }
    Ok(())
}

/// One rest sphere per bone across `mesh` and every level of `lods`, matching `actors_cull_bone_spheres`.
fn bone_spheres<'a>(
    arena: &Arena<'a>,
    bones: usize,
    mesh: &Mesh<'_>,
    lods: &Lods<'_>,
) -> Result<&'a [BoneSphere], LoadError> {
    let meshes = std::iter::once(mesh).chain(lods.levels.iter());
    arena.collect(0..bones, |bone| {
        let mut low = [f32::INFINITY; 3];
        let mut high = [f32::NEG_INFINITY; 3];
        for level in meshes.clone() {
            for vertex in level.vertices {
                if vertex.bone as usize != bone {
                    continue;
                }
                for axis in 0..3 {
                    low[axis] = low[axis].min(vertex.position[axis]);
                    high[axis] = high[axis].max(vertex.position[axis]);
                }
            }
        }
        if low[0] > high[0] {
            return Ok(BoneSphere { centre: [0.0; 3], radius: -1.0 });
        }
        let centre: [f32; 3] = std::array::from_fn(|axis| f32::midpoint(low[axis], high[axis]));
        let mut furthest = 0.0_f32;
        for level in meshes.clone() {
            for vertex in level.vertices {
                if vertex.bone as usize != bone {
                    continue;
                }
                let d: [f32; 3] = std::array::from_fn(|axis| vertex.position[axis] - centre[axis]);
                furthest = furthest.max(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
            }
        }
        Ok(BoneSphere { centre, radius: furthest.sqrt() })
    })
}

impl Rigs<'_> {
    /// The bytes `load` places for `files` and `lods`, as they are now.
    pub fn footprint(files: &[KindFiles], lods: &[ActorLodLevel]) -> Result<usize, LoadError> {
        Arena::measure(|arena| Rigs::load(arena, files, lods).map(drop))
    }

    /// The meshes each kind is drawn by: its own, then one for each level of `load`'s `lods`.
    pub const fn levels(&self) -> usize {
        self.lod_from_m.len() + 1
    }

    /// The level an actor of kind `kind` is drawn at when it stands `offset` metres from the eye: the last level
    /// whose distance it has reached, or the first, for a kind whose mesh cannot be told apart by part
    /// (`Lods::mixed_bone_faces`).
    pub fn level_at(&self, kind: usize, offset: [f32; 3]) -> usize {
        if self.kinds[kind].lods.mixed_bone_faces {
            return 0;
        }
        let squared = squared_length(offset);
        self.lod_from_m.iter().take_while(|&&from| squared >= from * from).count()
    }

    /// Whether an actor standing `offset` metres from the eye is posed once in `pose_every` pumps, not each: it
    /// stands at or past the far distance, and the rate is below every pump.
    pub fn is_far(&self, offset: [f32; 3]) -> bool {
        let from = f64::from(self.far_pose.far_from_m);
        self.far_pose.every > 1 && squared_length(offset) >= from * from
    }

    /// The pumps between the poses of an actor that is far.
    pub const fn pose_every(&self) -> u32 {
        self.far_pose.every
    }

    /// These rigs, posing the actors far from the eye as `rate` says. Every pump poses each actor until it is given.
    #[must_use]
    pub const fn with_far_pose(self, rate: ActorPoseRate) -> Self {
        Self { far_pose: rate, ..self }
    }

    /// These rigs, their kinds of at most `vertices` vertices drawn depth first by their own mesh
    /// (`ClientWorldContent::actor_depth_first_vertices`). None is until it is given.
    #[must_use]
    pub const fn with_depth_first(self, vertices: u32) -> Self {
        Self { depth_first_vertices: vertices, ..self }
    }

    /// Kind `kind`'s mesh at level `level`: 0 is the kind's own, each next one derived from it. `None` for no such
    /// kind, and past the last level.
    #[allow(clippy::cast_possible_truncation)] // a loaded mesh's counts fit u32
    pub fn mesh_view(&self, kind: usize, level: usize) -> Option<MorkActorMesh> {
        let kind = self.kinds.get(kind)?;
        let mesh = match level.checked_sub(1) {
            None => &kind.mesh,
            Some(derived) => kind.lods.levels.get(derived)?,
        };
        let vertex_count = mesh.vertices.len() as u32;
        Some(MorkActorMesh {
            vertices: mesh.vertices.as_ptr(),
            vertex_count,
            indices: mesh.indices.as_ptr(),
            index_count: mesh.indices.len() as u32,
            bones: kind.figure.body().bones.len() as u32,
            // A derived mesh stands for a far actor, which covers few pixels and so has little light to save.
            depth_first: u8::from(level == 0 && vertex_count <= self.depth_first_vertices),
        })
    }
}

/// The square of the length of `offset`, in f64.
fn squared_length(offset: [f32; 3]) -> f64 {
    offset.iter().map(|&metres| f64::from(metres).powi(2)).sum()
}

impl<'a> Rigs<'a> {
    /// Loads every kind of `files`, in order, into `arena`, each kind's mesh derived at each of `lods`: the share
    /// of its triangles a level keeps (`lod::derive`), and the distance from which an actor is drawn by it.
    pub fn load(arena: &Arena<'a>, files: &[KindFiles], lods: &[ActorLodLevel]) -> Result<Self, LoadError> {
        let keeps: Vec<f64> = lods.iter().map(|level| level.keeps).collect();
        let kinds = arena.collect(files.iter(), |files| Kind::load(arena, files, &keeps))?;
        let lod_from_m = arena.collect(lods.iter(), |level| Ok::<_, LoadError>(f64::from(level.from_m)))?;
        Ok(Self {
            kinds,
            max_bones: kinds.iter().map(|kind| kind.figure.body().bones.len()).max().unwrap_or(0),
            max_extents: kinds.iter().map(|kind| kind.figure.body().extents.len()).max().unwrap_or(0),
            lod_from_m,
            far_pose: EVERY_PUMP,
            depth_first_vertices: 0,
        })
    }

    /// Builds rigs directly from synthetic `kinds` in memory (one mesh level, posed every pump until
    /// `with_far_pose` says otherwise), for pure module tests.
    #[cfg(test)]
    pub(super) fn from_kinds(kinds: &'a [Kind<'a>]) -> Self {
        Self {
            kinds,
            max_bones: kinds.iter().map(|kind| kind.figure.body().bones.len()).max().unwrap_or(0),
            max_extents: kinds.iter().map(|kind| kind.figure.body().extents.len()).max().unwrap_or(0),
            lod_from_m: &[],
            far_pose: EVERY_PUMP,
            depth_first_vertices: 0,
        }
    }
}
