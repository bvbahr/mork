/* The faceted look's shared GLSL, in the vertex and the fragment stages alike. The lattice's throw is
   mirrored in client/src/look_facets.c, which stands figures on the drawn ground. Places are in voxels, x
   and z round the ground map's side. */
const float LATTICE = 4.0;
uint look_hashed(uint x) {
  x ^= x >> 16; x *= 0x7feb352du; x ^= x >> 15; x *= 0x846ca68bu;
  return x ^ (x >> 16);
}
uint look_hash_at(ivec3 c) {
  return look_hashed(uint(c.x & 511) + 512u * uint(c.z & 511) + 262144u * uint(c.y & 4095));
}
float look_unit(uint h) { return float(h & 65535u) / 65535.0; }
/* What the lattice point at voxel `c` is thrown by. */
vec3 look_throw(ivec3 c) {
  uint h = look_hash_at(c);
  vec3 r = vec3(float(h & 1023u), float(h >> 10 & 1023u), float(h >> 20 & 1023u)) / 511.5 - 1.0;
  return r * vec3(T_push_side, T_push_up, T_push_side);
}
/* The tetrahedron of its lattice cell that `f`, the place in the cell, lies in: the two steps on the way
   from the cell's low corner to its high one, and which of the six it is. */
int look_tetra(vec3 f, out ivec3 first, out ivec3 second) {
  int which = f.x >= f.y ? (f.y >= f.z ? 0 : f.x >= f.z ? 1 : 2) : (f.x >= f.z ? 3 : f.y >= f.z ? 4 : 5);
  first = which < 2 ? ivec3(1, 0, 0) : which == 2 || which == 5 ? ivec3(0, 0, 1) : ivec3(0, 1, 0);
  second = first + (which == 0 || which == 5 ? ivec3(0, 1, 0) : which == 1 || which == 4 ? ivec3(0, 0, 1) : ivec3(1, 0, 0));
  return which;
}
/* How the ground at `p` is pushed: linear in each tetrahedron, so every facet of the ground stays flat, and
   of the place alone, so faces that share a corner stay joined. */
vec3 look_push(vec3 p) {
  vec3 q = p / LATTICE;
  ivec3 b = ivec3(floor(q));
  vec3 f = q - vec3(b);
  ivec3 first, second;
  look_tetra(f, first, second);
  float high = max(f.x, max(f.y, f.z)), low = min(f.x, min(f.y, f.z)), mid = f.x + f.y + f.z - high - low;
  return (1.0 - high) * look_throw(b * 4) + (high - mid) * look_throw((b + first) * 4)
       + (mid - low) * look_throw((b + second) * 4) + low * look_throw((b + 1) * 4);
}
/* A corner's own move, as look_facets.c packs it: 10 bits an axis, signed, in 128ths of its cell. */
vec3 look_moved_by(uint word, float edge) {
  ivec3 s = ivec3(int(word << 22) >> 22, int(word << 12) >> 22, int(word << 2) >> 22);
  return vec3(s) * edge / 128.0;
}
/* Smooth noise over the plane, of period 64 cells. */
float look_drift(vec2 p) {
  ivec2 b = ivec2(floor(p));
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float v[4];
  for (int i = 0; i < 4; i++) {
    ivec2 c = b + ivec2(i & 1, i >> 1) & 63;
    v[i] = look_unit(look_hashed(uint(c.x + 64 * c.y) + 77u));
  }
  return mix(mix(v[0], v[1], f.x), mix(v[2], v[3], f.x), f.y);
}
