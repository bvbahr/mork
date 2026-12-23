/* The terrain's vertex stage under `facets`. */
layout(std430, binding = 7) readonly buffer Moved { uint look_moved[]; };
/* The place before the push, from the eye in metres, which shadows are read at. */
out vec3 v_rest;
/* The voxel surface's own point, which a built block's pattern is laid by. */
out vec3 v_cell;
/* The facet's hash and what it is made of (0 turf, 1 earth, 2 rock, 3 dust), and its middle. */
flat out uvec2 v_facet;
flat out vec3 v_centre;
void look_facet_vertex(ivec3 chunk, uint shape, uint look, uint face, uvec3 corner, uint k, uint quad) {
  uint axis = face >> 1;
  float edge = float(1u << (look >> 24));
  vec3 base = vec3((chunk & ivec3(31, -1, 31)) * 16);
  vec3 cell = base + vec3(corner);
  uint word = look_moved[quad * 4u + k];
  vec3 rest = cell + look_moved_by(word, edge);
  vec3 seen = rest + ((word >> 30 & 1u) != 0u ? vec3(0.0) : look_push(rest));
  /* The triangle: the one with the quad's corner 1, or the one with its corner 3. Flat outputs are the
     last vertex's, corner 0's for the first of the strip and the fourth vertex's for the second. */
  bool third = (gl_VertexID == 3) != ((face & 1u) == 0u);
  vec3 middle = base + vec3(shape & 31u, shape >> 5 & 31u, shape >> 10 & 31u);
  middle[(axis + 1u) % 3u] += float((shape >> 18 & 15u) + 1u) * (third ? 1.0 : 2.0) / 3.0;
  middle[(axis + 2u) % 3u] += float((shape >> 22 & 15u) + 1u) * (third ? 2.0 : 1.0) / 3.0;
  middle[axis] -= (face & 1u) == 1u ? 0.015625 : -0.015625;
  vec3 q = middle / LATTICE;
  ivec3 b = ivec3(floor(q)), first, second;
  int which = look_tetra(q - vec3(b), first, second);
  v_facet.x = look_hashed(look_hash_at(b * 4) + uint(which) * 7919u);
  uint one = third ? 2u : 0u;
  v_facet.y = (look_moved[quad * 4u + one] >> 31) | (look_moved[quad * 4u + one + 1u] >> 31) << 1;
  v_centre = (vec3(b) + (vec3(first) + vec3(second) + 1.0) * 0.25) * LATTICE;
  v_cell = cell;
  v_rest = v_seen + (rest - cell) * 0.5;
  v_seen += (seen - cell) * 0.5;
}
