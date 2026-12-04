//! A creature's static mesh from skelly-assets' GLB: one indexed triangle list whose vertices each belong to one
//! bone, named in the node's `extras.bones` and indexed by `TEXCOORD_1.x`. Read into neutral vertex data; the
//! client chooses how it goes to the GPU (D-WAITJHUJJGGWCIPM).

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

#[derive(Deserialize)]
struct Gltf {
    meshes: Vec<GltfMesh>,
    nodes: Vec<Node>,
    accessors: Vec<Accessor>,
    #[serde(rename = "bufferViews")]
    buffer_views: Vec<BufferView>,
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
    gltf: &Gltf,
    bin: &[u8],
    index: usize,
    kind: &str,
    component_type: u32,
    read: impl Fn(&[u8]) -> T,
) -> Result<Vec<T>, LoadError> {
    let Some(accessor) = gltf.accessors.get(index) else { return fail(format!("no accessor {index}")) };
    if accessor.kind != kind || accessor.component_type != component_type {
        return fail(format!(
            "accessor {index} is {} of {}, not {kind} of {component_type}",
            accessor.kind, accessor.component_type
        ));
    }
    let Some(view) = gltf.buffer_views.get(accessor.buffer_view) else {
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
        let a = &primitive.attributes;
        let position = elements(&gltf, bin, a.position, "VEC3", FLOAT, f32_of)?;
        let normal = elements(&gltf, bin, a.normal, "VEC3", FLOAT, f32_of)?;
        let color = elements(&gltf, bin, a.color, "VEC4", FLOAT, f32_of)?;
        let bone = elements(&gltf, bin, a.bone, "VEC2", FLOAT, f32_of)?;
        let count = position.len() / 3;
        if normal.len() != count * 3 || color.len() != count * 4 || bone.len() != count * 2 {
            return fail("vertex attributes differ in count");
        }
        let index_type = gltf.accessors.get(primitive.indices).map_or(UNSIGNED_INT, |accessor| accessor.component_type);
        let indices = if index_type == UNSIGNED_SHORT {
            elements(&gltf, bin, primitive.indices, "SCALAR", UNSIGNED_SHORT, |b| {
                u32::from(u16::from_le_bytes([b[0], b[1]]))
            })?
        } else {
            elements(&gltf, bin, primitive.indices, "SCALAR", UNSIGNED_INT, |b| {
                u32::from_le_bytes(b.try_into().expect("four bytes"))
            })?
        };
        if indices.len() % 3 != 0 || indices.iter().any(|&i| i as usize >= count) {
            return fail("indices are not whole triangles over the vertices");
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with one VEC3 float accessor of `count` at `offset` in a 12-byte view.
    fn one_accessor(count: usize, offset: usize) -> Gltf {
        let json = format!(
            r#"{{"meshes": [], "nodes": [],
                "accessors": [{{"bufferView": 0, "byteOffset": {offset}, "componentType": {FLOAT},
                                "count": {count}, "type": "VEC3"}}],
                "bufferViews": [{{"byteLength": 12}}]}}"#
        );
        serde_json::from_str(&json).expect("a well-formed file")
    }

    #[test]
    fn an_accessor_past_its_view_is_refused_however_large_its_numbers() {
        let bin = [0u8; 12];
        let read = |gltf: &Gltf| elements(gltf, &bin, 0, "VEC3", FLOAT, f32_of).map(|v| v.len());
        assert_eq!(read(&one_accessor(1, 0)).ok(), Some(3));
        assert!(read(&one_accessor(2, 0)).is_err());
        assert!(read(&one_accessor(usize::MAX, 0)).is_err());
        assert!(read(&one_accessor(1, usize::MAX)).is_err());
    }
}
