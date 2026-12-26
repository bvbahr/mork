//! Standalone glTF 2.0 binary (GLB) figure reader: loads a single figure (mesh, rig, clips and `extras.mork`)
//! into the same `Humanoid` and `Mesh` forms that skelly's JSON loader produces, refusing everything outside the
//! strict rigid-skinned subset by name.

use std::collections::{BTreeSet, VecDeque};
use std::path::Path;

use serde::Deserialize;

use super::arena::Arena;
use super::files;
use super::glb::{self, FLOAT, Mesh, MeshLimits, SkinnedGltfMesh, Store, f32_of};
use super::math::{IDENTITY_Q, Mat3, Quat, Vec3, clamp, mul_mv, quat_to_mat};
use super::rig::{
    Body, Bone, Easing, Extent, Frame, Humanoid, Idle, LoadError, Look, MobLowerBody, OverlayClip, OverlayFrames,
    PoseClip, QuatOverlayFrame, RolePaths, SpineShare,
};
use super::rigs::MAX_BONES;
use crate::protocol::LONGEST_DEED_CLIP_SECONDS;

// --- Table of limits (every count and numeric bound a figure GLB file brings) ---

/// Tolerance for unit scales, unit normals, unit quaternions, identity transforms, IBMs, timestamps,
/// vertex weights, loop spans, and overlay horizontal root checks.
const TOL: f64 = 1e-5;
/// Maximum zero-padding bytes allowed past `buffers[0].byteLength` (glTF 4-byte chunk alignment).
const MAX_BIN_PADDING_BYTES: usize = 3;
/// Exact top-level structural counts enforced for the rigid single-figure subset.
const SCENE_COUNT: usize = 1;
const BUFFER_COUNT: usize = 1;
const SKIN_COUNT: usize = 1;
const MESH_NODE_COUNT: usize = 1;
/// Joint count per skin: at least 1, capped at `MAX_BONES` (64, GPU palette row capacity).
const MIN_JOINTS: usize = 1;
/// Keyframe count per animation clip: at least 2 (one interval), capped at 1024 (< 7 MB on 64 bones,
/// ~17 s at 60 Hz).
const MIN_CLIP_KEYS: usize = 2;
const MAX_CLIP_KEYS: usize = 1024;
/// Maximum spatial length (m) for any coordinate or displacement: vertex positions, joint rest local
/// translations, accumulated joint rest heads, clip root displacements (and overlay drops), and the
/// ground extents derived from vertices. Keeps IBMs within f32 precision (half-ULP <= 7.6e-6 <= TOL at
/// sqrt(3)*100 m) and guarantees finite f32 palettes across 64-bone FK, ground fit, and stacked drops.
const MAX_LENGTH_METRES: f64 = 100.0;
const LENGTH_METRES_RANGE: (f64, f64) = (-MAX_LENGTH_METRES, MAX_LENGTH_METRES);
/// Linear vertex RGBA channel bounds (`COLOR_0`), per glTF 2.0.
const COLOR_CHANNEL_RANGE: (f64, f64) = (0.0, 1.0);
/// Head look-at yaw limit (degrees): none to a half turn either way.
const LOOK_YAW_LIMIT_DEG_RANGE: (f64, f64) = (0.0, 180.0);
/// Head look-at turn rate (degrees/second): bounded so `turn_rate * dt` stays finite at every pump step.
const LOOK_TURN_RATE_DEG_PER_SECOND_RANGE: (f64, f64) = (0.0, 3600.0);
/// Physical bounds on stride length (m): tiny step to giant stride, keeping gait phase division finite.
const STRIDE_METRES_RANGE: (f64, f64) = (0.01, 100.0);
/// Physical bounds on walk-to-idle blend speed (m/s): slow creep to sprint, keeping blend ratios finite.
const IDLE_BLEND_SPEED_RANGE: (f64, f64) = (0.01, 100.0);
/// Gait cycles per walk loop: at least one full cycle, bounded so gait period stays well-conditioned.
const WALK_CYCLES_RANGE: (f64, f64) = (1.0, 64.0);
/// Uniform key spacing (s): at least 1 ms (well above `2 * TOL` so every agreeing channel rises strictly)
/// and at most 10 s (capping clip span together with `MAX_CLIP_KEYS`).
const KEY_DT_SECONDS_RANGE: (f64, f64) = (1e-3, 10.0);
/// Relative rounding allowance at `KEY_DT_SECONDS_RANGE` edges because GLB timestamps are stored in f32
/// (e.g. six keys 1 ms apart end at `0.005f32`, slightly under `0.005`).
const KEY_DT_F32_MARGIN: f64 = f32::EPSILON as f64;
/// Minimum positive walk-release ramp (s): one minimum key step so division stays well-conditioned;
/// upper bound is the clip's own duration.
const MIN_RELEASE_SECONDS: f64 = KEY_DT_SECONDS_RANGE.0;
/// Maximum attack clip duration (s): matches the longest swing age the protocol carries at the fastest
/// tick rate (`LONGEST_DEED_CLIP_SECONDS`, 65.535 s).
const MAX_ATTACK_SECONDS: f64 = LONGEST_DEED_CLIP_SECONDS;
/// Spine unwind yaw limit for `extras.mork.lowerBody` (degrees): positive, at most a quarter turn.
const LOWER_BODY_YAW_LIMIT_DEG_RANGE: (f64, f64) = (TOL, 90.0);
/// Maximum yaw unwind any single spine bone may carry (`yawLimitDeg * share`, degrees).
const LOWER_BODY_MAX_JOINT_TWIST_DEG: f64 = 45.0;

const REQUIRED_CLIPS: [&str; 4] = ["idle", "walk", "attack", "flinch"];

/// Minimal header read before the restricted schema so required extensions (e.g. Draco, which omits
/// accessor `bufferView`) are always refused by name rather than by missing-field deserialization errors.
#[derive(Deserialize)]
struct GltfExtensionsHeader {
    #[serde(default, rename = "extensionsRequired")]
    extensions_required: Vec<String>,
}

#[derive(Deserialize)]
struct GltfFigure {
    #[serde(default)]
    scene: Option<usize>,
    #[serde(default)]
    scenes: Vec<GltfScene>,
    #[serde(default)]
    buffers: Vec<GltfBuffer>,
    #[serde(default)]
    nodes: Vec<GltfNode>,
    #[serde(default)]
    skins: Vec<GltfSkin>,
    #[serde(default)]
    meshes: Vec<SkinnedGltfMesh>,
    #[serde(default)]
    animations: Vec<GltfAnimation>,
    #[serde(flatten)]
    store: Store,
}

#[derive(Deserialize)]
struct GltfScene {
    #[serde(default)]
    nodes: Vec<usize>,
    extras: Option<SceneExtras>,
}

#[derive(Deserialize)]
struct SceneExtras {
    mork: Option<MorkExtras>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MorkExtras {
    head_bone: String,
    look_at: MorkLookAt,
    ground_bones: Vec<String>,
    stride_metres: f64,
    idle_blend_speed: f64,
    hit_at_sim_seconds: f64,
    attack_release_seconds: f64,
    attack_freed_bones: Vec<String>,
    flinch_release_seconds: f64,
    flinch_freed_bones: Vec<String>,
    #[serde(default)]
    lower_body: Option<MorkLowerBody>,
    clips: MorkClips,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MorkLowerBody {
    yaw_limit_deg: f64,
    spine: Vec<MorkSpineShare>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MorkSpineShare {
    bone: String,
    share: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MorkLookAt {
    yaw_limit_deg: f64,
    turn_rate_deg_per_second: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MorkClips {
    idle: MorkIdleClip,
    walk: MorkWalkClip,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MorkIdleClip {
    span_seconds: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MorkWalkClip {
    span_seconds: f64,
    cycles: f64,
}

#[derive(Deserialize)]
struct GltfBuffer {
    #[serde(rename = "byteLength")]
    byte_length: usize,
    uri: Option<String>,
}

#[derive(Deserialize)]
struct GltfNode {
    name: Option<String>,
    #[serde(default)]
    children: Vec<usize>,
    mesh: Option<usize>,
    skin: Option<usize>,
    translation: Option<[f64; 3]>,
    rotation: Option<[f64; 4]>,
    scale: Option<[f64; 3]>,
    matrix: Option<Vec<f64>>,
    #[serde(default)]
    weights: Vec<f64>,
}

#[derive(Deserialize)]
struct GltfSkin {
    #[serde(default)]
    joints: Vec<usize>,
    skeleton: Option<usize>,
    #[serde(rename = "inverseBindMatrices")]
    inverse_bind_matrices: Option<usize>,
}

#[derive(Deserialize)]
struct GltfAnimation {
    name: Option<String>,
    #[serde(default)]
    channels: Vec<GltfChannel>,
    #[serde(default)]
    samplers: Vec<GltfSampler>,
}

#[derive(Deserialize)]
struct GltfChannel {
    sampler: usize,
    target: GltfTarget,
}

#[derive(Deserialize)]
struct GltfTarget {
    node: Option<usize>,
    path: String,
}

fn linear() -> String {
    "LINEAR".to_owned()
}

#[derive(Deserialize)]
struct GltfSampler {
    input: usize,
    output: usize,
    #[serde(default = "linear")]
    interpolation: String,
}

fn fail<T>(file: &str, message: impl std::fmt::Display) -> Result<T, LoadError> {
    Err(LoadError::Broken(format!("{file}: {message}")))
}

/// `value`, when it is finite and within `[lo, hi]`.
fn in_range(file: &str, what: impl std::fmt::Display, value: f64, (lo, hi): (f64, f64)) -> Result<f64, LoadError> {
    if value.is_finite() && (lo..=hi).contains(&value) {
        Ok(value)
    } else {
        fail(file, format!("{what} is {value}, outside {lo}..={hi}"))
    }
}

fn quat_mul(a: &Quat, b: &Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn quat_conj(q: &Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}

fn normalize_unit_quat(q: [f64; 4]) -> Option<Quat> {
    if !q.iter().all(|c| c.is_finite()) {
        return None;
    }
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if !len.is_finite() || (len - 1.0).abs() > TOL {
        return None;
    }
    Some([q[0] / len, q[1] / len, q[2] / len, q[3] / len])
}

fn normalize_quat_unchecked(q: Quat) -> Quat {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
}

/// Resolved skeleton in parent-first bone order.
struct Skeleton {
    names: Vec<String>,
    parent_bone: Vec<Option<usize>>,
    bone_of_skin_joint: Vec<usize>,
    bone_of_node: Vec<Option<usize>>,
    q_world: Vec<Quat>,
    head: Vec<Vec3>,
}

/// Loads a standalone figure GLB from disk into `arena`.
pub fn load<'a>(arena: &Arena<'a>, path: &Path) -> Result<(Humanoid<'a>, Mesh<'a>), LoadError> {
    let bytes = files::bytes(path)?;
    from_glb(arena, &path.display().to_string(), &bytes)
}

/// Parses a standalone figure GLB from `bytes` into `arena`, naming `file` in any refusal.
pub fn from_glb<'a>(arena: &Arena<'a>, file: &str, bytes: &[u8]) -> Result<(Humanoid<'a>, Mesh<'a>), LoadError> {
    from_glb_counted(arena, file, bytes, &mut 0)
}

fn from_glb_counted<'a>(
    arena: &Arena<'a>,
    file: &str,
    bytes: &[u8],
    reach_steps: &mut usize,
) -> Result<(Humanoid<'a>, Mesh<'a>), LoadError> {
    let (json, bin) = glb::chunks(bytes).map_err(|e| e.prefixed(file))?;
    let header: GltfExtensionsHeader =
        serde_json::from_slice(json).map_err(|e| LoadError::Broken(format!("{file}: glb json: {e}")))?;
    if !header.extensions_required.is_empty() {
        return fail(file, format!("uses unsupported extensionsRequired: {}", header.extensions_required.join(", ")));
    }
    let gltf: GltfFigure =
        serde_json::from_slice(json).map_err(|e| LoadError::Broken(format!("{file}: glb json: {e}")))?;
    let bin_data = validate_buffer(file, &gltf.buffers, bin)?;
    let extras = extract_extras(file, &gltf)?;
    let skeleton = resolve_skeleton(file, &gltf, bin_data, reach_steps)?;
    let names = arena.collect(skeleton.names.iter(), |name| arena.str(name))?;
    let mesh_limits = MeshLimits { max_coord: MAX_LENGTH_METRES, color_range: COLOR_CHANNEL_RANGE, tol: TOL };
    let mesh = glb::read_skinned_rigid_mesh(
        arena,
        file,
        &gltf.store,
        bin_data,
        &gltf.meshes,
        &skeleton.bone_of_skin_joint,
        names,
        &mesh_limits,
    )?;
    let body = build_body(arena, file, &skeleton, names, &mesh, extras)?;
    let lower_body = build_lower_body(arena, file, &body, extras)?;
    let (idle, walk, attack, flinch) = decode_clips(arena, file, &gltf, bin_data, &skeleton, &body, extras)?;
    let humanoid = Humanoid {
        body,
        idle: Idle::Loop(idle),
        walk,
        attack,
        flinch,
        lower_body,
        roles: RolePaths { walk: arena.str("walk")?, attack: arena.str("attack")?, flinch: arena.str("flinch")? },
    };
    Ok((humanoid, mesh))
}

fn validate_buffer<'b>(file: &str, buffers: &[GltfBuffer], bin: &'b [u8]) -> Result<&'b [u8], LoadError> {
    if buffers.len() != BUFFER_COUNT {
        return fail(file, format!("needs exactly {BUFFER_COUNT} buffer, found {}", buffers.len()));
    }
    let buffer = &buffers[0];
    if buffer.uri.is_some() {
        return fail(file, "buffer 0 must not carry a uri");
    }
    if buffer.byte_length > bin.len() || bin.len() - buffer.byte_length > MAX_BIN_PADDING_BYTES {
        return fail(
            file,
            format!("buffer 0 byteLength {} does not match BIN chunk length {}", buffer.byte_length, bin.len()),
        );
    }
    if bin[buffer.byte_length..].iter().any(|&b| b != 0) {
        return fail(file, "BIN chunk padding contains a non-zero byte");
    }
    Ok(&bin[..buffer.byte_length])
}

fn extract_extras<'g>(file: &str, gltf: &'g GltfFigure) -> Result<&'g MorkExtras, LoadError> {
    if gltf.scenes.len() != SCENE_COUNT || gltf.scene.unwrap_or(0) != 0 {
        return fail(file, format!("needs exactly {SCENE_COUNT} scene, found {}", gltf.scenes.len()));
    }
    gltf.scenes[0]
        .extras
        .as_ref()
        .and_then(|e| e.mork.as_ref())
        .ok_or_else(|| LoadError::Broken(format!("{file}: scene 0 misses extras.mork")))
}

fn is_identity_node(node: &GltfNode) -> bool {
    if node.matrix.is_some() {
        return false;
    }
    let t_ok = node.translation.is_none_or(|t| t.iter().all(|c| c.is_finite() && c.abs() <= TOL));
    let r_ok = node.rotation.is_none_or(|q| {
        q.iter().all(|c| c.is_finite())
            && q[0].abs() <= TOL
            && q[1].abs() <= TOL
            && q[2].abs() <= TOL
            && (q[3].abs() - 1.0).abs() <= TOL
    });
    let s_ok = node.scale.is_none_or(|s| s.iter().all(|c| c.is_finite() && (c - 1.0).abs() <= TOL));
    t_ok && r_ok && s_ok
}

/// Validates the node graph (bounds, single parent, acyclicity) iteratively so untrusted files cannot loop.
fn node_parents(file: &str, nodes: &[GltfNode]) -> Result<Vec<Option<usize>>, LoadError> {
    let mut parent_of = vec![None; nodes.len()];
    for (p, node) in nodes.iter().enumerate() {
        for &child in &node.children {
            if child >= nodes.len() {
                return fail(file, format!("node {p} child {child} is out of range ({} nodes)", nodes.len()));
            }
            if child == p {
                return fail(file, format!("node hierarchy contains a cycle at node {p}"));
            }
            if parent_of[child].is_some() {
                return fail(file, format!("node {child} has more than one parent"));
            }
            parent_of[child] = Some(p);
        }
    }
    // 0 = unvisited, 1 = on current path, 2 = verified acyclic.
    let mut state = vec![0u8; nodes.len()];
    for start in 0..nodes.len() {
        if state[start] != 0 {
            continue;
        }
        let mut at = Some(start);
        while let Some(cur) = at {
            if state[cur] == 1 {
                return fail(file, format!("node hierarchy contains a cycle at node {cur}"));
            }
            if state[cur] == 2 {
                break;
            }
            state[cur] = 1;
            at = parent_of[cur];
        }
        let mut mark = Some(start);
        while let Some(cur) = mark {
            if state[cur] == 2 {
                break;
            }
            state[cur] = 2;
            mark = parent_of[cur];
        }
    }
    Ok(parent_of)
}

fn validate_mesh_node(
    file: &str,
    nodes: &[GltfNode],
    parent_of: &[Option<usize>],
    is_joint: &[bool],
) -> Result<usize, LoadError> {
    let mut mesh_node = None;
    for (idx, node) in nodes.iter().enumerate() {
        if node.mesh.is_some() {
            if mesh_node.is_some() {
                return fail(
                    file,
                    format!("needs exactly {MESH_NODE_COUNT} mesh node, found more than {MESH_NODE_COUNT}"),
                );
            }
            mesh_node = Some(idx);
        } else if node.skin.is_some() {
            return fail(file, format!("node {idx} carries a skin without a mesh"));
        }
    }
    let Some(mesh_idx) = mesh_node else {
        return fail(file, format!("needs exactly {MESH_NODE_COUNT} mesh node, found 0"));
    };
    let node = &nodes[mesh_idx];
    if node.mesh != Some(0) || node.skin != Some(0) {
        return fail(file, format!("mesh node {mesh_idx} must reference mesh 0 and skin 0"));
    }
    if is_joint[mesh_idx] {
        return fail(file, format!("mesh node {mesh_idx} must not also be a skin joint"));
    }
    if !node.weights.is_empty() {
        return fail(
            file,
            format!("mesh node {mesh_idx} has {} morph weights, which are not supported", node.weights.len()),
        );
    }
    let mut cur = Some(mesh_idx);
    while let Some(at) = cur {
        if !is_identity_node(&nodes[at]) {
            return fail(file, format!("mesh node {mesh_idx} (or ancestor {at}) is not identity"));
        }
        cur = parent_of[at];
    }
    Ok(mesh_idx)
}

fn is_reached_from_bitmap(target: usize, is_root: &[bool], parent_of: &[Option<usize>], steps: &mut usize) -> bool {
    let mut cur = Some(target);
    while let Some(at) = cur {
        *steps += 1;
        if is_root[at] {
            return true;
        }
        cur = parent_of[at];
    }
    false
}

fn validate_scene_reachability(
    file: &str,
    scene_nodes: &[usize],
    nodes: &[GltfNode],
    parent_of: &[Option<usize>],
    mesh_idx: usize,
    root_node: usize,
    steps: &mut usize,
) -> Result<(), LoadError> {
    let mut is_root = vec![false; nodes.len()];
    for &root in scene_nodes {
        *steps += 1;
        if root >= nodes.len() {
            return fail(file, format!("scene 0 node {root} is out of range ({} nodes)", nodes.len()));
        }
        is_root[root] = true;
    }
    if !is_reached_from_bitmap(mesh_idx, &is_root, parent_of, steps) {
        return fail(file, format!("scene 0 nodes do not reach mesh node {mesh_idx}"));
    }
    if !is_reached_from_bitmap(root_node, &is_root, parent_of, steps) {
        let name = nodes[root_node].name.as_deref().unwrap_or("");
        return fail(file, format!("scene 0 nodes do not reach root joint {name} (node {root_node})"));
    }
    Ok(())
}

fn validate_skin_skeleton(
    file: &str,
    skeleton: Option<usize>,
    node_count: usize,
    parent_of: &[Option<usize>],
    root_node: usize,
) -> Result<(), LoadError> {
    let Some(skel) = skeleton else { return Ok(()) };
    if skel >= node_count {
        return fail(file, format!("skin 0 skeleton node {skel} is out of range ({node_count} nodes)"));
    }
    let mut cur = Some(root_node);
    while let Some(at) = cur {
        if at == skel {
            return Ok(());
        }
        cur = parent_of[at];
    }
    fail(file, format!("skin 0 skeleton node {skel} is neither root joint node {root_node} nor an ancestor of it"))
}

fn resolve_skeleton(file: &str, gltf: &GltfFigure, bin: &[u8], reach_steps: &mut usize) -> Result<Skeleton, LoadError> {
    if gltf.skins.len() != SKIN_COUNT {
        return fail(file, format!("needs exactly {SKIN_COUNT} skin, found {}", gltf.skins.len()));
    }
    let skin = &gltf.skins[0];
    if !(MIN_JOINTS..=MAX_BONES).contains(&skin.joints.len()) {
        return fail(file, format!("skin 0 joint count {} must be in {MIN_JOINTS}..={MAX_BONES}", skin.joints.len()));
    }
    let Some(ibm_acc) = skin.inverse_bind_matrices else {
        return fail(file, "skin 0 misses inverseBindMatrices");
    };
    let parent_of = node_parents(file, &gltf.nodes)?;
    let (is_joint, skin_index_of_node) = index_skin_joints(file, &gltf.nodes, &skin.joints)?;
    let mesh_idx = validate_mesh_node(file, &gltf.nodes, &parent_of, &is_joint)?;

    let root_node = find_single_joint_root(file, &gltf.nodes, &skin.joints, &parent_of, &is_joint)?;
    validate_scene_reachability(
        file,
        &gltf.scenes[0].nodes,
        &gltf.nodes,
        &parent_of,
        mesh_idx,
        root_node,
        reach_steps,
    )?;
    validate_skin_skeleton(file, skin.skeleton, gltf.nodes.len(), &parent_of, root_node)?;
    let ordered_nodes = order_joints_parent_first(file, &gltf.nodes, root_node, &is_joint, skin.joints.len())?;

    let mut bone_of_node = vec![None; gltf.nodes.len()];
    let mut bone_of_skin_joint = vec![0usize; skin.joints.len()];
    let mut names = Vec::with_capacity(ordered_nodes.len());
    let mut parent_bone = Vec::with_capacity(ordered_nodes.len());
    let mut q_world = Vec::with_capacity(ordered_nodes.len());
    let mut w_mat = Vec::with_capacity(ordered_nodes.len());
    let mut head: Vec<Vec3> = Vec::with_capacity(ordered_nodes.len());

    for (b, &node_idx) in ordered_nodes.iter().enumerate() {
        bone_of_node[node_idx] = Some(b);
        bone_of_skin_joint[skin_index_of_node[node_idx].expect("joint")] = b;
        let node = &gltf.nodes[node_idx];
        let name = node.name.as_deref().expect("validated joint name");
        names.push(name.to_owned());
        if node.matrix.is_some() {
            return fail(file, format!("joint {name} (node {node_idx}) carries a matrix"));
        }
        let t_local = node.translation.unwrap_or([0.0; 3]);
        for (axis, &coord) in t_local.iter().enumerate() {
            in_range(file, format_args!("joint {name} translation[{axis}]"), coord, LENGTH_METRES_RANGE)?;
        }
        let Some(q_rest) = normalize_unit_quat(node.rotation.unwrap_or(IDENTITY_Q)) else {
            return fail(file, format!("joint {name} has non-unit or non-finite rotation"));
        };
        let scale = node.scale.unwrap_or([1.0; 3]);
        if !scale.iter().all(|s| s.is_finite() && (s - 1.0).abs() <= TOL) {
            return fail(file, format!("joint {name} has non-unit scale {scale:?}"));
        }
        let p_bone = parent_of[node_idx].and_then(|p| bone_of_node[p]);
        parent_bone.push(p_bone);
        let (qw, wm, pos) = match p_bone {
            None => (q_rest, quat_to_mat(&q_rest), t_local),
            Some(p) => {
                let qw = normalize_quat_unchecked(quat_mul(&q_world[p], &q_rest));
                let off = mul_mv(&w_mat[p], &t_local);
                (qw, quat_to_mat(&qw), [head[p][0] + off[0], head[p][1] + off[1], head[p][2] + off[2]])
            }
        };
        for (axis, &coord) in pos.iter().enumerate() {
            in_range(file, format_args!("joint {name} rest position[{axis}]"), coord, LENGTH_METRES_RANGE)?;
        }
        q_world.push(qw);
        w_mat.push(wm);
        head.push(pos);
    }

    verify_ibms(file, &gltf.store, bin, ibm_acc, &bone_of_skin_joint, &names, &w_mat, &head)?;
    Ok(Skeleton { names, parent_bone, bone_of_skin_joint, bone_of_node, q_world, head })
}

fn index_skin_joints(
    file: &str,
    nodes: &[GltfNode],
    joints: &[usize],
) -> Result<(Vec<bool>, Vec<Option<usize>>), LoadError> {
    let mut is_joint = vec![false; nodes.len()];
    let mut skin_index = vec![None; nodes.len()];
    let mut seen_names = BTreeSet::new();
    for (slot, &node_idx) in joints.iter().enumerate() {
        if node_idx >= nodes.len() {
            return fail(file, format!("skin 0 joint slot {slot} node {node_idx} is out of range"));
        }
        if is_joint[node_idx] {
            return fail(file, format!("skin 0 lists node {node_idx} more than once"));
        }
        let Some(name) = nodes[node_idx].name.as_deref().filter(|s| !s.is_empty()) else {
            return fail(file, format!("skin 0 joint node {node_idx} has no name"));
        };
        if !seen_names.insert(name) {
            return fail(file, format!("skin 0 has duplicate joint name {name}"));
        }
        is_joint[node_idx] = true;
        skin_index[node_idx] = Some(slot);
    }
    Ok((is_joint, skin_index))
}

fn find_single_joint_root(
    file: &str,
    nodes: &[GltfNode],
    joints: &[usize],
    parent_of: &[Option<usize>],
    is_joint: &[bool],
) -> Result<usize, LoadError> {
    let mut root = None;
    for &j_node in joints {
        match parent_of[j_node] {
            Some(p) if is_joint[p] => {}
            other => {
                // Verify no non-joint sits between two joints, and any ancestor above the root is identity.
                let mut cur = other;
                while let Some(anc) = cur {
                    if is_joint[anc] {
                        return fail(
                            file,
                            format!(
                                "joint node {j_node} has non-joint node {} between it and joint {anc}",
                                other.expect("some")
                            ),
                        );
                    }
                    if !is_identity_node(&nodes[anc]) {
                        return fail(file, format!("non-joint ancestor node {anc} above root joint is not identity"));
                    }
                    cur = parent_of[anc];
                }
                if root.is_some() {
                    return fail(file, format!("skin 0 has disconnected joint roots (node {j_node})"));
                }
                root = Some(j_node);
            }
        }
    }
    root.ok_or_else(|| LoadError::Broken(format!("{file}: skin 0 has no root joint")))
}

fn order_joints_parent_first(
    file: &str,
    nodes: &[GltfNode],
    root_node: usize,
    is_joint: &[bool],
    expected: usize,
) -> Result<Vec<usize>, LoadError> {
    let mut order = Vec::with_capacity(expected);
    let mut queue = VecDeque::new();
    queue.push_back(root_node);
    while let Some(cur) = queue.pop_front() {
        order.push(cur);
        for &child in &nodes[cur].children {
            if is_joint[child] {
                queue.push_back(child);
            }
        }
    }
    if order.len() != expected {
        return fail(
            file,
            format!("only {} of {expected} skin joints descend from root node {root_node}", order.len()),
        );
    }
    Ok(order)
}

#[allow(clippy::too_many_arguments)]
fn verify_ibms(
    file: &str,
    store: &Store,
    bin: &[u8],
    ibm_acc: usize,
    bone_of_skin_joint: &[usize],
    names: &[String],
    w_mat: &[Mat3],
    head: &[Vec3],
) -> Result<(), LoadError> {
    let ibms = glb::elements(store, bin, ibm_acc, "MAT4", FLOAT, f32_of)
        .map_err(|e| e.prefixed(format_args!("{file}: skin 0 inverseBindMatrices")))?;
    if ibms.len() != bone_of_skin_joint.len() * 16 {
        return fail(
            file,
            format!(
                "skin 0 inverseBindMatrices accessor {ibm_acc} has {} matrices, expected {}",
                ibms.len() / 16,
                bone_of_skin_joint.len()
            ),
        );
    }
    for (skin_idx, &b) in bone_of_skin_joint.iter().enumerate() {
        let w = &w_mat[b];
        let h = &head[b];
        // Column-major inverse of [W, h; 0, 1] is [W^T, -W^T * h; 0, 1].
        let mut expected = [0.0_f64; 16];
        for c in 0..3 {
            for r in 0..3 {
                expected[c * 4 + r] = w[c * 3 + r];
            }
        }
        for r in 0..3 {
            expected[12 + r] = -(w[r] * h[0] + w[3 + r] * h[1] + w[6 + r] * h[2]);
        }
        expected[15] = 1.0;
        let slice = &ibms[skin_idx * 16..skin_idx * 16 + 16];
        for (i, (&got, &want)) in slice.iter().zip(&expected).enumerate() {
            let val = f64::from(got);
            if !val.is_finite() || (val - want).abs() > TOL {
                return fail(
                    file,
                    format!(
                        "skin 0 inverseBindMatrices accessor {ibm_acc} joint {} entry {i} is {val}, expected {want}",
                        names[b]
                    ),
                );
            }
        }
    }
    Ok(())
}

fn build_body<'a>(
    arena: &Arena<'a>,
    file: &str,
    skeleton: &Skeleton,
    names: &'a [&'a str],
    mesh: &Mesh<'_>,
    extras: &MorkExtras,
) -> Result<Body<'a>, LoadError> {
    let bones = arena.collect(0..skeleton.names.len(), |b| {
        Ok::<_, LoadError>(Bone { parent: skeleton.parent_bone[b], head: skeleton.head[b], joint: None })
    })?;
    let yaw = in_range(file, "extras.mork.lookAt.yawLimitDeg", extras.look_at.yaw_limit_deg, LOOK_YAW_LIMIT_DEG_RANGE)?;
    let rate = in_range(
        file,
        "extras.mork.lookAt.turnRateDegPerSecond",
        extras.look_at.turn_rate_deg_per_second,
        LOOK_TURN_RATE_DEG_PER_SECOND_RANGE,
    )?;
    if yaw > 0.0 && rate <= 0.0 {
        return fail(
            file,
            format!("extras.mork.lookAt.turnRateDegPerSecond is {rate}, must be > 0 when yawLimitDeg > 0"),
        );
    }
    let look = Look { yaw_limit: yaw.to_radians(), turn_rate: rate.to_radians() };
    let mut body = Body { names, bones, extents: &[], head: 0, look };
    body.head = body.bone_index(&extras.head_bone).ok_or_else(|| {
        LoadError::Broken(format!("{file}: extras.mork.headBone names unknown bone {}", extras.head_bone))
    })?;

    if extras.ground_bones.is_empty() {
        return fail(file, "extras.mork.groundBones must not be empty");
    }
    // Accumulate every bone's vertex AABB in a single pass over the mesh so ground extent lookup stays O(V + B).
    let mut aabbs = vec![([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], false); skeleton.names.len()];
    for v in mesh.vertices {
        let entry = &mut aabbs[v.bone as usize];
        entry.2 = true;
        for axis in 0..3 {
            let c = f64::from(v.position[axis]);
            entry.0[axis] = entry.0[axis].min(c);
            entry.1[axis] = entry.1[axis].max(c);
        }
    }
    let mut seen_ground = BTreeSet::new();
    let mut ground_extents = Vec::with_capacity(extras.ground_bones.len());
    for bone_name in &extras.ground_bones {
        if !seen_ground.insert(bone_name.as_str()) {
            return fail(file, format!("extras.mork.groundBones lists {bone_name} more than once"));
        }
        let Some(bone_idx) = body.bone_index(bone_name) else {
            return fail(file, format!("extras.mork.groundBones names unknown bone {bone_name}"));
        };
        let (min, max, found) = aabbs[bone_idx];
        if !found {
            return fail(file, format!("extras.mork.groundBones bone {bone_name} has no mesh vertices"));
        }
        ground_extents.push(Extent { bone: bone_idx, min, max });
    }
    body.extents = arena.collect(ground_extents.into_iter(), Ok::<_, LoadError>)?;
    Ok(body)
}

