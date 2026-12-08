//! skelly-assets' GLB files, read into neutral vertex data; the client chooses how it goes to the GPU
//! (D-WAITJHUJJGGWCIPM). A mob's is its static mesh: one indexed triangle list whose vertices each belong to one
//! bone, named in the node's `extras.bones` and indexed by `TEXCOORD_1.x`. A doll's part model is a thing: a node
//! per part, each with a mesh of its own in the node's frame, coloured by material, which the doll assembler
//! (`assemble`) seats on the rig's bones.

use serde::Deserialize;

use super::arena::Arena;
use super::rig::LoadError;

/// One vertex at rest, in the actor's frame: metres, facing +z.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MorkActorVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Linear RGBA.
    pub color: [f32; 4],
    /// Index into the body's bones.
    pub bone: u32,
}

#[derive(Clone, Copy)]
pub struct Mesh<'a> {
    pub vertices: &'a [MorkActorVertex],
    pub indices: &'a [u32],
    /// Bone names in the order the bone indices count.
    pub bones: &'a [&'a str],
}

/// Where a file's vertex data lies in its binary chunk.
#[derive(Deserialize)]
struct Store {
    accessors: Vec<Accessor>,
    #[serde(rename = "bufferViews")]
    buffer_views: Vec<BufferView>,
}

#[derive(Deserialize)]
struct Gltf {
    meshes: Vec<GltfMesh>,
    nodes: Vec<Node>,
    #[serde(flatten)]
    store: Store,
}

#[derive(Deserialize)]
struct GltfMesh {
    primitives: Vec<Primitive>,
}

#[derive(Deserialize)]
struct Primitive {
    attributes: Attributes,
    indices: usize,
    #[serde(default = "triangles")]
    mode: u32,
}

const TRIANGLES: u32 = 4;

fn triangles() -> u32 {
    TRIANGLES
}

#[derive(Deserialize)]
struct Attributes {
    #[serde(rename = "POSITION")]
    position: usize,
    #[serde(rename = "NORMAL")]
    normal: usize,
    #[serde(rename = "COLOR_0")]
    color: usize,
    #[serde(rename = "TEXCOORD_1")]
    bone: usize,
}

#[derive(Deserialize)]
struct Node {
    mesh: Option<usize>,
    extras: Option<Extras>,
}

#[derive(Deserialize)]
struct Extras {
    bones: Vec<String>,
}

