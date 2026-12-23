/* The terrain's vertex stage under `facets`. All that never changes was worked out where the facets were built
   (client/src/look_facets.c), and is only unpacked here: a quad's four corners' moves, then two words for the
   facet of each of its triangles. */
layout(std430, binding = 7) readonly buffer Moved { uint look_moved[]; };
const uint MOVED_WORDS = 8u;
/* A facet's light and colour, worked out at the vertex its flat values are taken from: its colour before the
   light, its normal with how much of the sun reaches it, and what it is drawn in out of the sun and in it. */
flat out uvec4 v_ground;
/* The haze before the corner, laid on, and what is left of the ground's own colour behind it and in its
   corner's shade. */
SPAN out vec4 v_air;
void look_facet_vertex(ivec3 chunk, uint look, uint face, uint k, uint vertex, uint quad, bool as_meshed) {
  uint at = quad * MOVED_WORDS;
  v_seen += look_moved_by(as_meshed ? 0u : look_moved[at + k], float(1u << (look >> 24))) * VOXEL_METRES;
#ifdef EVEN_LIGHT
  if (v_light.x <= 0.0) {
    /* No light reaches the run: it is black behind what the sky lights of the air before it. */
    v_air = look_air(curve, fog, 0.0, v_seen);
    v_air = vec4(v_air.rgb * (look_air_lit(0.0, length(v_seen)) > 0.0 ? v_air.a : 0.0), 0.0);
    v_ground = uvec4(0u);
    return;
  }
#endif
  v_air = look_air(curve, fog, 15.0, v_seen);
  v_air = vec4(v_air.rgb * v_air.a, (1.0 - v_air.a) * pow(look_open(v_light.z), 1.0 / GAMMA));
  /* The triangle: the one with the quad's corner 1, or the one with its corner 3. Flat outputs are the
     last vertex's, corner 0's for the first of the strip and the fourth vertex's for the second. */
  at += (vertex == 3u) != ((face & 1u) == 0u) ? 6u : 4u;
  uint w = as_meshed ? 0u : look_moved[at], own = as_meshed ? 0u : look_moved[at + 1u];
  vec3 n = look_unfolded(w);
  if (w == 0u) {
    /* Not built yet. */
    n = vec3(0.0);
    n[face >> 1] = (face & 1u) == 1u ? 1.0 : -1.0;
  }
  vec3 middle = vec3(float(w >> 16 & 31u) - 8.0, float(own >> 16) / 32.0 - 32.0, float(w >> 21 & 31u) - 8.0);
  vec3 seen = vec3(chunk - eye_chunk.xyz) * CHUNK_METRES + middle * VOXEL_METRES - eye_offset.xyz;
  vec3 albedo = look_natural(w >> 26 & 3u, w >> 28 & 3u, w >> 30, vec2(own & 255u, own >> 8 & 255u) / 127.5 - 1.0, length(seen));
  float sunlit = look_sunlit(seen);
#ifdef EVEN_LIGHT
  v_ground = uvec4(0u, 0u, 0u, look_packed(look_encoded(albedo * look_light(curve, n, seen, sunlit, 15.0, 0.0, 0.0, 1.0))));
#else
  v_ground.x = look_packed(sqrt(albedo));
  v_ground.y = w & 0xffffu | uint(sunlit * 255.0 + 0.5) << 16;
  v_ground.z = look_packed(look_encoded(albedo * look_light(curve, n, seen, 0.0, 15.0, 0.0, 0.0, 1.0)));
  v_ground.w = look_packed(look_encoded(albedo * look_light(curve, n, seen, sunlit, 15.0, 0.0, 0.0, 1.0)));
#endif
}
