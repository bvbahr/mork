/* The field's ground (core/src/look_ground): a corner of a triangle, as `Painted::corners` lays it. */
uniform mat4 view_proj;
/* The eye, in voxels. */
uniform vec4 place;
uniform vec4 pose;
layout(location = 0) in vec4 at_in;
layout(location = 1) in vec4 facing_in;
layout(location = 2) in vec4 lit_in;
layout(location = 3) in vec4 own_in;
SPAN out vec3 v_seen;
/* The sky's light, 0 to 15, and how open the corner is, 0 to 3. */
SPAN out vec2 v_lit;
flat out vec3 v_normal;
/* From the eye, in metres: the middle of the whole facet, or of the voxel's face. */
flat out vec3 v_middle;
flat out vec2 v_own;
flat out float v_word;
void main() {
  v_seen = (at_in.xyz - place.xyz) * 0.5;
  v_normal = vec3(at_in.w, facing_in.xy);
  v_middle = (vec3(facing_in.zw, lit_in.x) - place.xyz) * 0.5;
  v_lit = lit_in.yz;
  v_word = lit_in.w;
  v_own = own_in.xy;
  gl_Position = view_proj * vec4(v_seen, 1.0);
}
