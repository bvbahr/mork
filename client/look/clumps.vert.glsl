/* `tufts`: a clump of a few broad, folded blades to an instance, in patches of the turf round the eye, and
   on bare facets a few loose stones. */
uniform mat4 view_proj;
uniform vec4 place;
uniform vec4 pose;
/* The instance's square of 2 by 2 voxels, round the ground map's side: one the client's list let by
   (look.c, `list_clumps`), which leaves out by the first of the tests below. */
in vec2 stands;
const int SIDE_CELLS = CLUMP_CELLS;
const int BLADE_VERTICES = 12;
const int STONE_VERTICES = 39;
SPAN out vec3 v_seen;
SPAN out vec3 v_rest;
out vec3 v_middle;
flat out vec3 v_colour;
flat out vec3 v_ground;
flat out float v_sky;
/* A blade: base, two shoulders, the fold between them, tip. */
const int BLADE[12] = int[12](0, 1, 3, 0, 3, 2, 1, 4, 3, 3, 4, 2);
void main() {
  gl_Position = vec4(0.0, 0.0, 0.0, 1.0);
  v_seen = v_middle = v_rest = v_colour = vec3(0.0);
  v_ground = vec3(0.0, 1.0, 0.0);
  v_sky = look_more.w > 0.0 ? 0.0 : 15.0;
  if (look_more.w > 0.0) { return; }
  /* A clump may stand in every square of 2 by 2 voxels, by its own place in the world. */
  ivec2 square = ivec2(stands);
  uint h = look_hash_at(ivec3(square.x * 2, 900, square.y * 2));
  uint h2 = look_hashed(h + 1u);
  vec2 at = (vec2(square) + vec2(look_unit(h), look_unit(h >> 13))) * 2.0;
  ivec2 cell = ivec2(floor(at));
  int column = look_at(cell);
  uvec4 rest = look_columns[column + 1];
  uvec4 moved = look_columns[column + 2];
  if ((rest.z & 8u) == 0u || (rest.z & 3u) != 0u) { return; }
  float away = length(at - look_eye.xz) / float(SIDE_CELLS);
  if (look_unit(h2 >> 9) < smoothstep(0.55, 1.0, away)) { return; }
  /* The drawn triangle under it: corners 0 to 3 lie at (z, x) 00, 10, 11, 01, split along 0 to 2. */
  vec2 in_cell = at - vec2(cell);
  bool third = in_cell.x > in_cell.y;
  uint made = third ? (moved.z >> 31) | (moved.w >> 31) << 1 : (moved.x >> 31) | (moved.y >> 31) << 1;
  float thick = look_drift(at / 11.0 + 5.0) * 0.72 + look_drift(at / 4.0) * 0.28;
  if (made == 0u && thick < 1.0 - T_tuft_cover + 0.22 * look_unit(h2)) { return; }
  float strewn = look_drift(at / 7.0 + 23.0);
  if (made != 0u && look_unit(h2) > T_rubble * smoothstep(0.35, 0.75, strewn)) { return; }
  vec3 low = vec3(cell.x, uintBitsToFloat(rest.x), cell.y);
  vec3 a = low + look_moved_by(moved.x, 1.0), c = low + vec3(1.0, 0.0, 1.0) + look_moved_by(moved.z, 1.0);
  vec3 b = third ? low + vec3(1.0, 0.0, 0.0) + look_moved_by(moved.w, 1.0) : low + vec3(0.0, 0.0, 1.0) + look_moved_by(moved.y, 1.0);
  a += look_push(a); b += look_push(b); c += look_push(c);
  float wc = third ? in_cell.y : in_cell.x, wb = third ? in_cell.x - in_cell.y : in_cell.y - in_cell.x;
  vec3 foot = a * (1.0 - wb - wc) + b * wb + c * wc;
  vec3 ground = normalize(cross(b - a, c - a));
  ground = ground.y < 0.0 ? -ground : ground;
  if (made != 0u) {
    if (ground.y < 0.62) { return; }
    int stone = gl_VertexID / STONE_VERTICES, v = gl_VertexID % STONE_VERTICES;
    uint hs = look_hashed(h2 + uint(stone) * 29u + 3u);
    if (stone > 1 || (stone == 1 && look_unit(hs) > 0.6)) { return; }
    float size = T_stone * (0.35 + 1.1 * pow(look_unit(hs >> 7), 3.0)) * (stone == 0 ? 1.0 : 0.6);
    vec3 way = normalize(vec3(look_unit(hs >> 3) - 0.5, 0.0, look_unit(hs >> 12) - 0.5) + 1e-3);
    vec3 spot = stone == 0 ? vec3(0.0) : way * (size + 0.22);
    spot.y -= dot(spot, ground) / ground.y;
    /* Five sides, each a quad, and a slanted top of three triangles. */
    int k = v % 6, fan = (v - 30) % 3;
    bool top = v >= 30 || k == 2 || k == 4 || k == 5;
    int ring = v < 30 ? v / 6 + (k == 1 || k == 3 || k == 5 ? 1 : 0) : fan == 0 ? 0 : (v - 30) / 3 + fan;
    uint hr = look_hashed(hs + uint(ring % 5) * 7u);
    float angle = (float(ring % 5) + 0.6 * look_unit(hr)) * 1.2566;
    vec2 round = vec2(cos(angle), sin(angle)) * size * (0.8 + 0.4 * look_unit(hr >> 5));
    float tall = size * (0.55 + 0.6 * look_unit(hs >> 11));
    vec2 tilt = (vec2(look_unit(hs >> 2), look_unit(hs >> 14)) - 0.5) * 0.9;
    vec3 q = top ? vec3(round.x * 0.68, tall + dot(tilt, round), round.y * 0.68) : vec3(round.x, -0.35 * size, round.y);
    v_rest = (foot - look_eye.xyz) * 0.5;
    v_seen = v_middle = v_rest + spot + q;
    v_ground = vec3(0.0);
    v_colour = mix(T_rock, T_rock_dark, look_unit(hs >> 6)) * (0.80 + 0.25 * look_unit(hs >> 10));
    gl_Position = view_proj * vec4(v_seen, 1.0);
    return;
  }
  if (ground.y < 0.80) { return; }
  int blade = gl_VertexID / BLADE_VERTICES, corner = BLADE[gl_VertexID % BLADE_VERTICES];
  uint h3 = look_hashed(h2 + uint(blade) * 13u + 7u), h4 = look_hashed(h3 + 1u);
  int blades = 4 + int(h2 >> 5 & 3u);
  if (blade >= blades) { return; }
  float turn = (float(blade) + 0.7 * look_unit(h3)) * 6.2832 / float(blades);
  vec3 out_way = vec3(cos(turn), 0.0, sin(turn)), across = vec3(-out_way.z, 0.0, out_way.x);
  float size = 0.65 + 0.7 * look_unit(h2 >> 11);
  float tall = T_tuft_tall * size * (0.65 + 0.6 * look_unit(h3 >> 8));
  float wide = T_tuft_wide * size * (0.8 + 0.5 * look_unit(h4));
  float lean = tall * (0.25 + 0.55 * look_unit(h4 >> 7));
  vec3 p = out_way * 0.04;
  if (corner == 1) { p += out_way * lean * 0.35 + across * wide + vec3(0.0, tall * 0.50, 0.0); }
  if (corner == 2) { p += out_way * lean * 0.35 - across * wide + vec3(0.0, tall * 0.50, 0.0); }
  if (corner == 3) { p += out_way * (lean * 0.35 - wide * 0.7) + vec3(0.0, tall * 0.56, 0.0); }
  if (corner == 4) { p += out_way * lean + vec3(0.0, tall, 0.0); }
  v_rest = (foot - look_eye.xyz) * 0.5;
  v_seen = v_middle = v_rest + p - vec3(0.0, 0.04, 0.0);
  v_ground = ground;
  /* Two tones to a blade: its lower half dark, its tip dry. */
  float dry = look_unit(look_hashed(h + 21u));
  vec3 tip = mix(T_tuft_tip, T_tuft_dry, dry > 0.55 ? 1.0 : 0.25);
  v_colour = (gl_VertexID % BLADE_VERTICES < 6 ? T_tuft_foot : tip) * (0.84 + 0.32 * look_unit(h3 >> 4));
  gl_Position = view_proj * vec4(v_seen, 1.0);
}
