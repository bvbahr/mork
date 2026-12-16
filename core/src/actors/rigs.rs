//! The actor kinds a client can draw, each a figure and its mesh, loaded from skelly-assets' files
//! into the content block: a mob, a humanoid rig with its mesh, or a doll, its parts assembled on its
//! rig. Everything a pump will assume of a kind is checked here, so a pump never meets content it
//! cannot compose.

use std::f64::consts::TAU;

use super::arena::Arena;
use super::assemble::assemble;
use super::doll::Doll;
use super::files;
use super::glb::Mesh;
use super::lod::{self, Lods};
use super::manifest::{KindFiles, MobFiles};
use super::rig::{Body, Humanoid, LoadError, positive};
use crate::content::within;

/// The most bones a rig may have. A palette row holds as many transforms as the loaded rig with the
/// most bones (`Rigs::max_bones`).
pub const MAX_BONES: usize = 64;

/// A kind's poser.
#[allow(clippy::large_enum_variant)] // one per kind in the content block: a few hundred bytes in all
#[derive(Clone, Copy)]
pub enum Figure<'a> {
    Mob {
        humanoid: Humanoid<'a>,
        stride_metres: f64,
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

#[derive(Clone, Copy)]
pub struct Kind<'a> {
    pub name: &'a str,
    pub figure: Figure<'a>,
    pub mesh: Mesh<'a>,
    /// The mesh at each distance level beyond the first, nearest first.
    pub lods: Lods<'a>,
}

#[derive(Clone, Copy)]
pub struct Rigs<'a> {
    pub kinds: &'a [Kind<'a>],
    /// The largest rig's bones, which a palette row and the compose scratch are sized for.
    pub max_bones: usize,
    /// The largest rig's extent boxes, which the ground fit's scratch is sized for.
    pub max_extents: usize,
}

impl<'a> Kind<'a> {
    fn load(arena: &Arena<'a>, files: &KindFiles, lod_keeps: &[f64]) -> Result<Self, LoadError> {
        match files {
            KindFiles::Mob(files) => Self::load_mob(arena, files, lod_keeps),
            KindFiles::Doll { kind, files, doll_content, eye_height } => {
                let doll = Doll::load(arena, files, doll_content)?;
                doll.validate_eye_height(kind, *eye_height)?;
                let mesh = assemble(arena, files, &doll.rig)?;
                let lods = lod::derive(arena, &mesh, lod_keeps).map_err(|e| e.prefixed(doll.name))?;
                Ok(Self { name: doll.name, figure: Figure::Doll(doll), mesh, lods })
            }
        }
    }

    fn load_mob(arena: &Arena<'a>, files: &MobFiles, lod_keeps: &[f64]) -> Result<Self, LoadError> {
        let name = &files.name;
        let humanoid = Humanoid::from_json(arena, &files::text(&files.body)?, &files::text(&files.clips)?)
            .map_err(|e| LoadError::Broken(format!("{name}: {e}")))?;
        within("bones", humanoid.body.bones.len(), MAX_BONES)
            .map_err(|why| LoadError::Broken(format!("{name}: {why}")))?;
        let mesh = Mesh::from_glb(arena, &files::bytes(&files.mesh)?)
            .map_err(|e| LoadError::Broken(format!("{name}: {e}")))?;
        if mesh.bones != humanoid.body.names {
            return Err(LoadError::Broken(format!("{name}: the mesh's bones differ from the body's")));
        }
        let walk = &humanoid.walk;
        let (Some(stride_metres), Some(cycles), Some(_)) = (walk.stride_metres, walk.cycles, walk.idle_blend_speed)
        else {
            return Err(LoadError::Broken(format!(
                "{name}: the walk states no strideMetres, cycles or idleBlendSpeed"
            )));
        };
        if humanoid.attack.hit_at.is_none() {
            return Err(LoadError::Broken(format!("{name}: the attack states no hitAtSimSeconds")));
        }
        let stride_metres = positive(format_args!("{name}: the walk's strideMetres"), stride_metres)?;
        let cycles = positive(format_args!("{name}: the walk's cycles"), cycles)?;
        let lods = lod::derive(arena, &mesh, lod_keeps).map_err(|e| e.prefixed(name))?;
        Ok(Self {
            name: arena.str(name)?,
            figure: Figure::Mob { humanoid, stride_metres, gait_period: TAU * cycles },
            mesh,
            lods,
        })
    }
}

impl Rigs<'_> {
    /// The bytes `load` places for `files` and `lod_keeps`, as they are now.
    pub fn footprint(files: &[KindFiles], lod_keeps: &[f64]) -> Result<usize, LoadError> {
        Arena::measure(|arena| Rigs::load(arena, files, lod_keeps).map(drop))
    }
}

impl<'a> Rigs<'a> {
    /// Loads every kind of `files`, in order, into `arena`, each kind's mesh derived at each of `lod_keeps`, the
    /// share of its triangles a level keeps (`lod::derive`).
    pub fn load(arena: &Arena<'a>, files: &[KindFiles], lod_keeps: &[f64]) -> Result<Self, LoadError> {
        let kinds = arena.collect(files.iter(), |files| Kind::load(arena, files, lod_keeps))?;
        Ok(Self {
            kinds,
            max_bones: kinds.iter().map(|kind| kind.figure.body().bones.len()).max().unwrap_or(0),
            max_extents: kinds.iter().map(|kind| kind.figure.body().extents.len()).max().unwrap_or(0),
        })
    }
}
