/* The terrain's vertex stage under `facets`. All that never changes was worked out where the facets were built
   (client/src/look_facets.c), and is only unpacked here: where each quad's four corners are drawn, then, after
   every quad's, two words for the facet of each of its triangles. */
layout(std430, binding = 7) readonly buffer Moved { uint look_moved[]; };
/* A facet's light and colour, worked out at the vertex its flat values are taken from: its colour before the
   light, its normal with how much of the sun reaches it, and what it is drawn in out of the sun and in it. */
flat out uvec4 v_ground;
/* The haze before the corner, laid on, and what is left of the ground's own colour behind it and in its
   corner's shade. */
SPAN out vec4 v_air;
/* From the eye, in metres, the place `p` of a chunk, in voxels from its low corner. */
vec3 look_from_eye(ivec3 chunk, vec3 p) { return vec3(chunk - eye_chunk.xyz) * CHUNK_METRES + p * VOXEL_METRES - eye_offset.xyz; }
vec3 look_placed(uint word) { return vec3(word & 2047u, word >> 11 & 1023u, word >> 21) / vec3(80.0, 40.0, 80.0) - 4.0; }
/* Where the facet of the triangle whose flat values are taken from `vertex` begins; of the others, one that the
   vertex is a corner of. */
uint look_facet_of(uint quad, uint vertex) { return uint(look_moved.length()) / 2u + quad * 4u + (vertex == 3u ? 2u : 0u); }
void look_air_vertex(float open) {
  v_air = look_air(curve, fog, 15.0, v_seen);
  v_air = vec4(v_air.rgb * v_air.a, (1.0 - v_air.a) * pow(look_open(open), 1.0 / GAMMA));
}
struct LookFacet { vec3 seen, n, albedo; float sunlit; };
LookFacet look_facet(ivec3 chunk, uint w, uint own) {
  LookFacet f;
  f.seen = look_from_eye(chunk, vec3(float(w >> 16 & 31u), float(own >> 16 & 1023u) / 32.0, float(w >> 21 & 31u)) - 8.0);
  f.n = look_unfolded(w);
  f.albedo = look_natural(w >> 26 & 3u, w >> 28 & 3u, w >> 30, vec2(own & 255u, own >> 8 & 255u) / 127.5 - 1.0, length(f.seen));
  f.sunlit = look_sunlit(f.seen);
  return f;
}
uint look_drawn(LookFacet f, float sunlit) {
  return look_packed(look_encoded(f.albedo * look_light(curve, f.n, f.seen, sunlit, 15.0, 0.0, 0.0, 1.0)));
}
#ifdef EVEN_LIGHT
void look_even_vertex(ivec3 chunk, bool dark, uint vertex, uint quad) {
  v_light = vec3(0.0);
  v_block = v_face = 0u;
  v_seen = look_from_eye(chunk, look_placed(look_moved[quad * 4u + vertex]));
  v_ground = uvec4(0u);
  if (dark) {
    /* No light reaches the run: it is black behind what the sky lights of the air before it. */
    v_air = look_air(curve, fog, 0.0, v_seen);
    v_air = vec4(v_air.rgb * (look_air_lit(0.0, length(v_seen)) > 0.0 ? v_air.a : 0.0), 0.0);
    return;
  }
  uint at = look_facet_of(quad, vertex), own = look_moved[at + 1u];
  look_air_vertex(float(own >> (vertex == 3u ? 26u : 26u + 2u * vertex) & 3u));
  LookFacet f = look_facet(chunk, look_moved[at], own);
  v_ground.w = look_drawn(f, f.sunlit);
}
#else
/* `v_seen` holds the corner's place as meshed. */
void look_facet_vertex(ivec3 chunk, uint face, uint vertex, uint quad, bool as_meshed) {
  uint at = look_facet_of(quad, vertex), w = 0u, own = 0u;
  if (!as_meshed) {
    v_seen = look_from_eye(chunk, look_placed(look_moved[quad * 4u + vertex]));
    w = look_moved[at];
    own = look_moved[at + 1u];
  }
  look_air_vertex(v_light.z);
  LookFacet f = look_facet(chunk, w, own);
  if (w == 0u) {
    /* Not built yet. */
    f.n = vec3(0.0);
    f.n[face >> 1] = (face & 1u) == 1u ? 1.0 : -1.0;
  }
  v_ground = uvec4(look_packed(sqrt(f.albedo)), w & 0xffffu | uint(f.sunlit * 255.0 + 0.5) << 16, look_drawn(f, 0.0), look_drawn(f, f.sunlit));
}
#endif
