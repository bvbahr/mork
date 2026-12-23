uniform vec4 fog;
uniform vec4 curve;
SPAN in vec3 v_seen;
SPAN in vec3 v_rest;
in vec3 v_middle;
flat in vec3 v_colour;
flat in vec3 v_ground;
flat in float v_sky;
out vec4 frag;
void main() {
  /* Between the blade's own side and the ground's, so that a clump keeps to the light it stands in. */
  vec3 n = normalize(look_flat_normal(v_middle) * 0.55 + v_ground);
  float sunlit = look_sunlit(v_rest) * look_past_bodies(v_rest, look_sun.xyz * 4.0, true, 0);
  float torch = look_torch_level(v_seen);
  vec3 light = look_light(curve, n, v_seen, sunlit, v_sky, 0.0, torch, look_past_bodies(v_seen, look_torch.xyz - v_seen, false, 1));
  float level = max(sky_lit(v_sky), torch);
  frag = vec4(look_fade(curve, fog, look_encoded(v_colour * light), level, v_sky, v_seen), 1.0);
}
