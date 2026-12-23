/* `smooth-edges`: smooths the staircases of the finished picture. Where a pixel differs enough from those
   beside it, the edge there is taken to run level or upright, whichever the brightness bends more across,
   and is walked both ways to where it ends; the pixel then takes from the one across the edge as much as a
   slanted line between those ends would cover of it. A speck, which has no edge to walk, is eased toward
   the mean of what is round it. */
uniform sampler2D from;
/* A pixel's size. */
uniform vec4 step_by;
in vec2 v_uv;
out vec4 frag;
/* The least contrast that makes an edge, and the least share of the brightness there. */
const float LEAST = 0.022;
const float LEAST_SHARE = 0.085;
/* How much a speck is eased. */
const float SPECK = 0.55;
/* The walk's steps, in pixels: one by one near by, where the ends of short stairs lie, then longer. */
const int STEPS = 11;
const float STEP[STEPS] = float[STEPS](1.0, 1.0, 1.0, 1.0, 1.0, 1.5, 2.0, 2.0, 3.0, 5.0, 8.0);
float bright(vec2 at) { return dot(textureLod(from, at, 0.0).rgb, vec3(0.30, 0.59, 0.11)); }
void main() {
  vec2 px = step_by.xy;
  vec3 here = textureLod(from, v_uv, 0.0).rgb;
  frag = vec4(here, 1.0);
  float m = dot(here, vec3(0.30, 0.59, 0.11));
  float up = bright(v_uv + vec2(0.0, px.y)), down = bright(v_uv - vec2(0.0, px.y));
  float right = bright(v_uv + vec2(px.x, 0.0)), left = bright(v_uv - vec2(px.x, 0.0));
  float high = max(m, max(max(up, down), max(right, left))), low = min(m, min(min(up, down), min(right, left)));
  float range = high - low;
  if (range < max(LEAST, LEAST_SHARE * high)) { return; }
  float up_right = bright(v_uv + px), down_left = bright(v_uv - px);
  float up_left = bright(v_uv + vec2(-px.x, px.y)), down_right = bright(v_uv + vec2(px.x, -px.y));
  float bent_level = abs(up_left + down_left - 2.0 * left) + 2.0 * abs(up + down - 2.0 * m) + abs(up_right + down_right - 2.0 * right);
  float bent_upright = abs(up_left + up_right - 2.0 * up) + 2.0 * abs(left + right - 2.0 * m) + abs(down_left + down_right - 2.0 * down);
  bool level = bent_level >= bent_upright;
  vec2 along = level ? vec2(px.x, 0.0) : vec2(0.0, px.y), across = level ? vec2(0.0, px.y) : vec2(px.x, 0.0);
  float one = level ? up : right, two = level ? down : left;
  bool toward_one = abs(one - m) >= abs(two - m);
  across = toward_one ? across : -across;
  float other = toward_one ? one : two;
  /* Between the two rows of pixels the edge parts, where one read holds the mean of both. */
  vec2 start = v_uv + across * 0.5;
  float mean = 0.5 * (m + other), ends = 0.25 * abs(other - m);
  float far[2], off[2];
  for (int way = 0; way < 2; way++) {
    vec2 go = way == 0 ? -along : along;
    far[way] = 0.0;
    for (int i = 0; i < STEPS; i++) {
      far[way] += STEP[i];
      off[way] = bright(start + go * far[way]) - mean;
      if (abs(off[way]) >= ends) { break; }
    }
  }
  int nearer = far[0] < far[1] ? 0 : 1;
  /* The line crosses the pixel only on the side of the stair whose end turns against it. */
  bool turns = (off[nearer] < 0.0) != (m - mean < 0.0);
  float covered = turns ? 0.5 - far[nearer] / (far[0] + far[1]) : 0.0;
  float round_it = (2.0 * (up + down + left + right) + up_left + up_right + down_left + down_right) / 12.0;
  float speck = smoothstep(0.0, 1.0, clamp(abs(round_it - m) / range, 0.0, 1.0));
  covered = max(covered, SPECK * speck * speck);
  frag.rgb = textureLod(from, v_uv + across * covered, 0.0).rgb;
}
