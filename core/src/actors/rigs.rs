//! The actor kinds a client can draw, each a humanoid rig and its mesh, loaded from skelly-assets'
//! files into the content block. Everything a pump will assume of a kind is checked here, so a
//! pump never meets content it cannot compose.

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use super::arena::Arena;
use super::glb::Mesh;
use super::rig::{Humanoid, LoadError, positive};

/// The most bones a rig may have. A palette row holds as many transforms as the loaded rig with the
/// most bones (`Rigs::max_bones`).
pub const MAX_BONES: usize = 64;

/// Where one kind's files are.
pub struct KindFiles {
    pub name: String,
    pub body: PathBuf,
    pub clips: PathBuf,
    pub mesh: PathBuf,
}

impl KindFiles {
    /// The kind `name` of the unpacked pack `pack` under `assets`, as skelly-assets lays a pack out.
    pub fn in_pack(assets: &Path, pack: &str, name: &str) -> Self {
        let pack = assets.join(pack);
        Self {
            name: name.to_string(),
            body: pack.join("actors").join(format!("{name}.body.json")),
            clips: pack.join("actors").join(format!("{name}.clips.json")),
            mesh: pack.join("assets/models/actors").join(format!("{name}.glb")),
        }
    }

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

#[derive(Clone, Copy)]
pub struct Kind<'a> {
    pub name: &'a str,
    pub figure: Humanoid<'a>,
    pub mesh: Mesh<'a>,
    pub stride_metres: f64,
    /// Gait phase over one span of the walk clip; the phase wraps at it, so it never grows coarse.
    pub gait_period: f64,
}

#[derive(Clone, Copy)]
pub struct Rigs<'a> {
    pub kinds: &'a [Kind<'a>],
    /// The largest rig's bones, which a palette row and the compose scratch are sized for.
    pub max_bones: usize,
    /// The largest rig's extent boxes, which the ground fit's scratch is sized for.
    pub max_extents: usize,
}

fn read(path: &Path) -> Result<Vec<u8>, LoadError> {
    std::fs::read(path).map_err(|e| LoadError(format!("{}: {e}", path.display())))
}

fn text(path: &Path) -> Result<String, LoadError> {
    String::from_utf8(read(path)?).map_err(|e| LoadError(format!("{}: {e}", path.display())))
}

impl<'a> Kind<'a> {
    fn load(arena: &Arena<'a>, files: &KindFiles) -> Result<Self, LoadError> {
        let name = &files.name;
        let figure = Humanoid::from_json(arena, &text(&files.body)?, &text(&files.clips)?)
            .map_err(|e| LoadError(format!("{name}: {e}")))?;
        let mesh = Mesh::from_glb(arena, &read(&files.mesh)?).map_err(|e| LoadError(format!("{name}: {e}")))?;
        if mesh.bones != figure.body.names {
            return Err(LoadError(format!("{name}: the mesh's bones differ from the body's")));
        }
        if figure.body.bones.len() > MAX_BONES {
            return Err(LoadError(format!("{name}: {} bones, more than {MAX_BONES}", figure.body.bones.len())));
        }
        let walk = &figure.walk;
        let (Some(stride_metres), Some(cycles), Some(_)) = (walk.stride_metres, walk.cycles, walk.idle_blend_speed)
        else {
            return Err(LoadError(format!("{name}: the walk states no strideMetres, cycles or idleBlendSpeed")));
        };
        if figure.attack.hit_at.is_none() {
            return Err(LoadError(format!("{name}: the attack states no hitAtSimSeconds")));
        }
        let stride_metres = positive(format_args!("{name}: the walk's strideMetres"), stride_metres)?;
        let cycles = positive(format_args!("{name}: the walk's cycles"), cycles)?;
        Ok(Self { name: arena.str(name)?, figure, mesh, stride_metres, gait_period: TAU * cycles })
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
            max_bones: kinds.iter().map(|kind| kind.figure.body.bones.len()).max().unwrap_or(0),
            max_extents: kinds.iter().map(|kind| kind.figure.body.extents.len()).max().unwrap_or(0),
        })
    }
}