#[derive(Deserialize)]
struct Accessor {
    #[serde(rename = "bufferView")]
    buffer_view: usize,
    #[serde(default, rename = "byteOffset")]
    byte_offset: usize,
    #[serde(rename = "componentType")]
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct BufferView {
    #[serde(default, rename = "byteOffset")]
    offset: usize,
    #[serde(rename = "byteLength")]
    length: usize,
    #[serde(rename = "byteStride")]
    stride: Option<usize>,
}

const FLOAT: u32 = 5126;
const UNSIGNED_SHORT: u32 = 5123;
const UNSIGNED_INT: u32 = 5125;

fn fail<T>(message: impl Into<String>) -> Result<T, LoadError> {
    Err(LoadError(format!("glb: {}", message.into())))
}

fn le_u32(bytes: &[u8], at: usize) -> Result<u32, LoadError> {
    match bytes.get(at..at + 4) {
        Some(word) => Ok(u32::from_le_bytes(word.try_into().expect("four bytes"))),
        None => fail("truncated"),
    }
}

/// The JSON and binary chunks of a GLB container.
fn chunks(bytes: &[u8]) -> Result<(&[u8], &[u8]), LoadError> {
    if bytes.get(0..4) != Some(b"glTF") || le_u32(bytes, 4)? != 2 {
        return fail("not a glTF 2 binary");
    }
    let mut at = 12;
    let mut found: [Option<&[u8]>; 2] = [None, None];
    while at < bytes.len() {
        let length = le_u32(bytes, at)? as usize;
        let kind = le_u32(bytes, at + 4)?;
        let Some(data) = bytes.get(at + 8..at + 8 + length) else { return fail("a chunk runs past the end") };
        match &kind.to_le_bytes() {
            b"JSON" => found[0] = Some(data),
            b"BIN\0" => found[1] = Some(data),
            _ => {}
        }
        at += 8 + length;
    }
    match found {
        [Some(json), Some(bin)] => Ok((json, bin)),
        _ => fail("needs a JSON and a BIN chunk"),
    }
}

/// An accessor's components, each element `width` components wide, as f32 or u32 read through `read`.
fn elements<T>(
    store: &Store,
    bin: &[u8],
    index: usize,
    kind: &str,
    component_type: u32,
    read: impl Fn(&[u8]) -> T,
) -> Result<Vec<T>, LoadError> {
    let Some(accessor) = store.accessors.get(index) else { return fail(format!("no accessor {index}")) };
    if accessor.kind != kind || accessor.component_type != component_type {
        return fail(format!(
            "accessor {index} is {} of {}, not {kind} of {component_type}",
            accessor.kind, accessor.component_type
        ));
    }
    let Some(view) = store.buffer_views.get(accessor.buffer_view) else {
        return fail(format!("no buffer view for accessor {index}"));
    };
    let component = if component_type == UNSIGNED_SHORT { 2 } else { 4 };
    let width = match kind {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => return fail(format!("accessor type {kind}")),
    };
    let element = component * width;
    let stride = view.stride.unwrap_or(element);
    if stride < element {
        return fail(format!("accessor {index}'s elements overlap: a stride of {stride} for {element} bytes"));
    }
    // The file's offsets and count are untrusted: a sum past usize runs past the buffer too.
    let start = view.offset.checked_add(accessor.byte_offset);
    let view_end = view.offset.checked_add(view.length);
    let end = accessor
        .count
        .checked_sub(1)
        .map_or(start, |last| stride.checked_mul(last).and_then(|span| start?.checked_add(span)?.checked_add(element)));
    let (Some(start), Some(view_end), Some(end)) = (start, view_end, end) else {
        return fail(format!("accessor {index} runs past its buffer view"));
    };
    if end > view_end || end > bin.len() {
        return fail(format!("accessor {index} runs past its buffer view"));
    }
    let mut out = Vec::with_capacity(accessor.count * width);
    for n in 0..accessor.count {
        let at = start + n * stride;
        for c in 0..width {
            out.push(read(&bin[at + c * component..at + (c + 1) * component]));
        }
    }
    Ok(out)
}

fn f32_of(bytes: &[u8]) -> f32 {
    f32::from_le_bytes(bytes.try_into().expect("four bytes"))
}

/// The indices of accessor `index`, as u16 or u32, checked to be whole triangles over `count` vertices.
fn triangle_indices(store: &Store, bin: &[u8], index: usize, count: usize) -> Result<Vec<u32>, LoadError> {
    let index_type = store.accessors.get(index).map_or(UNSIGNED_INT, |accessor| accessor.component_type);
    let indices = if index_type == UNSIGNED_SHORT {
        elements(store, bin, index, "SCALAR", UNSIGNED_SHORT, |b| u32::from(u16::from_le_bytes([b[0], b[1]])))?
    } else {
        elements(store, bin, index, "SCALAR", UNSIGNED_INT, |b| u32::from_le_bytes(b.try_into().expect("four bytes")))?
    };
    if indices.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= count) {
        return fail("indices are not whole triangles over the vertices");
    }
    Ok(indices)
}

/// `values`, flat, as elements of `N`.
fn grouped<const N: usize>(values: &[f32]) -> Vec<[f32; N]> {
    values.as_chunks::<N>().0.to_vec()
}