fn is_strict_descendant(body: &Body<'_>, bone: usize, ancestor: usize) -> bool {
    let mut cur = body.bones[bone].parent;
    while let Some(parent) = cur {
        if parent == ancestor {
            return true;
        }
        cur = body.bones[parent].parent;
    }
    false
}

fn build_lower_body<'a>(
    arena: &Arena<'a>,
    file: &str,
    body: &Body<'_>,
    extras: &MorkExtras,
) -> Result<Option<MobLowerBody<'a>>, LoadError> {
    let Some(raw) = &extras.lower_body else {
        return Ok(None);
    };
    let yaw_limit_deg =
        in_range(file, "extras.mork.lowerBody.yawLimitDeg", raw.yaw_limit_deg, LOWER_BODY_YAW_LIMIT_DEG_RANGE)?;
    if raw.spine.is_empty() {
        return fail(file, "extras.mork.lowerBody.spine must not be empty");
    }
    let mut seen = BTreeSet::new();
    let mut shares = Vec::with_capacity(raw.spine.len());
    let mut prev_bone: Option<usize> = None;
    let mut share_sum = 0.0;
    for entry in &raw.spine {
        let Some(bone) = body.bone_index(&entry.bone) else {
            return fail(file, format!("extras.mork.lowerBody.spine names unknown bone {}", entry.bone));
        };
        if !seen.insert(bone) {
            return fail(file, format!("extras.mork.lowerBody.spine lists {} more than once", entry.bone));
        }
        if body.bones[bone].parent.is_none() {
            return fail(file, format!("extras.mork.lowerBody.spine must not list root bone {}", entry.bone));
        }
        if let Some(prev) = prev_bone
            && !is_strict_descendant(body, bone, prev)
        {
            return fail(
                file,
                format!("extras.mork.lowerBody.spine bone {} is not a descendant of {}", entry.bone, body.names[prev]),
            );
        }
        if !entry.share.is_finite() || entry.share <= 0.0 || entry.share > 1.0 + TOL {
            return fail(
                file,
                format!("extras.mork.lowerBody.spine bone {} share {} must be in (0, 1]", entry.bone, entry.share),
            );
        }
        let joint_deg = yaw_limit_deg * entry.share;
        if joint_deg > LOWER_BODY_MAX_JOINT_TWIST_DEG + TOL {
            return fail(
                file,
                format!(
                    "extras.mork.lowerBody.spine bone {} twist {joint_deg:.2} deg exceeds {LOWER_BODY_MAX_JOINT_TWIST_DEG} deg",
                    entry.bone
                ),
            );
        }
        share_sum += entry.share;
        prev_bone = Some(bone);
        shares.push(SpineShare { bone, share: entry.share });
    }
    if (share_sum - 1.0).abs() > TOL {
        return fail(file, format!("extras.mork.lowerBody.spine shares sum to {share_sum}, expected 1.0"));
    }
    let spine = arena.collect(shares.into_iter(), Ok::<_, LoadError>)?;
    Ok(Some(MobLowerBody { yaw_limit: yaw_limit_deg.to_radians(), spine }))
}

/// Decoded channels of one validated clip on a shared uniform clock.
struct RawClip {
    keys: usize,
    dt: f64,
    rotations: Vec<Option<Vec<Quat>>>,
    root_translations: Option<Vec<Vec3>>,
}

fn decode_clips<'a>(
    arena: &Arena<'a>,
    file: &str,
    gltf: &GltfFigure,
    bin: &[u8],
    skeleton: &Skeleton,
    body: &Body<'_>,
    extras: &MorkExtras,
) -> Result<(PoseClip<'a>, PoseClip<'a>, OverlayClip<'a>, OverlayClip<'a>), LoadError> {
    let mut by_role: [Option<&GltfAnimation>; 4] = [None; 4];
    for (idx, anim) in gltf.animations.iter().enumerate() {
        let Some(name) = anim.name.as_deref() else {
            return fail(file, format!("animation {idx} has no name"));
        };
        let Some(role) = REQUIRED_CLIPS.iter().position(|&r| r == name) else {
            return fail(file, format!("animation {idx} has unexpected clip name {name}"));
        };
        if by_role[role].is_some() {
            return fail(file, format!("clip {name} is listed more than once"));
        }
        by_role[role] = Some(anim);
    }
    let anim_for = |role: usize| {
        by_role[role]
            .ok_or_else(|| LoadError::Broken(format!("{file}: missing required clip {}", REQUIRED_CLIPS[role])))
    };
    let stride = in_range(file, "extras.mork.strideMetres", extras.stride_metres, STRIDE_METRES_RANGE)?;
    let blend_speed = in_range(file, "extras.mork.idleBlendSpeed", extras.idle_blend_speed, IDLE_BLEND_SPEED_RANGE)?;
    let walk_cycles = in_range(file, "extras.mork.clips.walk.cycles", extras.clips.walk.cycles, WALK_CYCLES_RANGE)?;

    let raw_idle = read_clip(file, "idle", anim_for(0)?, &gltf.store, bin, skeleton)?;
    let raw_walk = read_clip(file, "walk", anim_for(1)?, &gltf.store, bin, skeleton)?;
    let raw_attack = read_clip(file, "attack", anim_for(2)?, &gltf.store, bin, skeleton)?;
    let raw_flinch = read_clip(file, "flinch", anim_for(3)?, &gltf.store, bin, skeleton)?;

    let idle =
        build_loop_pose_clip(arena, file, "idle", &raw_idle, skeleton.head[0], extras.clips.idle.span_seconds, None)?;
    let walk = build_loop_pose_clip(
        arena,
        file,
        "walk",
        &raw_walk,
        skeleton.head[0],
        extras.clips.walk.span_seconds,
        Some((walk_cycles, blend_speed, stride)),
    )?;
    let attack = build_overlay_clip(
        arena,
        file,
        "attack",
        &raw_attack,
        skeleton.head[0],
        body,
        Some(extras.hit_at_sim_seconds),
        extras.attack_release_seconds,
        &extras.attack_freed_bones,
    )?;
    let flinch = build_overlay_clip(
        arena,
        file,
        "flinch",
        &raw_flinch,
        skeleton.head[0],
        body,
        None,
        extras.flinch_release_seconds,
        &extras.flinch_freed_bones,
    )?;
    Ok((idle, walk, attack, flinch))
}

