/* The field's ground: a facet is one flat colour in or out of the sun, a cut's face is one of its voxel's, and a
   built block is drawn as the study draws it. */
uniform vec4 fog;
uniform vec4 curve;
SPAN in vec3 v_seen;
SPAN in vec2 v_lit;
flat in vec3 v_normal;
flat in vec3 v_middle;
flat in vec2 v_own;
flat in float v_word;
out vec4 frag;
void main() {
  uint word = uint(v_word + 0.5), stuff = word >> 12 & 15u, face = word >> 8 & 7u;
  bool roofed = (word >> 6 & 1u) != 0u, past = (word >> 16 & 1u) != 0u;
  vec3 n = v_normal, albedo;
  float ao = T_ao_ground, sunlit = 1.0;
  if (stuff > 1u) {
    uint axis = face >> 1;
    n = vec3(0.0);
    n[axis] = (face & 1u) == 1u ? 1.0 : -1.0;
    vec3 p = v_seen * 2.0 + look_eye.xyz;
    p.xz -= 512.0 * floor(p.xz / 512.0);
    p[axis] = floor(p[axis] + 0.5);
    albedo = look_built(vec3(0.6), float(stuff - 2u), p, axis, n, length(v_seen));
  } else {
    albedo = look_natural(word & 3u, word >> 2 & 3u, word >> 4 & 3u, v_own, length(v_middle));
  }
  if (stuff > 0u) {
    ao = T_ao_built;
    sunlit = look_sunlit(v_seen + n * 0.3);
  } else if (!past) {
    sunlit = look_sunlit(v_middle);
  }
  if (T_walk > 0.0 && stuff == 0u && !past) {
    bool walked = n.y >= cos(radians(T_walk));
    albedo = mix(albedo, walked ? vec3(0.07, 0.24, 0.07) : vec3(0.42, 0.045, 0.03), 0.72);
  }
  sunlit = roofed ? 0.0 : sunlit * look_past_bodies(v_seen, look_sun.xyz * 4.0, true, 0);
  float torch = look_torch_level(v_seen);
  float by_body = torch > 0.0 ? look_past_bodies(v_seen, look_torch.xyz - v_seen, false, 1) : 1.0;
  vec3 lit = look_light(curve, n, v_seen, sunlit, v_lit.x, 0.0, torch, by_body);
  float open = 1.0 - (1.0 - v_lit.y / 3.0) * ao;
  float level = max(sky_lit(v_lit.x), torch);
  frag = vec4(look_fade(curve, fog, look_encoded(albedo * lit * open), level, v_lit.x, v_seen), 1.0);
}
