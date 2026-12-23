uniform vec4 fog;
uniform vec4 curve;
SPAN in vec3 v_seen;
SPAN in vec3 v_normal;
SPAN in vec4 v_colour;
/* v_seen at the pixel's middle: a centroid's derivatives jump at a triangle's edge. */
in vec3 v_middle;
SPAN in vec3 v_rest;
out vec4 frag;
void main() {
  vec3 n = look_flat_normal(v_middle);
  vec3 c = v_colour.rgb;
  /* Muted with the world, but for what is strongly red: blood keeps its colour. */
  float grey = dot(c, vec3(0.30, 0.59, 0.11));
  float vivid = smoothstep(0.60, 0.85, (c.r - max(c.g, c.b)) / max(c.r, 0.001));
  c = mix(vec3(grey), c, mix(T_figure_colour, 1.0, vivid)) * mix(T_figure_tint * T_figure_much, vec3(1.0), vivid);
  float sky_in = look_more.w > 0.0 ? 0.0 : 15.0;
  float sunlit = 1.0;
  if (look_parts[0].w > 0.0) {
    vec3 q = v_seen * 2.0 + look_eye.xyz + vec3(0.0, 1.4, 0.0);
    float hidden = uintBitsToFloat(look_columns[look_at(ivec2(floor(q.xz))) + 3].x);
    sunlit = smoothstep(-0.3, 0.9, q.y - hidden);
  }
  float torch = look_torch_level(v_seen);
  vec3 light = look_light(curve, n, v_seen, sunlit, sky_in, 0.0, torch, 1.0);
  /* The moon's edge on a figure, so that it stands out from the wall behind it. */
  float edge = pow(1.0 - max(dot(n, -normalize(v_seen)), 0.0), 1.5) * (0.12 + 0.88 * max(n.y, 0.0));
  vec3 rim = T_moon * edge * T_rim * (1.0 - look_sun.w) * (sky_in > 0.0 ? 1.0 : 0.0) * brightness(curve, sky_lit(15.0));
  float level = max(sky_lit(sky_in), torch);
  vec3 lit = v_colour.a < 0.0 ? look_encoded(v_colour.rgb) : look_encoded(c * light + rim);
  frag = vec4(look_fade(curve, fog, lit, max(level, v_colour.a < 0.0 ? 1.0 : 0.0), sky_in, v_seen), 1.0);
}
