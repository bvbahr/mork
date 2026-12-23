/* Bloom, tone and `smooth-edges` under `facets`, in one pass. The tone fades in above the dark, and never
   takes a dark place darker. */
#ifndef SMOOTH_EDGES
uniform sampler2D from;
#endif
uniform sampler2D glow;
/* Whether there is bloom, and tone; then a pixel's size. */
uniform vec4 step_by;
in vec2 v_uv;
out vec4 frag;
void main() {
  vec2 at = v_uv;
#ifdef SMOOTH_EDGES
  at = look_across(at, step_by.zw);
#endif
  vec3 e = textureLod(from, at, 0.0).rgb;
  vec3 shines = step_by.x > 0.0 ? texture(glow, v_uv).rgb * T_bloom : vec3(0.0);
  /* Most of the picture lies where nothing shines, and is as it was. The least glow counts, as over black 0.0003
     would be four of 255 levels, and the glow would end in an edge. */
  if (shines.r + shines.g + shines.b > 0.000001) {
    e = pow(pow(e, vec3(2.2)) + shines, vec3(1.0 / 2.2));
  }
  if (step_by.y > 0.0) {
    float l = dot(e, vec3(0.30, 0.59, 0.11));
    /* Flame and blood keep their colour whatever the world loses. */
    float vivid = smoothstep(0.45, 0.80, (max(e.r, max(e.g, e.b)) - min(e.r, min(e.g, e.b))) / max(max(e.r, max(e.g, e.b)), 0.001)) * smoothstep(0.25, 0.6, e.r);
    vec3 s = mix(vec3(l), e, mix(T_saturation, 1.05, vivid));
    vec3 curved = s * s * (3.0 - 2.0 * s);
    s = mix(s, curved, T_contrast) * T_tint * T_tint_much;
    vec2 off = v_uv - 0.5;
    s *= 1.0 - T_vignette * smoothstep(0.25, 0.75, dot(off, off) * 2.0);
    e = mix(e, s, smoothstep(0.08, 0.30, l));
  }
  frag = vec4(e, 1.0);
}