#[allow(clippy::cast_precision_loss)]
fn read_clip(
    file: &str,
    name: &str,
    anim: &GltfAnimation,
    store: &Store,
    bin: &[u8],
    skeleton: &Skeleton,
) -> Result<RawClip, LoadError> {
    if anim.channels.is_empty() {
        return fail(file, format!("clip {name} has no channels"));
    }
    let bones = skeleton.names.len();
    let mut rotations: Vec<Option<Vec<Quat>>> = vec![None; bones];
    let mut root_translations: Option<Vec<Vec3>> = None;
    let mut clock: Option<(Vec<f32>, f64)> = None;

    for (ch_idx, ch) in anim.channels.iter().enumerate() {
        let Some(sampler) = anim.samplers.get(ch.sampler) else {
            return fail(file, format!("clip {name} channel {ch_idx} references missing sampler {}", ch.sampler));
        };
        if sampler.interpolation != "LINEAR" {
            return fail(
                file,
                format!("clip {name} channel {ch_idx} uses interpolation {}, expected LINEAR", sampler.interpolation),
            );
        }
        let Some(node_idx) = ch.target.node else {
            return fail(file, format!("clip {name} channel {ch_idx} has no target node"));
        };
        let Some(Some(bone)) = skeleton.bone_of_node.get(node_idx).copied() else {
            return fail(file, format!("clip {name} channel {ch_idx} targets non-joint node {node_idx}"));
        };
        let times = read_channel_clock(file, name, ch_idx, sampler.input, store, bin, &mut clock)?;
        match ch.target.path.as_str() {
            "rotation" => {
                if rotations[bone].is_some() {
                    return fail(
                        file,
                        format!("clip {name} channel {ch_idx} duplicates rotation for joint {}", skeleton.names[bone]),
                    );
                }
                rotations[bone] =
                    Some(read_rotation_channel(file, name, ch_idx, sampler.output, times, bone, store, bin, skeleton)?);
            }
            "translation" => {
                if bone != 0 {
                    return fail(
                        file,
                        format!("clip {name} channel {ch_idx} translates non-root joint {}", skeleton.names[bone]),
                    );
                }
                if root_translations.is_some() {
                    return fail(file, format!("clip {name} channel {ch_idx} duplicates root translation"));
                }
                root_translations = Some(read_translation_channel(
                    file,
                    name,
                    ch_idx,
                    sampler.output,
                    times,
                    skeleton.head[0],
                    store,
                    bin,
                )?);
            }
            other => {
                return fail(file, format!("clip {name} channel {ch_idx} has unsupported target path {other}"));
            }
        }
    }
    let (ref_times, dt) = clock.expect("non-empty channels set clock");
    Ok(RawClip { keys: ref_times.len(), dt, rotations, root_translations })
}

fn check_clip_key_count(
    file: &str,
    clip: &str,
    ch_idx: usize,
    role: &str,
    acc: usize,
    store: &Store,
) -> Result<(), LoadError> {
    if let Some(accessor) = store.accessors.get(acc)
        && accessor.count > MAX_CLIP_KEYS
    {
        return fail(
            file,
            format!(
                "clip {clip} channel {ch_idx} {role} accessor {acc} has {} keys, exceeding max {MAX_CLIP_KEYS}",
                accessor.count
            ),
        );
    }
    Ok(())
}

