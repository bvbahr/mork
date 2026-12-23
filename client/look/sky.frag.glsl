/* The sky behind all: clouds in flat, broad shapes that begin well above the horizon, so that far ground
   stands against one colour. */
uniform vec4 right;
uniform vec4 up;
uniform vec4 forward;
in vec2 v_uv;
out vec4 frag;
void main() {
  vec2 s = v_uv * 2.0 - 1.0;
  vec3 dir = normalize(forward.xyz + right.xyz * s.x + up.xyz * s.y);
  vec3 c = look_sky(dir);
  float to_sun = dot(dir, look_sun.xyz);
  float day = look_sun.w;
  if (day < 1.0) {
    vec2 star = dir.xz / (abs(dir.y) + 0.35) * 90.0;
    float twinkle = fract(sin(dot(floor(star), vec2(127.1, 311.7))) * 43758.5);
    float dot_of = smoothstep(0.35, 0.10, length(fract(star) - 0.5));
    c += vec3(0.40, 0.46, 0.55) * step(0.992, twinkle) * dot_of * smoothstep(0.10, 0.40, dir.y) * (1.0 - day);
  }
  /* The noise over a lattice of triangles, linear in each, so that the clouds' edges are straight. */
  vec2 g = dir.xz / (max(dir.y, 0.0) + 0.16) * vec2(3.2, 5.0);
  vec2 wide = fwidth(g);
  float over = smoothstep(T_cloud_from, T_cloud_from + 0.24, dir.y);
  if (over > 0.0) {
    vec2 b = floor(g), f = g - b;
    /* How thick the clouds are at the four corners of the lattice's square (look.c, `make_clouds`). */
    vec4 at = texelFetch(look_surface, ivec3(ivec2(b) & 63, 0), 0) * 2.0;
    float mid = f.x > f.y ? at.y : at.z;
    float n = at.x * (1.0 - max(f.x, f.y)) + mid * abs(f.x - f.y) + at.w * min(f.x, f.y);
    vec2 steep = abs(f.x > f.y ? vec2(mid - at.x, at.w - mid) : vec2(at.w - mid, mid - at.x));
    float clear = 1.0 - T_cloud_much, edge = dot(steep, wide) * 1.2 + 0.004;
    float thick = 0.45 * smoothstep(clear, clear + edge, n) + 0.30 * smoothstep(clear + 0.09, clear + 0.09 + edge, n)
                + 0.25 * smoothstep(clear + 0.18, clear + 0.18 + edge, n);
    vec3 lit = mix(T_cloud_dark, T_cloud_light, clamp(0.45 + 0.55 * to_sun + 0.5 * (0.5 - thick), 0.0, 1.0));
    c = mix(c, mix(T_night_cloud, lit, day), thick * over * 0.75);
  }
  if (dir.y > 0.0) {
    float disc = smoothstep(0.9988, 0.9994, to_sun) * mix(0.35, T_disc, day);
    c += mix(vec3(0.75, 0.82, 0.95), T_glow, day) * disc;
  }
  frag = vec4(c, 1.0);
}
