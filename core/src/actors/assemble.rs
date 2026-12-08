//! The doll assembler (D-L5Z3CAXLHO5IQNRE): each bone's node, read from its thing's GLB, seated on the bone as its
//! bind says, into one static mesh of rigid bones in the doll's model frame at rest, which the client draws as it
//! draws a mob's. A bone's frame stands at the bone's head, unturned (the rig's node rotations are identity at the
//! revision read), and the bind's rest seats the node's own frame in it; a mirrored copy, whose rest scales by a
//! negative determinant, has its triangles' winding reversed so that they still face out. Colour is the node's
//! material's. Dressing seats worn pieces on the same bones by the same data, so it is this mechanism again.

use super::arena::Arena;
use super::doll::DollRig;
use super::files::{self, at};
use super::glb::{Mesh, MorkActorVertex, Thing};
use super::manifest::DollFiles;
use super::math::{Vec3, mul_mv, quat_to_mat};
use super::rig::LoadError;

/// The doll's mesh: every bone's node seated on it, in bone order, placed in `arena`.
pub fn assemble<'a>(arena: &Arena<'a>, files: &DollFiles, rig: &DollRig<'a>) -> Result<Mesh<'a>, LoadError> {
    let things = files
        .parts
        .iter()
        .map(|part| Thing::from_glb(&files::bytes(&part.mesh)?).map_err(|error| at(&part.mesh, error)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut vertices: Vec<MorkActorVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for (bone, (bind, joint)) in rig.binds.iter().zip(rig.body.bones).enumerate() {
        let (path, name) = (&files.rig, rig.body.names[bone]);
        let Some(node) = things[bind.model].node(bind.node) else {
            let model = &files.parts[bind.model].mesh;
            return Err(at(
                path,
                format_args!("bone {name} binds node {}, which {} has none of", bind.node, model.display()),
            ));
        };
        let scale = bind.rest.scale;
        if !scale.iter().all(|s| s.is_finite() && *s != 0.0) {
            return Err(at(path, format_args!("bone {name}'s rest scales node {} by {scale:?}", bind.node)));
        }
        let mirrored = scale[0] * scale[1] * scale[2] < 0.0;
        if mirrored != bind.mirror {
            return Err(at(
                path,
                format_args!(
                    "bone {name}'s bind says mirror {}, where its rest scale {scale:?} says {mirrored}",
                    bind.mirror
                ),
            ));
        }
        let turn = quat_to_mat(&bind.rest.rotation);
        let seat = |p: Vec3| {
            let turned = mul_mv(&turn, &[p[0] * scale[0], p[1] * scale[1], p[2] * scale[2]]);
            [0, 1, 2].map(|i| joint.head[i] + bind.rest.translation[i] + turned[i])
        };
        // A normal goes by the inverse transpose: for a turn and a scale, the turn of the normal divided by the scale.
        // The thing reader refuses a normal of no direction, and the scale is finite and non-zero, so it has a length.
        let face = |n: Vec3| {
            let turned = mul_mv(&turn, &[n[0] / scale[0], n[1] / scale[1], n[2] / scale[2]]);
            let length = turned.iter().map(|c| c * c).sum::<f64>().sqrt();
            turned.map(|c| c / length)
        };
        let first =
            u32::try_from(vertices.len()).map_err(|_| at(path, "the doll has more vertices than a u32 counts"))?;
        let bone_index = u32::try_from(bone).expect("a bone index is below MAX_BONES");
        for ((position, normal), color) in node.positions.iter().zip(&node.normals).zip(&node.colors) {
            vertices.push(MorkActorVertex {
                position: narrow(seat(widen(*position))),
                normal: narrow(face(widen(*normal))),
                color: *color,
                bone: bone_index,
            });
        }
        for triangle in node.indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|index| first + index);
            indices.extend(if mirrored { [a, c, b] } else { [a, b, c] });
        }
    }
    Ok(Mesh {
        vertices: arena.collect(vertices.into_iter(), Ok::<_, LoadError>)?,
        indices: arena.collect(indices.into_iter(), Ok::<_, LoadError>)?,
        bones: rig.body.names,
    })
}

fn widen(v: [f32; 3]) -> Vec3 {
    v.map(f64::from)
}

#[allow(clippy::cast_possible_truncation)] // a vertex's metres, to the GPU's f32
fn narrow(v: Vec3) -> [f32; 3] {
    v.map(|c| c as f32)
}
