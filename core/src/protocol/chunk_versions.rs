//! A version for each of the chunks a build changed besides that of its `Build::at`, which `BuildOutcome::Landed`
//! tells. Each chunk is held as its step from that one, which both ends know from the build, whatever either
//! planned of it.

use crate::build::MAX_EDIT_CHUNKS;
use crate::world::ChunkPos;

/// Most chunks a build changes besides that of its `Build::at`: a plan's voxels are that voxel, or one of its owner
/// and the owner's six neighbours, so they are of `MAX_EDIT_CHUNKS` chunks at most.
pub const MAX_OTHER_CHUNKS: usize = 3;
const _: () = assert!(MAX_OTHER_CHUNKS + 1 == MAX_EDIT_CHUNKS);

/// The step codes: 0 in a place that holds no chunk, else one past the place of the step among the 3 × 3 × 3 round
/// a chunk.
const STEPS: u8 = 27;
/// The code of no step at all, which names no other chunk.
const NO_STEP: u8 = 14;

/// Up to `MAX_OTHER_CHUNKS` chunks round one, none of them twice, each with a version, never 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChunkVersions {
    /// The step code of each, 0 past the last.
    steps: [u8; MAX_OTHER_CHUNKS],
    versions: [u32; MAX_OTHER_CHUNKS],
}

/// The code of the step from `of` to `chunk`, when that is another chunk at most one away along each axis.
fn step_code(of: ChunkPos, chunk: ChunkPos) -> Option<u8> {
    let step = [chunk.x.wrapping_sub(of.x), chunk.y.wrapping_sub(of.y), chunk.z.wrapping_sub(of.z)];
    let [x, y, z] = step.map(|part| u8::try_from(part.wrapping_add(1)).ok().filter(|&part| part < 3));
    let code = 1 + x? + 3 * y? + 9 * z?;
    (code != NO_STEP).then_some(code)
}

/// The chunk a step of `code` from `of` leads to.
fn stepped(of: ChunkPos, code: u8) -> ChunkPos {
    let place = i32::from(code - 1);
    let [x, y, z] = [place % 3, place / 3 % 3, place / 9].map(|part| part - 1);
    ChunkPos::new(of.x.wrapping_add(x), of.y.wrapping_add(y), of.z.wrapping_add(z))
}

impl ChunkVersions {
    pub const NONE: Self = Self { steps: [0; MAX_OTHER_CHUNKS], versions: [0; MAX_OTHER_CHUNKS] };

    /// Adds a chunk as the wire tells it. `false`, with nothing added, for a step code that leads to no other chunk
    /// round one, a chunk held already, a version 0, and where `MAX_OTHER_CHUNKS` are held.
    #[must_use]
    pub(super) fn push_wire(&mut self, code: u8, version: u32) -> bool {
        let sound = (1..=STEPS).contains(&code) && code != NO_STEP && version != 0 && !self.steps.contains(&code);
        let Some(at) = self.steps.iter().position(|&held| held == 0).filter(|_| sound) else { return false };
        self.steps[at] = code;
        self.versions[at] = version;
        true
    }

    /// The step code and version of each chunk held.
    pub(super) fn wire(&self) -> impl Iterator<Item = (u8, u32)> + use<> {
        self.steps.into_iter().zip(self.versions).take_while(|&(code, _)| code != 0)
    }

    /// Notes `version` of `chunk`, keeping the newest told of it. `false`, with nothing noted, for a chunk that is
    /// `of` or lies further from it than a build reaches, and where `MAX_OTHER_CHUNKS` others are held.
    #[must_use]
    pub fn note(&mut self, of: ChunkPos, chunk: ChunkPos, version: u32) -> bool {
        let Some(code) = step_code(of, chunk) else { return false };
        let Some(at) = self.steps.iter().position(|&held| held == code || held == 0) else { return false };
        self.steps[at] = code;
        self.versions[at] = self.versions[at].max(version);
        true
    }

    /// The version held of `chunk`, if one is.
    pub fn version(&self, of: ChunkPos, chunk: ChunkPos) -> Option<u32> {
        let code = step_code(of, chunk)?;
        let at = self.steps.iter().position(|&held| held == code)?;
        Some(self.versions[at])
    }

    /// Each chunk held, round `of`, with its version.
    pub fn iter(&self, of: ChunkPos) -> impl Iterator<Item = (ChunkPos, u32)> + use<> {
        self.wire().map(move |(code, version)| (stepped(of, code), version))
    }

    /// Those held of chunks `keep` says.
    #[must_use]
    pub fn kept(&self, of: ChunkPos, mut keep: impl FnMut(ChunkPos) -> bool) -> Self {
        let mut kept = Self::NONE;
        for (chunk, version) in self.iter(of).filter(|&(chunk, _)| keep(chunk)) {
            let noted = kept.note(of, chunk, version);
            debug_assert!(noted, "no more than were held");
        }
        kept
    }
}