#[allow(clippy::cast_precision_loss)]
fn read_channel_clock(
    file: &str,
    clip: &str,
    ch_idx: usize,
    input_acc: usize,
    store: &Store,
    bin: &[u8],
    clock: &mut Option<(Vec<f32>, f64)>,
) -> Result<usize, LoadError> {
    check_clip_key_count(file, clip, ch_idx, "input", input_acc, store)?;
    let times = glb::elements(store, bin, input_acc, "SCALAR", FLOAT, f32_of)
        .map_err(|e| e.prefixed(format_args!("{file}: clip {clip} channel {ch_idx} input")))?;
    if times.len() < MIN_CLIP_KEYS {
        return fail(
            file,
            format!(
                "clip {clip} channel {ch_idx} accessor {input_acc} has {} keys, need >= {MIN_CLIP_KEYS}",
                times.len()
            ),
        );
    }
    if times.iter().any(|t| !t.is_finite()) {
        return fail(file, format!("clip {clip} channel {ch_idx} accessor {input_acc} has non-finite timestamp"));
    }
    match clock {
        None => {
            if f64::from(times[0]).abs() > TOL {
                return fail(
                    file,
                    format!("clip {clip} channel {ch_idx} accessor {input_acc} starts at {}, expected 0.0", times[0]),
                );
            }
            let n = times.len();
            let dt = (f64::from(times[n - 1]) - f64::from(times[0])) / (n - 1) as f64;
            let (dt_lo, dt_hi) = KEY_DT_SECONDS_RANGE;
            if !dt.is_finite() || dt < dt_lo * (1.0 - KEY_DT_F32_MARGIN) || dt > dt_hi * (1.0 + KEY_DT_F32_MARGIN) {
                return fail(
                    file,
                    format!(
                        "clip {clip} channel {ch_idx} accessor {input_acc} key interval is {dt}, outside {dt_lo}..={dt_hi}"
                    ),
                );
            }
            for k in 0..n {
                if k > 0 && times[k] <= times[k - 1] {
                    return fail(
                        file,
                        format!("clip {clip} channel {ch_idx} accessor {input_acc} key {k} is not strictly rising"),
                    );
                }
                if (f64::from(times[k]) - k as f64 * dt).abs() > TOL {
                    return fail(
                        file,
                        format!(
                            "clip {clip} channel {ch_idx} accessor {input_acc} key {k} time {} is not uniform (expected {})",
                            times[k],
                            k as f64 * dt
                        ),
                    );
                }
            }
            *clock = Some((times, dt));
            Ok(n)
        }
        Some((ref_times, _)) => {
            if times.len() != ref_times.len() {
                return fail(
                    file,
                    format!(
                        "clip {clip} channel {ch_idx} accessor {input_acc} has {} keys, expected {}",
                        times.len(),
                        ref_times.len()
                    ),
                );
            }
            // Reference keys are >= 1 ms apart, so agreeing within 1e-5 s guarantees this channel rises too.
            for (k, (&got, &want)) in times.iter().zip(ref_times.iter()).enumerate() {
                if (f64::from(got) - f64::from(want)).abs() > TOL {
                    return fail(
                        file,
                        format!(
                            "clip {clip} channel {ch_idx} accessor {input_acc} key {k} time {got} differs from clip clock {want}"
                        ),
                    );
                }
            }
            Ok(ref_times.len())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn read_rotation_channel(
    file: &str,
    clip: &str,
    ch_idx: usize,
    output_acc: usize,
    keys: usize,
    bone: usize,
    store: &Store,
    bin: &[u8],
    skeleton: &Skeleton,
) -> Result<Vec<Quat>, LoadError> {
    check_clip_key_count(file, clip, ch_idx, "output", output_acc, store)?;
    let raw = glb::elements(store, bin, output_acc, "VEC4", FLOAT, f32_of)
        .map_err(|e| e.prefixed(format_args!("{file}: clip {clip} channel {ch_idx} output")))?;
    if raw.len() != keys * 4 {
        return fail(
            file,
            format!(
                "clip {clip} channel {ch_idx} accessor {output_acc} has {} rotations, expected {keys}",
                raw.len() / 4
            ),
        );
    }
    let q_parent = skeleton.parent_bone[bone].map_or(IDENTITY_Q, |p| skeleton.q_world[p]);
    let q_self_inv = quat_conj(&skeleton.q_world[bone]);
    let mut out = Vec::with_capacity(keys);
    for k in 0..keys {
        let q_raw =
            [f64::from(raw[k * 4]), f64::from(raw[k * 4 + 1]), f64::from(raw[k * 4 + 2]), f64::from(raw[k * 4 + 3])];
        let Some(q_local) = normalize_unit_quat(q_raw) else {
            return fail(
                file,
                format!("clip {clip} channel {ch_idx} accessor {output_acc} key {k} has non-unit quaternion"),
            );
        };
        // Core bone turn in rest-world axes: W(p) * q(t) * W(b)^-1.
        let q_core = normalize_quat_unchecked(quat_mul(&quat_mul(&q_parent, &q_local), &q_self_inv));
        out.push(q_core);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn read_translation_channel(
    file: &str,
    clip: &str,
    ch_idx: usize,
    output_acc: usize,
    keys: usize,
    rest_root: Vec3,
    store: &Store,
    bin: &[u8],
) -> Result<Vec<Vec3>, LoadError> {
    check_clip_key_count(file, clip, ch_idx, "output", output_acc, store)?;
    let raw = glb::elements(store, bin, output_acc, "VEC3", FLOAT, f32_of)
        .map_err(|e| e.prefixed(format_args!("{file}: clip {clip} channel {ch_idx} output")))?;
    if raw.len() != keys * 3 {
        return fail(
            file,
            format!(
                "clip {clip} channel {ch_idx} accessor {output_acc} has {} translations, expected {keys}",
                raw.len() / 3
            ),
        );
    }
    let mut out = Vec::with_capacity(keys);
    for k in 0..keys {
        let v = [f64::from(raw[k * 3]), f64::from(raw[k * 3 + 1]), f64::from(raw[k * 3 + 2])];
        if !v.iter().all(|c| c.is_finite()) {
            return fail(
                file,
                format!("clip {clip} channel {ch_idx} accessor {output_acc} key {k} has non-finite translation"),
            );
        }
        for axis in 0..3 {
            in_range(
                file,
                format_args!("clip {clip} channel {ch_idx} accessor {output_acc} key {k} root displacement[{axis}]"),
                v[axis] - rest_root[axis],
                LENGTH_METRES_RANGE,
            )?;
        }
        out.push(v);
    }
    Ok(out)
}

fn is_duplicate_loop_seam(raw: &RawClip) -> bool {
    let last = raw.keys - 1;
    let rots_match = raw.rotations.iter().flatten().all(|keys| {
        let dot = (keys[0][0] * keys[last][0]
            + keys[0][1] * keys[last][1]
            + keys[0][2] * keys[last][2]
            + keys[0][3] * keys[last][3])
            .abs();
        2.0 * clamp(dot, 0.0, 1.0).acos() <= TOL
    });
    let root_matches =
        raw.root_translations.as_ref().is_none_or(|t| (0..3).all(|axis| (t[last][axis] - t[0][axis]).abs() <= TOL));
    rots_match && root_matches
}

#[allow(clippy::cast_precision_loss)]
fn build_loop_pose_clip<'a>(
    arena: &Arena<'a>,
    file: &str,
    name: &str,
    raw: &RawClip,
    rest_root: Vec3,
    span_seconds: f64,
    walk: Option<(f64, f64, f64)>,
) -> Result<PoseClip<'a>, LoadError> {
    let expected_span = raw.keys as f64 * raw.dt;
    if !span_seconds.is_finite() || span_seconds <= 0.0 || (span_seconds - expected_span).abs() > TOL {
        return fail(
            file,
            format!("clip {name}: extras.mork.clips.{name}.spanSeconds is {span_seconds}, expected {expected_span}"),
        );
    }
    if is_duplicate_loop_seam(raw) {
        return fail(file, format!("clip {name}: last key duplicates key 0 across all channels"));
    }
    let bones = raw.rotations.len();
    let frames = arena.collect(0..raw.keys, |k| {
        let quat = arena.slice(bones, IDENTITY_Q)?;
        for (b, channel) in raw.rotations.iter().enumerate() {
            if let Some(keys) = channel {
                quat[b] = keys[k];
            }
        }
        let mat = arena.collect(quat.iter(), |q| Ok::<_, LoadError>(quat_to_mat(q)))?;
        // Frame.root is a displacement from the rest root, not an absolute position.
        let root = raw
            .root_translations
            .as_ref()
            .map_or([0.0; 3], |t| [t[k][0] - rest_root[0], t[k][1] - rest_root[1], t[k][2] - rest_root[2]]);
        Ok::<_, LoadError>(Frame { root, quat, mat })
    })?;
    let phases = arena.collect(0..raw.keys, |k| Ok::<_, LoadError>(k as f64 / raw.keys as f64))?;
    let easing = arena.slice(raw.keys, Easing::Linear)?;
    let (cycles, idle_blend_speed, stride_metres) = match walk {
        Some((c, b, s)) => (Some(c), Some(b), Some(s)),
        None => (None, None, None),
    };
    Ok(PoseClip { looping: true, frames, phases, easing, span: span_seconds, cycles, idle_blend_speed, stride_metres })
}

#[allow(clippy::cast_precision_loss, clippy::too_many_arguments)]
fn build_overlay_clip<'a>(
    arena: &Arena<'a>,
    file: &str,
    name: &str,
    raw: &RawClip,
    rest_root: Vec3,
    body: &Body<'_>,
    hit_at: Option<f64>,
    release_seconds: f64,
    freed_bones: &[String],
) -> Result<OverlayClip<'a>, LoadError> {
    let duration = (raw.keys - 1) as f64 * raw.dt;
    if hit_at.is_some() && duration > MAX_ATTACK_SECONDS {
        return fail(file, format!("clip {name} duration {duration} s exceeds max {MAX_ATTACK_SECONDS} s"));
    }
    if let Some(hit) = hit_at
        && (!hit.is_finite() || hit < 0.0 || hit > duration)
    {
        return fail(file, format!("extras.mork.hitAtSimSeconds is {hit}, outside 0..={duration}"));
    }
    let release_valid = release_seconds.is_finite()
        && ((freed_bones.is_empty() && release_seconds == 0.0)
            || (MIN_RELEASE_SECONDS..=duration).contains(&release_seconds));
    if !release_valid {
        return fail(file, format!("clip {name} release seconds {release_seconds} is invalid"));
    }
    let bones = body.bones.len();
    let walk_blend = arena.slice(bones, false)?;
    for bone_name in freed_bones {
        let Some(bone_idx) = body.bone_index(bone_name) else {
            return fail(file, format!("clip {name} freed bone {bone_name} is unknown"));
        };
        if walk_blend[bone_idx] {
            return fail(file, format!("clip {name} lists freed bone {bone_name} more than once"));
        }
        walk_blend[bone_idx] = true;
    }

    let last = raw.keys - 1;
    let frames = arena.collect(0..raw.keys, |k| {
        let present = arena.slice(bones, false)?;
        let rotations = arena.slice(bones, IDENTITY_Q)?;
        for (b, channel) in raw.rotations.iter().enumerate() {
            if let Some(keys) = channel {
                present[b] = true;
                rotations[b] = keys[k];
            } else if walk_blend[b] {
                present[b] = true;
            }
        }
        let drop_metres = match &raw.root_translations {
            None => 0.0,
            Some(t) => {
                let dx = t[k][0] - rest_root[0];
                let dz = t[k][2] - rest_root[2];
                if dx.abs() > TOL || dz.abs() > TOL {
                    return fail(
                        file,
                        format!("clip {name} key {k} moves root sideways or ahead by ({dx:.6}, {dz:.6}) m from rest"),
                    );
                }
                rest_root[1] - t[k][1]
            }
        };
        let walk_blend_weight = if release_seconds > 0.0 {
            (1.0 - (k.min(last - k) as f64 * raw.dt) / release_seconds).max(0.0)
        } else {
            1.0
        };
        Ok::<_, LoadError>(QuatOverlayFrame { present, rotations, walk_blend_weight, drop_metres })
    })?;
    Ok(OverlayClip { duration, hit_at, side_scales_z: false, walk_blend, frames: OverlayFrames::Quat(frames) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actors::arena::OwnedBlock;
    use crate::actors::glb::{UNSIGNED_BYTE, UNSIGNED_INT, UNSIGNED_SHORT};
    use crate::actors::manifest::{FigureFiles, KindFiles, Manifest};
    use crate::actors::math::{euler_to_mat, mat_to_quat, rot_x, rot_z};
    use crate::actors::motion::Motion;
    use crate::actors::position::MorkPosition;
    use crate::actors::rigs::{Figure, Rigs};
    use crate::actors::table::Table;
    use crate::content::{ActorLodLevel, KindModel};
    use serde_json::{Value, json};

    /// Packs JSON (space-padded to 4-byte alignment) and BIN (zero-padded to 4-byte alignment) into a GLB.
    fn pack_glb(json_bytes: &[u8], bin_bytes: &[u8], json_pad: u8, bin_pad: u8) -> Vec<u8> {
        let mut json_chunk = json_bytes.to_vec();
        while !json_chunk.len().is_multiple_of(4) {
            json_chunk.push(json_pad);
        }
        let mut bin_chunk = bin_bytes.to_vec();
        while !bin_chunk.len().is_multiple_of(4) {
            bin_chunk.push(bin_pad);
        }
        let total = 12 + 8 + json_chunk.len() + 8 + bin_chunk.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&u32::try_from(total).expect("len").to_le_bytes());
        out.extend_from_slice(&u32::try_from(json_chunk.len()).expect("len").to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&json_chunk);
        out.extend_from_slice(&u32::try_from(bin_chunk.len()).expect("len").to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin_chunk);
        out
    }

    struct BinBuilder {
        data: Vec<u8>,
        views: Vec<Value>,
        accessors: Vec<Value>,
    }

    impl BinBuilder {
        fn new() -> Self {
            Self { data: Vec::new(), views: Vec::new(), accessors: Vec::new() }
        }

        fn push(&mut self, bytes: &[u8], align: usize, count: usize, kind: &str, comp: u32) -> usize {
            while !self.data.len().is_multiple_of(align) {
                self.data.push(0);
            }
            let offset = self.data.len();
            self.data.extend_from_slice(bytes);
            let view = self.views.len();
            self.views.push(json!({ "buffer": 0, "byteOffset": offset, "byteLength": bytes.len() }));
            let acc = self.accessors.len();
            self.accessors.push(json!({
                "bufferView": view, "componentType": comp, "count": count, "type": kind
            }));
            acc
        }

        #[allow(clippy::cast_possible_truncation)]
        fn push_f32(&mut self, vals: &[f64], count: usize, kind: &str) -> usize {
            let mut raw = Vec::with_capacity(vals.len() * 4);
            for &v in vals {
                raw.extend_from_slice(&(v as f32).to_le_bytes());
            }
            self.push(&raw, 4, count, kind, FLOAT)
        }
    }

    /// Synthetic non-UAL 6-bone creature ("gourd beast") with non-zero rest root (x, y, z),
    /// rotated rest, scrambled `skin.joints` order, unaligned JSON and BIN lengths, and 4 clips.
    #[derive(Clone)]
    struct SyntheticFigure {
        json: Value,
        raw_json: Vec<u8>,
        bin: Vec<u8>,
        rest_root: Vec3,
        /// Raw glTF inputs kept for independent 4x4 `World * IBM` skinning verification.
        t_local: [Vec3; 6],
        ibms_by_node: [[f64; 16]; 6],
        walk_key1_root: Vec3,
        walk_key1_local_q: [Quat; 6],
        ground_aabbs: [(Vec3, Vec3); 2],
    }

    impl SyntheticFigure {
        fn build(joints_u16: bool, indices_u32: bool) -> Self {
            Self::build_with_timing(joints_u16, indices_u32, (0.25, 0.125, 0.1), 1.2, 0.3, 1.0)
        }

        #[allow(clippy::too_many_lines)]
        fn build_with_timing(
            joints_u16: bool,
            indices_u32: bool,
            (dt_loop, dt_atk, dt_fl): (f64, f64, f64),
            stride_metres: f64,
            idle_blend_speed: f64,
            walk_cycles: f64,
        ) -> Self {
            // Tree: 0:gourd (root), 1:stalk (0), 2:knob (1), 3:branch (1), 4:stilt_a (0), 5:stilt_b (0).
            let names = ["gourd", "stalk", "knob", "branch", "stilt_a", "stilt_b"];
            let parents: [Option<usize>; 6] = [None, Some(0), Some(1), Some(1), Some(0), Some(0)];
            // Non-zero rest root on all three axes (x, y, z).
            let rest_root = [0.15, 0.82, -0.09];
            let t_local: [Vec3; 6] = [
                rest_root,
                [0.02, 0.35, 0.04],
                [0.0, 0.22, 0.03],
                [0.24, 0.14, 0.02],
                [-0.14, -0.05, 0.01],
                [0.14, -0.05, -0.01],
            ];
            let q_rest: [Quat; 6] = [
                mat_to_quat(&euler_to_mat(12.0, 18.0, 0.0)),
                mat_to_quat(&rot_z(-8.0)),
                mat_to_quat(&rot_x(-10.0)),
                mat_to_quat(&euler_to_mat(15.0, 0.0, 25.0)),
                mat_to_quat(&rot_x(-5.0)),
                mat_to_quat(&rot_x(5.0)),
            ];
            let mut qw = [IDENTITY_Q; 6];
            let mut wm = [quat_to_mat(&IDENTITY_Q); 6];
            let mut head = [[0.0; 3]; 6];
            for b in 0..6 {
                match parents[b] {
                    None => {
                        qw[b] = q_rest[b];
                        wm[b] = quat_to_mat(&qw[b]);
                        head[b] = t_local[b];
                    }
                    Some(p) => {
                        qw[b] = normalize_quat_unchecked(quat_mul(&qw[p], &q_rest[b]));
                        wm[b] = quat_to_mat(&qw[b]);
                        let off = mul_mv(&wm[p], &t_local[b]);
                        head[b] = [head[p][0] + off[0], head[p][1] + off[1], head[p][2] + off[2]];
                    }
                }
            }
            // Deliberately scrambled skin joint order (children before parents, root last).
            // Node indices 0..6 hold the bones in parent-first order; node 6 is the identity mesh node.
            let skin_joints: [usize; 6] = [2, 5, 3, 1, 4, 0];
            let mut skin_slot_of_bone = [0usize; 6];
            for (slot, &b) in skin_joints.iter().enumerate() {
                skin_slot_of_bone[b] = slot;
            }

            let mut bb = BinBuilder::new();
            // Mesh: 7 triangles (21 vertices; 2 on gourd, 1 on each other bone) -> 21 u16 indices = 42 bytes
            // so when `indices_u32 == false` and indices go last, raw BIN length is 2 mod 4 (needs zero padding).
            let tri_bones = [0usize, 0, 1, 2, 3, 4, 5];
            let (mut pos, mut norm, mut col, mut wts) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let mut j_bytes = Vec::new();
            let mut ground_aabbs = [([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]); 2];
            for (tri, &b) in tri_bones.iter().enumerate() {
                let c = if b == 4 {
                    [-0.14, 0.04, 0.0]
                } else if b == 5 {
                    [0.14, 0.04, 0.0]
                } else {
                    [head[b][0] + 0.03 * f64::from(u32::try_from(tri).expect("tri")), head[b][1], head[b][2]]
                };
                let pts = [
                    [c[0] - 0.05, c[1] - 0.04, c[2] - 0.05],
                    [c[0] + 0.05, c[1] - 0.04, c[2] + 0.06],
                    [c[0], c[1] + 0.06, c[2]],
                ];
                let slot = skin_slot_of_bone[b];
                for p in pts {
                    if b == 4 || b == 5 {
                        let g = b - 4;
                        for (axis, &coord) in p.iter().enumerate() {
                            ground_aabbs[g].0[axis] = ground_aabbs[g].0[axis].min(coord);
                            ground_aabbs[g].1[axis] = ground_aabbs[g].1[axis].max(coord);
                        }
                    }
                    pos.extend_from_slice(&p);
                    norm.extend_from_slice(&[0.0, 1.0, 0.0]);
                    col.extend_from_slice(&[0.4, 0.6, 0.3, 1.0]);
                    wts.extend_from_slice(&[1.0, 0.0, 0.0, 0.0]);
                    if joints_u16 {
                        for v in [u16::try_from(slot).expect("slot"), 0, 0, 0] {
                            j_bytes.extend_from_slice(&v.to_le_bytes());
                        }
                    } else {
                        j_bytes.extend_from_slice(&[u8::try_from(slot).expect("slot"), 0, 0, 0]);
                    }
                }
            }
            let vcount = tri_bones.len() * 3;
            let pos_acc = bb.push_f32(&pos, vcount, "VEC3");
            let norm_acc = bb.push_f32(&norm, vcount, "VEC3");
            let col_acc = bb.push_f32(&col, vcount, "VEC4");
            let j_acc = bb.push(
                &j_bytes,
                if joints_u16 { 2 } else { 4 },
                vcount,
                "VEC4",
                if joints_u16 { UNSIGNED_SHORT } else { UNSIGNED_BYTE },
            );
            let w_acc = bb.push_f32(&wts, vcount, "VEC4");

            // IBMs in skin.joints order.
            let mut ibms_by_node = [[0.0; 16]; 6];
            let mut ibm_vals = Vec::with_capacity(6 * 16);
            for &b in &skin_joints {
                let w = &wm[b];
                let h = &head[b];
                let mut m = [0.0; 16];
                for c in 0..3 {
                    for r in 0..3 {
                        m[c * 4 + r] = w[c * 3 + r];
                    }
                }
                for r in 0..3 {
                    m[12 + r] = -(w[r] * h[0] + w[3 + r] * h[1] + w[6 + r] * h[2]);
                }
                m[15] = 1.0;
                ibms_by_node[b] = m;
                ibm_vals.extend_from_slice(&m);
            }
            let ibm_acc = bb.push_f32(&ibm_vals, 6, "MAT4");

            // Helper to encode a bone rotation in local glTF space for a desired world-axis delta `q_core`:
            // q_core = W(p) * q_local * W(b)^-1  =>  q_local = W(p)^-1 * q_core * W(b).
            let local_for_core = |b: usize, core_mat: &Mat3| -> Quat {
                let q_core = mat_to_quat(core_mat);
                let qp_inv = parents[b].map_or(IDENTITY_Q, |p| quat_conj(&qw[p]));
                normalize_quat_unchecked(quat_mul(&quat_mul(&qp_inv, &q_core), &qw[b]))
            };

            let mut add_clip =
                |clip_name: &str, times: &[f64], root_t: Option<&[Vec3]>, rots: &[(usize, Vec<Quat>)]| -> Value {
                    let t_acc = bb.push_f32(times, times.len(), "SCALAR");
                    let mut samplers = Vec::new();
                    let mut channels = Vec::new();
                    if let Some(ts) = root_t {
                        let flat: Vec<f64> = ts.iter().flat_map(|v| *v).collect();
                        let out = bb.push_f32(&flat, times.len(), "VEC3");
                        let s = samplers.len();
                        samplers.push(json!({ "input": t_acc, "output": out, "interpolation": "LINEAR" }));
                        channels.push(json!({ "sampler": s, "target": { "node": 0, "path": "translation" } }));
                    }
                    for (bone, qs) in rots {
                        let flat: Vec<f64> = qs.iter().flat_map(|q| *q).collect();
                        let out = bb.push_f32(&flat, times.len(), "VEC4");
                        let s = samplers.len();
                        samplers.push(json!({ "input": t_acc, "output": out, "interpolation": "LINEAR" }));
                        channels.push(json!({ "sampler": s, "target": { "node": bone, "path": "rotation" } }));
                    }
                    json!({ "name": clip_name, "samplers": samplers, "channels": channels })
                };

            let r = rest_root;
            let loop_times = [0.0, dt_loop, 2.0 * dt_loop, 3.0 * dt_loop];
            let idle_t = [
                [r[0], r[1], r[2]],
                [r[0] + 0.01, r[1] + 0.02, r[2] - 0.01],
                [r[0] + 0.02, r[1] + 0.04, r[2] - 0.02],
                [r[0] + 0.03, r[1] + 0.01, r[2] - 0.03],
            ];
            let idle_anim = add_clip(
                "idle",
                &loop_times,
                Some(&idle_t),
                &[
                    (1, [0.0, 5.0, 10.0, 15.0].map(|d| local_for_core(1, &rot_x(d))).to_vec()),
                    (3, [0.0, 20.0, 40.0, 60.0].map(|d| local_for_core(3, &rot_x(d))).to_vec()),
                    (4, [0.0, 6.0, 12.0, 6.0].map(|d| local_for_core(4, &rot_x(d))).to_vec()),
                ],
            );
            // Asymmetric walk with mixed-axis rotations on parent `stalk` (node 1) and child `branch` (node 3),
            // authored directly as local glTF quaternions so key 1 != key 3 under phase reversal.
            let walk_t = [
                [r[0], r[1], r[2]],
                [r[0] + 0.03, r[1] - 0.02, r[2] - 0.04],
                [r[0] - 0.01, r[1] + 0.01, r[2] + 0.02],
                [r[0] - 0.02, r[1] + 0.03, r[2] + 0.01],
            ];
            let walk_stalk = [
                q_rest[1],
                mat_to_quat(&euler_to_mat(14.0, -22.0, 11.0)),
                mat_to_quat(&euler_to_mat(-8.0, 15.0, -18.0)),
                mat_to_quat(&euler_to_mat(6.0, 28.0, -5.0)),
            ];
            let walk_branch = [
                mat_to_quat(&euler_to_mat(-15.0, 10.0, -8.0)),
                mat_to_quat(&euler_to_mat(32.0, -24.0, 18.0)),
                mat_to_quat(&euler_to_mat(10.0, 18.0, -26.0)),
                mat_to_quat(&euler_to_mat(-28.0, -12.0, 14.0)),
            ];
            let walk_stilt_a = [-30.0, 35.0, 10.0, -10.0].map(|d| local_for_core(4, &rot_x(d)));
            let walk_stilt_b = [25.0, -15.0, -35.0, 5.0].map(|d| local_for_core(5, &rot_x(d)));
            let walk_key1_local_q =
                [q_rest[0], walk_stalk[1], q_rest[2], walk_branch[1], walk_stilt_a[1], walk_stilt_b[1]];
            let walk_anim = add_clip(
                "walk",
                &loop_times,
                Some(&walk_t),
                &[
                    (1, walk_stalk.to_vec()),
                    (3, walk_branch.to_vec()),
                    (4, walk_stilt_a.to_vec()),
                    (5, walk_stilt_b.to_vec()),
                ],
            );
            // Attack turns branch from identity to Rz(90)·Rx(90) at key 1 (to verify slerp midpoint)
            // and drops root vertically only by [0, 0.03, 0.06, 0.03, 0].
            let atk_t = [
                [r[0], r[1], r[2]],
                [r[0], r[1] - 0.03, r[2]],
                [r[0], r[1] - 0.06, r[2]],
                [r[0], r[1] - 0.03, r[2]],
                [r[0], r[1], r[2]],
            ];
            let atk_key1 = crate::actors::math::mul_mm(&rot_z(90.0), &rot_x(90.0));
            let attack_anim = add_clip(
                "attack",
                &[0.0, dt_atk, 2.0 * dt_atk, 3.0 * dt_atk, 4.0 * dt_atk],
                Some(&atk_t),
                &[(
                    3,
                    [
                        local_for_core(3, &rot_x(0.0)),
                        local_for_core(3, &atk_key1),
                        local_for_core(3, &rot_x(195.0)),
                        local_for_core(3, &atk_key1),
                        local_for_core(3, &rot_x(0.0)),
                    ]
                    .to_vec(),
                )],
            );
            let flinch_t =
                [[r[0], r[1], r[2]], [r[0], r[1] - 0.02, r[2]], [r[0], r[1] - 0.01, r[2]], [r[0], r[1], r[2]]];
            let flinch_anim = add_clip(
                "flinch",
                &[0.0, dt_fl, 2.0 * dt_fl, 3.0 * dt_fl],
                Some(&flinch_t),
                &[(1, [0.0, -18.0, -9.0, 0.0].map(|d| local_for_core(1, &rot_x(d))).to_vec())],
            );

            // Put INDICES last so u16 indices leave raw BIN length == 2 mod 4 (requires zero padding).
            let mut idx_bytes = Vec::new();
            for i in 0..vcount {
                if indices_u32 {
                    idx_bytes.extend_from_slice(&u32::try_from(i).expect("idx").to_le_bytes());
                } else {
                    idx_bytes.extend_from_slice(&u16::try_from(i).expect("idx").to_le_bytes());
                }
            }
            let idx_acc = bb.push(
                &idx_bytes,
                if indices_u32 { 4 } else { 2 },
                vcount,
                "SCALAR",
                if indices_u32 { UNSIGNED_INT } else { UNSIGNED_SHORT },
            );

            let children_of = |b: usize| -> Vec<usize> { (0..6).filter(|&c| parents[c] == Some(b)).collect() };
            let mut nodes: Vec<Value> = (0..6)
                .map(|b| {
                    let mut obj = json!({
                        "name": names[b],
                        "translation": t_local[b],
                        "rotation": q_rest[b],
                        "scale": [1.0, 1.0, 1.0],
                    });
                    let ch = children_of(b);
                    if !ch.is_empty() {
                        obj["children"] = json!(ch);
                    }
                    obj
                })
                .collect();
            nodes.push(json!({ "name": "body_mesh", "mesh": 0, "skin": 0 }));

            let mut json = json!({
                "asset": { "version": "2.0" },
                "scene": 0,
                "scenes": [{
                    "nodes": [0, 6],
                    "extras": {
                        "mork": {
                            "headBone": "knob",
                            "lookAt": { "yawLimitDeg": 35.0, "turnRateDegPerSecond": 120.0 },
                            "groundBones": ["stilt_a", "stilt_b"],
                            "strideMetres": stride_metres,
                            "idleBlendSpeed": idle_blend_speed,
                            "hitAtSimSeconds": 2.0 * dt_atk,
                            "attackReleaseSeconds": dt_atk,
                            "attackFreedBones": ["branch"],
                            "flinchReleaseSeconds": 0.0,
                            "flinchFreedBones": [],
                            "clips": {
                                "idle": { "spanSeconds": 4.0 * dt_loop },
                                "walk": { "spanSeconds": 4.0 * dt_loop, "cycles": walk_cycles }
                            }
                        }
                    }
                }],
                "buffers": [{ "byteLength": bb.data.len() }],
                "bufferViews": bb.views,
                "accessors": bb.accessors,
                "nodes": nodes,
                "skins": [{ "joints": skin_joints, "inverseBindMatrices": ibm_acc }],
                "meshes": [{
                    "primitives": [{
                        "mode": 4,
                        "indices": idx_acc,
                        "attributes": {
                            "POSITION": pos_acc,
                            "NORMAL": norm_acc,
                            "COLOR_0": col_acc,
                            "JOINTS_0": j_acc,
                            "WEIGHTS_0": w_acc
                        }
                    }]
                }],
                "animations": [idle_anim, walk_anim, attack_anim, flinch_anim]
            });

            // Guarantee serialized JSON length is not divisible by 4 so space padding is always exercised.
            let mut raw_json = serde_json::to_vec(&json).expect("json");
            if raw_json.len().is_multiple_of(4) {
                json["asset"]["generator"] = json!("mork");
                raw_json = serde_json::to_vec(&json).expect("json");
            }
            Self {
                json,
                raw_json,
                bin: bb.data,
                rest_root,
                t_local,
                ibms_by_node,
                walk_key1_root: walk_t[1],
                walk_key1_local_q,
                ground_aabbs,
            }
        }

        fn to_glb(&self) -> Vec<u8> {
            let mut raw_json = serde_json::to_vec(&self.json).expect("json");
            if raw_json.len().is_multiple_of(4) {
                raw_json.push(b' ');
            }
            pack_glb(&raw_json, &self.bin, b' ', 0)
        }

        fn glb_with_bin(&self, edit: impl FnOnce(&mut [u8])) -> Vec<u8> {
            let mut bin = self.bin.clone();
            edit(&mut bin);
            pack_glb(&self.raw_json, &bin, b' ', 0)
        }
    }

    fn assert_refused(block: &mut OwnedBlock, bytes: &[u8], expected_substr: &str, label: &str) {
        let arena = block.arena();
        let err = from_glb(&arena, "synth.glb", bytes)
            .err()
            .unwrap_or_else(|| panic!("{label}: expected LoadError::Broken, got Ok"));
        match err {
            LoadError::Broken(msg) => {
                assert!(msg.contains("synth.glb"), "{label}: error missed file name: {msg}");
                assert!(
                    msg.contains(expected_substr),
                    "{label}: expected error containing {expected_substr:?}, got {msg:?}"
                );
            }
            LoadError::Unusable { why, .. } => panic!("{label}: expected Broken, got Unusable({why})"),
        }
    }

    /// Tests container framing, padding, buffer and accessor safety refusals.
    fn check_container_and_accessor_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        let valid_json = serde_json::to_vec(&base.json).expect("json");
        assert_ne!(valid_json.len() % 4, 0, "base JSON must require padding");
        assert_ne!(base.bin.len() % 4, 0, "base BIN must require padding");
        let base_glb = base.to_glb();

        let mut bad = base_glb.clone();
        bad[0] = b'X';
        assert_refused(block, &bad, "not a glTF 2 binary", "bad_magic");

        let mut bad = base_glb.clone();
        bad[4..8].copy_from_slice(&1u32.to_le_bytes());
        assert_refused(block, &bad, "not a glTF 2 binary", "bad_version");

        let mut bad = base_glb.clone();
        bad.pop();
        assert_refused(block, &bad, "header length", "wrong_total_length");

        let mut bad = base_glb.clone();
        let unaligned_len = (u32::from_le_bytes(bad[12..16].try_into().expect("u32")) - 1).to_le_bytes();
        bad[12..16].copy_from_slice(&unaligned_len);
        assert_refused(block, &bad, "unaligned length", "unaligned_chunk_length");

        let mut bad = base_glb.clone();
        bad[12..16].copy_from_slice(&0xFFFF_FFFCu32.to_le_bytes());
        assert_refused(block, &bad, "runs past the end", "chunk_past_end");

        // Duplicate JSON and BIN chunks.
        let mut bad = base_glb.clone();
        let extra = [4u32.to_le_bytes(), *b"JSON", *b"{}  "].concat();
        bad.extend_from_slice(&extra);
        let new_len = u32::try_from(bad.len()).expect("len").to_le_bytes();
        bad[8..12].copy_from_slice(&new_len);
        assert_refused(block, &bad, "duplicate JSON chunk", "duplicate_json_chunk");

        let mut bad = base_glb;
        let extra_bin = [4u32.to_le_bytes(), *b"BIN\0", [0, 0, 0, 0]].concat();
        bad.extend_from_slice(&extra_bin);
        let new_len = u32::try_from(bad.len()).expect("len").to_le_bytes();
        bad[8..12].copy_from_slice(&new_len);
        assert_refused(block, &bad, "duplicate BIN chunk", "duplicate_bin_chunk");

        // Missing BIN chunk.
        let mut json_only = valid_json.clone();
        while !json_only.len().is_multiple_of(4) {
            json_only.push(b' ');
        }
        let total = u32::try_from(12 + 8 + json_only.len()).expect("len");
        let mut no_bin = Vec::new();
        no_bin.extend_from_slice(b"glTF");
        no_bin.extend_from_slice(&2u32.to_le_bytes());
        no_bin.extend_from_slice(&total.to_le_bytes());
        no_bin.extend_from_slice(&u32::try_from(json_only.len()).expect("len").to_le_bytes());
        no_bin.extend_from_slice(b"JSON");
        no_bin.extend_from_slice(&json_only);
        assert_refused(block, &no_bin, "needs a JSON and a BIN chunk", "missing_bin_chunk");

        // JSON padded with zero bytes instead of spaces; BIN padded with spaces instead of zeros.
        assert_refused(block, &pack_glb(&valid_json, &base.bin, 0, 0), "zero byte padding", "json_zero_padded");
        assert_refused(block, &pack_glb(&valid_json, &base.bin, b' ', b' '), "non-zero byte", "bin_nonzero_padded");

        // Buffer refusals.
        let mut m = base.clone();
        m.json["buffers"] = json!([]);
        assert_refused(block, &m.to_glb(), "needs exactly 1 buffer", "wrong_buffer_count");

        let mut m = base.clone();
        m.json["buffers"][0]["uri"] = json!("ext.bin");
        assert_refused(block, &m.to_glb(), "must not carry a uri", "buffer_with_uri");

        let mut m = base.clone();
        m.json["buffers"][0]["byteLength"] = json!(m.bin.len() + 4);
        assert_refused(block, &m.to_glb(), "does not match BIN chunk length", "buffer_length_mismatch");

        // Accessor & bufferView safety refusals (OOB, overflow, count==0 OOB, stride, buffer!=0, normalized, sparse).
        let mut m = base.clone();
        m.json["accessors"][0]["count"] = json!(usize::MAX);
        assert_refused(block, &m.to_glb(), "runs past its buffer view", "accessor_overflow_count");

        let mut m = base.clone();
        m.json["accessors"][0]["count"] = json!(0);
        m.json["bufferViews"][0]["byteLength"] = json!(m.bin.len() + 100);
        assert_refused(block, &m.to_glb(), "runs past its buffer view", "accessor_count_zero_view_oob");

        let mut m = base.clone();
        m.json["bufferViews"][0]["byteStride"] = json!(4);
        assert_refused(block, &m.to_glb(), "elements overlap", "accessor_overlapping_stride");

        let mut m = base.clone();
        m.json["bufferViews"][0]["buffer"] = json!(1);
        assert_refused(block, &m.to_glb(), "references buffer 1", "accessor_wrong_buffer");

        let mut m = base.clone();
        m.json["accessors"][0]["normalized"] = json!(true);
        assert_refused(block, &m.to_glb(), "is normalized", "accessor_normalized");

        let mut m = base.clone();
        m.json["accessors"][0]["sparse"] = json!({ "count": 1 });
        assert_refused(block, &m.to_glb(), "sparse storage", "accessor_sparse");
    }

    /// Tests mesh, attribute encoding, single-joint vertex, and single-joint triangle refusals.
    fn check_mesh_and_ownership_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        let mut m = base.clone();
        m.json["meshes"] = json!([]);
        assert_refused(block, &m.to_glb(), "needs exactly 1 mesh", "wrong_mesh_count");

        let mut m = base.clone();
        let prim = m.json["meshes"][0]["primitives"][0].clone();
        m.json["meshes"][0]["primitives"] = json!([prim.clone(), prim]);
        assert_refused(block, &m.to_glb(), "needs exactly 1 primitive", "wrong_primitive_count");

        let mut m = base.clone();
        m.json["meshes"][0]["primitives"][0]["mode"] = json!(5);
        assert_refused(block, &m.to_glb(), "has mode 5", "non_triangle_mode");

        let mut m = base.clone();
        m.json["meshes"][0]["primitives"][0].as_object_mut().expect("obj").remove("indices");
        assert_refused(block, &m.to_glb(), "has no indices", "missing_indices");

        let mut m = base.clone();
        let idx_acc =
            usize::try_from(m.json["meshes"][0]["primitives"][0]["indices"].as_u64().expect("acc")).expect("usize");
        m.json["accessors"][idx_acc]["componentType"] = json!(UNSIGNED_BYTE);
        assert_refused(block, &m.to_glb(), "INDICES: glb: accessor", "wrong_indices_type");

        let mut m = base.clone();
        let idx_acc =
            usize::try_from(m.json["meshes"][0]["primitives"][0]["indices"].as_u64().expect("acc")).expect("usize");
        m.json["accessors"][idx_acc]["count"] = json!(0);
        assert_refused(block, &m.to_glb(), "has no indices", "empty_indices");

        let mut m = base.clone();
        let idx_acc =
            usize::try_from(m.json["meshes"][0]["primitives"][0]["indices"].as_u64().expect("acc")).expect("usize");
        m.json["accessors"][idx_acc]["count"] = json!(20);
        assert_refused(block, &m.to_glb(), "not whole triangles", "bad_index_count");

        let mut m = base.clone();
        m.json["meshes"][0]["primitives"][0]["attributes"].as_object_mut().expect("obj").remove("COLOR_0");
        assert_refused(block, &m.to_glb(), "misses attribute COLOR_0", "missing_color_attr");

        let mut m = base.clone();
        m.json["accessors"][3]["componentType"] = json!(FLOAT);
        assert_refused(block, &m.to_glb(), "JOINTS_0 accessor 3", "wrong_joints_type");

        let mut m = base.clone();
        m.json["accessors"][2]["type"] = json!("VEC3");
        assert_refused(block, &m.to_glb(), "COLOR_0", "wrong_color_type");

        let mut m = base.clone();
        m.json["accessors"][1]["count"] = json!(18);
        assert_refused(block, &m.to_glb(), "attributes differ in count", "mismatched_attr_count");

        // Non-finite POSITION and zero NORMAL.
        let pos_off = usize::try_from(base.json["bufferViews"][0]["byteOffset"].as_u64().expect("off")).expect("usize");
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[pos_off..pos_off + 4].copy_from_slice(&f32::NAN.to_le_bytes())),
            "non-finite POSITION",
            "nan_position",
        );

        let norm_off =
            usize::try_from(base.json["bufferViews"][1]["byteOffset"].as_u64().expect("off")).expect("usize");
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[norm_off..norm_off + 12].fill(0)),
            "invalid NORMAL",
            "zero_normal",
        );

        // Shared vertex weights [0.5, 0.5, 0, 0].
        let w_off = usize::try_from(base.json["bufferViews"][4]["byteOffset"].as_u64().expect("off")).expect("usize");
        assert_refused(
            block,
            &base.glb_with_bin(|bin| {
                bin[w_off..w_off + 4].copy_from_slice(&0.5f32.to_le_bytes());
                bin[w_off + 4..w_off + 8].copy_from_slice(&0.5f32.to_le_bytes());
            }),
            "weights on more than one joint",
            "shared_vertex_weights",
        );

        let idx_acc =
            usize::try_from(base.json["meshes"][0]["primitives"][0]["indices"].as_u64().expect("acc")).expect("usize");
        let idx_off = accessor_offset(&base.json, u64::try_from(idx_acc).expect("u64"));
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[idx_off..idx_off + 2].copy_from_slice(&99u16.to_le_bytes())),
            "not whole triangles",
            "oob_triangle_index",
        );

        // Single weight != 1.0 ([0.9, 0, 0, 0]) and zero weights ([0, 0, 0, 0]).
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[w_off..w_off + 4].copy_from_slice(&0.9f32.to_le_bytes())),
            "expected 1.0 within 1e-5",
            "bad_single_weight",
        );

        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[w_off..w_off + 16].fill(0)),
            "no non-zero joint weight",
            "zero_vertex_weight",
        );

        // Out-of-range joint index on vertex.
        let j_off = usize::try_from(base.json["bufferViews"][3]["byteOffset"].as_u64().expect("off")).expect("usize");
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[j_off] = 99),
            "joint index 99 is out of range",
            "oob_vertex_joint",
        );

        // Mixed-joint triangle whose 3 vertices are each single-joint (triangle 0 gets vertex 6 from stalk).
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[idx_off + 4..idx_off + 6].copy_from_slice(&6u16.to_le_bytes())),
            "mesh 0 primitive 0 triangle 0 spans multiple joints",
            "mixed_joint_triangle",
        );
    }

    /// Tests skin, hierarchy, rest transform, mesh node, and IBM refusals.
    fn check_skin_and_hierarchy_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        let mut m = base.clone();
        m.json["skins"] = json!([]);
        assert_refused(block, &m.to_glb(), "needs exactly 1 skin", "wrong_skin_count");

        let mut m = base.clone();
        m.json["skins"][0]["joints"] = json!([]);
        assert_refused(block, &m.to_glb(), "joint count 0", "zero_joints");

        let mut m = base.clone();
        m.json["skins"][0]["joints"] = json!((0..65).collect::<Vec<usize>>());
        assert_refused(block, &m.to_glb(), "joint count 65", "too_many_joints");

        let mut m = base.clone();
        m.json["skins"][0]["joints"][0] = json!(99);
        assert_refused(block, &m.to_glb(), "node 99 is out of range", "oob_skin_joint");

        let mut m = base.clone();
        m.json["skins"][0]["joints"][0] = json!(0);
        assert_refused(block, &m.to_glb(), "lists node 0 more than once", "duplicate_skin_joint");

        let mut m = base.clone();
        m.json["nodes"][1]["name"] = json!("");
        assert_refused(block, &m.to_glb(), "has no name", "missing_joint_name");

        let mut m = base.clone();
        m.json["nodes"][2]["name"] = json!("stalk");
        assert_refused(block, &m.to_glb(), "duplicate joint name stalk", "duplicate_joint_name");

        // Hierarchy cycle (node 2 -> node 0) and multi-parent DAG (node 2 under both node 1 and node 4).
        let mut m = base.clone();
        m.json["nodes"][2]["children"] = json!([0]);
        assert_refused(block, &m.to_glb(), "contains a cycle", "node_hierarchy_cycle");

        let mut m = base.clone();
        m.json["nodes"][4]["children"] = json!([2]);
        assert_refused(block, &m.to_glb(), "more than one parent", "node_multi_parent");

        // Disconnected joint roots (detach stalk from gourd).
        let mut m = base.clone();
        m.json["nodes"][0]["children"] = json!([4, 5]);
        assert_refused(block, &m.to_glb(), "disconnected joint roots", "disconnected_joint_roots");

        // Non-joint node inserted between gourd (0) and stalk (1).
        let mut m = base.clone();
        m.json["nodes"].as_array_mut().expect("arr").push(json!({ "name": "spacer", "children": [1] }));
        m.json["nodes"][0]["children"] = json!([7, 4, 5]);
        assert_refused(block, &m.to_glb(), "non-joint node 7 between", "non_joint_between_joints");

        // Non-identity ancestor above root joint.
        let mut m = base.clone();
        m.json["nodes"].as_array_mut().expect("arr").push(json!({
            "name": "armature", "translation": [0.1, 0.0, 0.0], "children": [0]
        }));
        assert_refused(
            block,
            &m.to_glb(),
            "ancestor node 7 above root joint is not identity",
            "non_identity_root_ancestor",
        );

        // Joint matrix, non-unit scale, non-unit rotation.
        let mut m = base.clone();
        m.json["nodes"][1]["matrix"] =
            json!([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        assert_refused(block, &m.to_glb(), "carries a matrix", "joint_matrix");

        let mut m = base.clone();
        m.json["nodes"][1]["scale"] = json!([1.0, 1.05, 1.0]);
        assert_refused(block, &m.to_glb(), "non-unit scale", "non_unit_joint_scale");

        let mut m = base.clone();
        m.json["nodes"][1]["rotation"] = json!([0.0, 0.0, 0.0, 2.0]);
        assert_refused(block, &m.to_glb(), "non-unit or non-finite rotation", "non_unit_joint_rotation");

        // Mesh node missing skin, transformed mesh node, missing IBM, mismatched IBM.
        let mut m = base.clone();
        m.json["nodes"][6].as_object_mut().expect("obj").remove("skin");
        assert_refused(block, &m.to_glb(), "must reference mesh 0 and skin 0", "mesh_node_missing_skin");

        let mut m = base.clone();
        m.json["nodes"][6]["translation"] = json!([0.0, 0.05, 0.0]);
        assert_refused(block, &m.to_glb(), "mesh node 6 (or ancestor 6) is not identity", "transformed_mesh_node");

        let mut m = base.clone();
        m.json["skins"][0].as_object_mut().expect("obj").remove("inverseBindMatrices");
        assert_refused(block, &m.to_glb(), "misses inverseBindMatrices", "missing_ibm");

        let ibm_off = usize::try_from(base.json["bufferViews"][5]["byteOffset"].as_u64().expect("off")).expect("usize");
        let orig = f32::from_le_bytes(base.bin[ibm_off..ibm_off + 4].try_into().expect("f32"));
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[ibm_off..ibm_off + 4].copy_from_slice(&(orig + 0.01).to_le_bytes())),
            "inverseBindMatrices accessor 5",
            "mismatched_ibm",
        );
    }

    /// Tests animation, clock, loop seam, and overlay root refusals.
    fn check_clip_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        let mut m = base.clone();
        m.json["animations"].as_array_mut().expect("arr").pop();
        assert_refused(block, &m.to_glb(), "missing required clip flinch", "missing_required_clip");

        let mut m = base.clone();
        let mut extra = m.json["animations"][0].clone();
        extra["name"] = json!("jump");
        m.json["animations"].as_array_mut().expect("arr").push(extra);
        assert_refused(block, &m.to_glb(), "unexpected clip name jump", "extra_clip");

        let mut m = base.clone();
        let dup = m.json["animations"][0].clone();
        m.json["animations"].as_array_mut().expect("arr").push(dup);
        assert_refused(block, &m.to_glb(), "clip idle is listed more than once", "duplicate_clip");

        let mut m = base.clone();
        m.json["animations"][0]["channels"] = json!([]);
        assert_refused(block, &m.to_glb(), "clip idle has no channels", "empty_clip_channels");

        let mut m = base.clone();
        m.json["animations"][0]["samplers"][0]["interpolation"] = json!("STEP");
        assert_refused(block, &m.to_glb(), "expected LINEAR", "non_linear_interpolation");

        let mut m = base.clone();
        m.json["animations"][0]["channels"][1]["target"]["node"] = json!(6);
        assert_refused(block, &m.to_glb(), "targets non-joint node 6", "non_joint_channel_target");

        let mut m = base.clone();
        m.json["animations"][0]["channels"][0]["target"]["node"] = json!(1);
        assert_refused(block, &m.to_glb(), "translates non-root joint stalk", "non_root_translation");

        let mut m = base.clone();
        m.json["animations"][0]["channels"][1]["target"]["path"] = json!("scale");
        assert_refused(block, &m.to_glb(), "unsupported target path scale", "scale_channel");

        let mut m = base.clone();
        m.json["animations"][0]["channels"][2]["target"]["node"] = json!(1);
        assert_refused(block, &m.to_glb(), "duplicates rotation for joint stalk", "duplicate_channel_target");

        // Key count < 2, mismatched channel clocks, non-zero start, uneven spacing.
        let mut m = base.clone();
        let t_acc =
            usize::try_from(m.json["animations"][0]["samplers"][0]["input"].as_u64().expect("acc")).expect("usize");
        m.json["accessors"][t_acc]["count"] = json!(1);
        assert_refused(block, &m.to_glb(), "need >= 2", "too_few_keys");

        let mut m = base.clone();
        let flinch_t_acc = m.json["animations"][3]["samplers"][0]["input"].clone();
        m.json["animations"][0]["samplers"][1]["input"] = flinch_t_acc;
        assert_refused(block, &m.to_glb(), "differs from clip clock", "mismatched_channel_timestamps");

        let t_off =
            accessor_offset(&base.json, base.json["animations"][0]["samplers"][0]["input"].as_u64().expect("a"));
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[t_off..t_off + 4].copy_from_slice(&0.05f32.to_le_bytes())),
            "starts at 0.05",
            "non_zero_start_time",
        );

        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[t_off + 4..t_off + 8].copy_from_slice(&0.20f32.to_le_bytes())),
            "not uniform",
            "uneven_key_spacing",
        );

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["clips"]["idle"]["spanSeconds"] = json!(0.75);
        assert_refused(block, &m.to_glb(), "spanSeconds is 0.75, expected 1", "wrong_loop_span");

        assert_refused(
            block,
            &base.glb_with_bin(|bin| {
                for s in 0..4 {
                    let off = accessor_offset(
                        &base.json,
                        base.json["animations"][0]["samplers"][s]["output"].as_u64().expect("a"),
                    );
                    let elem = if s == 0 { 12 } else { 16 };
                    let k0 = bin[off..off + elem].to_vec();
                    bin[off + 3 * elem..off + 4 * elem].copy_from_slice(&k0);
                }
            }),
            "last key duplicates key 0",
            "duplicated_loop_seam_key",
        );

        let rot_off =
            accessor_offset(&base.json, base.json["animations"][0]["samplers"][1]["output"].as_u64().expect("a"));
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[rot_off..rot_off + 4].copy_from_slice(&2.0f32.to_le_bytes())),
            "non-unit quaternion",
            "non_unit_clip_quat",
        );
        check_overlay_root_refusals(base, block);
    }

    fn check_overlay_root_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        // Overlay sideways (+x) and forward (-z) root movement > 1e-5 m refused naming clip and key.
        let atk_off =
            accessor_offset(&base.json, base.json["animations"][2]["samplers"][0]["output"].as_u64().expect("a"));
        #[allow(clippy::cast_possible_truncation)]
        let shifted_x = (base.rest_root[0] + 2e-5) as f32;
        assert_refused(
            block,
            &base.glb_with_bin(|bin| {
                bin[atk_off + 2 * 12..atk_off + 2 * 12 + 4].copy_from_slice(&shifted_x.to_le_bytes());
            }),
            "clip attack key 2 moves root sideways or ahead",
            "overlay_sideways_root",
        );

        let fl_off =
            accessor_offset(&base.json, base.json["animations"][3]["samplers"][0]["output"].as_u64().expect("a"));
        #[allow(clippy::cast_possible_truncation)]
        let shifted_z = (base.rest_root[2] - 2e-5) as f32;
        assert_refused(
            block,
            &base.glb_with_bin(|bin| {
                bin[fl_off + 12 + 8..fl_off + 12 + 12].copy_from_slice(&shifted_z.to_le_bytes());
            }),
            "clip flinch key 1 moves root sideways or ahead",
            "overlay_forward_root",
        );
    }

    fn accessor_offset(json: &Value, acc: u64) -> usize {
        let acc = usize::try_from(acc).expect("usize");
        let view = usize::try_from(json["accessors"][acc]["bufferView"].as_u64().expect("v")).expect("usize");
        usize::try_from(json["bufferViews"][view]["byteOffset"].as_u64().expect("o")).expect("usize")
    }

    /// Tests `extras.mork` metadata, unknown-field, and `lowerBody` acceptance/refusals.
    fn check_extras_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        let mut m = base.clone();
        m.json["scenes"][0].as_object_mut().expect("obj").remove("extras");
        assert_refused(block, &m.to_glb(), "misses extras.mork", "missing_extras_mork");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["unknownField"] = json!(true);
        assert_refused(block, &m.to_glb(), "unknownField", "unknown_extra_field");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["headBone"] = json!("missing_head");
        assert_refused(block, &m.to_glb(), "unknown bone missing_head", "unknown_head_bone");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["lookAt"]["turnRateDegPerSecond"] = json!(0.0);
        assert_refused(block, &m.to_glb(), "turnRateDegPerSecond", "bad_look_at");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["groundBones"] = json!([]);
        assert_refused(block, &m.to_glb(), "groundBones must not be empty", "empty_ground_bones");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["groundBones"] = json!(["stilt_a", "stilt_a"]);
        assert_refused(block, &m.to_glb(), "more than once", "duplicate_ground_bones");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["groundBones"] = json!(["no_such_bone"]);
        assert_refused(block, &m.to_glb(), "unknown bone no_such_bone", "unknown_ground_bone");

        // Ground bone with zero mesh vertices (reassign stilt_b's triangle vertices to gourd).
        let j_off = usize::try_from(base.json["bufferViews"][3]["byteOffset"].as_u64().expect("o")).expect("usize");
        assert_refused(
            block,
            &base.glb_with_bin(|bin| {
                for v in 18..21 {
                    bin[j_off + v * 4] = 5; // skin slot 5 is gourd
                }
            }),
            "stilt_b has no mesh vertices",
            "vertexless_ground_bone",
        );

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["strideMetres"] = json!(0.0);
        assert_refused(block, &m.to_glb(), "strideMetres", "bad_stride");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["clips"]["walk"]["cycles"] = json!(0.0);
        assert_refused(block, &m.to_glb(), "clips.walk.cycles", "bad_walk_cycles");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["idleBlendSpeed"] = json!(-0.1);
        assert_refused(block, &m.to_glb(), "idleBlendSpeed", "bad_idle_blend_speed");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["hitAtSimSeconds"] = json!(0.6);
        assert_refused(block, &m.to_glb(), "hitAtSimSeconds", "hit_past_attack_duration");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["attackReleaseSeconds"] = json!(0.0);
        assert_refused(block, &m.to_glb(), "release seconds", "zero_release_with_freed_bones");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["attackFreedBones"] = json!(["no_branch"]);
        assert_refused(block, &m.to_glb(), "freed bone no_branch is unknown", "unknown_freed_bone");

        check_lower_body_extras(base, block);
    }

    /// Tests `extras.mork.lowerBody` acceptance (absent and valid) and every limit/chain refusal.
    fn check_lower_body_extras(base: &SyntheticFigure, block: &mut OwnedBlock) {
        // Absent `lowerBody` yields `None` (figures without it stay on Piece 1's rule).
        {
            let arena = block.arena();
            let (humanoid, _) = from_glb(&arena, "synth.glb", &base.to_glb()).expect("base loads");
            assert!(humanoid.lower_body.is_none(), "absent lowerBody must load as None");
        }
        // Valid parent-first spine chain (`stalk` -> `knob`, 60 deg limit, 24 + 36 <= 45 deg per joint).
        {
            let mut m = base.clone();
            m.json["scenes"][0]["extras"]["mork"]["lowerBody"] = json!({
                "yawLimitDeg": 60.0,
                "spine": [
                    { "bone": "stalk", "share": 0.4 },
                    { "bone": "knob", "share": 0.6 }
                ]
            });
            let arena = block.arena();
            let (humanoid, _) = from_glb(&arena, "synth.glb", &m.to_glb()).expect("valid lowerBody loads");
            let lower = humanoid.lower_body.expect("lower_body parsed");
            assert!((lower.yaw_limit - 60.0_f64.to_radians()).abs() < 1e-12);
            // BFS parent-first remap of [gourd, stalk(0), knob(1), branch(1), stilt_a(0), stilt_b(0)]
            // places stalk at 1 and knob at 4.
            assert_eq!(humanoid.body.bone_index("stalk"), Some(1));
            assert_eq!(humanoid.body.bone_index("knob"), Some(4));
            assert_eq!(
                lower.spine,
                [SpineShare { bone: 1, share: 0.4 }, SpineShare { bone: 4, share: 0.6 }].as_slice()
            );
        }

        let cases = [
            (json!({ "yawLimitDeg": 0.0, "spine": [{ "bone": "stalk", "share": 1.0 }] }), "yawLimitDeg", "lb_zero_yaw"),
            (
                json!({ "yawLimitDeg": 95.0, "spine": [{ "bone": "stalk", "share": 0.5 }, { "bone": "knob", "share": 0.5 }] }),
                "yawLimitDeg",
                "lb_huge_yaw",
            ),
            (json!({ "yawLimitDeg": 60.0, "spine": [] }), "spine must not be empty", "lb_empty_spine"),
            (
                json!({ "yawLimitDeg": 30.0, "spine": [{ "bone": "no_spine", "share": 1.0 }] }),
                "unknown bone no_spine",
                "lb_unknown_bone",
            ),
            (
                json!({ "yawLimitDeg": 30.0, "spine": [{ "bone": "gourd", "share": 1.0 }] }),
                "root bone gourd",
                "lb_root_bone",
            ),
            (
                json!({ "yawLimitDeg": 30.0, "spine": [{ "bone": "stalk", "share": 0.5 }, { "bone": "stalk", "share": 0.5 }] }),
                "more than once",
                "lb_dup_bone",
            ),
            (
                json!({ "yawLimitDeg": 60.0, "spine": [{ "bone": "knob", "share": 0.5 }, { "bone": "stalk", "share": 0.5 }] }),
                "not a descendant of knob",
                "lb_reversed_chain",
            ),
            (
                json!({ "yawLimitDeg": 60.0, "spine": [{ "bone": "stalk", "share": 0.5 }, { "bone": "stilt_a", "share": 0.5 }] }),
                "not a descendant of stalk",
                "lb_sibling_chain",
            ),
            (
                json!({ "yawLimitDeg": 60.0, "spine": [{ "bone": "stalk", "share": 0.0 }, { "bone": "knob", "share": 1.0 }] }),
                "share",
                "lb_zero_share",
            ),
            (
                json!({ "yawLimitDeg": 60.0, "spine": [{ "bone": "stalk", "share": 0.4 }, { "bone": "knob", "share": 0.4 }] }),
                "shares sum to",
                "lb_bad_sum",
            ),
            (
                json!({ "yawLimitDeg": 60.0, "spine": [{ "bone": "stalk", "share": 1.0 }] }),
                "exceeds",
                "lb_joint_twist_cap",
            ),
        ];
        for (value, substr, label) in cases {
            let mut m = base.clone();
            m.json["scenes"][0]["extras"]["mork"]["lowerBody"] = value;
            assert_refused(block, &m.to_glb(), substr, label);
        }
    }

    /// Tests remaining bounds, index, NaN, and malformed-table refusal branches.
    fn check_more_safety_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        let mut m = base.clone();
        m.json["meshes"][0]["primitives"][0]["attributes"]["POSITION"] = json!(999);
        assert_refused(block, &m.to_glb(), "no accessor 999", "missing_accessor");

        let mut m = base.clone();
        m.json["accessors"][0]["bufferView"] = json!(999);
        assert_refused(block, &m.to_glb(), "no buffer view for accessor 0", "missing_buffer_view");

        let mut m = base.clone();
        for a in 0..5 {
            m.json["accessors"][a]["count"] = json!(0);
        }
        assert_refused(block, &m.to_glb(), "invalid vertex count 0", "zero_vertices");

        let col_off = usize::try_from(base.json["bufferViews"][2]["byteOffset"].as_u64().expect("o")).expect("usize");
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[col_off..col_off + 4].copy_from_slice(&f32::NAN.to_le_bytes())),
            "non-finite COLOR_0",
            "nan_color",
        );

        let w_off = usize::try_from(base.json["bufferViews"][4]["byteOffset"].as_u64().expect("o")).expect("usize");
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[w_off..w_off + 4].copy_from_slice(&f32::NAN.to_le_bytes())),
            "non-finite WEIGHTS_0",
            "nan_weight",
        );

        let mut m = base.clone();
        m.json["scenes"] = json!([]);
        assert_refused(block, &m.to_glb(), "needs exactly 1 scene", "wrong_scene_count");

        let mut m = base.clone();
        m.json["nodes"][0]["children"] = json!([99]);
        assert_refused(block, &m.to_glb(), "child 99 is out of range", "oob_node_child");

        let mut m = base.clone();
        m.json["nodes"][6].as_object_mut().expect("obj").remove("mesh");
        m.json["nodes"][6].as_object_mut().expect("obj").remove("skin");
        assert_refused(block, &m.to_glb(), "needs exactly 1 mesh node, found 0", "no_mesh_node");

        let mut m = base.clone();
        m.json["nodes"].as_array_mut().expect("arr").push(json!({ "name": "extra_mesh", "mesh": 0, "skin": 0 }));
        assert_refused(block, &m.to_glb(), "found more than 1", "two_mesh_nodes");

        let mut m = base.clone();
        m.json["nodes"][6].as_object_mut().expect("obj").remove("mesh");
        m.json["nodes"][6].as_object_mut().expect("obj").remove("skin");
        m.json["nodes"][0]["mesh"] = json!(0);
        m.json["nodes"][0]["skin"] = json!(0);
        assert_refused(block, &m.to_glb(), "must not also be a skin joint", "mesh_node_is_joint");

        let mut m = base.clone();
        m.json["accessors"][5]["count"] = json!(5);
        assert_refused(block, &m.to_glb(), "has 5 matrices, expected 6", "wrong_ibm_count");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["lookAt"]["yawLimitDeg"] = json!(200.0);
        assert_refused(block, &m.to_glb(), "yawLimitDeg", "bad_look_at_yaw");

        let mut m = base.clone();
        m.json["animations"][0]["channels"][0]["sampler"] = json!(99);
        assert_refused(block, &m.to_glb(), "missing sampler 99", "missing_sampler");

        let t_off =
            accessor_offset(&base.json, base.json["animations"][0]["samplers"][0]["input"].as_u64().expect("a"));
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[t_off + 4..t_off + 8].copy_from_slice(&f32::NAN.to_le_bytes())),
            "non-finite timestamp",
            "nan_timestamp",
        );

        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[t_off + 4..t_off + 8].copy_from_slice(&0.0f32.to_le_bytes())),
            "not strictly rising",
            "non_rising_timestamp",
        );

        let mut m = base.clone();
        let r_acc =
            usize::try_from(m.json["animations"][0]["samplers"][1]["output"].as_u64().expect("a")).expect("usize");
        m.json["accessors"][r_acc]["count"] = json!(3);
        assert_refused(block, &m.to_glb(), "has 3 rotations, expected 4", "wrong_rotation_count");

        let tr_off =
            accessor_offset(&base.json, base.json["animations"][0]["samplers"][0]["output"].as_u64().expect("a"));
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[tr_off..tr_off + 4].copy_from_slice(&f32::NAN.to_le_bytes())),
            "non-finite translation",
            "nan_clip_translation",
        );
    }

    /// Tests clip key count cap (input & output, tiny 1M-key file and valid-buffer 1025-key clip)
    /// and the reviewer's 5-microsecond multi-channel clock case.
    fn check_clip_key_cap_and_clock_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        let append_f32 = |m: &mut SyntheticFigure, vals: &[f32], count: usize, kind: &str| -> usize {
            while !m.bin.len().is_multiple_of(4) {
                m.bin.push(0);
            }
            let off = m.bin.len();
            for &v in vals {
                m.bin.extend_from_slice(&v.to_le_bytes());
            }
            let views = m.json["bufferViews"].as_array_mut().expect("views");
            let v_idx = views.len();
            views.push(json!({ "buffer": 0, "byteOffset": off, "byteLength": vals.len() * 4 }));
            let accs = m.json["accessors"].as_array_mut().expect("accs");
            let a_idx = accs.len();
            accs.push(json!({ "bufferView": v_idx, "componentType": FLOAT, "count": count, "type": kind }));
            a_idx
        };

        // Point 1: tiny file (~few hundred bytes of clip data) claiming 1,000,000 keys through shared accessor,
        // checked on input and output alike BEFORE decoding.
        let mut m = base.clone();
        let t_acc =
            usize::try_from(m.json["animations"][0]["samplers"][0]["input"].as_u64().expect("a")).expect("usize");
        m.json["accessors"][t_acc]["count"] = json!(1_000_000);
        assert_refused(
            block,
            &m.to_glb(),
            "clip idle channel 0 input accessor",
            "tiny_file_million_keys_input_names_channel",
        );
        assert_refused(block, &m.to_glb(), "1000000 keys, exceeding max 1024", "tiny_file_million_keys_input_count");

        let mut m = base.clone();
        let tr_acc =
            usize::try_from(m.json["animations"][0]["samplers"][0]["output"].as_u64().expect("a")).expect("usize");
        m.json["accessors"][tr_acc]["count"] = json!(1_000_000);
        assert_refused(
            block,
            &m.to_glb(),
            "clip idle channel 0 output accessor",
            "million_keys_translation_output_channel",
        );
        assert_refused(block, &m.to_glb(), "1000000 keys, exceeding max 1024", "million_keys_translation_output_count");

        let mut m = base.clone();
        let rot_acc =
            usize::try_from(m.json["animations"][0]["samplers"][1]["output"].as_u64().expect("a")).expect("usize");
        m.json["accessors"][rot_acc]["count"] = json!(1_000_000);
        assert_refused(
            block,
            &m.to_glb(),
            "clip idle channel 1 output accessor",
            "million_keys_rotation_output_channel",
        );
        assert_refused(block, &m.to_glb(), "1000000 keys, exceeding max 1024", "million_keys_rotation_output_count");

        // Real 1025-key valid-buffer clip (would decode and load cleanly without MAX_CLIP_KEYS).
        let mut m = base.clone();
        let keys = MAX_CLIP_KEYS + 1;
        #[allow(clippy::cast_precision_loss)]
        let ts: Vec<f32> = (0..keys).map(|k| k as f32 * 0.01).collect();
        #[allow(clippy::cast_possible_truncation)]
        let root_ts: Vec<f32> = (0..keys).flat_map(|_| base.rest_root.map(|c| c as f32)).collect();
        let rots: Vec<f32> = (0..keys).flat_map(|_| [0.0f32, 0.0, 0.0, 1.0]).collect();
        let t_1025 = append_f32(&mut m, &ts, keys, "SCALAR");
        let tr_1025 = append_f32(&mut m, &root_ts, keys, "VEC3");
        let rot_1025 = append_f32(&mut m, &rots, keys, "VEC4");
        m.json["animations"][3]["samplers"][0]["input"] = json!(t_1025);
        m.json["animations"][3]["samplers"][0]["output"] = json!(tr_1025);
        m.json["animations"][3]["samplers"][1]["input"] = json!(t_1025);
        m.json["animations"][3]["samplers"][1]["output"] = json!(rot_1025);
        m.json["buffers"][0]["byteLength"] = json!(m.bin.len());
        assert_refused(block, &m.to_glb(), "1025 keys, exceeding max 1024", "valid_buffer_1025_keys");

        // Point 7: reviewer's exact 5 us case: channel 0 = [0, 5e-6, 10e-6], channel 1 = [0, 0, 10e-6].
        let mut m = base.clone();
        let t_ref_5us = append_f32(&mut m, &[0.0, 5e-6, 10e-6], 3, "SCALAR");
        let t_nonrising_5us = append_f32(&mut m, &[0.0, 0.0, 10e-6], 3, "SCALAR");
        m.json["animations"][3]["samplers"][0]["input"] = json!(t_ref_5us);
        m.json["animations"][3]["samplers"][1]["input"] = json!(t_nonrising_5us);
        let fl_tr =
            usize::try_from(m.json["animations"][3]["samplers"][0]["output"].as_u64().expect("a")).expect("usize");
        let fl_rot =
            usize::try_from(m.json["animations"][3]["samplers"][1]["output"].as_u64().expect("a")).expect("usize");
        m.json["accessors"][fl_tr]["count"] = json!(3);
        m.json["accessors"][fl_rot]["count"] = json!(3);
        m.json["buffers"][0]["byteLength"] = json!(m.bin.len());
        assert_refused(block, &m.to_glb(), "outside 0.001..=10", "five_microsecond_non_rising_clock");
    }

    /// Tests unsupported scene/skin/morph/extension refusals and playback parameter range bounds.
    fn check_scene_morph_ext_and_range_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        // Point 5: extensionsRequired, scene reachability, skin.skeleton, morph targets and weights.
        let mut m = base.clone();
        m.json["extensionsRequired"] = json!(["KHR_draco_mesh_compression", "EXT_meshopt_compression"]);
        let err = from_glb(&block.arena(), "synth.glb", &m.to_glb()).err().expect("refused").to_string();
        assert!(
            err.contains("extensionsRequired")
                && err.contains("KHR_draco_mesh_compression")
                && err.contains("EXT_meshopt_compression"),
            "extensionsRequired must name every extension: {err}"
        );

        let mut m = base.clone();
        m.json["scenes"][0]["nodes"] = json!([0]);
        assert_refused(block, &m.to_glb(), "scene 0 nodes do not reach mesh node 6", "scene_omits_mesh");

        let mut m = base.clone();
        m.json["scenes"][0]["nodes"] = json!([6]);
        assert_refused(block, &m.to_glb(), "scene 0 nodes do not reach root joint gourd", "scene_omits_root");

        let mut m = base.clone();
        m.json["scenes"][0]["nodes"] = json!([0, 6, 99]);
        assert_refused(block, &m.to_glb(), "scene 0 node 99 is out of range", "scene_oob_node");

        let mut m = base.clone();
        m.json["skins"][0]["skeleton"] = json!(1);
        assert_refused(
            block,
            &m.to_glb(),
            "skin 0 skeleton node 1 is neither root joint node 0 nor an ancestor",
            "skin_skeleton_child",
        );

        let mut m = base.clone();
        m.json["skins"][0]["skeleton"] = json!(6);
        assert_refused(
            block,
            &m.to_glb(),
            "skin 0 skeleton node 6 is neither root joint node 0 nor an ancestor",
            "skin_skeleton_mesh_node",
        );

        let mut m = base.clone();
        m.json["skins"][0]["skeleton"] = json!(99);
        assert_refused(block, &m.to_glb(), "skin 0 skeleton node 99 is out of range", "skin_skeleton_oob");

        let mut m = base.clone();
        m.json["meshes"][0]["primitives"][0]["targets"] = json!([{ "POSITION": 0 }]);
        assert_refused(block, &m.to_glb(), "mesh 0 primitive 0 has 1 morph targets", "morph_targets");

        let mut m = base.clone();
        m.json["meshes"][0]["weights"] = json!([0.25]);
        assert_refused(block, &m.to_glb(), "mesh 0 has 1 morph weights", "mesh_morph_weights");

        let mut m = base.clone();
        m.json["nodes"][6]["weights"] = json!([0.5]);
        assert_refused(block, &m.to_glb(), "mesh node 6 has 1 morph weights", "node_morph_weights");

        // Point 6: just outside each playback parameter bound.
        for (field, val, label) in [
            ("strideMetres", 1e-310, "stride_tiny_overflow"),
            ("strideMetres", 0.0099, "stride_below_min"),
            ("strideMetres", 100.01, "stride_above_max"),
            ("idleBlendSpeed", 0.0099, "blend_speed_below_min"),
            ("idleBlendSpeed", 100.01, "blend_speed_above_max"),
        ] {
            let mut m = base.clone();
            m.json["scenes"][0]["extras"]["mork"][field] = json!(val);
            assert_refused(block, &m.to_glb(), "outside 0.01..=100", label);
        }
        for (val, label) in [(0.99, "cycles_below_min"), (64.01, "cycles_above_max")] {
            let mut m = base.clone();
            m.json["scenes"][0]["extras"]["mork"]["clips"]["walk"]["cycles"] = json!(val);
            assert_refused(block, &m.to_glb(), "outside 1..=64", label);
        }
        for (dt, label) in [(0.0009, "dt_below_1ms"), (10.01, "dt_above_10s")] {
            let m = SyntheticFigure::build_with_timing(false, false, (dt, 0.125, 0.1), 1.2, 0.3, 1.0);
            assert_refused(block, &m.to_glb(), "outside 0.001..=10", label);
        }
    }

    /// Tests every remaining limit in the table (just past each limit) and Draco `extensionsRequired` without `bufferView`.
    fn check_table_limit_refusals(base: &SyntheticFigure, block: &mut OwnedBlock) {
        // Draco GLB omits `bufferView` on compressed accessors: `extensionsRequired` must be refused first.
        let mut m = base.clone();
        m.json["extensionsRequired"] = json!(["KHR_draco_mesh_compression"]);
        m.json["accessors"][0].as_object_mut().expect("obj").remove("bufferView");
        assert_refused(block, &m.to_glb(), "KHR_draco_mesh_compression", "draco_without_buffer_view");

        // Spatial limits: vertices, rest translations, rest heads, clip root displacements, overlay drops (> 100 m).
        let pos_off = usize::try_from(base.json["bufferViews"][0]["byteOffset"].as_u64().expect("o")).expect("usize");
        for (val, label) in [(100.01f32, "vertex_pos_over_100m"), (-100.01f32, "vertex_neg_over_100m")] {
            assert_refused(
                block,
                &base.glb_with_bin(|bin| bin[pos_off..pos_off + 4].copy_from_slice(&val.to_le_bytes())),
                "outside -100..=100",
                label,
            );
        }

        let mut m = base.clone();
        m.json["nodes"][0]["translation"] = json!([0.0, 100.01, 0.0]);
        assert_refused(block, &m.to_glb(), "outside -100..=100", "rest_translation_over_100m");

        // Accumulated rest head > 100 m even when each local translation <= 100 m (60 + 50 = 110 m).
        let mut m = base.clone();
        m.json["nodes"][0]["translation"] = json!([0.0, 60.0, 0.0]);
        m.json["nodes"][0]["rotation"] = json!([0.0, 0.0, 0.0, 1.0]);
        m.json["nodes"][1]["translation"] = json!([0.0, 50.0, 0.0]);
        assert_refused(block, &m.to_glb(), "outside -100..=100", "rest_head_over_100m");

        // Loop clip root displacement > 100 m from rest.
        let idle_tr_off =
            accessor_offset(&base.json, base.json["animations"][0]["samplers"][0]["output"].as_u64().expect("a"));
        #[allow(clippy::cast_possible_truncation)]
        let over_x = (base.rest_root[0] + 100.01) as f32;
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[idle_tr_off + 12..idle_tr_off + 16].copy_from_slice(&over_x.to_le_bytes())),
            "outside -100..=100",
            "loop_root_displacement_over_100m",
        );

        // Overlay clip drops > 100 m (just past 100 m and huge 2e38 f32 drop).
        let atk_tr_off =
            accessor_offset(&base.json, base.json["animations"][2]["samplers"][0]["output"].as_u64().expect("a"));
        #[allow(clippy::cast_possible_truncation)]
        for (y, label) in [((base.rest_root[1] - 100.01) as f32, "overlay_drop_over_100m"), (-2e38f32, "overlay_2e38")]
        {
            assert_refused(
                block,
                &base.glb_with_bin(|bin| {
                    bin[atk_tr_off + 12 + 4..atk_tr_off + 12 + 8].copy_from_slice(&y.to_le_bytes());
                }),
                "outside -100..=100",
                label,
            );
        }

        // Mesh COLOR_0 outside 0..=1 and non-unit NORMAL.
        let col_off = usize::try_from(base.json["bufferViews"][2]["byteOffset"].as_u64().expect("o")).expect("usize");
        for (val, label) in [(-0.01f32, "color_below_0"), (1.01f32, "color_above_1")] {
            assert_refused(
                block,
                &base.glb_with_bin(|bin| bin[col_off..col_off + 4].copy_from_slice(&val.to_le_bytes())),
                "outside 0..=1",
                label,
            );
        }
        let norm_off = usize::try_from(base.json["bufferViews"][1]["byteOffset"].as_u64().expect("o")).expect("usize");
        assert_refused(
            block,
            &base.glb_with_bin(|bin| bin[norm_off..norm_off + 4].copy_from_slice(&2.0f32.to_le_bytes())),
            "invalid NORMAL",
            "non_unit_normal",
        );

        // Look turn rate above 3600 deg/s, release seconds sub-ms or past duration, duplicate freed bones.
        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["lookAt"]["turnRateDegPerSecond"] = json!(3600.01);
        assert_refused(block, &m.to_glb(), "outside 0..=3600", "look_turn_rate_over_max");

        for (val, label) in [(0.0005, "release_below_1ms"), (0.51, "release_past_duration")] {
            let mut m = base.clone();
            m.json["scenes"][0]["extras"]["mork"]["attackReleaseSeconds"] = json!(val);
            assert_refused(block, &m.to_glb(), "release seconds", label);
        }
        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["flinchReleaseSeconds"] = json!(0.31);
        assert_refused(block, &m.to_glb(), "release seconds", "flinch_release_past_duration");

        let mut m = base.clone();
        m.json["scenes"][0]["extras"]["mork"]["attackFreedBones"] = json!(["branch", "branch"]);
        assert_refused(block, &m.to_glb(), "more than once", "duplicate_freed_bone");

        // Tighter clock edge just past 1 ms and 10 s.
        for (dt, label) in [(0.000_999, "dt_1us_below_1ms"), (10.001, "dt_1ms_above_10s")] {
            let m = SyntheticFigure::build_with_timing(false, false, (dt, 0.125, 0.1), 1.2, 0.3, 1.0);
            assert_refused(block, &m.to_glb(), "outside 0.001..=10", label);
        }
    }

    /// Attack duration over `MAX_ATTACK_SECONDS` (`70 s > 65.535 s`) is refused by the reader naming file and clip.
    fn check_attack_duration_limit(base: &SyntheticFigure, block: &mut OwnedBlock) {
        let mut m = base.clone();
        let append_f32 = |m: &mut SyntheticFigure, vals: &[f32], count: usize, kind: &str| -> usize {
            while !m.bin.len().is_multiple_of(4) {
                m.bin.push(0);
            }
            let off = m.bin.len();
            for &v in vals {
                m.bin.extend_from_slice(&v.to_le_bytes());
            }
            let views = m.json["bufferViews"].as_array_mut().expect("views");
            let v_idx = views.len();
            views.push(json!({ "buffer": 0, "byteOffset": off, "byteLength": vals.len() * 4 }));
            let accs = m.json["accessors"].as_array_mut().expect("accs");
            let a_idx = accs.len();
            accs.push(json!({ "bufferView": v_idx, "componentType": FLOAT, "count": count, "type": kind }));
            a_idx
        };
        let keys = 8usize;
        #[allow(clippy::cast_precision_loss)]
        let ts: Vec<f32> = (0..keys).map(|k| k as f32 * 10.0).collect();
        #[allow(clippy::cast_possible_truncation)]
        let root_ts: Vec<f32> = (0..keys).flat_map(|_| base.rest_root.map(|c| c as f32)).collect();
        let rots: Vec<f32> = (0..keys).flat_map(|_| [0.0f32, 0.0, 0.0, 1.0]).collect();
        let t_70s = append_f32(&mut m, &ts, keys, "SCALAR");
        let tr_70s = append_f32(&mut m, &root_ts, keys, "VEC3");
        let rot_70s = append_f32(&mut m, &rots, keys, "VEC4");
        m.json["animations"][2]["samplers"][0]["input"] = json!(t_70s);
        m.json["animations"][2]["samplers"][0]["output"] = json!(tr_70s);
        m.json["animations"][2]["samplers"][1]["input"] = json!(t_70s);
        m.json["animations"][2]["samplers"][1]["output"] = json!(rot_70s);
        m.json["buffers"][0]["byteLength"] = json!(m.bin.len());
        let err = from_glb(&block.arena(), "synth.glb", &m.to_glb())
            .err()
            .expect("70 s attack must be refused by figure::from_glb")
            .to_string();
        assert!(
            err.contains("synth.glb") && err.contains("clip attack") && err.contains("65.535"),
            "70 s attack refusal must name file, clip, and ceiling: {err}"
        );
    }

    #[test]
    fn synthetic_figure_refusals() {
        let base = SyntheticFigure::build(false, false);
        let mut block = OwnedBlock::new(64 * 1024);
        check_container_and_accessor_refusals(&base, &mut block);
        check_mesh_and_ownership_refusals(&base, &mut block);
        check_skin_and_hierarchy_refusals(&base, &mut block);
        check_clip_refusals(&base, &mut block);
        check_extras_refusals(&base, &mut block);
        check_more_safety_refusals(&base, &mut block);
        check_clip_key_cap_and_clock_refusals(&base, &mut block);
        check_scene_morph_ext_and_range_refusals(&base, &mut block);
        check_table_limit_refusals(&base, &mut block);
        check_attack_duration_limit(&base, &mut block);
    }

    /// Independent column-major 4x4 matrix multiplication.
    fn mul_mat4(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
        let mut out = [0.0; 16];
        for col in 0..4 {
            for row in 0..4 {
                out[col * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[col * 4 + k]).sum();
            }
        }
        out
    }

    /// Independent column-major 4x4 matrix from local translation `t` and unit quaternion `q`.
    fn trs_mat4(t: Vec3, q: Quat) -> [f64; 16] {
        let r = quat_to_mat(&q);
        [r[0], r[3], r[6], 0.0, r[1], r[4], r[7], 0.0, r[2], r[5], r[8], 0.0, t[0], t[1], t[2], 1.0]
    }

    /// Computes expected bone palette rows at walk key 1 purely by glTF 4x4 `World(j) * IBM(j)` FK
    /// (never using `W(p)·q·W(b)⁻¹`, `Humanoid::compose`, or `forward_kinematics`), plus the
    /// smooth-min ground height offset over the ground-bone AABBs, in BFS bone order.
    fn independent_gltf_walk_key1_palette(synth: &SyntheticFigure) -> [f64; 6 * 12] {
        let parents: [Option<usize>; 6] = [None, Some(0), Some(1), Some(1), Some(0), Some(0)];
        let mut world = [[0.0; 16]; 6];
        let mut skin = [[0.0; 16]; 6];
        for j in 0..6 {
            let t = if j == 0 { synth.walk_key1_root } else { synth.t_local[j] };
            let local = trs_mat4(t, synth.walk_key1_local_q[j]);
            world[j] = match parents[j] {
                None => local,
                Some(p) => mul_mat4(&world[p], &local),
            };
            skin[j] = mul_mat4(&world[j], &synth.ibms_by_node[j]);
        }
        // Smooth-min vertical offset over all 16 rest-space corners of stilt_a (node 4) and stilt_b (node 5).
        let mut heights = Vec::with_capacity(16);
        for (g, node) in [(0usize, 4usize), (1usize, 5usize)] {
            let (min, max) = synth.ground_aabbs[g];
            let m = &skin[node];
            for x in [min[0], max[0]] {
                for y in [min[1], max[1]] {
                    for z in [min[2], max[2]] {
                        heights.push(m[1] * x + m[5] * y + m[9] * z + m[13]);
                    }
                }
            }
        }
        let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
        let smooth = crate::actors::layers::GROUND_SMOOTHING;
        let sum: f64 = heights.iter().map(|&h| (-(h - lowest) / smooth).exp()).sum();
        let dy = -(lowest - smooth * sum.ln());
        for m in &mut skin {
            m[13] += dy;
        }
        // BFS parent-first bone order: 0:gourd(0), 1:stalk(1), 2:stilt_a(4), 3:stilt_b(5), 4:knob(2), 5:branch(3).
        let bfs_nodes = [0usize, 1, 4, 5, 2, 3];
        let mut expected = [0.0; 6 * 12];
        for (bone, &node) in bfs_nodes.iter().enumerate() {
            let m = &skin[node];
            for row in 0..3 {
                for col in 0..4 {
                    expected[bone * 12 + row * 4 + col] = m[col * 4 + row];
                }
            }
        }
        expected
    }

    fn verify_direct_foreign_load(synth: &SyntheticFigure, glb_bytes: &[u8]) {
        let mut direct_block = OwnedBlock::new(128 * 1024);
        let direct_arena = direct_block.arena();
        let (humanoid, mesh) = from_glb(&direct_arena, "gourd_beast.glb", glb_bytes).expect("valid foreign figure");
        assert_eq!(humanoid.body.names, &["gourd", "stalk", "stilt_a", "stilt_b", "knob", "branch"]);
        // Verify exact vertex bone ownership after parent-first remap from scrambled skin.joints [2,5,3,1,4,0].
        let expected_vertex_bones: [(usize, u32, &str); 7] = [
            (0, 0, "gourd"),
            (3, 0, "gourd"),
            (6, 1, "stalk"),
            (9, 4, "knob"),
            (12, 5, "branch"),
            (15, 2, "stilt_a"),
            (18, 3, "stilt_b"),
        ];
        for (start, bone, name) in expected_vertex_bones {
            assert_eq!(mesh.bones[bone as usize], name);
            for v in start..start + 3 {
                assert_eq!(mesh.vertices[v].bone, bone, "vertex {v} must belong to remapped bone {name} ({bone})");
            }
        }

        // Verify valid skin.skeleton cases: root joint itself, and an identity ancestor above root in scene.nodes.
        let mut with_root_skel = synth.clone();
        with_root_skel.json["skins"][0]["skeleton"] = json!(0);
        from_glb(&direct_arena, "root_skel.glb", &with_root_skel.to_glb()).expect("skin.skeleton == root loads");

        let mut with_anc_skel = synth.clone();
        with_anc_skel.json["nodes"].as_array_mut().expect("arr").push(json!({ "name": "armature", "children": [0] }));
        with_anc_skel.json["scenes"][0]["nodes"] = json!([7, 6]);
        with_anc_skel.json["skins"][0]["skeleton"] = json!(7);
        from_glb(&direct_arena, "anc_skel.glb", &with_anc_skel.to_glb()).expect("skin.skeleton == ancestor loads");

        let Idle::Loop(idle) = humanoid.idle else { panic!("figure must use Idle::Loop") };
        // Frame.root is displacement from rest_root = [0.15, 0.82, -0.09].
        for (k, expected) in
            [[0.0, 0.0, 0.0], [0.01, 0.02, -0.01], [0.02, 0.04, -0.02], [0.03, 0.01, -0.03]].iter().enumerate()
        {
            for (axis, &want) in expected.iter().enumerate() {
                assert!((idle.frames[k].root[axis] - want).abs() < 1e-6, "idle key {k} axis {axis}");
            }
        }
        // Overlay drop_metres is rest_root[1] - file_root[1]; figure overlays keep quaternions and slerp.
        let branch_idx = humanoid.body.bone_index("branch").expect("branch");
        let expected_drops = [0.0, 0.03, 0.06, 0.03, 0.0];
        let expected_weights = [1.0, 0.0, 0.0, 0.0, 1.0];
        assert!(humanoid.attack.walk_blend[branch_idx]);
        let OverlayFrames::Quat(atk_frames) = humanoid.attack.frames else {
            panic!("figure overlay must store quaternions");
        };
        for k in 0..5 {
            assert!((atk_frames[k].drop_metres - expected_drops[k]).abs() < 1e-6);
            assert!((atk_frames[k].walk_blend_weight - expected_weights[k]).abs() < 1e-12);
        }
        // Halfway between key 0 (identity) and key 1 (Rz(90)·Rx(90)), apply_overlay slerps to the quaternion midpoint.
        let mut fit = crate::actors::layers::FitScratch::new(&direct_arena, 6, 2).expect("fit");
        let mut rot = [crate::actors::math::IDENTITY; 6];
        let mut pose = crate::actors::rig::Pose { root: [0.0; 3], rot: &mut rot };
        crate::actors::layers::apply_overlay(&humanoid.body, &humanoid.attack, &mut pose, 0.0625, 0.0, &mut fit);
        let q_target = mat_to_quat(&crate::actors::math::mul_mm(&rot_z(90.0), &rot_x(90.0)));
        let want_mid = quat_to_mat(&crate::actors::math::slerp(&IDENTITY_Q, &q_target, 0.5));
        for (a, b) in pose.rot[branch_idx].iter().zip(want_mid.iter()) {
            assert!((a - b).abs() < 1e-5, "GLB overlay halfway must match quaternion slerp midpoint");
        }

        let alt = SyntheticFigure::build(true, true).to_glb();
        let (_, alt_mesh) = from_glb(&direct_arena, "alt.glb", &alt).expect("u16 joints / u32 indices");
        assert_eq!(mesh.vertices, alt_mesh.vertices);
        assert_eq!(mesh.indices, alt_mesh.indices);
    }

    /// Loads a figure at an accepted playback parameter extreme and verifies finite palettes at
    /// 1/256 m/s and at the fastest finite velocity `Table` accepts (`[f32::MAX, 0.0, f32::MAX]`).
    fn verify_extreme_playback_palettes(
        scratch: &std::path::Path,
        label: &str,
        dt: f64,
        stride: f64,
        blend_speed: f64,
        cycles: f64,
    ) {
        let fig = SyntheticFigure::build_with_timing(false, false, (dt, dt, dt), stride, blend_speed, cycles);
        let glb_path = scratch.join(format!("{label}.glb"));
        std::fs::write(&glb_path, fig.to_glb()).expect("write extreme glb");
        let files = vec![KindFiles::Figure(FigureFiles { name: label.to_owned(), mesh: glb_path })];
        let rigs_bytes = Rigs::footprint(&files, &[]).expect("extreme footprint");
        let mut rigs_block = OwnedBlock::new(rigs_bytes);
        let rigs_arena = rigs_block.arena();
        let rigs = Rigs::load(&rigs_arena, &files, &[]).expect("extreme rigs load");
        let table_bytes = Table::footprint(2, &rigs).expect("extreme table footprint");
        let mut table_block = OwnedBlock::new(table_bytes);
        let table_arena = table_block.arena();
        let mut table = Table::new(&table_arena, 2, &rigs, 1).expect("extreme table");
        let origin = MorkPosition::at_metres([0.0, 0.0, 0.0]).expect("origin");
        let slow = table.spawn(&rigs, 0, 1, origin, 0.0).expect("spawn slow");
        let fast = table.spawn(&rigs, 0, 2, origin, 0.0).expect("spawn fast");
        table.set_motion(slow, Motion::walking(1.0 / 256.0, 0.0, false).expect("1/256")).expect("slow motion");
        let fastest = Motion {
            velocity: [f32::MAX, 0.0, f32::MAX],
            heading: 0.0,
            body_heading: None,
            climbing: false,
            pitch: 0.0,
            grounded: true,
            chasing: false,
        };
        assert!(fastest.is_valid(), "fastest motion must be accepted by Table");
        table.set_motion(fast, fastest).expect("fastest motion");
        table.start_attack(slow, 0.25).expect("attack");
        table.start_flinch(fast).expect("flinch");
        #[allow(clippy::cast_possible_truncation)]
        let mid_dt = (dt * 0.5) as f32;
        for pump_dt in [0.0f32, mid_dt, 1.0 / 60.0, 1.0] {
            table.pump(&rigs, pump_dt, origin, None).expect("extreme pump");
            for row in 0..2 {
                assert!(
                    table.palette_row(row).iter().all(|v| v.is_finite()),
                    "{label} row {row} dt {pump_dt}: non-finite palette"
                );
            }
        }
    }

    /// Builds a valid figure with a 6-key 1 ms f32 clock (`[0, 0.001, ..., 0.005]` in f32) and verifies it loads.
    fn verify_six_key_1ms_clip() {
        let mut m = SyntheticFigure::build(false, false);
        let append_f32 = |fig: &mut SyntheticFigure, vals: &[f64], count: usize, kind: &str| -> usize {
            while !fig.bin.len().is_multiple_of(4) {
                fig.bin.push(0);
            }
            let off = fig.bin.len();
            #[allow(clippy::cast_possible_truncation)]
            for &v in vals {
                fig.bin.extend_from_slice(&(v as f32).to_le_bytes());
            }
            let views = fig.json["bufferViews"].as_array_mut().expect("views");
            let v_idx = views.len();
            views.push(json!({ "buffer": 0, "byteOffset": off, "byteLength": vals.len() * 4 }));
            let accs = fig.json["accessors"].as_array_mut().expect("accs");
            let a_idx = accs.len();
            accs.push(json!({ "bufferView": v_idx, "componentType": FLOAT, "count": count, "type": kind }));
            a_idx
        };
        let times: Vec<f64> = (0..6).map(|k| f64::from(k) * 0.001).collect();
        let t_acc = append_f32(&mut m, &times, 6, "SCALAR");
        let r = m.rest_root;
        let fl_tr: Vec<f64> =
            [0.0, 0.01, 0.02, 0.02, 0.01, 0.0].into_iter().flat_map(|drop| [r[0], r[1] - drop, r[2]]).collect();
        let tr_acc = append_f32(&mut m, &fl_tr, 6, "VEC3");
        let rots: Vec<f64> = (0..6).flat_map(|_| [0.0, 0.0, 0.0, 1.0]).collect();
        let rot_acc = append_f32(&mut m, &rots, 6, "VEC4");
        m.json["animations"][3]["samplers"][0]["input"] = json!(t_acc);
        m.json["animations"][3]["samplers"][0]["output"] = json!(tr_acc);
        m.json["animations"][3]["samplers"][1]["input"] = json!(t_acc);
        m.json["animations"][3]["samplers"][1]["output"] = json!(rot_acc);
        m.json["buffers"][0]["byteLength"] = json!(m.bin.len());

        let mut block = OwnedBlock::new(64 * 1024);
        let arena = block.arena();
        from_glb(&arena, "six_key_1ms.glb", &m.to_glb()).expect("6 keys 1 ms apart in f32 must load");
    }

    /// Builds a valid figure with every limit at its maximum simultaneously (64 joints, 1024 keys at 10 s,
    /// ±100 m vertices, 100 m rest translations/heads, 100 m loop root move, both attack and flinch dropping
    /// 100 m simultaneously, max look/stride/blend/cycles/release) and verifies finite palettes.
    #[allow(clippy::too_many_lines)]
    fn verify_combined_max_limits(scratch: &std::path::Path) {
        let mut bb = BinBuilder::new();
        let names: Vec<String> = (0..MAX_BONES).map(|i| format!("b{i}")).collect();
        let mut t_local: Vec<Vec3> = Vec::with_capacity(MAX_BONES);
        let mut head: Vec<Vec3> = Vec::with_capacity(MAX_BONES);
        // Root at [100, 100, 100], children alternating [-100, 0, 0] and [+100, 0, 0] along the chain so every
        // rest translation hits 100 m and every rest head stays within [-100, 100]^3 hitting 100 m.
        for i in 0..MAX_BONES {
            let t = if i == 0 {
                [100.0, 100.0, 100.0]
            } else if i % 2 == 1 {
                [-100.0, 0.0, 0.0]
            } else {
                [100.0, 0.0, 0.0]
            };
            let h = if i == 0 { t } else { [head[i - 1][0] + t[0], head[i - 1][1] + t[1], head[i - 1][2] + t[2]] };
            t_local.push(t);
            head.push(h);
        }

        // Two triangles on b0 and b1 with vertices hitting ±100 m and COLOR_0 at [0, 1].
        let pos = [
            -100.0, -100.0, -100.0, 100.0, -100.0, 100.0, 0.0, 100.0, 0.0, // b0
            -100.0, -100.0, 100.0, 100.0, -100.0, -100.0, 0.0, 100.0, 0.0, // b1
        ];
        let norm = [0.0, 1.0, 0.0].repeat(6);
        let col = [0.0, 1.0, 1.0, 1.0].repeat(6);
        let wts = [1.0, 0.0, 0.0, 0.0].repeat(6);
        let joints: Vec<u8> = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0].into();
        let indices: Vec<u8> = (0u16..6).flat_map(u16::to_le_bytes).collect();
        let pos_acc = bb.push_f32(&pos, 6, "VEC3");
        let norm_acc = bb.push_f32(&norm, 6, "VEC3");
        let col_acc = bb.push_f32(&col, 6, "VEC4");
        let j_acc = bb.push(&joints, 4, 6, "VEC4", UNSIGNED_BYTE);
        let w_acc = bb.push_f32(&wts, 6, "VEC4");
        let idx_acc = bb.push(&indices, 2, 6, "SCALAR", UNSIGNED_SHORT);

        let mut ibm_vals = Vec::with_capacity(MAX_BONES * 16);
        for h in &head {
            ibm_vals.extend_from_slice(&[
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -h[0], -h[1], -h[2], 1.0,
            ]);
        }
        let ibm_acc = bb.push_f32(&ibm_vals, MAX_BONES, "MAT4");

        let keys = MAX_CLIP_KEYS;
        let dt = 10.0;
        #[allow(clippy::cast_precision_loss)]
        let times: Vec<f64> = (0..keys).map(|k| k as f64 * dt).collect();
        let t_acc = bb.push_f32(&times, keys, "SCALAR");
        // `MAX_ATTACK_SECONDS` caps attack duration at `LONGEST_DEED_CLIP_SECONDS` (65.535 s); use the largest
        // 1024-key step that stays under it (`0.064 s` -> `65.472 s`), while idle/walk/flinch use `10.0 s`.
        let atk_dt = 0.064;
        #[allow(clippy::cast_precision_loss)]
        let atk_times: Vec<f64> = (0..keys).map(|k| k as f64 * atk_dt).collect();
        let atk_t_acc = bb.push_f32(&atk_times, keys, "SCALAR");

        // Loop root moves by -100 m on all axes at key 1; non-duplicate last key.
        let mut loop_t = Vec::with_capacity(keys * 3);
        for k in 0..keys {
            if k == 0 {
                loop_t.extend_from_slice(&[100.0, 100.0, 100.0]);
            } else {
                loop_t.extend_from_slice(&[0.0, 0.0, 0.0]);
            }
        }
        let loop_t_acc = bb.push_f32(&loop_t, keys, "VEC3");

        // Overlay root drops by full +100 m (`y = 0.0` from `rest_root[1] = 100.0`) on every key so both
        // layers sit at +100 m drop simultaneously (200 m stacked) during the pump below.
        let mut drop_t = Vec::with_capacity(keys * 3);
        for _ in 0..keys {
            drop_t.extend_from_slice(&[100.0, 0.0, 100.0]);
        }
        let drop_t_acc = bb.push_f32(&drop_t, keys, "VEC3");

        let mut rots = Vec::with_capacity(keys * 4);
        let q_turn = mat_to_quat(&rot_x(45.0));
        for k in 0..keys {
            let q = if k == 0 || k == keys - 1 { IDENTITY_Q } else { q_turn };
            rots.extend_from_slice(&q);
        }
        let rot_acc = bb.push_f32(&rots, keys, "VEC4");

        let make_anim = |name: &str, clock: usize, tr: usize| {
            json!({
                "name": name,
                "samplers": [
                    { "input": clock, "output": tr, "interpolation": "LINEAR" },
                    { "input": clock, "output": rot_acc, "interpolation": "LINEAR" }
                ],
                "channels": [
                    { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                    { "sampler": 1, "target": { "node": 1, "path": "rotation" } }
                ]
            })
        };

        let mut nodes: Vec<Value> = (0..MAX_BONES)
            .map(|i| {
                let mut n = json!({
                    "name": names[i],
                    "translation": t_local[i],
                    "rotation": IDENTITY_Q,
                    "scale": [1.0, 1.0, 1.0],
                });
                if i + 1 < MAX_BONES {
                    n["children"] = json!([i + 1]);
                }
                n
            })
            .collect();
        nodes.push(json!({ "name": "mesh", "mesh": 0, "skin": 0 }));

        #[allow(clippy::cast_precision_loss)]
        let atk_dur = (keys - 1) as f64 * atk_dt;
        #[allow(clippy::cast_precision_loss)]
        let fl_dur = (keys - 1) as f64 * dt;
        #[allow(clippy::cast_precision_loss)]
        let span = keys as f64 * dt;
        let gltf_json = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{
                "nodes": [0, MAX_BONES],
                "extras": {
                    "mork": {
                        "headBone": "b0",
                        "lookAt": { "yawLimitDeg": 180.0, "turnRateDegPerSecond": 3600.0 },
                        "groundBones": ["b0", "b1"],
                        "strideMetres": 100.0,
                        "idleBlendSpeed": 100.0,
                        "hitAtSimSeconds": atk_dur,
                        "attackReleaseSeconds": atk_dur,
                        "attackFreedBones": ["b1"],
                        "flinchReleaseSeconds": fl_dur,
                        "flinchFreedBones": ["b1"],
                        "clips": {
                            "idle": { "spanSeconds": span },
                            "walk": { "spanSeconds": span, "cycles": 64.0 }
                        }
                    }
                }
            }],
            "buffers": [{ "byteLength": bb.data.len() }],
            "bufferViews": bb.views,
            "accessors": bb.accessors,
            "nodes": nodes,
            "skins": [{ "joints": (0..MAX_BONES).collect::<Vec<usize>>(), "inverseBindMatrices": ibm_acc }],
            "meshes": [{
                "primitives": [{
                    "mode": 4,
                    "indices": idx_acc,
                    "attributes": {
                        "POSITION": pos_acc, "NORMAL": norm_acc, "COLOR_0": col_acc,
                        "JOINTS_0": j_acc, "WEIGHTS_0": w_acc
                    }
                }]
            }],
            "animations": [
                make_anim("idle", t_acc, loop_t_acc),
                make_anim("walk", t_acc, loop_t_acc),
                make_anim("attack", atk_t_acc, drop_t_acc),
                make_anim("flinch", t_acc, drop_t_acc)
            ]
        });
        let glb_bytes = pack_glb(&serde_json::to_vec(&gltf_json).expect("json"), &bb.data, b' ', 0);
        let glb_path = scratch.join("combined_max.glb");
        std::fs::write(&glb_path, &glb_bytes).expect("write combined max glb");

        let files = vec![KindFiles::Figure(FigureFiles { name: "combined_max".to_owned(), mesh: glb_path })];
        let rigs_bytes = Rigs::footprint(&files, &[]).expect("combined max footprint");
        let mut rigs_block = OwnedBlock::new(rigs_bytes);
        let rigs_arena = rigs_block.arena();
        let rigs = Rigs::load(&rigs_arena, &files, &[]).expect("combined max rigs load");
        let table_bytes = Table::footprint(2, &rigs).expect("combined max table footprint");
        let mut table_block = OwnedBlock::new(table_bytes);
        let table_arena = table_block.arena();
        let mut table = Table::new(&table_arena, 2, &rigs, 1).expect("combined max table");
        let origin = MorkPosition::at_metres([0.0, 0.0, 0.0]).expect("origin");
        let slow = table.spawn(&rigs, 0, 1, origin, 0.0).expect("spawn slow");
        let fast = table.spawn(&rigs, 0, 2, origin, 0.0).expect("spawn fast");
        table.set_motion(slow, Motion::walking(1.0 / 256.0, 0.0, false).expect("1/256")).expect("slow motion");
        let fastest = Motion {
            velocity: [f32::MAX, 0.0, f32::MAX],
            heading: 0.0,
            body_heading: None,
            climbing: false,
            pitch: 0.0,
            grounded: true,
            chasing: false,
        };
        table.set_motion(fast, fastest).expect("fastest motion");
        // Pump baseline without overlays first so we can verify both +100 m drops actually apply together.
        table.pump(&rigs, 0.0, origin, None).expect("combined max baseline pump");
        let base_y = table.palette_row(0)[7];
        for h in [slow, fast] {
            table.set_head_yaw(h, std::f32::consts::PI).expect("head yaw");
            table.play_attack(h, 10.0, 0.0).expect("attack at +100 m drop");
            table.start_flinch(h).expect("flinch at +100 m drop");
        }
        // Pump dt = 5.0 so both attack (time = 60.472 s <= 65.472 s) and flinch (t = 5 s <= 10230 s)
        // are active at full +100 m drop simultaneously (200 m stacked).
        table.pump(&rigs, 5.0, origin, None).expect("combined max dual-drop pump");
        let dropped_y = table.palette_row(0)[7];
        assert!(
            base_y - dropped_y > 190.0,
            "both 100 m drops must be active together (base_y={base_y}, dropped_y={dropped_y})"
        );
        for pump_dt in [0.0f32, 0.5, 1.0 / 60.0] {
            table.pump(&rigs, pump_dt, origin, None).expect("combined max pump");
            for row in 0..2 {
                assert!(
                    table.palette_row(row).iter().all(|v| v.is_finite()),
                    "combined max row {row} dt {pump_dt}: non-finite palette"
                );
            }
        }
    }

    /// Verifies that a 50,000-node identity chain above the root joint with 50,000 scene roots loads in
    /// linear step count (not quadratic `depth * roots`).
    fn verify_linear_node_graph(base: &SyntheticFigure) {
        const CHAIN: usize = 50_000;
        const ROOTS: usize = 50_000;
        let mut m = base.clone();
        let nodes = m.json["nodes"].as_array_mut().expect("nodes");
        let base_count = nodes.len(); // 7 (0..6 joints, 6 mesh)
        // Chain nodes: base_count .. base_count + CHAIN, each pointing to the next, last pointing to root joint 0.
        let chain_start = base_count;
        for i in 0..CHAIN {
            let child = if i + 1 < CHAIN { chain_start + i + 1 } else { 0 };
            nodes.push(json!({ "children": [child] }));
        }
        // Unrelated empty scene root nodes so total scene roots = ROOTS (chain_start placed LAST to trigger
        // worst-case linear scans of scene roots if any quadratic loop exists).
        let extra_roots = ROOTS - 2;
        let extra_start = nodes.len();
        for _ in 0..extra_roots {
            nodes.push(json!({}));
        }
        let mut scene_nodes: Vec<usize> = (extra_start..extra_start + extra_roots).collect();
        scene_nodes.push(6);
        scene_nodes.push(chain_start);
        assert_eq!(scene_nodes.len(), ROOTS);
        let node_count = nodes.len();
        m.json["scenes"][0]["nodes"] = json!(scene_nodes);

        let glb = m.to_glb();
        let mut block = OwnedBlock::new(64 * 1024);
        let arena = block.arena();
        let mut steps = 0usize;
        from_glb_counted(&arena, "chain50k.glb", &glb, &mut steps).expect("50k chain + 50k roots loads");
        let budget = ROOTS + 2 * node_count;
        assert!(
            steps <= budget,
            "scene reachability took {steps} steps for {CHAIN}-node chain and {ROOTS} roots (budget {budget})"
        );
    }

    #[test]
    fn foreign_figure_loads_and_plays_end_to_end() {
        let synth = SyntheticFigure::build(false, false);
        let glb_bytes = synth.to_glb();
        verify_direct_foreign_load(&synth, &glb_bytes);
        verify_six_key_1ms_clip();
        verify_linear_node_graph(&synth);

        // Write figure + pack manifest to a Scratch folder, resolve via Manifest -> kind_files using the smallest
        // SharedContent constructed from test_shared(), load via Rigs::footprint + Rigs::load with derived LODs,
        // and play through Table::pump with zero heap allocations.
        let scratch = mork_test_support::Scratch::new("foreign-figure");
        let glb_rel = "assets/models/actors/gourd_beast.glb";
        let glb_path = scratch.join("foreign.pack").join(glb_rel);
        std::fs::create_dir_all(glb_path.parent().expect("parent")).expect("mkdir");
        std::fs::write(&glb_path, &glb_bytes).expect("write glb");
        let manifest_json = json!({
            "models": [{ "id": "gourd_beast", "kind": "figure", "pack": "foreign.pack", "path": glb_rel }],
            "dolls": [],
            "motions": []
        });
        std::fs::write(scratch.join("manifest.json"), manifest_json.to_string()).expect("write manifest");

        let mut shared = crate::content::tests_support::test_shared().clone();
        let (key, mut kind_cfg) = shared.actors.kinds.pop_first().expect("a test kind");
        kind_cfg.model = KindModel::try_from("foreign.pack/gourd_beast".to_owned()).expect("model");
        shared.actors.kinds.clear();
        shared.actors.kinds.insert(key, kind_cfg);
        shared.dolls.kinds.clear();

        let manifest = Manifest::load(&scratch).expect("manifest loads");
        let kind_files = manifest.kind_files(&scratch, &shared).expect("kind_files resolves");
        assert_eq!(kind_files, vec![KindFiles::Figure(FigureFiles { name: "gourd_beast".into(), mesh: glb_path })]);

        let lods = [ActorLodLevel { from_m: 15, keeps: 0.6 }, ActorLodLevel { from_m: 35, keeps: 0.3 }];
        let rigs_bytes = Rigs::footprint(&kind_files, &lods).expect("footprint");
        let mut rigs_block = OwnedBlock::new(rigs_bytes);
        let live_before = mork_test_support::thread_live_bytes();
        let rigs_arena = rigs_block.arena();
        let rigs = Rigs::load(&rigs_arena, &kind_files, &lods).expect("rigs load");
        assert_eq!(mork_test_support::thread_live_bytes(), live_before, "Rigs::load must leak no heap bytes");
        assert_eq!(rigs.kinds.len(), 1);
        assert!(matches!(rigs.kinds[0].figure, Figure::Mob { .. }));
        assert!(!rigs.kinds[0].lods.mixed_bone_faces, "strict single-joint triangles never set mixed_bone_faces");
        for level in rigs.kinds[0].lods.levels {
            for face in level.indices.as_chunks::<3>().0 {
                let b0 = level.vertices[face[0] as usize].bone;
                assert_eq!(level.vertices[face[1] as usize].bone, b0);
                assert_eq!(level.vertices[face[2] as usize].bone, b0);
            }
        }

        let table_bytes = Table::footprint(4, &rigs).expect("table footprint");
        let mut table_block = OwnedBlock::new(table_bytes);
        let table_arena = table_block.arena();
        let mut table = Table::new(&table_arena, 4, &rigs, 1).expect("table");
        let origin = MorkPosition::at_metres([0.0, 0.0, 0.0]).expect("origin");

        // Isolated asymmetric walk at full speed (1.2 m/s, stride 1.2 m -> 0.25 s lands exactly on walk key 1):
        // compare mixed-axis transforms against independent 4x4 glTF `World * IBM` calculation.
        let walker = table.spawn(&rigs, 0, 10, origin, 0.0).expect("spawn walker");
        table.set_motion(walker, Motion::walking(1.2, 0.0, false).expect("full walk")).expect("walker motion");
        table.pump(&rigs, 0.25, origin, None).expect("quarter-cycle walk pump");
        let expected_walk_key1 = independent_gltf_walk_key1_palette(&synth);
        let got_walk_key1 = table.palette_row(0);
        for (i, (&got, &want)) in got_walk_key1.iter().zip(expected_walk_key1.iter()).enumerate() {
            assert!(
                (f64::from(got) - want).abs() < 1e-5,
                "walk key 1 palette float {i}: got {got}, independent glTF FK wants {want}"
            );
        }
        table.despawn(walker).expect("despawn walker");

        let a0 = table.spawn(&rigs, 0, 1, origin, 0.0).expect("spawn a0");
        let a1 = table.spawn(&rigs, 0, 2, origin.moved([2.0, 0.0, 0.0]).expect("offset"), 0.0).expect("spawn a1");

        // Standing with different seeds yields different looping-idle poses; repeating at dt=0 is deterministic.
        table.pump(&rigs, 0.0, origin, None).expect("initial pump");
        let p0_stand = table.palette_row(0).to_vec();
        let p1_stand = table.palette_row(1).to_vec();
        assert_ne!(p0_stand, p1_stand, "distinct seeds must stand at distinct idle phases");
        table.pump(&rigs, 0.0, origin, None).expect("repeat pump");
        assert_eq!(table.palette_row(0), p0_stand.as_slice(), "idle phase must be deterministic for one seed");

        // Walk, slow-blend, head turn, strike, and flinch must produce non-trivial poses with 0 pump allocations.
        table.set_motion(a0, Motion::walking(1.0, 0.0, false).expect("walk")).expect("motion a0");
        table.set_motion(a1, Motion::walking(0.12, 0.0, false).expect("slow")).expect("motion a1");
        table.set_head_yaw(a0, 0.4).expect("head yaw");
        table.start_attack(a0, 0.25).expect("attack");
        table.start_flinch(a1).expect("flinch");

        let allocs_before = mork_test_support::thread_allocations();
        for _ in 0..15 {
            table.pump(&rigs, 1.0 / 60.0, origin, None).expect("pump");
        }
        let allocs_during_pump = mork_test_support::thread_allocations() - allocs_before;
        assert_eq!(allocs_during_pump, 0, "Table::pump must not allocate on the heap");
        assert_ne!(table.palette_row(0), p0_stand.as_slice(), "walking+attack+head_yaw must move bones");
        assert_ne!(table.palette_row(1), p1_stand.as_slice(), "slow-blend+flinch must move bones");

        // Point 6: finite palettes at both accepted parameter extremes, at 1/256 m/s and at fastest speed,
        // and with every limit at its maximum simultaneously (including both 100 m overlay drops).
        verify_extreme_playback_palettes(&scratch, "extreme_min", 1e-3, 0.01, 0.01, 1.0);
        verify_extreme_playback_palettes(&scratch, "extreme_max", 10.0, 100.0, 100.0, 64.0);
        verify_combined_max_limits(&scratch);
    }
}