impl<'a> Mesh<'a> {
    /// Parses a GLB holding one mesh of one indexed triangle list into `arena`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // a whole, non-negative index below the bone count
    pub fn from_glb(arena: &Arena<'a>, bytes: &[u8]) -> Result<Self, LoadError> {
        let (json, bin) = chunks(bytes)?;
        let gltf: Gltf = serde_json::from_slice(json).map_err(|e| LoadError(format!("glb json: {e}")))?;
        let [mesh] = &gltf.meshes[..] else { return fail("needs exactly one mesh") };
        let [primitive] = &mesh.primitives[..] else { return fail("needs exactly one primitive") };
        if primitive.mode != TRIANGLES {
            return fail("the primitive is not a triangle list");
        }
        let Some(bones) = gltf.nodes.iter().find(|node| node.mesh == Some(0)).and_then(|node| node.extras.as_ref())
        else {
            return fail("the mesh node names no bones in extras.bones");
        };
        let (a, store) = (&primitive.attributes, &gltf.store);
        let position = elements(store, bin, a.position, "VEC3", FLOAT, f32_of)?;
        let normal = elements(store, bin, a.normal, "VEC3", FLOAT, f32_of)?;
        let color = elements(store, bin, a.color, "VEC4", FLOAT, f32_of)?;
        let bone = elements(store, bin, a.bone, "VEC2", FLOAT, f32_of)?;
        let count = position.len() / 3;
        if normal.len() != count * 3 || color.len() != count * 4 || bone.len() != count * 2 {
            return fail("vertex attributes differ in count");
        }
        let indices = triangle_indices(store, bin, primitive.indices, count)?;
        let names = bones.bones.len();
        let vertices = arena.collect(0..count, |n| {
            let index = bone[n * 2];
            if index < 0.0 || index.fract() != 0.0 || index as usize >= names {
                return fail(format!("vertex {n} has bone index {index}, not one of {names} bones"));
            }
            Ok(MorkActorVertex {
                position: [position[n * 3], position[n * 3 + 1], position[n * 3 + 2]],
                normal: [normal[n * 3], normal[n * 3 + 1], normal[n * 3 + 2]],
                color: [color[n * 4], color[n * 4 + 1], color[n * 4 + 2], color[n * 4 + 3]],
                bone: index as u32,
            })
        })?;
        Ok(Self {
            vertices,
            indices: arena.collect(indices.into_iter(), Ok::<_, LoadError>)?,
            bones: arena.collect(bones.bones.iter(), |name| arena.str(name))?,
        })
    }
}

/// A thing's file as skelly's thing-authoring tool writes it: only what the assembler reads.
#[derive(Deserialize)]
struct ThingGltf {
    meshes: Vec<ThingMesh>,
    nodes: Vec<ThingNode>,
    materials: Vec<Material>,
    #[serde(flatten)]
    store: Store,
}

#[derive(Deserialize)]
struct ThingMesh {
    primitives: Vec<ThingPrimitive>,
}

#[derive(Deserialize)]
struct ThingPrimitive {
    attributes: ThingAttributes,
    indices: usize,
    material: usize,
    #[serde(default = "triangles")]
    mode: u32,
}

#[derive(Deserialize)]
struct ThingAttributes {
    #[serde(rename = "POSITION")]
    position: usize,
    #[serde(rename = "NORMAL")]
    normal: usize,
}

#[derive(Deserialize)]
struct ThingNode {
    mesh: Option<usize>,
    extras: Option<PartExtras>,
}

/// A part node's extras: the part's name, which a doll's bind names as its node.
#[derive(Deserialize)]
struct PartExtras {
    part: Option<String>,
}

#[derive(Deserialize)]
struct Material {
    #[serde(rename = "pbrMetallicRoughness")]
    pbr: Option<Pbr>,
}

#[derive(Deserialize)]
struct Pbr {
    #[serde(rename = "baseColorFactor")]
    base_color: Option<[f32; 4]>,
}

/// One part of a thing, in its node's frame: indexed triangles with a colour per vertex, its material's linear
/// base colour.
#[derive(Debug, Default)]
pub struct Part {
    pub name: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
}

