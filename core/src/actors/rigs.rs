//! The actor kinds a client can draw, each a figure and its mesh, loaded from skelly-assets' files
//! into the content block: a mob, a humanoid rig with its mesh, or a doll, its parts assembled on its
//! rig. Everything a pump will assume of a kind is checked here, so a pump never meets content it
//! cannot compose.

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use super::arena::Arena;
use super::assemble::assemble;
use super::doll::{Doll, RoleMap};
use super::files;
use super::glb::Mesh;
use super::manifest::DollFiles;
use super::rig::{Body, Humanoid, LoadError, positive};

/// The most bones a rig may have. A palette row holds as many transforms as the loaded rig with the
/// most bones (`Rigs::max_bones`).
pub const MAX_BONES: usize = 64;

/// Where one mob's files are: as the release's manifest names them (`manifest::Manifest::mob_files`),
/// or as the conformance fixtures keep them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MobFiles {
    pub name: String,
    pub body: PathBuf,
    pub clips: PathBuf,
    pub mesh: PathBuf,
}

impl MobFiles {
    /// The kind `name` with all its files in `dir`, as the conformance fixtures keep them.
    pub fn flat(dir: &Path, name: &str) -> Self {
        Self {
            name: name.to_string(),
            body: dir.join(format!("{name}.body.json")),
            clips: dir.join(format!("{name}.clips.json")),
            mesh: dir.join(format!("{name}.glb")),
        }
    }
}

/// What a kind is loaded from: a mob's files, or a doll's with the clips its roles play and the eye
/// height of the kind, which the doll's standing eye is checked against.
#[allow(clippy::large_enum_variant)] // one per kind, on the heap for the length of a load
#[derive(Clone, Debug, PartialEq)]
pub enum KindFiles {
    Mob(MobFiles),
    Doll {
        /// The kind's key in content, which an error about its eye names.
        kind: String,
        files: DollFiles,
        roles: RoleMap,
        /// Metres above the feet, the kind's habitus's.
        eye_height: f64,
    },
}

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
    fn load(arena: &Arena<'a>, files: &KindFiles) -> Result<Self, LoadError> {
        match files {
            KindFiles::Mob(files) => Self::load_mob(arena, files),
            KindFiles::Doll { kind, files, roles, eye_height } => {
                let doll = Doll::load(arena, files, roles)?;
                doll.check_eye(kind, *eye_height)?;
                let mesh = assemble(arena, files, &doll.rig)?;
                Ok(Self { name: doll.name, figure: Figure::Doll(doll), mesh })
            }
        }
    }

    fn load_mob(arena: &Arena<'a>, files: &MobFiles) -> Result<Self, LoadError> {
        let name = &files.name;
        let humanoid = Humanoid::from_json(arena, &files::text(&files.body)?, &files::text(&files.clips)?)
            .map_err(|e| LoadError(format!("{name}: {e}")))?;
        let mesh = Mesh::from_glb(arena, &files::bytes(&files.mesh)?).map_err(|e| LoadError(format!("{name}: {e}")))?;
        if mesh.bones != humanoid.body.names {
            return Err(LoadError(format!("{name}: the mesh's bones differ from the body's")));
        }
        if humanoid.body.bones.len() > MAX_BONES {
            return Err(LoadError(format!("{name}: {} bones, more than {MAX_BONES}", humanoid.body.bones.len())));
        }
        let walk = &humanoid.walk;
        let (Some(stride_metres), Some(cycles), Some(_)) = (walk.stride_metres, walk.cycles, walk.idle_blend_speed)
        else {
            return Err(LoadError(format!("{name}: the walk states no strideMetres, cycles or idleBlendSpeed")));
        };
        if humanoid.attack.hit_at.is_none() {
            return Err(LoadError(format!("{name}: the attack states no hitAtSimSeconds")));
        }
        let stride_metres = positive(format_args!("{name}: the walk's strideMetres"), stride_metres)?;
        let cycles = positive(format_args!("{name}: the walk's cycles"), cycles)?;
        Ok(Self {
            name: arena.str(name)?,
            figure: Figure::Mob { humanoid, stride_metres, gait_period: TAU * cycles },
            mesh,
        })
    }
}

impl Rigs<'_> {
    /// The bytes `load` places for `files`, as they are now.
    pub fn footprint(files: &[KindFiles]) -> Result<usize, LoadError> {
        Arena::measure(|arena| Rigs::load(arena, files).map(drop))
    }
}

impl<'a> Rigs<'a> {
    /// Loads every kind of `files`, in order, into `arena`.
    pub fn load(arena: &Arena<'a>, files: &[KindFiles]) -> Result<Self, LoadError> {
        let kinds = arena.collect(files.iter(), |files| Kind::load(arena, files))?;
        Ok(Self {
            kinds,
            max_bones: kinds.iter().map(|kind| kind.figure.body().bones.len()).max().unwrap_or(0),
            max_extents: kinds.iter().map(|kind| kind.figure.body().extents.len()).max().unwrap_or(0),
        })
    }
}
