/* The faceted look's shared GLSL, in the vertex and the fragment stages alike. The hashes and the noise are
   mirrored in client/src/look_facets.c. Places are in voxels, x and z round the ground map's side. */
uint look_hashed(uint x) {
  x ^= x >> 16; x *= 0x7feb352du; x ^= x >> 15; x *= 0x846ca68bu;
  return x ^ (x >> 16);
}
uint look_hash_at(ivec3 c) {
  return look_hashed(uint(c.x & 511) + 512u * uint(c.z & 511) + 262144u * uint(c.y & 4095));
}
float look_unit(uint h) { return float(h & 65535u) / 65535.0; }
/* A corner's move to where it is drawn, as look_facets.c packs it: 10 bits an axis, signed, in 128ths of its cell. */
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
/* A normal as look_facets.c packs it, in the low 16 bits: folded onto the octahedron. */
vec3 look_unfolded(uint word) {
  vec2 folded = vec2(word & 255u, word >> 8 & 255u) / 127.0 - 1.0;
  vec3 n = vec3(folded.x, 1.0 - abs(folded.x) - abs(folded.y), folded.y);
  n.xz -= (step(0.0, n.xz) * 2.0 - 1.0) * max(-n.y, 0.0);
  return normalize(n);
}
/* A colour below 2 in one word. */
uint look_packed(vec3 c) {
  uvec3 u = uvec3(min(c * vec3(1023.5, 1023.5, 511.5) + 0.5, vec3(2047.0, 2047.0, 1023.0)));
  return u.r | u.g << 11 | u.b << 22;
}
vec3 look_unpacked(uint word) {
  return vec3(word & 2047u, word >> 11 & 2047u, word >> 22) / vec3(1023.5, 1023.5, 511.5);
}
/* How open ground of the occlusion `light_z`, 0 to 3, is to the light. */
float look_open(float light_z) { return 1.0 - (1.0 - light_z / 3.0) * T_ao_ground; }
/* A facet's own shift of value and hue, each -1 to 1. */
vec3 look_shifted(vec3 c, vec2 by, float value, float hue) {
  return c * (1.0 + by.x * value) * (1.0 + vec3(by.y, 0.0, -by.y) * hue);
}
/* The ground's colour: made of `made` (0 turf, 1 earth, 2 rock, 3 dust), in that coat's tone `near` by and
   `off` far away. The facets' own shifts and each coat's tones calm with distance (`away`, in metres), and
   farther off the coats draw together too, so that far hills read by their planes of light and shade. */
vec3 look_natural(uint made, uint near, uint off, vec2 by, float away) {
  float far = smoothstep(14.0, 55.0, away);
  /* A road of the map walk: asphalt, gravel or dirt, near and far in its one colour. */
  if (near == 3u) {
    vec3 road = off == 0u ? vec3(0.035, 0.036, 0.042) : off == 1u ? vec3(0.42, 0.37, 0.27) : vec3(0.23, 0.085, 0.028);
    return look_shifted(road, by, 0.05 * (1.0 - far), 0.01);
  }
  float half_way = made == 0u ? 0.45 : 0.5;
  float tone = mix(near == 1u ? half_way : float(near) * 0.5, off == 1u ? half_way : float(off) * 0.5, far);
  tone = mix(tone, 0.5, 0.85 * far);
  vec3 c = made == 0u ? mix(T_turf, T_turf_dry, tone) : made == 1u ? mix(T_earth, T_earth_pale, tone)
         : made == 2u ? mix(T_rock, T_rock_dark, tone) : T_dust;
  c = mix(c, (T_turf + T_turf_dry + T_earth_pale + T_rock) * 0.25, T_far_calm * smoothstep(16.0, 75.0, away));
  return look_shifted(c, by, T_facet_value * (1.0 - 0.85 * far), T_facet_hue * (1.0 - far));
}