/// A thing's parts, each read once at load and seated by the assembler; nothing of it is kept.
#[derive(Debug)]
pub struct Thing {
    pub parts: Vec<Part>,
}

impl Thing {
    /// Parses a thing's GLB: every node with a mesh is a part, named by its `extras.part`, its primitives' triangles
    /// one list over their vertices.
    pub fn from_glb(bytes: &[u8]) -> Result<Self, LoadError> {
        let (json, bin) = chunks(bytes)?;
        let gltf: ThingGltf = serde_json::from_slice(json).map_err(|e| LoadError(format!("glb json: {e}")))?;
        let colors = gltf
            .materials
            .iter()
            .enumerate()
            .map(|(index, material)| match material.pbr.as_ref().and_then(|pbr| pbr.base_color) {
                Some(color) if color.iter().all(|c| c.is_finite()) => Ok(color),
                _ => fail(format!("material {index} states no finite baseColorFactor")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut parts: Vec<Part> = Vec::new();
        for node in &gltf.nodes {
            let Some(mesh) = node.mesh else { continue };
            let Some(name) = node.extras.as_ref().and_then(|extras| extras.part.clone()) else {
                return fail(format!("the node of mesh {mesh} names no part in extras.part"));
            };
            if parts.iter().any(|part| part.name == name) {
                return fail(format!("two nodes are part {name}"));
            }
            let Some(mesh) = gltf.meshes.get(mesh) else { return fail(format!("part {name} has no mesh {mesh}")) };
            let mut part = Part { name, ..Part::default() };
            for primitive in &mesh.primitives {
                if primitive.mode != TRIANGLES {
                    return fail(format!("a primitive of part {} is not a triangle list", part.name));
                }
                let Some(&color) = colors.get(primitive.material) else {
                    return fail(format!("part {} names no material {}", part.name, primitive.material));
                };
                let (a, store) = (&primitive.attributes, &gltf.store);
                let positions = grouped::<3>(&elements(store, bin, a.position, "VEC3", FLOAT, f32_of)?);
                let normals = grouped::<3>(&elements(store, bin, a.normal, "VEC3", FLOAT, f32_of)?);
                if normals.len() != positions.len() {
                    return fail(format!("part {}'s vertex attributes differ in count", part.name));
                }
                let first =
                    u32::try_from(part.positions.len()).map_err(|_| LoadError("glb: too many vertices".into()))?;
                let indices = triangle_indices(store, bin, primitive.indices, positions.len())?;
                part.indices.extend(indices.into_iter().map(|index| first + index));
                part.colors.extend(std::iter::repeat_n(color, positions.len()));
                part.positions.extend(positions);
                part.normals.extend(normals);
            }
            parts.push(part);
        }
        Ok(Self { parts })
    }

    pub fn part(&self, name: &str) -> Option<&Part> {
        self.parts.iter().find(|part| part.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with one VEC3 float accessor of `count` at `offset` in a 12-byte view.
    fn one_accessor(count: usize, offset: usize) -> Store {
        let json = format!(
            r#"{{"accessors": [{{"bufferView": 0, "byteOffset": {offset}, "componentType": {FLOAT},
                                "count": {count}, "type": "VEC3"}}],
                "bufferViews": [{{"byteLength": 12}}]}}"#
        );
        serde_json::from_str(&json).expect("a well-formed file")
    }

    #[test]
    fn an_accessor_past_its_view_is_refused_however_large_its_numbers() {
        let bin = [0u8; 12];
        let read = |store: &Store| elements(store, &bin, 0, "VEC3", FLOAT, f32_of).map(|v| v.len());
        assert_eq!(read(&one_accessor(1, 0)).ok(), Some(3));
        assert!(read(&one_accessor(2, 0)).is_err());
        assert!(read(&one_accessor(usize::MAX, 0)).is_err());
        assert!(read(&one_accessor(1, usize::MAX)).is_err());
    }
}
