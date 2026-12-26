#include "look.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "look_facets.h"
#include "platform.h"

#pragma GCC diagnostic ignored "-Woverlength-strings"

/* The ground map's side, in voxels: columns around the eye, by their place modulo it. */
#define LOOK_SIDE 512
constexpr int SIDE = LOOK_SIDE;
constexpr int MASK = SIDE - 1;
/* How far from the eye columns are kept, short of the side's half so that none lands on another's. */
constexpr int REACH = SIDE / 2 - 20;
constexpr int NOTHING = -100000;
/* How far a rise is eased over, in cells. */
constexpr int EASE = 4;

#define TEXT(x) #x
#define VALUE(x) TEXT(x)

/* A column of the map as the shaders read it: each corner's rise (8 bits, of a cell) and the ground's
   slope there (two signed bytes in 32nds), and whether something stands over it; then the top's height,
   the height the sun is hidden below, what the top is, and the lowest pane's height over 1024 below the
   world's middle, or 0; then the top's corners as `facets` moves them (look_facets.h); then the height the
   sun is hidden below for what is placed there, which the placed buildings and things do not shade. */
typedef struct Column {
    uint32_t corner[4];
    float top;
    float hidden;
    uint32_t what;
    uint32_t pane;
    uint32_t moved[4];
    float hidden_placed;
    uint32_t unused[3];
} Column;
static_assert(sizeof(Column) == 64, "a column is four uvec4");

enum { LEVEL_MASK = 3, NATURAL_BIT = 4, GRASS_BIT = 8 };

typedef struct FigureVertex {
    float position[3];
    float normal[3];
    float colour[4];
    float bones[4];
} FigureVertex;

/* A placed figure, as the figures' file holds it: `floor` is the absolute height in metres it stands at,
   or NO_FLOOR to stand on the drawn ground. */
typedef struct Figure {
    float first, count, pose;
    float x, z, yaw, lift, height;
    float floor;
} Figure;
constexpr float NO_FLOOR = -1000000;

/* A column in which a placed building or thing stands, and how high, in metres over what it stands on. */
typedef struct Cast {
    int figure, x, z;
    float high;
} Cast;
static_assert(sizeof(Figure) == 9 * sizeof(float), "a placed figure is nine floats in the file");

/* A piece of the dress of a building of blocks (client/look/dress.mjs), as the figures' file holds it: its vertices
   and the blocks it goes by. It is drawn while each of the first `needs` stands and, where it names more, one of
   those has gone: what is left of a longer piece. */
typedef struct DressPiece {
    float first, count, block, needs, fallen;
} DressPiece;
static_assert(sizeof(DressPiece) == 5 * sizeof(float), "a piece is five floats in the file");
/* A block the dress goes by, its world voxel. */
typedef struct DressBlock {
    float at[3];
} DressBlock;
enum { DRESS_CHUNKS = 64 };

/* The dress of the one house of blocks there is. */
typedef struct Dress {
    /* The place its vertices are from, in the world's metres. */
    float origin[3];
    FigureVertex *mesh;
    size_t vertices;
    DressPiece *pieces;
    size_t piece_count;
    DressBlock *blocks;
    /* Whether each block stands; one of a chunk not held does. */
    bool *stands;
    size_t block_count;
    /* The chunks they lie in, and the version of each last looked at, 0 for none. */
    int32_t chunks[DRESS_CHUNKS][3];
    uint32_t versions[DRESS_CHUNKS];
    int chunk_count;
    /* The vertices of the pieces to draw, made anew whenever one goes or comes back. */
    FigureVertex *shown;
    size_t shown_count;
    sg_buffer buffer;
    bool stale;
} Dress;

typedef struct Draw {
    float view_proj[16];
    float place[4];
    float pose[4];
} Draw;

typedef struct Surroundings {
    float fog[4];
    float curve[4];
} Surroundings;

typedef struct SkyView {
    float right[4];
    float up[4];
    float forward[4];
} SkyView;

static const char *const NAMES[LOOK_PARTS] = {
    [LOOK_RAMPS] = "ramps",   [LOOK_SUN] = "sun",     [LOOK_TEXTURE] = "texture", [LOOK_SHADOW] = "shadow",
    [LOOK_HAZE] = "haze",     [LOOK_SKY] = "sky",     [LOOK_BLOOM] = "bloom",     [LOOK_TONE] = "tone",
    [LOOK_GRASS] = "grass",   [LOOK_ACTOR] = "actor", [LOOK_WARM] = "warm",       [LOOK_COARSE_LIT] = "coarse-lit",
    [LOOK_COARSE_EASED] = "coarse-eased", [LOOK_TREES] = "trees",   [LOOK_MUTED] = "muted",
    [LOOK_FACETS] = "facets", [LOOK_TUFTS] = "tufts", [LOOK_WARM_WORN] = "warm-worn", [LOOK_COLD_BLEAK] = "cold-bleak",
    [LOOK_TORCH_FACING] = "torch-facing", [LOOK_MSAA] = "msaa", [LOOK_SMOOTH_EDGES] = "smooth-edges",
    [LOOK_ONE_SIDED] = "one-sided", [LOOK_BARE_PIXELS] = "bare-pixels",
    [LOOK_SKIP_DARK] = "skip-dark", [LOOK_SKIP_REST] = "skip-rest",
};

static struct {
    bool read;
    bool on;
    bool parts[LOOK_PARTS];
    /* The one viewpoint the camera stands at, or empty. */
    char stands_at[32];
    LookUniforms uniforms;
    LookTuneValues tune;
    /* The map: what the columns are, and as uploaded. */
    uint8_t kinds[MORK_BLOCK_KINDS];
    /* What each kind is to the facets, and whether it is a pane. */
    uint8_t made[MORK_BLOCK_KINDS];
    bool panes[MORK_BLOCK_KINDS];
    /* The kind whose faces of every voxel are left undrawn, or 0. */
    int unseen_kind;
    int *tops;
    int *tops_before;
    /* What a column casts its shadow from: its top, or where that hangs out over the ground, what lies under it. */
    int *casting;
    uint8_t *whats;
    float *hidden;
    Column *columns;
    int32_t eye_chunk[3];
    bool built;
    /* The faceted ground: whether the pages have changed since it was built, and when it was. */
    bool stale;
    uint64_t facets_ms;
    /* Whether this frame is a shot, which waits for no rest. */
    bool due;
    /* Whether the view is all there, since when, and when the ground was first asked for. */
    bool whole;
    uint64_t whole_ms;
    /* The chunks held and meshed, and since when and for how many frames no more have come. */
    uint32_t held;
    uint32_t held_frames;
    uint64_t held_ms;
    uint64_t began_ms;
    uint64_t changed_ms;
    uint32_t *moved;
    size_t moved_bytes;
    sg_buffer moved_buffer;
    sg_buffer moved_staging;
    sg_view moved_view;
    FacetRuns runs;
    /* The pages with each chunk's quads in the order they are drawn in, and whether they were built this frame. */
    uint32_t *pages;
    bool pages_new;
    /* The squares a clump may stand in, round the eye's, and those of them the frame draws. */
    float (*clumps)[2];
    int clump_count;
    int clumps_at[2];
    bool clumps_stale;
    sg_buffer clump_buffer;
    int clumps_drawn;
    sg_buffer ground;
    sg_buffer ground_staging;
    sg_view ground_view;
    sg_image surface;
    sg_view surface_view;
    sg_sampler surface_sampler;
    sg_sampler linear;
    sg_sampler nearest;
    sg_pipeline sky;
    sg_pipeline grass;
    sg_pipeline figures;
    sg_buffer figure_vertices;
    sg_image poses;
    sg_view poses_view;
    Figure *placed;
    int placed_count;
    Cast *casts;
    int cast_count;
    /* The middle of the first figure's flame, from its feet and before its yaw, in metres; height 0 for none. */
    float flame[3];
    /* The lab's choice of figures (its shots' `only`). */
    int only[3];
    /* The tour's choice (look_show_figures): the figures left undrawn, their light put out, and whether they
       are still to be stood. */
    bool figures_hidden;
    bool torch_out;
    bool restand;
    LookDrawn drawn;
    Dress dress;
    /* The height each placed figure stands at on the faceted ground, in metres, or NO_FLOOR. */
    float *stands;
    /* The field's ground, with MORK_LOOK_FIELD: what the core lent, by which options, and whether it is new. */
    MorkLookGround field;
    char field_options[256];
    bool field_new;
    float *heights;
    sg_buffer field_corners;
    sg_pipeline field_pipeline;
    /* The post passes. */
    sg_image shown;
    sg_view shown_attachment;
    sg_image glow[2];
    sg_view glow_attachment[2];
    sg_view glow_texture[2];
    sg_pipeline bright;
    sg_pipeline blur;
    sg_pipeline compose;
    sg_pipeline window;
    /* `smooth-edges`: its picture, which takes the place of all before it. */
} look;

#define LOOK_COMMON(binding)                                                                                           \
    "uniform vec4 look_parts[2];\n"                                                                                    \
    "uniform vec4 look_sun;\n"                                                                                         \
    "uniform vec4 look_eye;\n"                                                                                         \
    "uniform vec4 look_bodies[" VALUE(LOOK_BODIES) "];\n"                                                              \
    "uniform vec4 look_torch;\n"                                                                                       \
    "uniform vec4 look_more;\n"                                                                                        \
    /* Named apart in each stage, as its binding is. */                                                               \
    "#define look_columns look_columns_" VALUE(binding) "\n"                                                           \
    "layout(std430, binding = " VALUE(binding) ") readonly buffer Ground" VALUE(binding) " { uvec4 look_columns[]; };\n" \
    "int look_at(ivec2 c) { return ((c.y & 511) * 512 + (c.x & 511)) * 4; }\n"                                         \
    "float look_rise(uint corner) { return float(corner & 255u) / 255.0; }\n"                                          \
    "vec2 look_slope(uint corner) {\n"                                                                                 \
    "  return vec2(float(int(corner << 16) >> 24), float(int(corner << 8) >> 24)) / 32.0;\n"                           \
    "}\n"                                                                                                              \
    "vec3 look_normal(vec2 slope) { return normalize(vec3(-slope.x, 1.0, -slope.y)); }\n"

static const char *const LOOK_VS_GLSL = LOOK_COMMON(LOOK_GROUND_VS);

static const char *const LOOK_FS_GLSL = LOOK_COMMON(LOOK_GROUND_FS)
    "uniform sampler2DArray look_surface;\n"
    /* A meadow's: straw where the broad noise is low, a dull green where it is high. */
    "#define LOOK_GRASS_COLOUR mix(vec3(0.275, 0.215, 0.066), vec3(0.124, 0.138, 0.044), smoothstep(0.30, 0.66, broad))\n"
    /* How much of the sun reaches the point `seen` of a face looking along `n`. */
    "float look_sunlit(vec3 seen, vec3 n) {\n"
    "  if (look_parts[0].w == 0.0) { return 1.0; }\n"
    "  vec3 p = seen * 2.0 + look_eye.xyz + n * 0.6;\n"
    "  vec2 q = p.xz - 0.5;\n"
    "  ivec2 b = ivec2(floor(q));\n"
    "  vec2 f = q - vec2(b);\n"
    "  float h00 = uintBitsToFloat(look_columns[look_at(b) + 1].y);\n"
    "  float h10 = uintBitsToFloat(look_columns[look_at(b + ivec2(1, 0)) + 1].y);\n"
    "  float h01 = uintBitsToFloat(look_columns[look_at(b + ivec2(0, 1)) + 1].y);\n"
    "  float h11 = uintBitsToFloat(look_columns[look_at(b + ivec2(1, 1)) + 1].y);\n"
    "  float hidden = mix(mix(h00, h10, f.x), mix(h01, h11, f.x), f.y);\n"
    "  float lit = smoothstep(-0.3, 0.9, p.y - hidden);\n"
    "  for (int i = 0; i < " VALUE(LOOK_BODIES) "; i++) {\n"
    "    vec4 body = look_bodies[i];\n"
    "    if (body.w <= 0.0) { break; }\n"
    "    vec3 squash = vec3(1.0, 0.66 / body.w, 1.0);\n"
    "    vec3 o = (seen - body.xyz - vec3(0.0, 0.5 * body.w, 0.0)) * squash;\n"
    "    vec3 d = normalize(look_sun.xyz * squash);\n"
    "    float along = dot(o, d);\n"
    "    float off = sqrt(max(dot(o, o) - along * along, 0.0));\n"
    "    lit *= along < 0.0 ? smoothstep(0.17, 0.36, off) : 1.0;\n"
    "  }\n"
    "  return lit;\n"
    "}\n"
    /* The share of the light a face looking along `n` gives back: by day a warm sun over a cool sky, by
       night the moon's own, and never less than the darkest of content's face shares. */
    "vec3 look_shade(vec3 n, float flat_share, float sunlit, float open_sky) {\n"
    "  if (look_parts[0].y == 0.0) {\n"
    "    return vec3(flat_share) * mix(1.0, mix(0.62, 1.0, sunlit), open_sky * look_sun.w);\n"
    "  }\n"
    "  float to_sun = max(dot(n, look_sun.xyz), 0.0) * sunlit;\n"
    "  float up = 0.5 + 0.5 * n.y;\n"
    "  vec3 day = mix(vec3(0.52, 0.50, 0.50), vec3(0.56, 0.62, 0.72), up) + vec3(1.02, 0.82, 0.54) * to_sun;\n"
    "  vec3 night = vec3(mix(0.55, 0.78, up)) + 0.5 * to_sun;\n"
    "  return mix(vec3(flat_share), mix(night, day, look_sun.w), open_sky);\n"
    "}\n"
    /* Smooth, though the surface is sampled by the point. */
    "float look_noise(vec2 p) {\n"
    "  vec2 q = p * 64.0 - 0.5, f = fract(q);\n"
    "  vec4 g = textureGather(look_surface, vec3((floor(q) + 1.0) / 64.0, 6.0));\n"
    "  return mix(mix(g.w, g.z, f.x), mix(g.x, g.y, f.x), f.y);\n"
    "}\n"
    /* The sky's colour, encoded, along `dir`. */
    "vec3 look_sky(vec3 dir) {\n"
    "  if (look_parts[1].y == 0.0) { return sky.rgb; }\n"
    "  float up = clamp(dir.y, 0.0, 1.0);\n"
    "  float to_sun = max(dot(dir, look_sun.xyz), 0.0);\n"
    "  vec3 day = mix(vec3(0.80, 0.83, 0.80), vec3(0.36, 0.53, 0.74), pow(up, 0.6));\n"
    "  day += vec3(0.32, 0.20, 0.04) * pow(to_sun, 5.0) * (1.0 - 0.5 * up);\n"
    "  vec3 night = mix(vec3(0.085, 0.115, 0.165), vec3(0.03, 0.042, 0.075), pow(up, 0.5));\n"
    "  night += vec3(0.05, 0.065, 0.09) * pow(to_sun, 12.0);\n"
    "  return mix(night, day, look_sun.w);\n"
    "}\n"
    /* SKY_GLSL's `fade` with a haze that starts near and takes the sky's colour along the look. */
    "vec3 look_fade(vec4 curve, vec4 fog, vec3 drawn, float level, float sky_light_level, vec3 seen) {\n"
    "  float metres = length(seen);\n"
    "  if (look_parts[1].x == 0.0) { return fade(curve, fog, drawn, level, sky_light_level, metres); }\n"
    "  float fogged = clamp((metres - fog.x) / (fog.y - fog.x), 0.0, 1.0);\n"
    "  float skyward = clamp(1.0 - (1.0 - fogged) / fog.z, 0.0, 1.0) * min(sky_light_level, 1.0);\n"
    "  float hazed = 1.0 - (1.0 - fogged) * exp(-pow(max(metres - 8.0, 0.0) / 92.0, 1.25));\n"
    "  vec3 dir = seen / metres;\n"
    "  dir.y = max(dir.y, 0.0);\n"
    "  vec3 haze = look_sky(normalize(dir)) * mix(pow(brightness(curve, sky_light_level), 1.0 / GAMMA), 1.0, skyward);\n"
    "  return level > 0.0 ? mix(drawn, haze, hazed) : vec3(0.0);\n"
    "}\n"
    /* The surface's mean, its coarsest level: what stands for it without the texture. */
    "vec3 look_mean(float layer) { return textureLod(look_surface, vec3(0.5, 0.5, layer), 16.0).rgb; }\n"
    /* The colours' slow drift over the ground at `xz`, in voxels. */
    "float look_broad(vec2 xz) {\n"
    "  if (look_parts[0].z < 0.0) { return look_mean(6.0).r; }\n"
    "  return look_noise(xz / 128.0) * 0.65 + look_noise(xz.yx / 32.0 + 0.37) * 0.35;\n"
    "}\n"
    "vec3 look_sample(vec3 p, uint axis, float layer) {\n"
    "  if (look_parts[0].z < 0.0) { return look_mean(layer) * 2.0; }\n"
    "  vec2 uv = axis == 1u ? p.xz : axis == 0u ? vec2(p.z, -p.y) : vec2(p.x, -p.y);\n"
    "  return texture(look_surface, vec3(uv * 0.25, layer)).rgb * 2.0;\n"
    "}\n"
    /* What a surface of linear colour `c` under the open sky and the study's torch is drawn as, encoded. */
    "vec3 look_lit(vec4 curve, vec3 c, vec3 shade, vec3 n, vec3 seen) {\n"
    "  vec3 lit = pow(c * shade * brightness(curve, sky_lit(15.0)), vec3(1.0 / GAMMA)) * sky_light.rgb;\n"
    "  if (look_torch.w > 0.0) {\n"
    "    vec3 to = look_torch.xyz - seen;\n"
    "    float level = max(look_torch.w - 2.3 * length(to), 0.0);\n"
    "    float share = 0.55 + 0.45 * max(dot(n, normalize(to)), 0.0);\n"
    "    lit = max(lit, pow(c * share * brightness(curve, level), vec3(1.0 / GAMMA)) * vec3(1.0, 0.74, 0.42));\n"
    "  }\n"
    "  return lit;\n"
    "}\n"
    /* The colour, linear, of a surface of `base` and texture `layer` at `p`, in voxels: grass gives way
       to earth where the ground is steep and on the walls of its blocks. */
    "vec3 look_albedo(vec3 base, float layer, vec3 p, uint axis, vec3 n, bool wall) {\n"
    "  if (look_parts[0].z == 0.0) { return base; }\n"
    "  float broad = look_broad(p.xz);\n"
    /* Brick, muted: content's is a flat colour that had to be told apart by its hue alone. */
    "  if (layer > 3.5 && layer < 4.5) { base = mix(base, vec3(0.20, 0.105, 0.075), 0.75); }\n"
    "  if (layer > 1.5) {\n"
    "    return base * look_sample(p, axis, layer) * (0.80 + 0.36 * broad);\n"
    "  }\n"
    "  vec3 earth = mix(vec3(0.150, 0.098, 0.056), vec3(0.165, 0.130, 0.092), broad) * look_sample(p, axis, 1.0);\n"
    "  if (layer > 0.5) { return earth; }\n"
    "  vec3 grass = LOOK_GRASS_COLOUR * look_sample(p, axis, 0.0);\n"
    /* The turf hangs over the top of a wall of earth by a ragged edge. */
    "  float ragged = look_parts[0].z < 0.0 ? 0.0 : (look_noise(vec2(p.x + p.z, 0.5) / 8.0) - 0.5) * 0.5;\n"
    "  float hang = wall ? 1.0 - smoothstep(0.16, 0.20, 1.0 - fract(p.y - 0.001) + ragged) : 1.0;\n"
    "  float steep = wall ? 1.0 - hang : smoothstep(0.76, 0.58, n.y + (broad - 0.5) * 0.30);\n"
    "  return mix(grass, earth, steep);\n"
    "}\n";

static const char *const SCREEN_VS = "#version 430\n"
                                     "out vec2 v_uv;\n"
                                     "void main() {\n"
                                     "  v_uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);\n"
                                     "  gl_Position = vec4(v_uv * 2.0 - 1.0, 1.0, 1.0);\n"
                                     "}\n";

static const char *const SKY_FS = "uniform vec4 right;\n"
                                  "uniform vec4 up;\n"
                                  "uniform vec4 forward;\n"
                                  "in vec2 v_uv;\n"
                                  "out vec4 frag;\n"
                                  "void main() {\n"
                                  "  vec2 s = v_uv * 2.0 - 1.0;\n"
                                  "  vec3 dir = normalize(forward.xyz + right.xyz * s.x + up.xyz * s.y);\n"
                                  "  vec3 c = look_sky(dir);\n"
                                  "  float to_sun = dot(dir, look_sun.xyz);\n"
                                  "  vec2 star = dir.xz / (abs(dir.y) + 0.35) * 90.0;\n"
                                  "  float twinkle = fract(sin(dot(floor(star), vec2(127.1, 311.7))) * 43758.5);\n"
                                  "  float dot_of = smoothstep(0.35, 0.10, length(fract(star) - 0.5));\n"
                                  "  c += vec3(0.55, 0.62, 0.75) * step(0.988, twinkle) * dot_of * smoothstep(0.02, 0.25, dir.y) * (1.0 - look_sun.w);\n"
                                  "  if (dir.y > 0.0) {\n"
                                  "    vec2 q = dir.xz / (dir.y + 0.12);\n"
                                  "    float n = look_noise(q * vec2(0.10, 0.17)) * 0.62 + look_noise(q.yx * 0.31 + 0.21) * 0.38;\n"
                                  "    float cloud = smoothstep(0.50, 0.72, n) * smoothstep(0.02, 0.22, dir.y);\n"
                                  "    vec3 day = mix(vec3(0.74, 0.77, 0.80), vec3(1.0, 0.95, 0.85), 0.5 + 0.5 * to_sun);\n"
                                  "    c = mix(c, mix(vec3(0.075, 0.09, 0.12), day, look_sun.w), cloud * 0.62);\n"
                                  "    c += vec3(1.0, 0.9, 0.7) * smoothstep(0.9990, 0.9996, to_sun) * mix(0.25, 1.0, look_sun.w);\n"
                                  "  }\n"
                                  "  frag = vec4(c, 1.0);\n"
                                  "}\n";

/* Tufts of three blades on the grass around the eye: no texture and nothing cut out, so no fragment is
   discarded. */
#define GRASS_CELLS 88
#define GRASS_TUFTS 5
constexpr int GRASS_VERTICES = 9;
static const char *const GRASS_VS =
    "uniform mat4 view_proj;\n"
    "uniform vec4 place;\n"
    "uniform vec4 pose;\n"
    "SPAN out vec3 v_seen;\n"
    "SPAN out vec3 v_normal;\n"
    "SPAN out vec2 v_blade;\n"
    "uint hashed(uint x) { x ^= x >> 16; x *= 0x7feb352du; x ^= x >> 15; x *= 0x846ca68bu; return x ^ (x >> 16); }\n"
    "float unit(uint h) { return float(h & 65535u) / 65535.0; }\n"
    "float patchy(vec2 p) {\n"
    "  ivec2 b = ivec2(floor(p)); vec2 f = fract(p); f = f * f * (3.0 - 2.0 * f);\n"
    "  float v[4];\n"
    "  for (int i = 0; i < 4; i++) { ivec2 c = b + ivec2(i & 1, i >> 1) & 63; v[i] = unit(hashed(uint(c.x + 64 * c.y) + 77u)); }\n"
    "  return mix(mix(v[0], v[1], f.x), mix(v[2], v[3], f.x), f.y);\n"
    "}\n"
    "void main() {\n"
    "  gl_Position = vec4(0.0, 0.0, 0.0, 1.0);\n"
    "  v_seen = vec3(0.0); v_normal = vec3(0.0, 1.0, 0.0); v_blade = vec2(0.0);\n"
    "  int tuft = gl_InstanceID % " VALUE(GRASS_TUFTS) ";\n"
    "  int at = gl_InstanceID / " VALUE(GRASS_TUFTS) ";\n"
    "  ivec2 cell = ivec2(floor(look_eye.xz)) - " VALUE(GRASS_CELLS) " / 2 + ivec2(at % " VALUE(GRASS_CELLS) ", at / " VALUE(GRASS_CELLS) ");\n"
    "  int column = look_at(cell);\n"
    "  uvec4 corners = look_columns[column];\n"
    "  uvec4 rest = look_columns[column + 1];\n"
    "  if ((rest.z & 8u) == 0u || (rest.z & 3u) != 0u) { return; }\n"
    "  uint h = hashed(uint(cell.x & 511) + 512u * uint(cell.y & 511) + 262144u * uint(tuft));\n"
    "  vec2 in_cell = vec2(unit(h), unit(h >> 11));\n"
    "  vec2 at_xz = vec2(cell) + in_cell;\n"
    "  uint h2 = hashed(h + 1u);\n"
    "  float away = length(at_xz - look_eye.xz) / (0.5 * float(" VALUE(GRASS_CELLS) "));\n"
    "  float thick = patchy(at_xz / 7.0) * 0.75 + patchy(at_xz / 2.5) * 0.35;\n"
    "  if (thick < 0.28 + 0.6 * unit(h2) || unit(h2 >> 9) < away * away) { return; }\n"
    /* Corners 0 to 3 lie at (z, x) 00, 10, 11, 01. */
    "  float rise = mix(mix(look_rise(corners.x), look_rise(corners.w), in_cell.x), mix(look_rise(corners.y), look_rise(corners.z), in_cell.x), in_cell.y);\n"
    "  vec2 slope = mix(mix(look_slope(corners.x), look_slope(corners.w), in_cell.x), mix(look_slope(corners.y), look_slope(corners.z), in_cell.x), in_cell.y);\n"
    "  v_normal = look_normal(slope);\n"
    "  if (v_normal.y < 0.74) { return; }\n"
    "  vec3 foot = (vec3(at_xz.x, uintBitsToFloat(rest.x) + (look_parts[0].x > 0.0 ? rise : 0.0), at_xz.y) - look_eye.xyz) * 0.5;\n"
    "  int blade = gl_VertexID / 3, corner = gl_VertexID % 3;\n"
    "  uint h3 = hashed(h2 + uint(blade));\n"
    "  float turn = unit(h3) * 6.2832;\n"
    "  vec3 across = vec3(cos(turn), 0.0, sin(turn));\n"
    "  vec3 lean = vec3(-across.z, 0.0, across.x) * (0.05 + 0.16 * unit(h3 >> 7)) + across * (unit(h3 >> 12) - 0.5) * 0.16;\n"
    "  float tall = (0.16 + 0.30 * thick * (0.6 + 0.6 * unit(h3 >> 3))) * smoothstep(1.0, 0.7, away);\n"
    "  vec3 spread = vec3(unit(h3 >> 5) - 0.5, 0.0, unit(h3 >> 10) - 0.5) * 0.16;\n"
    "  v_seen = foot + spread - vec3(0.0, 0.03, 0.0);\n"
    "  v_seen += corner == 0 ? across * -0.022 : corner == 1 ? across * 0.022 : lean + vec3(0.0, tall, 0.0);\n"
    "  v_blade = vec2(corner == 2 ? 1.0 : 0.0, unit(h3 >> 2));\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n";

static const char *const GRASS_FS = "uniform vec4 fog;\n"
                                    "uniform vec4 curve;\n"
                                    "SPAN in vec3 v_seen;\n"
                                    "SPAN in vec3 v_normal;\n"
                                    "SPAN in vec2 v_blade;\n"
                                    "out vec4 frag;\n"
                                    "void main() {\n"
                                    "  vec3 p = v_seen * 2.0 + look_eye.xyz;\n"
                                    "  float broad = look_broad(p.xz);\n"
                                    "  vec3 c = LOOK_GRASS_COLOUR;\n"
                                    "  c *= mix(0.62, 1.42, v_blade.x) * mix(0.80, 1.18, v_blade.y);\n"
                                    "  c += vec3(0.05, 0.035, 0.0) * v_blade.x * v_blade.y;\n"
                                    "  vec3 shade = look_shade(normalize(v_normal), 1.0, look_sunlit(v_seen, vec3(0.0, 0.5, 0.0)), 1.0);\n"
                                    "  float level = sky_lit(15.0);\n"
                                    "  vec3 lit = look_lit(curve, c, shade, normalize(v_normal), v_seen);\n"
                                    "  frag = vec4(look_fade(curve, fog, lit, level, 15.0, v_seen), 1.0);\n"
                                    "}\n";

/* A figure of the study: two bones a vertex, its texture laid by its place in the rest pose. */
static const char *const FIGURE_VS =
    "uniform mat4 view_proj;\n"
    "uniform vec4 place;\n"
    "uniform vec4 pose;\n"
    "uniform sampler2D poses;\n"
    "layout(location = 0) in vec3 position;\n"
    "layout(location = 1) in vec3 normal;\n"
    "layout(location = 2) in vec4 colour;\n"
    "layout(location = 3) in vec4 bones;\n"
    "SPAN out vec3 v_seen;\n"
    "SPAN out vec3 v_normal;\n"
    "SPAN out vec4 v_colour;\n"
    "out vec3 v_middle;\n"
    "SPAN out vec3 v_rest;\n"
    "flat out float v_sky;\n"
    "vec4 row(float bone, int k) { return texelFetch(poses, ivec2(int(bone) * 3 + k, int(pose.x)), 0); }\n"
    "void main() {\n"
    "  vec4 r[3];\n"
    "  for (int k = 0; k < 3; k++) { r[k] = mix(row(bones.y, k), row(bones.x, k), bones.z); }\n"
    "  vec4 p = vec4(position, 1.0);\n"
    "  vec3 body = vec3(dot(r[0], p), dot(r[1], p), dot(r[2], p));\n"
    "  vec3 n = vec3(dot(r[0].xyz, normal), dot(r[1].xyz, normal), dot(r[2].xyz, normal));\n"
    "  float c = cos(place.w), s = sin(place.w);\n"
    "  mat3 yaw = mat3(c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c);\n"
    "  v_seen = yaw * body + place.xyz;\n"
    "  v_middle = v_seen;\n"
    "  v_normal = yaw * n;\n"
    "  v_colour = colour;\n"
    "  v_rest = position;\n"
    "  v_sky = pose.y;\n"
    "  gl_Position = view_proj * vec4(v_seen, 1.0);\n"
    "}\n";

static const char *const FIGURE_FS =
    "uniform vec4 fog;\n"
    "uniform vec4 curve;\n"
    "SPAN in vec3 v_seen;\n"
    "SPAN in vec3 v_normal;\n"
    "SPAN in vec4 v_colour;\n"
    "SPAN in vec3 v_rest;\n"
    "out vec4 frag;\n"
    "void main() {\n"
    "  vec3 n = normalize(v_normal);\n"
    "  vec3 c = v_colour.rgb;\n"
    "  if (look_parts[0].z > 0.0 && v_colour.a > 0.0) {\n"
    "    vec3 facing = abs(cross(dFdx(v_rest), dFdy(v_rest)));\n"
    "    vec2 uv = facing.x > max(facing.y, facing.z) ? v_rest.zy : facing.y > facing.z ? v_rest.xz : v_rest.xy;\n"
    "    c *= texture(look_surface, vec3(uv * 1.1, v_colour.a)).rgb * 2.0;\n"
    "  }\n"
    /* The height map's shadow is taken at the figure's own column's edge toward the sun. */
    "  float sunlit = 1.0;\n"
    "  if (look_parts[0].w > 0.0) {\n"
    "    vec3 q = v_seen * 2.0 + look_eye.xyz + vec3(0.0, 0.5, 0.0);\n"
    "    float hidden = uintBitsToFloat(look_columns[look_at(ivec2(floor(q.xz))) + 3].x);\n"
    "    sunlit = smoothstep(-0.3, 0.9, q.y - hidden);\n"
    "  }\n"
    /* Lit as a block's face is: by content's share for each side (light.faces), an incline by the squares of its
       normal, as the game lights its faceted ground. */
    "  vec3 side = vec3(0.8, n.y > 0.0 ? 1.0 : 0.5, 0.65);\n"
    "  vec3 shade = look_shade(n, dot(n * n, side), sunlit, 1.0);\n"
    "  float level = sky_lit(15.0);\n"
    "  vec3 lit = v_colour.a < 0.0 ? pow(v_colour.rgb, vec3(1.0 / GAMMA)) : look_lit(curve, c, shade, n, v_seen);\n"
    "  frag = vec4(look_fade(curve, fog, lit, level, 15.0, v_seen), 1.0);\n"
    "}\n";

static const char *const BRIGHT_FS = "#version 430\n"
                                     "uniform sampler2D from;\n"
                                     "in vec2 v_uv;\n"
                                     "out vec4 frag;\n"
                                     "void main() {\n"
                                     "  vec2 t = 1.0 / vec2(textureSize(from, 0));\n"
                                     "  vec3 c = vec3(0.0);\n"
                                     "  for (int i = 0; i < 16; i++) {\n"
                                     "    c += pow(texture(from, v_uv + t * (vec2(i & 3, i >> 2) * 2.0 - 3.0)).rgb, vec3(2.2)) * 0.0625;\n"
                                     "  }\n"
                                     "  float bright = max(c.r, max(c.g, c.b));\n"
                                     "  frag = vec4(c * smoothstep(0.30, 0.85, bright), 1.0);\n"
                                     "}\n";

static const char *const BLUR_FS = "#version 430\n"
                                   "uniform sampler2D from;\n"
                                   "uniform vec4 step_by;\n"
                                   "in vec2 v_uv;\n"
                                   "out vec4 frag;\n"
                                   "void main() {\n"
                                   "  vec3 c = texture(from, v_uv).rgb * 0.0966;\n"
                                   /* Each tap lies between two texels, so that none is stepped over. */
                                   "  const float w[6] = float[6](0.1798, 0.1349, 0.0804, 0.0381, 0.0143, 0.0043);\n"
                                   "  const float far[6] = float[6](1.478, 3.449, 5.420, 7.392, 9.365, 11.338);\n"
                                   "  for (int i = 0; i < 6; i++) {\n"
                                   "    vec2 o = step_by.xy * far[i];\n"
                                   "    c += (texture(from, v_uv + o).rgb + texture(from, v_uv - o).rgb) * w[i];\n"
                                   "  }\n"
                                   "  frag = vec4(c, 1.0);\n"
                                   "}\n";

/* The tone never takes a dark place darker: it fades in above the dark. */
static const char *const COMPOSE_FS = "#version 430\n"
                                      "uniform sampler2D from;\n"
                                      "uniform sampler2D glow;\n"
                                      "uniform vec4 step_by;\n"
                                      "in vec2 v_uv;\n"
                                      "out vec4 frag;\n"
                                      "void main() {\n"
                                      "  vec3 e = texture(from, v_uv).rgb;\n"
                                      "  if (step_by.x > 0.0) {\n"
                                      "    e = pow(pow(e, vec3(2.2)) + texture(glow, v_uv).rgb * 0.42, vec3(1.0 / 2.2));\n"
                                      "  }\n"
                                      "  if (step_by.y > 0.0) {\n"
                                      "    float l = dot(e, vec3(0.30, 0.59, 0.11));\n"
                                      "    vec3 s = mix(vec3(l), e, 1.06);\n"
                                      "    vec3 curved = s * s * (3.0 - 2.0 * s);\n"
                                      "    s = mix(s, curved, 0.34) * vec3(1.035, 1.0, 0.945);\n"
                                      "    e = mix(e, s, smoothstep(0.16, 0.42, l));\n"
                                      "  }\n"
                                      "  frag = vec4(e, 1.0);\n"
                                      "}\n";

enum { SOURCE_BYTES = 65536 };

/* The GLSL of the parts under `facets` (client/look), or as MORK_LOOK_GLSL's folder holds it now. A
   compiler without #embed, which only checks this file, leaves the texts empty. */
enum { COMMON_GLSL, AIR_FRAG, SURFACE_FRAG, FACETS_VERT, SKY_FRAG, CLUMPS_VERT, CLUMPS_FRAG, FIGURE_FRAG, COMPOSE_FRAG, EDGES_FRAG,
       FIELD_VERT, FIELD_FRAG, GLSL_FILES };

static const char *look_glsl(int which)
{
    static const char COMMON_TEXT[] = {
#ifdef __has_embed
#embed "../look/common.glsl"
        ,
#endif
        0 };
    static const char AIR_TEXT[] = {
#ifdef __has_embed
#embed "../look/air.frag.glsl"
        ,
#endif
        0 };
    static const char SURFACE_TEXT[] = {
#ifdef __has_embed
#embed "../look/surface.frag.glsl"
        ,
#endif
        0 };
    static const char FACETS_TEXT[] = {
#ifdef __has_embed
#embed "../look/facets.vert.glsl"
        ,
#endif
        0 };
    static const char SKY_TEXT_[] = {
#ifdef __has_embed
#embed "../look/sky.frag.glsl"
        ,
#endif
        0 };
    static const char CLUMPS_VS_TEXT[] = {
#ifdef __has_embed
#embed "../look/clumps.vert.glsl"
        ,
#endif
        0 };
    static const char CLUMPS_FS_TEXT[] = {
#ifdef __has_embed
#embed "../look/clumps.frag.glsl"
        ,
#endif
        0 };
    static const char FIGURE_TEXT[] = {
#ifdef __has_embed
#embed "../look/figure.frag.glsl"
        ,
#endif
        0 };
    static const char COMPOSE_TEXT[] = {
#ifdef __has_embed
#embed "../look/compose.frag.glsl"
        ,
#endif
        0 };
    static const char EDGES_TEXT[] = {
#ifdef __has_embed
#embed "../look/edges.frag.glsl"
        ,
#endif
        0 };
    static const char FIELD_VS_TEXT[] = {
#ifdef __has_embed
#embed "../look/field.vert.glsl"
        ,
#endif
        0 };
    static const char FIELD_FS_TEXT[] = {
#ifdef __has_embed
#embed "../look/field.frag.glsl"
        ,
#endif
        0 };
    static const struct {
        const char *name, *text;
    } FILES[GLSL_FILES] = {
        [COMMON_GLSL] = { "common.glsl", COMMON_TEXT },       [AIR_FRAG] = { "air.frag.glsl", AIR_TEXT },
        [SURFACE_FRAG] = { "surface.frag.glsl", SURFACE_TEXT }, [FACETS_VERT] = { "facets.vert.glsl", FACETS_TEXT },
        [SKY_FRAG] = { "sky.frag.glsl", SKY_TEXT_ },          [CLUMPS_VERT] = { "clumps.vert.glsl", CLUMPS_VS_TEXT },
        [CLUMPS_FRAG] = { "clumps.frag.glsl", CLUMPS_FS_TEXT }, [FIGURE_FRAG] = { "figure.frag.glsl", FIGURE_TEXT },
        [COMPOSE_FRAG] = { "compose.frag.glsl", COMPOSE_TEXT }, [EDGES_FRAG] = { "edges.frag.glsl", EDGES_TEXT },
        [FIELD_VERT] = { "field.vert.glsl", FIELD_VS_TEXT },  [FIELD_FRAG] = { "field.frag.glsl", FIELD_FS_TEXT },
    };
    const char *dir = getenv("MORK_LOOK_GLSL");
    if (dir == nullptr) {
        return FILES[which].text;
    }
    static char read[GLSL_FILES][32768];
    char path[1024];
    snprintf(path, sizeof path, "%s/%s", dir, FILES[which].name);
    FILE *file = fopen(path, "rb");
    size_t bytes = file == nullptr ? 0 : fread(read[which], 1, sizeof read[which] - 1, file);
    if (file != nullptr) {
        fclose(file);
    }
    read[which][bytes] = '\0';
    if (bytes == 0) {
        fprintf(stderr, "look: cannot read %s\n", path);
    }
    return read[which];
}

static void take_parts(const char *name)
{
    static const char AT[] = "at:";
    memset(look.parts, 0, sizeof look.parts);
    look.on = false;
    look.stands_at[0] = '\0';
    while (name != nullptr && *name != '\0') {
        size_t length = strcspn(name, ",");
        bool known = strncmp(name, AT, sizeof AT - 1) == 0;
        if (known) {
            snprintf(look.stands_at, sizeof look.stands_at, "%.*s", (int)(length - (sizeof AT - 1)),
                     name + sizeof AT - 1);
        }
        for (int part = 0; part < LOOK_PARTS; part++) {
            if (strlen(NAMES[part]) == length && memcmp(name, NAMES[part], length) == 0) {
                look.parts[part] = known = true;
                look.on = look.on || part < LOOK_BARE_PIXELS;
            }
        }
        if (!known) {
            fprintf(stderr, "look: no part is named %.*s\n", (int)length, name);
        }
        name += length;
        name += *name == ',';
    }
}

bool look_on(void)
{
    if (!look.read) {
        look.read = true;
        take_parts(getenv("MORK_LOOK"));
        look_tune_take(look.tune, look.parts[LOOK_COLD_BLEAK], getenv("MORK_LOOK_TUNE"));
    }
    return look.on;
}

bool look_has(LookPart part)
{
    return (look_on() || part >= LOOK_BARE_PIXELS) && look.parts[part];
}

int look_samples(void)
{
    static int samples;
    if (samples == 0) {
        samples = look_has(LOOK_MSAA) ? 4 : 1;
    }
    return samples;
}

const char *look_glsl_version(void)
{
    return look_samples() > 1 ? "#version 430\n#define SPAN centroid\n" : "#version 430\n#define SPAN\n";
}

/* The layer of a block that states a finish: its own colour, which `surface.frag.glsl` paints no pattern on. */
static const float FINISHED_LAYER = 10;

/* The block whose window is the dress's to draw (content/packs/mork.look-walls.ts `window`), by its colour. */
static bool dressed_window(const float colour[3])
{
    return fabsf(colour[0] * 255 - 181) < 0.6f && fabsf(colour[1] * 255 - 211) < 0.6f && fabsf(colour[2] * 255 - 226) < 0.6f;
}

int look_unseen_kind(void)
{
    return look.unseen_kind;
}

float look_layer(const MorkContent *content, size_t kind)
{
    const float *colour = content->block_colours[kind];
    if (content->blocks.finish[kind].panel[0] != 0) {
        return FINISHED_LAYER;
    }
    static const struct {
        float rgb[3];
        float layer;
    } LAYERS[] = {
        { { 96, 140, 64 }, 0 }, { { 121, 85, 58 }, 1 }, { { 128, 128, 132 }, 2 },
        { { 170, 170, 165 }, 3 }, { { 150, 70, 55 }, 4 },
    };
    for (size_t i = 0; i < sizeof LAYERS / sizeof *LAYERS; i++) {
        float off = 0;
        for (int c = 0; c < 3; c++) {
            off += fabsf(colour[c] * 255.0f - LAYERS[i].rgb[c]);
        }
        if (off < 4.0f) {
            return LAYERS[i].layer;
        }
    }
    /* A pane, bluish and light: a surface of its own under `facets` alone. */
    return look_has(LOOK_FACETS) && colour[2] > colour[0] + 0.1f && colour[0] > 0.6f ? 9 : 5;
}

void look_take_kinds(const MorkContent *content)
{
    for (size_t kind = 1; kind < MORK_BLOCK_KINDS; kind++) {
        float layer = look_layer(content, kind);
        look.kinds[kind] = (uint8_t)((layer < 2.5f ? NATURAL_BIT : 0) | (layer < 0.5f ? GRASS_BIT : 0));
        look.made[kind] = layer < 2.5f ? (uint8_t)layer : FACET_BUILT;
        look.panes[kind] = layer == 9;
        look.unseen_kind = dressed_window(content->block_colours[kind]) ? (int)kind : look.unseen_kind;
    }
}

/* --- The surface texture, made here: 64 texels a side over two metres, a layer each. --- */

enum { TEXELS = 64, LAYERS = 9, MIPS = 7 };

static uint32_t hashed(uint32_t x)
{
    x ^= x >> 16;
    x *= 0x7feb352du;
    x ^= x >> 15;
    x *= 0x846ca68bu;
    return x ^ x >> 16;
}

static float unit(uint32_t h)
{
    return (float)(h & 0xffff) / 65535.0f;
}

/* Smooth noise that repeats every `period` lattice cells of `cell` texels. */
static float noise(float x, float y, int period, uint32_t salt)
{
    int bx = (int)floorf(x), by = (int)floorf(y);
    float fx = x - (float)bx, fy = y - (float)by;
    fx = fx * fx * (3 - 2 * fx);
    fy = fy * fy * (3 - 2 * fy);
    float v[4];
    for (int i = 0; i < 4; i++) {
        uint32_t cx = (uint32_t)(((bx + (i & 1)) % period + period) % period);
        uint32_t cy = (uint32_t)(((by + (i >> 1)) % period + period) % period);
        v[i] = unit(hashed(cx + cy * 977 + salt * 7919));
    }
    return (v[0] * (1 - fx) + v[1] * fx) * (1 - fy) + (v[2] * (1 - fx) + v[3] * fx) * fy;
}

static void paint_layer(float (*out)[4], int layer)
{
    for (int y = 0; y < TEXELS; y++) {
        for (int x = 0; x < TEXELS; x++) {
            float fx = (float)x, fy = (float)y;
            uint32_t at = (uint32_t)(x + y * TEXELS);
            float grain = unit(hashed(at + 100000u * (uint32_t)(layer + 1))) - 0.5f;
            float a = noise(fx / 8, fy / 8, 8, (uint32_t)layer * 10 + 1) - 0.5f;
            float b = noise(fx / 4, fy / 4, 16, (uint32_t)layer * 10 + 2) - 0.5f;
            float c = noise(fx / 2, fy / 2, 32, (uint32_t)layer * 10 + 3) - 0.5f;
            float v = 1, r = 1, g = 1, bl = 1;
            switch (layer) {
            case 0: { /* grass: painted strokes, light over dark */
                float stroke = noise(fx / 1.4f, fy / 5, 13, 91);
                v = 1 + 0.55f * a + 0.38f * b + 0.35f * grain + (stroke > 0.72f ? 0.22f : 0);
                r = 1 + 0.25f * b;
                bl = 1 - 0.3f * a;
                break;
            }
            case 1: { /* earth: clods and pebbles */
                float pebble = noise(fx / 3, fy / 3, 21, 92);
                v = 1 + 0.5f * a + 0.45f * b + 0.3f * grain + (pebble > 0.80f ? 0.35f : 0);
                break;
            }
            case 2: { /* stone: cracks along a noise's middle */
                float crack = fabsf(noise(fx / 11, fy / 6.4f, 6, 93) - 0.5f);
                v = 1 + 0.45f * a + 0.35f * b + 0.22f * c + 0.16f * grain - (crack < 0.035f ? 0.42f : 0);
                r = 1 + 0.06f * a;
                bl = 1 - 0.06f * a;
                break;
            }
            case 3: { /* concrete: stains, and a form's joint every metre */
                v = 1 + 0.18f * a + 0.12f * b + 0.10f * grain - (x % 32 == 0 || y % 32 == 0 ? 0.16f : 0);
                break;
            }
            case 4: { /* brick */
                int course = y / 6 % 11 + (y >= 60 ? 1 : 0);
                int along = (x + course % 2 * 8) % TEXELS;
                bool mortar = y % 6 == 0 || along % 16 == 0;
                float brick = unit(hashed((uint32_t)(along / 16 + course * 64) + 555));
                v = mortar ? 0.92f : 0.80f + 0.42f * brick + 0.2f * grain + 0.2f * a;
                if (mortar) {
                    g = 1.55f;
                    bl = 1.7f;
                }
                break;
            }
            case 6: { /* the broad noise */
                v = 0.5f * noise(fx / 16, fy / 16, 4, 61) + 0.3f * noise(fx / 8, fy / 8, 8, 62)
                  + 0.2f * noise(fx / 4, fy / 4, 16, 63);
                v = (v - 0.5f) * 1.6f + 0.5f;
                v *= 0.5f; /* stored as a share, not a doubled factor */
                v *= 2.0f;
                out[at][0] = out[at][1] = out[at][2] = v;
                continue;
            }
            case 7: /* cloth: a weave */
                v = 1 + 0.35f * b + 0.30f * a + ((x + y) % 2 == 0 ? 0.09f : -0.09f) + 0.16f * grain;
                break;
            case 8: /* skin, leather and bark: soft blotches */
                v = 1 + 0.40f * a + 0.35f * b + 0.14f * grain;
                break;
            default:
                v = 1 + 0.12f * a + 0.08f * grain;
                break;
            }
            out[at][0] = 0.5f * v * r;
            out[at][1] = 0.5f * v * g;
            out[at][2] = 0.5f * v * bl;
        }
    }
}

/* Under `facets`, in the surfaces' place: how thick the clouds are at each point of their lattice and at the
   three after it, halved, which the sky's stage would else work out from eight hashes each at every pixel. */
static bool make_clouds(void)
{
    enum { SIDE_POINTS = 64 };
    static uint16_t points[SIDE_POINTS * SIDE_POINTS][4];
    for (int i = 0; i < SIDE_POINTS * SIDE_POINTS * 4; i++) {
        /* The lattice's own points, from -32 on: the sky is flat enough that it reaches no farther. */
        int x = (i / 4 % SIDE_POINTS + (i & 1) + 32) % SIDE_POINTS - 32;
        int y = (i / 4 / SIDE_POINTS + (i >> 1 & 1) + 32) % SIDE_POINTS - 32;
        float qx = (float)x / 3.2f, qy = (float)y / 5.0f;
        float thick = 0.62f * facets_drift(qx * 0.9f + 11, qy * 1.6f + 11) + 0.38f * facets_drift(qy * 2.3f + 3, qx * 2.3f + 3)
                    + 0.06f * ((float)(facets_hash_at(x, 5, y) & 65535) / 65535 - 0.5f);
        points[i / 4][i & 3] = (uint16_t)lroundf(fminf(fmaxf(thick / 2, 0), 1) * 65535);
    }
    look.surface = sg_make_image(&(sg_image_desc){
        .type = SG_IMAGETYPE_ARRAY,
        .width = SIDE_POINTS,
        .height = SIDE_POINTS,
        .num_slices = 1,
        .pixel_format = SG_PIXELFORMAT_RGBA16,
        .data = SG_RANGE(points),
        .label = "look clouds",
    });
    look.surface_view = sg_make_view(&(sg_view_desc){ .texture.image = look.surface });
    look.surface_sampler = sg_make_sampler(&(sg_sampler_desc){ .label = "look clouds" });
    return sg_query_image_state(look.surface) == SG_RESOURCESTATE_VALID;
}

static bool make_surface(void)
{
    if (look_has(LOOK_FACETS)) {
        return make_clouds();
    }
    size_t bytes = 0;
    for (int mip = 0; mip < MIPS; mip++) {
        bytes += (size_t)(TEXELS >> mip) * (size_t)(TEXELS >> mip) * 4 * LAYERS;
    }
    uint8_t *data = malloc(bytes);
    static float layers[LAYERS][TEXELS * TEXELS][4];
    if (data == nullptr) {
        return false;
    }
    for (int layer = 0; layer < LAYERS; layer++) {
        paint_layer(layers[layer], layer);
    }
    uint8_t *to = data;
    for (int mip = 0; mip < MIPS; mip++) {
        int side = TEXELS >> mip;
        for (int layer = 0; layer < LAYERS; layer++) {
            for (int at = 0; at < side * side; at++) {
                for (int c = 0; c < 4; c++) {
                    float v = c == 3 ? 1.0f : layers[layer][at][c];
                    *to++ = (uint8_t)lroundf(fminf(fmaxf(v, 0), 1) * 255);
                }
            }
            /* Halved in place for the next mip. */
            for (int y = 0; y < side / 2; y++) {
                for (int x = 0; x < side / 2; x++) {
                    for (int c = 0; c < 3; c++) {
                        const float(*l)[4] = layers[layer];
                        int from = 2 * x + 2 * y * side;
                        layers[layer][x + y * (side / 2)][c] =
                            (l[from][c] + l[from + 1][c] + l[from + side][c] + l[from + side + 1][c]) / 4;
                    }
                }
            }
        }
    }
    look.surface = sg_make_image(&(sg_image_desc){
        .type = SG_IMAGETYPE_ARRAY,
        .width = TEXELS,
        .height = TEXELS,
        .num_slices = LAYERS,
        .num_mipmaps = MIPS,
        .pixel_format = SG_PIXELFORMAT_RGBA8,
        .data = { data, bytes },
        .label = "look surface",
    });
    free(data);
    look.surface_view = sg_make_view(&(sg_view_desc){ .texture.image = look.surface });
    look.surface_sampler = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_LINEAR,
        .mag_filter = SG_FILTER_NEAREST,
        .mipmap_filter = SG_FILTER_LINEAR,
        .wrap_u = SG_WRAP_REPEAT,
        .wrap_v = SG_WRAP_REPEAT,
    });
    return sg_query_image_state(look.surface) == SG_RESOURCESTATE_VALID;
}

/* --- Pipelines. --- */

static const char *joined(char *out, size_t capacity, const char *const *parts, size_t count)
{
    size_t at = 0;
    for (size_t i = 0; i < count; i++) {
        int wrote = snprintf(out + at, capacity - at, "%s", parts[i]);
        if (wrote < 0 || (size_t)wrote >= capacity - at) {
            fprintf(stderr, "look: a shader's source does not fit\n");
            return nullptr;
        }
        at += (size_t)wrote;
    }
    return out;
}

#define SOURCE(out, ...)                                                                                               \
    joined(out, sizeof out, (const char *const[]){ __VA_ARGS__ }, sizeof((const char *const[]){ __VA_ARGS__ }) / sizeof(char *))


#define SKY_BLOCK                                                                                                      \
    {                                                                                                                  \
        .stage = SG_SHADERSTAGE_FRAGMENT, .size = sizeof(SkyUniforms),                                                 \
        .glsl_uniforms = {                                                                                             \
            [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky" },                                               \
            [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "sky_light" },                                         \
        },                                                                                                             \
    }
#define SURROUNDINGS_BLOCK                                                                                             \
    {                                                                                                                  \
        .stage = SG_SHADERSTAGE_FRAGMENT, .size = sizeof(Surroundings),                                                \
        .glsl_uniforms = {                                                                                             \
            [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "fog" },                                               \
            [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "curve" },                                             \
        },                                                                                                             \
    }
#define DRAW_BLOCK                                                                                                     \
    {                                                                                                                  \
        .stage = SG_SHADERSTAGE_VERTEX, .size = sizeof(Draw),                                                          \
        .glsl_uniforms = {                                                                                             \
            [0] = { .type = SG_UNIFORMTYPE_MAT4, .glsl_name = "view_proj" },                                           \
            [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "place" },                                             \
            [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "pose" },                                              \
        },                                                                                                             \
    }
#define LOOK_BLOCK(in_stage) { .stage = (in_stage), .size = sizeof(LookUniforms), .glsl_uniforms = { LOOK_UNIFORMS } }
#define GROUND_VIEW(in_stage, binding)                                                                                 \
    { .storage_buffer = { .stage = (in_stage), .readonly = true, .glsl_binding_n = (binding) } }
#define SURFACE_VIEW                                                                                                   \
    { .texture = { .stage = SG_SHADERSTAGE_FRAGMENT, .image_type = SG_IMAGETYPE_ARRAY, .sample_type = SG_IMAGESAMPLETYPE_FLOAT } }

/* The vertex stages' and the fragment stages' shared source under `facets`. */
#define FACETS_VS LOOK_VS_GLSL, look_tune_glsl(), look_glsl(COMMON_GLSL)
/* The uniforms are the pixel stage's own, by one name in one program. */
#define FACETS_AIR_VS "#define IN_VERTEX\nuniform vec4 fog;\nuniform vec4 curve;\n", SKY_GLSL, look_glsl(AIR_FRAG)
#define FACETS_FS LOOK_COMMON(LOOK_GROUND_FS), look_tune_glsl(), look_glsl(COMMON_GLSL), look_glsl(AIR_FRAG)

const char *look_terrain_vs(void)
{
    static char source[SOURCE_BYTES];
    return look_has(LOOK_FACETS) ? SOURCE(source, FACETS_VS, FACETS_AIR_VS, look_glsl(FACETS_VERT)) : LOOK_VS_GLSL;
}

const char *look_terrain_fs(void)
{
    static char source[SOURCE_BYTES];
    return look_has(LOOK_FACETS) ? SOURCE(source, FACETS_FS, look_glsl(SURFACE_FRAG)) : LOOK_FS_GLSL;
}

/* Clumps may stand in a square of this many cells of a metre round the eye, each of at most seven blades of
   four triangles. */
#define CLUMP_CELLS 72
constexpr int CLUMP_VERTICES = 7 * 12;

static bool make_world_pipelines(void)
{
    bool facets = look_has(LOOK_FACETS);
    static char fragment[SOURCE_BYTES], vertex[SOURCE_BYTES];
    const char *fs = facets ? SOURCE(fragment, "#version 430\n", SKY_GLSL, FACETS_FS, look_glsl(SKY_FRAG))
                            : SOURCE(fragment, "#version 430\n", SKY_GLSL, LOOK_FS_GLSL, SKY_FS);
    if (fs == nullptr) {
        return false;
    }
    sg_shader_desc sky = {
        .vertex_func.source = SCREEN_VS,
        .fragment_func.source = fs,
        .uniform_blocks = {
            [0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .size = sizeof(SkyView),
                    .glsl_uniforms = {
                        [0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "right" },
                        [1] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "up" },
                        [2] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "forward" },
                    } },
            [1] = SKY_BLOCK,
            [2] = LOOK_BLOCK(SG_SHADERSTAGE_FRAGMENT),
        },
        .views = { [0] = SURFACE_VIEW, [1] = GROUND_VIEW(SG_SHADERSTAGE_FRAGMENT, LOOK_GROUND_FS) },
        .samplers[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING },
        .texture_sampler_pairs[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = 0, .sampler_slot = 0,
                                      .glsl_name = "look_surface" },
        .label = "look sky shader",
    };
    look.sky = sg_make_pipeline(&(sg_pipeline_desc){
        .shader = sg_make_shader(&sky),
        .sample_count = look_samples(),
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS_EQUAL },
        .label = "look sky pipeline",
    });
    const char *vs = facets ? SOURCE(vertex, look_glsl_version(), "#define CLUMP_CELLS " VALUE(CLUMP_CELLS) "\n", FACETS_VS,
                                     look_glsl(CLUMPS_VERT))
                            : SOURCE(vertex, look_glsl_version(), LOOK_VS_GLSL, GRASS_VS);
    fs = facets ? SOURCE(fragment, look_glsl_version(), SKY_GLSL, FACETS_FS, look_glsl(CLUMPS_FRAG))
                : SOURCE(fragment, look_glsl_version(), SKY_GLSL, LOOK_FS_GLSL, GRASS_FS);
    if (vs == nullptr || fs == nullptr) {
        return false;
    }
    sg_shader_desc grass = {
        .vertex_func.source = vs,
        .fragment_func.source = fs,
        .uniform_blocks = {
            [0] = DRAW_BLOCK,
            [1] = SKY_BLOCK,
            [2] = SURROUNDINGS_BLOCK,
            [3] = LOOK_BLOCK(SG_SHADERSTAGE_FRAGMENT),
            [4] = LOOK_BLOCK(SG_SHADERSTAGE_VERTEX),
        },
        .views = {
            [0] = SURFACE_VIEW,
            [1] = GROUND_VIEW(SG_SHADERSTAGE_FRAGMENT, LOOK_GROUND_FS),
            [2] = GROUND_VIEW(SG_SHADERSTAGE_VERTEX, LOOK_GROUND_VS),
        },
        .samplers[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING },
        .texture_sampler_pairs[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = 0, .sampler_slot = 0,
                                      .glsl_name = "look_surface" },
        .label = "look grass shader",
    };
    sg_vertex_layout_state laid = {};
    if (facets) {
        grass.attrs[0] = (sg_shader_vertex_attr){ .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "stands" };
        laid.buffers[0].step_func = SG_VERTEXSTEP_PER_INSTANCE;
        laid.attrs[0].format = SG_VERTEXFORMAT_FLOAT2;
    }
    look.grass = sg_make_pipeline(&(sg_pipeline_desc){
        .shader = sg_make_shader(&grass),
        .layout = laid,
        .sample_count = look_samples(),
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS, .write_enabled = true },
        .label = "look grass pipeline",
    });
    vs = SOURCE(vertex, look_glsl_version(), FIGURE_VS);
    fs = facets ? SOURCE(fragment, look_glsl_version(), SKY_GLSL, FACETS_FS, look_glsl(FIGURE_FRAG))
                : SOURCE(fragment, look_glsl_version(), SKY_GLSL, LOOK_FS_GLSL, FIGURE_FS);
    if (vs == nullptr || fs == nullptr) {
        return false;
    }
    sg_shader_desc figures = {
        .vertex_func.source = vs,
        .fragment_func.source = fs,
        .attrs = {
            [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "position" },
            [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "normal" },
            [2] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "colour" },
            [3] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "bones" },
        },
        .uniform_blocks = {
            [0] = DRAW_BLOCK,
            [1] = SKY_BLOCK,
            [2] = SURROUNDINGS_BLOCK,
            [3] = LOOK_BLOCK(SG_SHADERSTAGE_FRAGMENT),
        },
        .views = {
            [0] = SURFACE_VIEW,
            [1] = GROUND_VIEW(SG_SHADERSTAGE_FRAGMENT, LOOK_GROUND_FS),
            [2].texture = { .stage = SG_SHADERSTAGE_VERTEX, .image_type = SG_IMAGETYPE_2D,
                            .sample_type = SG_IMAGESAMPLETYPE_UNFILTERABLE_FLOAT },
        },
        .samplers = {
            [0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING },
            [1] = { .stage = SG_SHADERSTAGE_VERTEX, .sampler_type = SG_SAMPLERTYPE_NONFILTERING },
        },
        .texture_sampler_pairs = {
            [0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = 0, .sampler_slot = 0, .glsl_name = "look_surface" },
            [1] = { .stage = SG_SHADERSTAGE_VERTEX, .view_slot = 2, .sampler_slot = 1, .glsl_name = "poses" },
        },
        .label = "look figure shader",
    };
    look.figures = sg_make_pipeline(&(sg_pipeline_desc){
        .shader = sg_make_shader(&figures),
        .layout.attrs = {
            [0] = { .offset = offsetof(FigureVertex, position), .format = SG_VERTEXFORMAT_FLOAT3 },
            [1] = { .offset = offsetof(FigureVertex, normal), .format = SG_VERTEXFORMAT_FLOAT3 },
            [2] = { .offset = offsetof(FigureVertex, colour), .format = SG_VERTEXFORMAT_FLOAT4 },
            [3] = { .offset = offsetof(FigureVertex, bones), .format = SG_VERTEXFORMAT_FLOAT4 },
        },
        .sample_count = look_samples(),
        .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
        .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS_EQUAL, .write_enabled = true },
        .cull_mode = SG_CULLMODE_BACK,
        .face_winding = SG_FACEWINDING_CCW,
        .label = "look figure pipeline",
    });
    if (look_field_on()) {
        vs = SOURCE(vertex, look_glsl_version(), look_glsl(FIELD_VERT));
        fs = SOURCE(fragment, look_glsl_version(), SKY_GLSL, FACETS_FS, "#define FIELD\n", look_glsl(SURFACE_FRAG), look_glsl(FIELD_FRAG));
        if (vs == nullptr || fs == nullptr) {
            return false;
        }
        sg_shader_desc field = {
            .vertex_func.source = vs,
            .fragment_func.source = fs,
            .attrs = {
                [0] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "at_in" },
                [1] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "facing_in" },
                [2] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "lit_in" },
                [3] = { .base_type = SG_SHADERATTRBASETYPE_FLOAT, .glsl_name = "own_in" },
            },
            .uniform_blocks = {
                [0] = DRAW_BLOCK,
                [1] = SKY_BLOCK,
                [2] = SURROUNDINGS_BLOCK,
                [3] = LOOK_BLOCK(SG_SHADERSTAGE_FRAGMENT),
            },
            .views = { [0] = SURFACE_VIEW, [1] = GROUND_VIEW(SG_SHADERSTAGE_FRAGMENT, LOOK_GROUND_FS) },
            .samplers[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING },
            .texture_sampler_pairs[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = 0, .sampler_slot = 0,
                                          .glsl_name = "look_surface" },
            .label = "look field shader",
        };
        look.field_pipeline = sg_make_pipeline(&(sg_pipeline_desc){
            .shader = sg_make_shader(&field),
            .layout.attrs = {
                [0] = { .offset = 0, .format = SG_VERTEXFORMAT_FLOAT4 },
                [1] = { .offset = 16, .format = SG_VERTEXFORMAT_FLOAT4 },
                [2] = { .offset = 32, .format = SG_VERTEXFORMAT_FLOAT4 },
                [3] = { .offset = 48, .format = SG_VERTEXFORMAT_FLOAT4 },
            },
            .sample_count = look_samples(),
            .colors[0].pixel_format = WORLD_COLOUR_FORMAT,
            .depth = { .pixel_format = WORLD_DEPTH_FORMAT, .compare = SG_COMPAREFUNC_LESS, .write_enabled = true },
            /* A closed shape: what a hole would show is the sky, not the back of the ground. */
            .cull_mode = SG_CULLMODE_BACK,
            .face_winding = SG_FACEWINDING_CCW,
            .label = "look field pipeline",
        });
        if (sg_query_pipeline_state(look.field_pipeline) != SG_RESOURCESTATE_VALID) {
            return false;
        }
    }
    return sg_query_pipeline_state(look.sky) == SG_RESOURCESTATE_VALID
        && sg_query_pipeline_state(look.grass) == SG_RESOURCESTATE_VALID
        && sg_query_pipeline_state(look.figures) == SG_RESOURCESTATE_VALID;
}

static sg_pipeline make_post(const char *fragment, int textures, sg_pixel_format format, const char *label)
{
    sg_shader_desc description = {
        .vertex_func.source = SCREEN_VS,
        .fragment_func.source = fragment,
        .samplers[0] = { .stage = SG_SHADERSTAGE_FRAGMENT, .sampler_type = SG_SAMPLERTYPE_FILTERING },
        .label = label,
    };
    static const char *const FROM[2] = { "from", "glow" };
    for (int i = 0; i < textures; i++) {
        description.views[i].texture = (sg_shader_texture_view){
            .stage = SG_SHADERSTAGE_FRAGMENT, .image_type = SG_IMAGETYPE_2D, .sample_type = SG_IMAGESAMPLETYPE_FLOAT,
        };
        description.texture_sampler_pairs[i] = (sg_shader_texture_sampler_pair){
            .stage = SG_SHADERSTAGE_FRAGMENT, .view_slot = (uint8_t)i, .sampler_slot = 0, .glsl_name = FROM[i],
        };
    }
    if (fragment != BRIGHT_FS) {
        description.uniform_blocks[0] = (sg_shader_uniform_block){
            .stage = SG_SHADERSTAGE_FRAGMENT, .size = 16,
            .glsl_uniforms[0] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "step_by" },
        };
    }
    if (textures == 2) {
        description.uniform_blocks[1] = (sg_shader_uniform_block)LOOK_BLOCK(SG_SHADERSTAGE_FRAGMENT);
    }
    return sg_make_pipeline(&(sg_pipeline_desc){
        .shader = sg_make_shader(&description),
        .colors[0].pixel_format = format,
        .depth.pixel_format = format == _SG_PIXELFORMAT_DEFAULT ? _SG_PIXELFORMAT_DEFAULT : SG_PIXELFORMAT_NONE,
        .label = label,
    });
}

/* What lays the bloom, the tone and the smoothed edges on, in a target of `format`: by default the window's. */
static sg_pipeline make_compose(sg_pixel_format format)
{
    static char source[SOURCE_BYTES];
    const char *fragment = COMPOSE_FS;
    if (look_has(LOOK_FACETS)) {
        bool edges = look_has(LOOK_SMOOTH_EDGES);
        fragment = SOURCE(source, "#version 430\n", look_tune_glsl(), edges ? "#define SMOOTH_EDGES\n" : "",
                          edges ? look_glsl(EDGES_FRAG) : "", look_glsl(COMPOSE_FRAG));
    }
    return fragment == nullptr ? (sg_pipeline){} : make_post(fragment, 2, format, "look compose");
}

static sg_image make_target(int width, int height, sg_pixel_format format, const char *label)
{
    return sg_make_image(&(sg_image_desc){
        .usage.color_attachment = true,
        .width = width,
        .height = height,
        .pixel_format = format,
        .label = label,
    });
}

/* The bloom's targets are this much smaller than the picture, each way. */
constexpr int GLOW_SHARE = 8;

static bool make_post_passes(int width, int height)
{
    look.shown = make_target(width, height, WORLD_COLOUR_FORMAT, "look shown");
    look.shown_attachment = sg_make_view(&(sg_view_desc){ .color_attachment.image = look.shown });
    for (int i = 0; i < 2; i++) {
        look.glow[i] = make_target(width / GLOW_SHARE, height / GLOW_SHARE, SG_PIXELFORMAT_RGBA16F, "look glow");
        look.glow_attachment[i] = sg_make_view(&(sg_view_desc){ .color_attachment.image = look.glow[i] });
        look.glow_texture[i] = sg_make_view(&(sg_view_desc){ .texture.image = look.glow[i] });
    }
    look.bright = make_post(BRIGHT_FS, 1, SG_PIXELFORMAT_RGBA16F, "look bright");
    look.blur = make_post(BLUR_FS, 1, SG_PIXELFORMAT_RGBA16F, "look blur");
    look.compose = make_compose(WORLD_COLOUR_FORMAT);
    look.window = make_compose(_SG_PIXELFORMAT_DEFAULT);
    return sg_query_pipeline_state(look.bright) == SG_RESOURCESTATE_VALID
        && sg_query_pipeline_state(look.blur) == SG_RESOURCESTATE_VALID
        && sg_query_pipeline_state(look.compose) == SG_RESOURCESTATE_VALID
        && sg_query_pipeline_state(look.window) == SG_RESOURCESTATE_VALID;
}

/* The study's figures from MORK_LOOK_FIGURES: a header of six counts as floats, then the vertices, the
   poses' bone rows and the placed figures (tools of the study write it, none is committed). */
/* Finds the first figure's flame: what of it shines by itself, a vertex of negative alpha, as posed. */
static void find_flame(const FigureVertex *mesh, size_t vertices, const float *rows, size_t bones)
{
    float sum[3] = {}, count = 0;
    memset(look.flame, 0, sizeof look.flame);
    if (look.placed_count == 0) {
        return;
    }
    const Figure *figure = &look.placed[0];
    const float *pose = rows + (size_t)figure->pose * bones * 12;
    for (size_t v = (size_t)figure->first; v < (size_t)(figure->first + figure->count) && v < vertices; v++) {
        const float *at = (const float *)&mesh[v];
        if (at[9] >= 0) {
            continue;
        }
        for (int i = 0; i < 3; i++) {
            for (int b = 0; b < 2; b++) {
                const float *row = pose + (size_t)at[10 + b] * 12 + (size_t)i * 4;
                float share = b == 0 ? at[12] : 1 - at[12];
                sum[i] += share * (row[0] * at[0] + row[1] * at[1] + row[2] * at[2] + row[3]);
            }
        }
        count++;
    }
    for (int i = 0; i < 3 && count > 0; i++) {
        look.flame[i] = sum[i] / count;
    }
}

/* The columns the placed buildings and things cast from: those with something near the ground, which fills
   the column's side or its top. What only hangs over a column, an eave, casts nothing, nor does a wire. */
static void find_casts(const FigureVertex *mesh, size_t vertices)
{
    enum { ACROSS = 64, MOST = 65536 };
    typedef struct Filled {
        float low, high, area, above;
    } Filled;
    static Filled filled[ACROSS][ACROSS];
    look.cast_count = 0;
    look.casts = look.casts != nullptr ? look.casts : malloc(MOST * sizeof *look.casts);
    for (int i = 0; look.casts != nullptr && i < look.placed_count; i++) {
        const Figure *figure = &look.placed[i];
        /* A person has a height, and a tree one below nothing. */
        if (figure->height >= 0 || figure->height < -0.5f) {
            continue;
        }
        memset(filled, 0, sizeof filled);
        float c = cosf(figure->yaw), s = sinf(figure->yaw);
        int left = (int)floorf(figure->x * 2) - ACROSS / 2, back = (int)floorf(figure->z * 2) - ACROSS / 2;
        size_t end = (size_t)(figure->first + figure->count);
        for (size_t v = (size_t)figure->first; v + 2 < end && v + 2 < vertices; v += 3) {
            float at[3][3], a[3], b[3];
            for (int k = 0; k < 3; k++) {
                const float *from = mesh[v + (size_t)k].position;
                at[k][0] = figure->x + c * from[0] + s * from[2];
                at[k][1] = figure->lift + from[1];
                at[k][2] = figure->z - s * from[0] + c * from[2];
            }
            float longest = 0;
            for (int k = 0; k < 3; k++) {
                a[k] = at[1][k] - at[0][k];
                b[k] = at[2][k] - at[0][k];
                longest = fmaxf(longest, fmaxf(fmaxf(fabsf(a[k]), fabsf(b[k])), fabsf(b[k] - a[k])));
            }
            float cross[3] = { a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0] };
            float area = sqrtf(cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]) / 2;
            int steps = 1 + (int)(longest / 0.12f);
            float share = 1.0f / (float)(steps * steps);
            /* The middles of the triangle's steps * steps parts. */
            for (int u = 0; u < steps; u++) {
                for (int w = 0; w < 2 * (steps - u) - 1; w++) {
                    float fu = ((float)u + (w % 2 == 0 ? 1.0f : 2.0f) / 3) / (float)steps;
                    float fw = ((float)(w / 2) + (w % 2 == 0 ? 1.0f : 2.0f) / 3) / (float)steps;
                    float y = at[0][1] + fu * a[1] + fw * b[1];
                    int x = (int)floorf((at[0][0] + fu * a[0] + fw * b[0]) * 2) - left;
                    int z = (int)floorf((at[0][2] + fu * a[2] + fw * b[2]) * 2) - back;
                    if (x < 0 || z < 0 || x >= ACROSS || z >= ACROSS || y < 0) {
                        continue;
                    }
                    Filled *column = &filled[z][x];
                    column->low = column->area > 0 ? fminf(column->low, y) : y;
                    column->high = fmaxf(column->high, y);
                    column->area += area * share;
                    column->above += cross[1] > 0 ? cross[1] / 2 * share : 0;
                }
            }
        }
        for (int z = 0; z < ACROSS; z++) {
            for (int x = 0; x < ACROSS; x++) {
                const Filled *column = &filled[z][x];
                bool side = column->area > 0.25f * (column->high - column->low) + 0.05f, top = column->above > 0.2f;
                if (column->area > 0 && column->low < 1.2f && (side || top) && look.cast_count < MOST) {
                    look.casts[look.cast_count++] = (Cast){ i, left + x, back + z, column->high };
                }
            }
        }
    }
}

static void drop_dress(void)
{
    Dress *dress = &look.dress;
    sg_destroy_buffer(dress->buffer);
    free(dress->mesh);
    free(dress->pieces);
    free(dress->blocks);
    free(dress->stands);
    free(dress->shown);
    *dress = (Dress){};
}

/* The dress at the file's end, if it holds one: a header of how many vertices, pieces and blocks there are and the
   origin, then those. */
static bool load_dress(FILE *file)
{
    drop_dress();
    float head[6];
    if (fread(head, sizeof head, 1, file) != 1) {
        return true;
    }
    Dress *dress = &look.dress;
    dress->vertices = (size_t)head[0];
    dress->piece_count = (size_t)head[1];
    dress->block_count = (size_t)head[2];
    memcpy(dress->origin, head + 3, sizeof dress->origin);
    dress->mesh = malloc(dress->vertices * sizeof *dress->mesh);
    dress->shown = malloc(dress->vertices * sizeof *dress->shown);
    dress->pieces = malloc(dress->piece_count * sizeof *dress->pieces);
    dress->blocks = malloc(dress->block_count * sizeof *dress->blocks);
    dress->stands = malloc(dress->block_count * sizeof *dress->stands);
    if (dress->mesh == nullptr || dress->shown == nullptr || dress->pieces == nullptr || dress->blocks == nullptr
        || dress->stands == nullptr || fread(dress->mesh, dress->vertices * sizeof *dress->mesh, 1, file) != 1
        || fread(dress->pieces, dress->piece_count * sizeof *dress->pieces, 1, file) != 1
        || fread(dress->blocks, dress->block_count * sizeof *dress->blocks, 1, file) != 1) {
        drop_dress();
        return false;
    }
    for (size_t b = 0; b < dress->block_count; b++) {
        dress->stands[b] = true;
        int32_t chunk[3];
        for (int i = 0; i < 3; i++) {
            chunk[i] = (int32_t)dress->blocks[b].at[i] >> 4;
        }
        int c = 0;
        while (c < dress->chunk_count && memcmp(dress->chunks[c], chunk, sizeof chunk) != 0) {
            c++;
        }
        if (c == DRESS_CHUNKS) {
            fprintf(stderr, "look: the dress lies in more than %d chunks\n", DRESS_CHUNKS);
            drop_dress();
            return false;
        }
        if (c == dress->chunk_count) {
            memcpy(dress->chunks[dress->chunk_count++], chunk, sizeof chunk);
        }
    }
    dress->stale = true;
    return true;
}

/* The pieces that belong to what stands now, as the buffer to draw. */
static void show_dress(void)
{
    Dress *dress = &look.dress;
    dress->shown_count = 0;
    for (size_t p = 0; p < dress->piece_count; p++) {
        const DressPiece *piece = &dress->pieces[p];
        const bool *stands = dress->stands + (size_t)piece->block;
        size_t needs = (size_t)piece->needs, all = needs + (size_t)piece->fallen;
        bool shown = true, fallen = all == needs;
        for (size_t b = 0; b < all; b++) {
            shown = shown && (b >= needs || stands[b]);
            fallen = fallen || (b >= needs && !stands[b]);
        }
        if (shown && fallen) {
            memcpy(dress->shown + dress->shown_count, dress->mesh + (size_t)piece->first, (size_t)piece->count * sizeof *dress->shown);
            dress->shown_count += (size_t)piece->count;
        }
    }
    sg_destroy_buffer(dress->buffer);
    dress->buffer = (sg_buffer){};
    if (dress->shown_count > 0) {
        dress->buffer = sg_make_buffer(&(sg_buffer_desc){
            .data = { dress->shown, dress->shown_count * sizeof *dress->shown }, .label = "look dress",
        });
    }
    dress->stale = false;
    if (look_lab_on()) {
        printf("look: the dress shows %zu triangles of %zu\n", dress->shown_count / 3, dress->vertices / 3);
    }
}

void look_dress(MorkCore *core)
{
    Dress *dress = &look.dress;
    for (int c = 0; core != nullptr && c < dress->chunk_count; c++) {
        const int32_t *chunk = dress->chunks[c];
        MorkChunk held;
        if (mork_core_chunk(core, chunk[0], chunk[1], chunk[2], &held) != MorkResult_Ok || held.version + 1 == dress->versions[c]) {
            continue;
        }
        dress->versions[c] = held.version + 1;
        for (size_t b = 0; b < dress->block_count; b++) {
            int32_t at[3];
            for (int i = 0; i < 3; i++) {
                at[i] = (int32_t)dress->blocks[b].at[i];
            }
            if (at[0] >> 4 != chunk[0] || at[1] >> 4 != chunk[1] || at[2] >> 4 != chunk[2]) {
                continue;
            }
            size_t voxel = (size_t)((at[1] & 15) << 8 | (at[2] & 15) << 4 | (at[0] & 15)) * held.voxel_bytes;
            bool stands = held.voxels[voxel] != 0 || (held.voxel_bytes == 2 && held.voxels[voxel + 1] != 0);
            dress->stale = dress->stale || stands != dress->stands[b];
            dress->stands[b] = stands;
        }
    }
    if (dress->stale) {
        show_dress();
    }
}

static bool load_figures(const char *path)
{
    if (path == nullptr) {
        return true;
    }
    FILE *file = fopen(path, "rb");
    float head[4] = {};
    if (file == nullptr || fread(head, sizeof head, 1, file) != 1) {
        fprintf(stderr, "look: cannot read the figures at MORK_LOOK_FIGURES\n");
        if (file != nullptr) {
            fclose(file);
        }
        return false;
    }
    size_t vertices = (size_t)head[0], bones = (size_t)head[1], poses = (size_t)head[2], placed = (size_t)head[3];
    size_t vertex_bytes = vertices * sizeof(FigureVertex), pose_bytes = bones * poses * 12 * sizeof(float);
    void *mesh = malloc(vertex_bytes), *rows = malloc(pose_bytes);
    look.placed_count = 0;
    free(look.placed);
    free(look.stands);
    look.placed = calloc(placed, sizeof *look.placed);
    look.stands = calloc(placed, sizeof *look.stands);
    bool whole = mesh != nullptr && rows != nullptr && look.placed != nullptr && look.stands != nullptr
              && fread(mesh, vertex_bytes, 1, file) == 1 && fread(rows, pose_bytes, 1, file) == 1
              && fread(look.placed, placed * sizeof *look.placed, 1, file) == 1 && load_dress(file);
    fclose(file);
    if (whole) {
        look.placed_count = (int)placed;
        for (size_t i = 0; i < placed; i++) {
            look.stands[i] = NO_FLOOR;
        }
        find_flame(mesh, vertices, rows, bones);
        find_casts(mesh, vertices);
        sg_destroy_view(look.poses_view);
        sg_destroy_image(look.poses);
        sg_destroy_buffer(look.figure_vertices);
        look.figure_vertices = sg_make_buffer(&(sg_buffer_desc){ .data = { mesh, vertex_bytes }, .label = "look figures" });
        look.poses = sg_make_image(&(sg_image_desc){
            .width = (int)bones * 3,
            .height = (int)poses,
            .pixel_format = SG_PIXELFORMAT_RGBA32F,
            .data = { rows, pose_bytes },
            .label = "look poses",
        });
        look.poses_view = sg_make_view(&(sg_view_desc){ .texture.image = look.poses });
    } else {
        fprintf(stderr, "look: the figures' file is short\n");
    }
    free(mesh);
    free(rows);
    return whole;
}

bool look_init(int width, int height, uint32_t pages)
{
    if (!look_on()) {
        return true;
    }
    constexpr size_t COLUMNS = (size_t)SIDE * SIDE;
    look.tops = malloc(COLUMNS * sizeof *look.tops);
    look.tops_before = malloc(COLUMNS * sizeof *look.tops);
    look.casting = calloc(COLUMNS, sizeof *look.tops);
    look.whats = calloc(COLUMNS, 1);
    look.hidden = calloc(COLUMNS, sizeof *look.hidden);
    look.columns = calloc(COLUMNS, sizeof *look.columns);
    if (look.tops == nullptr || look.tops_before == nullptr || look.casting == nullptr || look.whats == nullptr
        || look.hidden == nullptr || look.columns == nullptr) {
        return false;
    }
    for (size_t i = 0; i < COLUMNS; i++) {
        look.tops_before[i] = NOTHING;
        look.columns[i].top = look.columns[i].hidden = look.columns[i].hidden_placed = (float)NOTHING;
    }
    look.ground = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .storage_buffer = true, .copy_dst = true },
        .size = COLUMNS * sizeof(Column),
        .label = "look ground",
    });
    look.ground_staging = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .staging_buffer = true, .write_transient = true, .copy_src = true },
        .size = COLUMNS * sizeof(Column),
        .label = "look ground staging",
    });
    look.ground_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = look.ground });
    if (look_has(LOOK_FACETS) || look_lab_on()) {
        look.moved_bytes = (size_t)pages * MORK_PAGE_QUADS * MOVED_WORDS * sizeof *look.moved;
        look.moved = calloc(1, look.moved_bytes);
        size_t runs = (size_t)pages * (MORK_PAGE_QUADS / MORK_RUN_QUADS);
        look.runs.runs = malloc(runs * sizeof *look.runs.runs);
        look.runs.boxes = malloc(pages * sizeof *look.runs.boxes);
        look.pages = malloc((size_t)pages * MORK_PAGE_QUADS * MORK_QUAD_WORDS * sizeof *look.pages);
        if (look.moved == nullptr || look.runs.runs == nullptr || look.runs.boxes == nullptr || look.pages == nullptr) {
            return false;
        }
        for (uint32_t page = 0; page < pages; page++) {
            facets_forget(&look.runs, page);
        }
        look.moved_buffer = sg_make_buffer(&(sg_buffer_desc){
            .usage = { .storage_buffer = true, .copy_dst = true }, .size = look.moved_bytes, .label = "look moved",
        });
        look.moved_staging = sg_make_buffer(&(sg_buffer_desc){
            .usage = { .staging_buffer = true, .write_transient = true, .copy_src = true },
            .size = look.moved_bytes,
            .label = "look moved staging",
        });
        look.moved_view = sg_make_view(&(sg_view_desc){ .storage_buffer.buffer = look.moved_buffer });
        printf("look: %zu MiB for how the ground's corners move\n", look.moved_bytes >> 20);
    }
    constexpr size_t CLUMPS = (size_t)CLUMP_CELLS * CLUMP_CELLS;
    look.clumps = malloc(CLUMPS * sizeof *look.clumps);
    if (look.clumps == nullptr) {
        return false;
    }
    look.clump_buffer = sg_make_buffer(&(sg_buffer_desc){
        .usage = { .vertex_buffer = true, .write_transient = true },
        .size = CLUMPS * sizeof *look.clumps,
        .label = "look clumps",
    });
    look.linear = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_LINEAR, .mag_filter = SG_FILTER_LINEAR,
        .wrap_u = SG_WRAP_CLAMP_TO_EDGE, .wrap_v = SG_WRAP_CLAMP_TO_EDGE,
    });
    look.nearest = sg_make_sampler(&(sg_sampler_desc){
        .min_filter = SG_FILTER_NEAREST, .mag_filter = SG_FILTER_NEAREST,
        .wrap_u = SG_WRAP_CLAMP_TO_EDGE, .wrap_v = SG_WRAP_CLAMP_TO_EDGE,
    });
    bool made = make_surface() && make_world_pipelines() && make_post_passes(width, height)
             && (!(look_has(LOOK_ACTOR) || look_has(LOOK_TREES)) || load_figures(getenv("MORK_LOOK_FIGURES")));
    if (!made) {
        fprintf(stderr, "look: the study's parts could not be made\n");
    }
    return made;
}

void look_shutdown(void)
{
    free(look.tops);
    free(look.heights);
    free(look.tops_before);
    free(look.casting);
    free(look.whats);
    free(look.hidden);
    free(look.casts);
    free(look.columns);
    free(look.placed);
    free(look.stands);
    free(look.moved);
    free(look.runs.runs);
    free(look.runs.boxes);
    free(look.pages);
    free(look.clumps);
    free(look.dress.mesh);
    free(look.dress.pieces);
    free(look.dress.blocks);
    free(look.dress.stands);
    free(look.dress.shown);
    facets_shutdown();
}

/* --- The ground map. --- */

static int at_column(int x, int z)
{
    return (z & MASK) * SIDE + (x & MASK);
}

/* A low sun, off the stage's axes, so that slopes and walls tell apart. */
static void sun_toward(float out[3])
{
    float sun[3] = { -0.68f, 0.56f, 0.22f };
    if (look_has(LOOK_FACETS)) {
        constexpr float DEGREE = 0.01745329f;
        float high = look.tune[TUNE_sun_high][0] * DEGREE, bearing = look.tune[TUNE_sun_bearing][0] * DEGREE;
        sun[0] = cosf(high) * cosf(bearing);
        sun[1] = sinf(high);
        sun[2] = cosf(high) * sinf(bearing);
    }
    float length = sqrtf(sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]);
    for (int i = 0; i < 3; i++) {
        out[i] = sun[i] / length;
    }
}

/* Takes every live page's faces that look up: the topmost of each column. */
static void take_tops(const MorkTerrain *terrain, int eye_x, int eye_z)
{
    for (int i = 0; i < SIDE * SIDE; i++) {
        look.tops[i] = NOTHING;
        look.whats[i] = 0;
        look.columns[i].pane = 0;
    }
    for (uint32_t s = 0; s < terrain->sector_count; s++) {
        uint32_t page = terrain->sectors[s].first;
        for (uint32_t n = 0; n < terrain->sectors[s].pages; n++, page = terrain->next_live[page]) {
            const int32_t *header = &terrain->page_headers[(size_t)page * 4];
            int bx = header[0] * MORK_CHUNK_EDGE_VOXELS, by = header[1] * MORK_CHUNK_EDGE_VOXELS,
                bz = header[2] * MORK_CHUNK_EDGE_VOXELS;
            if (abs(bx - eye_x) > REACH || abs(bz - eye_z) > REACH) {
                continue;
            }
            uint32_t count = (uint32_t)header[3] & ((1u << MORK_PAGE_COUNT_BITS) - 1);
            const uint32_t *quads = &terrain->pages[(size_t)page * MORK_PAGE_QUADS * MORK_QUAD_WORDS];
            for (uint32_t q = 0; q < count; q++, quads += MORK_QUAD_WORDS) {
                uint32_t face = quads[0] >> 15 & 7;
                if (look.panes[look_quad_block(quads)] && face >> 1 != 1 && look_quad_level(quads) == 0) {
                    /* The pane's own column: a side that looks up its axis lies on the voxel's far plane. */
                    int px = bx + (int)(quads[0] & 31) - (face == 1), pz = bz + (int)(quads[0] >> 10 & 31) - (face == 5);
                    uint32_t *pane = &look.columns[at_column(px, pz)].pane;
                    uint32_t sill = (uint32_t)(by + (int)(quads[0] >> 5 & 31) + 1024);
                    *pane = *pane == 0 || sill < *pane ? sill : *pane;
                }
                if (face != 3 || quads[0] >> 26 & 1) {
                    continue;
                }
                int level = (int)look_quad_level(quads), side = 1 << level;
                int x = bx + (int)(quads[0] & 31), y = by + (int)(quads[0] >> 5 & 31), z = bz + (int)(quads[0] >> 10 & 31);
                uint8_t what = (uint8_t)level | look.kinds[look_quad_block(quads)];
                for (int dz = 0; dz < side; dz++) {
                    for (int dx = 0; dx < side; dx++) {
                        int c = at_column(x + dx, z + dz);
                        if (y > look.tops[c]) {
                            look.tops[c] = y;
                            look.whats[c] = what;
                        }
                    }
                }
            }
        }
    }
}

/* What each column casts from, by its faces: a block or a few that hang over air, as a roof does past its wall, would
   else shade that wall down to its foot, as if they stood on the ground. The walls and gables under a roof still cast. */
static void take_casting(const MorkTerrain *terrain, int eye_x, int eye_z)
{
    enum { THIN = 4 };
    static int under[LOOK_SIDE * LOOK_SIDE];
    for (int i = 0; i < SIDE * SIDE; i++) {
        under[i] = look.casting[i] = NOTHING;
    }
    /* First the lowest face of what each column's top belongs to, and then the highest top beneath that. */
    for (int pass = 0; pass < 2; pass++) {
        for (uint32_t s = 0; s < terrain->sector_count; s++) {
            uint32_t page = terrain->sectors[s].first;
            for (uint32_t n = 0; n < terrain->sectors[s].pages; n++, page = terrain->next_live[page]) {
                const int32_t *header = &terrain->page_headers[(size_t)page * 4];
                int bx = header[0] * MORK_CHUNK_EDGE_VOXELS, by = header[1] * MORK_CHUNK_EDGE_VOXELS,
                    bz = header[2] * MORK_CHUNK_EDGE_VOXELS;
                if (abs(bx - eye_x) > REACH || abs(bz - eye_z) > REACH) {
                    continue;
                }
                uint32_t count = (uint32_t)header[3] & ((1u << MORK_PAGE_COUNT_BITS) - 1);
                const uint32_t *quads = &terrain->pages[(size_t)page * MORK_PAGE_QUADS * MORK_QUAD_WORDS];
                for (uint32_t q = 0; q < count; q++, quads += MORK_QUAD_WORDS) {
                    uint32_t face = quads[0] >> 15 & 7;
                    if (face != (pass == 0 ? 2 : 3) || quads[0] >> 26 & 1 || look_quad_level(quads) != 0) {
                        continue;
                    }
                    int c = at_column(bx + (int)(quads[0] & 31), bz + (int)(quads[0] >> 10 & 31)), y = by + (int)(quads[0] >> 5 & 31);
                    if (pass == 0) {
                        /* A slanted block's top is told by its foot, which is where its lowest face lies too. */
                        bool thin = !(look.whats[c] & NATURAL_BIT) && y <= look.tops[c] && y >= look.tops[c] - THIN;
                        under[c] = thin && y > under[c] ? y : under[c];
                    } else if (under[c] != NOTHING && y < under[c] && y > look.casting[c]) {
                        look.casting[c] = y;
                    }
                }
            }
        }
    }
    for (int i = 0; i < SIDE * SIDE; i++) {
        look.casting[i] = look.casting[i] == NOTHING ? look.tops[i] : look.casting[i];
    }
}

/* The distance from the corner (`x`, `z`) to the square of `side` whose lowest corner is given. */
static float to_square(int x, int z, int low_x, int low_z, int side)
{
    int dx = x < low_x ? low_x - x : x > low_x + side ? x - low_x - side : 0;
    int dz = z < low_z ? low_z - z : z > low_z + side ? z - low_z - side : 0;
    return sqrtf((float)(dx * dx + dz * dz));
}

/* How far the ground at the corner (`x`, `z`) of a cell of top `top` has risen toward a neighbour one cell
   higher: a drop or a wall's top holds it down, so that cells which share a corner share its height. */
static float rise_at(int x, int z, int top, int side)
{
    float rise = 1e9f, drop = 1e9f;
    for (int cz = -EASE; cz < EASE; cz++) {
        for (int cx = -EASE; cx < EASE; cx++) {
            int low_x = x + cx * side, low_z = z + cz * side;
            int c = at_column(low_x, low_z);
            int other = look.tops[c];
            if (other == top || other == NOTHING) {
                continue;
            }
            float far = to_square(x, z, low_x, low_z, side);
            bool natural = look.whats[c] & NATURAL_BIT;
            if (other > top && other <= top + side && natural) {
                rise = fminf(rise, far);
            } else if (other < top) {
                drop = fminf(drop, far);
            }
        }
    }
    if (drop <= 0 || rise >= 1e8f) {
        return 0;
    }
    float over = fminf((float)(EASE * side), rise + drop);
    return fmaxf(0, 1 - rise / over);
}

/* The ground's slope at a corner from the tops around it, each held near the corner's own. */
static void broad_slope(int x, int z, int top, int side, int reach, float out[2])
{
    float sums[2][2] = {};
    float limit = 2.5f * (float)side;
    for (int cz = -reach; cz < reach; cz++) {
        for (int cx = -reach; cx < reach; cx++) {
            int other = look.tops[at_column(x + cx * side, z + cz * side)];
            float over = other == NOTHING ? 0 : (float)(other - top);
            over = fminf(fmaxf(over, -limit), limit);
            sums[0][cx >= 0] += over;
            sums[1][cz >= 0] += over;
        }
    }
    float half = 2.0f * (float)(reach * reach), run = (float)(reach * side);
    out[0] = (sums[0][1] - sums[0][0]) / half / run;
    out[1] = (sums[1][1] - sums[1][0]) / half / run;
}

static uint32_t packed_slope(float slope)
{
    return (uint32_t)(int32_t)lroundf(fminf(fmaxf(slope * 32, -127), 127)) & 255;
}

/* Corner k's place in its cell, as the mesher goes round a face that looks up: u is z, v is x. */
static const int CORNER_X[4] = { 0, 0, 1, 1 }, CORNER_Z[4] = { 0, 1, 1, 0 };

static void ease_cell(int x, int z, int side)
{
    int c = at_column(x, z), top = look.tops[c];
    Column *column = &look.columns[c];
    column->top = (float)top;
    column->what = look.whats[c];
    if (top == NOTHING) {
        return;
    }
    bool natural = look.whats[c] & NATURAL_BIT;
    bool eased = natural && (side == 1 ? look.parts[LOOK_RAMPS] : look.parts[LOOK_COARSE_EASED]);
    for (int k = 0; k < 4; k++) {
        int cx = x + CORNER_X[k] * side, cz = z + CORNER_Z[k] * side;
        float rise = eased ? rise_at(cx, cz, top, side) : 0;
        float slope[2] = {};
        if (natural) {
            broad_slope(cx, cz, top, side, side == 1 ? 3 : 2, slope);
        }
        /* What stands over the corner: only a wall, once the ground is eased. */
        uint32_t over = 0;
        for (int i = 0; i < 4; i++) {
            int o = look.tops[at_column(cx - (i & 1) * side, cz - (i >> 1) * side)];
            over += o > top + side;
        }
        column->corner[k] = (uint32_t)lroundf(rise * 255) | packed_slope(slope[0]) << 8 | packed_slope(slope[1]) << 16
                          | (3 - (over > 3 ? 3 : over)) << 24;
    }
}

/* The height below which the sun is hidden in each column by what the columns hold up to `casts`: its
   neighbour toward the sun's, top or hidden, less what the sun climbs between them. */
static void sweep(const float *casts, float *hidden, int eye_x, int eye_z)
{
    float sun[3];
    sun_toward(sun);
    float major = fmaxf(fabsf(sun[0]), fabsf(sun[2]));
    float dx = sun[0] / major, dz = sun[2] / major, climb = sun[1] / major;
    for (int i = 0; i < SIDE * SIDE; i++) {
        hidden[i] = (float)NOTHING;
    }
    /* The sun lies along x more than z: columns go from the side of the map toward it back. */
    int step_x = (int)lroundf(dx);
    for (int n = 2; n < 2 * REACH - 2; n++) {
        int x = eye_x + step_x * (REACH - n);
        for (int z = eye_z - REACH + 2; z < eye_z + REACH - 2; z++) {
            float toward = (float)z + dz;
            int z0 = (int)floorf(toward);
            float f = toward - (float)z0;
            int a = at_column(x + step_x, z0), b = at_column(x + step_x, z0 + 1);
            float ha = fmaxf(casts[a], hidden[a]), hb = fmaxf(casts[b], hidden[b]);
            float over = fminf(ha, hb) < (float)NOTHING / 2 ? fmaxf(ha, hb) : ha * (1 - f) + hb * f;
            hidden[at_column(x, z)] = over - climb;
        }
    }
}

static void sweep_shadows(void)
{
    int eye_x = look.eye_chunk[0] * MORK_CHUNK_EDGE_VOXELS + 8, eye_z = look.eye_chunk[2] * MORK_CHUNK_EDGE_VOXELS + 8;
    /* The trees cast as cones of columns, which carry the ground's own height where there are none. */
    static float casts[LOOK_SIDE * LOOK_SIDE];
    for (int i = 0; i < SIDE * SIDE; i++) {
        casts[i] = look_field_on() ? look.heights[i] : (float)look.casting[i];
    }
    for (int i = 0; look.parts[LOOK_TREES] && i < look.placed_count; i++) {
        const Figure *tree = &look.placed[i];
        float tall = -tree->height * 2, wide = tall * 0.2f;
        int mx = (int)floorf(tree->x * 2), mz = (int)floorf(tree->z * 2), foot = look.tops[at_column(mx, mz)];
        if (tall < 1 || foot == NOTHING || tree->floor > NO_FLOOR) {
            continue;
        }
        for (int z = -(int)wide; z <= (int)wide; z++) {
            for (int x = -(int)wide; x <= (int)wide; x++) {
                float off = sqrtf((float)(x * x + z * z)) / wide;
                float *cast = &casts[at_column(mx + x, mz + z)];
                if (off < 1) {
                    /* In five tiers, each wider at its foot, as the pines are drawn. */
                    float tier = ceilf((1 - off) * 5) / 5;
                    *cast = fmaxf(*cast, (float)foot + tall * tier);
                }
            }
        }
    }
    sweep(casts, look.hidden, eye_x, eye_z);
    for (int i = 0; i < SIDE * SIDE; i++) {
        look.columns[i].hidden_placed = look.hidden[i];
    }
    for (int i = 0; i < look.cast_count; i++) {
        const Cast *cast = &look.casts[i];
        const Figure *figure = &look.placed[cast->figure];
        int foot = look.tops[at_column((int)floorf(figure->x * 2), (int)floorf(figure->z * 2))];
        float stand = look.stands[cast->figure] > NO_FLOOR ? look.stands[cast->figure] * 2 : (float)foot;
        float *column = &casts[at_column(cast->x, cast->z)];
        *column = fmaxf(*column, stand + cast->high * 2);
    }
    sweep(casts, look.hidden, eye_x, eye_z);
    for (int i = 0; i < SIDE * SIDE; i++) {
        look.columns[i].hidden = look.hidden[i];
    }
}

/* The height each placed figure stands at: of the drawn triangle under it, the topmost, or by a figure of a
   given floor the nearest to it. */
static void stand_figures(void)
{
    uint32_t count = 0;
    const FacetFace *faces = facets_faces(&count);
    for (int i = 0; i < look.placed_count; i++) {
        look.stands[i] = NO_FLOOR;
    }
    for (uint32_t f = 0; f < count; f++) {
        const int32_t *low = facets_corner(&faces[f], 0);
        for (int i = 0; i < look.placed_count; i++) {
            const Figure *figure = &look.placed[i];
            float x = figure->x * 2, z = figure->z * 2, want = figure->floor * 2;
            bool floored = figure->floor > NO_FLOOR;
            if (fabsf((float)low[0] - x) > 8 || fabsf((float)low[2] - z) > 8 || faces[f].face == 2
                || (floored && fabsf((float)low[1] - want) > 4)) {
                continue;
            }
            float p[4][3];
            for (int k = 0; k < 4; k++) {
                facets_drawn(&faces[f], k, p[k]);
            }
            for (int t = 0; t < 2; t++) {
                const float *a = p[0], *b = p[1 + t], *c = p[2 + t];
                float whole = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
                if (fabsf(whole) < 1e-4f) {
                    continue;
                }
                float wb = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / whole;
                float wc = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / whole;
                if (wb < -1e-3f || wc < -1e-3f || wb + wc > 1.001f) {
                    continue;
                }
                float y = a[1] + wb * (b[1] - a[1]) + wc * (c[1] - a[1]), held = look.stands[i] * 2;
                bool better = look.stands[i] <= NO_FLOOR || (floored ? fabsf(y - want) < fabsf(held - want) : y > held);
                look.stands[i] = better ? y / 2 : look.stands[i];
            }
        }
    }
}

/* How the corners of the ground map's tops move, by the facets as last built. */
static void map_moved(void)
{
    uint32_t count = 0;
    const FacetFace *faces = facets_faces(&count);
    for (uint32_t f = 0; f < count; f++) {
        if (faces[f].face == 3 && faces[f].level == 0) {
            const int32_t *at = facets_corner(&faces[f], 0);
            int c = at_column(at[0], at[2]);
            if (look.tops[c] == at[1]) {
                facets_moves(&faces[f], look.columns[c].moved);
            }
        }
    }
}

/* The faceted ground from the pages as they are, to the GPU, the ground map and the figures. */
static void build_facets(const MorkTerrain *terrain)
{
    uint64_t began = now_ms();
    if (!facets_build(terrain, look.made, look.tune, look.pages, look.moved, &look.runs)) {
        fprintf(stderr, "look: no memory for the faceted ground\n");
        return;
    }
    map_moved();
    stand_figures();
    /* Again, from where the placed things stand now. */
    sweep_shadows();
    for (int i = 0; look_lab_on() && i < look.placed_count; i++) {
        const Figure *figure = &look.placed[i];
        printf("look: figure %d at %.2f %.2f stands at %.2f, the ground's top %.1f\n", i, (double)figure->x, (double)figure->z,
               (double)look.stands[i], look.tops[at_column((int)floorf(figure->x * 2), (int)floorf(figure->z * 2))] / 2.0);
    }
    sg_write_buffer_transient(&(sg_write_buffer_desc){
        .src.data = { look.moved, look.moved_bytes }, .dst.buffer = look.moved_staging, .size = look.moved_bytes,
    });
    sg_copy_buffer_to_buffer(&(sg_copy_buffer_to_buffer_desc){
        .src.buffer = look.moved_staging, .dst.buffer = look.moved_buffer, .size = look.moved_bytes,
    });
    look.facets_ms = now_ms();
    look.stale = false;
    look.pages_new = true;
    uint32_t count = 0;
    facets_faces(&count);
    printf("look: %u faces of the ground moved in %u ms\n", (unsigned)count, (unsigned)(look.facets_ms - began));
    fflush(stdout);
}

static void map_ground(const MorkTerrain *terrain, const int32_t *chunk)
{
    look.built = true;
    memcpy(look.eye_chunk, chunk, sizeof look.eye_chunk);
    int eye_x = chunk[0] * MORK_CHUNK_EDGE_VOXELS + 8, eye_z = chunk[2] * MORK_CHUNK_EDGE_VOXELS + 8;
    take_tops(terrain, eye_x, eye_z);
    take_casting(terrain, eye_x, eye_z);
    /* The chunks whose tops changed, and those beside them, are eased anew. */
    enum { CHUNKS = LOOK_SIDE / 16 };
    static bool changed[CHUNKS][CHUNKS];
    memset(changed, 0, sizeof changed);
    for (int c = 0; c < SIDE * SIDE; c++) {
        if (look.tops[c] != look.tops_before[c] || look.columns[c].what != look.whats[c]) {
            int cz = c / SIDE / 16, cx = c % SIDE / 16;
            for (int i = 0; i < 9; i++) {
                changed[(cz + i / 3 - 1 + CHUNKS) % CHUNKS][(cx + i % 3 - 1 + CHUNKS) % CHUNKS] = true;
            }
        }
    }
    memcpy(look.tops_before, look.tops, (size_t)SIDE * SIDE * sizeof *look.tops);
    for (int cz = 0; cz < CHUNKS; cz++) {
        for (int cx = 0; cx < CHUNKS; cx++) {
            if (!changed[cz][cx]) {
                continue;
            }
            for (int z = cz * 16; z < cz * 16 + 16; z++) {
                for (int x = cx * 16; x < cx * 16 + 16; x++) {
                    int side = 1 << (look.whats[at_column(x, z)] & LEVEL_MASK);
                    if ((x | z) % side == 0) {
                        ease_cell(x, z, side);
                        continue;
                    }
                    Column *column = &look.columns[at_column(x, z)];
                    column->top = (float)look.tops[at_column(x, z)];
                    column->what = look.whats[at_column(x, z)];
                }
            }
        }
    }
    sweep_shadows();
}

bool look_show_figures(const char *path, bool drawn, bool torch)
{
    look.figures_hidden = !drawn;
    look.torch_out = !torch;
    look.restand = true;
    if (!load_figures(path)) {
        return false;
    }
    /* What is not drawn casts no shadow either. */
    look.cast_count = drawn ? look.cast_count : 0;
    return true;
}

LookDrawn look_drawn(void)
{
    return look.drawn;
}

void look_shot_due(void)
{
    look.due = true;
}

void look_view_whole(bool whole, uint32_t held)
{
    constexpr uint64_t STOPPED_MS = 3000;
    constexpr uint32_t STOPPED_FRAMES = 10;
    if (held != look.held) {
        look.held = held;
        look.held_ms = now_ms();
        look.held_frames = 0;
    }
    look.held_frames++;
    whole = whole || (held > 0 && look.held_frames > STOPPED_FRAMES && now_ms() - look.held_ms > STOPPED_MS);
    look.whole_ms = whole && !look.whole ? now_ms() : look.whole_ms;
    look.whole = whole;
}

bool look_settles(void)
{
    return look_has(LOOK_FACETS) || look.stands_at[0] != '\0';
}

bool look_stand(MorkViewSettings *view)
{
    if (!look_settles() || look.stands_at[0] == '\0') {
        return true;
    }
    for (uint32_t i = 0; i < view->viewpoint_count; i++) {
        if (strcmp((const char *)view->viewpoints[i].name, look.stands_at) == 0) {
            view->viewpoints[0] = view->viewpoints[i];
            view->viewpoint_count = 1;
            return true;
        }
    }
    fprintf(stderr, "look: the content has no viewpoint named %s\n", look.stands_at);
    return false;
}

bool look_settled(void)
{
    constexpr uint64_t STILL_MS = 1000;
    uint64_t now = now_ms();
    return !look_settles()
        || (look.whole && now - look.whole_ms > STILL_MS
            && (!look_has(LOOK_FACETS)
                || (look.facets_ms > 0 && !look.stale && now - look.changed_ms > STILL_MS
                    && now - look.facets_ms > STILL_MS)));
}

bool look_unbuilt(void)
{
    if (look_field_on()) {
        return look.field.corner_count == 0 || look.field_new;
    }
    return look_has(LOOK_FACETS) && (!look.whole || look.facets_ms == 0 || look.stale);
}

const uint32_t *look_pages(void)
{
    return look.pages_new ? look.pages : nullptr;
}

const FacetRuns *look_runs(void)
{
    return look_has(LOOK_FACETS) ? &look.runs : nullptr;
}

/* The squares of 2 by 2 voxels round the eye where a clump or a stone may stand, by the first tests of
   clumps.vert.glsl, a little widely where they turn on what the GPU reckons: most squares hold neither,
   and the GPU would draw each one's empty triangles. */
static void list_clumps(int eye_x, int eye_z)
{
    look.clump_count = 0;
    for (int i = 0; i < CLUMP_CELLS * CLUMP_CELLS; i++) {
        int x = eye_x - CLUMP_CELLS / 2 + i % CLUMP_CELLS, z = eye_z - CLUMP_CELLS / 2 + i / CLUMP_CELLS;
        uint32_t h = facets_hash_at(x * 2, 900, z * 2), h2 = hashed(h + 1);
        float at_x = ((float)x + unit(h)) * 2, at_z = ((float)z + unit(h >> 13)) * 2;
        int cell_x = (int)floorf(at_x), cell_z = (int)floorf(at_z);
        const Column *column = &look.columns[at_column(cell_x, cell_z)];
        if ((column->what & GRASS_BIT) == 0 || (column->what & LEVEL_MASK) != 0) {
            continue;
        }
        bool third = at_x - (float)cell_x > at_z - (float)cell_z;
        const uint32_t *moved = &column->moved[third ? 2 : 0];
        bool turf = (moved[0] >> 31 | moved[1] >> 31) == 0;
        float most = turf ? facets_drift(at_x / 11 + 5, at_z / 11 + 5) * 0.72f + facets_drift(at_x / 4, at_z / 4) * 0.28f
                          : facets_drift(at_x / 7 + 23, at_z / 7 + 23);
        float eased = fminf(fmaxf((most - 0.35f) / 0.4f, 0), 1);
        float least = turf ? 1 - look.tune[TUNE_tuft_cover][0] + 0.22f * unit(h2)
                           : unit(h2) / fmaxf(look.tune[TUNE_rubble][0], 0.001f);
        most = turf ? most : eased * eased * (3 - 2 * eased);
        if (most < least - 0.01f) {
            continue;
        }
        look.clumps[look.clump_count][0] = (float)x;
        look.clumps[look.clump_count++][1] = (float)z;
    }
}

/* The clumps for the frame: those listed that do not stand behind the eye. */
static void take_clumps(const Camera *camera)
{
    const float *eye = look.uniforms.eye;
    int at[2] = { (int)floorf(eye[0]) >> 1, (int)floorf(eye[2]) >> 1 };
    if (look.clumps_stale || at[0] != look.clumps_at[0] || at[1] != look.clumps_at[1]) {
        look.clumps_stale = false;
        memcpy(look.clumps_at, at, sizeof at);
        list_clumps(at[0], at[1]);
    }
    static float drawn[CLUMP_CELLS * CLUMP_CELLS][2];
    look.clumps_drawn = 0;
    for (int i = 0; i < look.clump_count; i++) {
        const float *square = look.clumps[i];
        float top = look.columns[at_column((int)square[0] * 2, (int)square[1] * 2)].top;
        const float from[3] = { square[0] * 2 + 1 - eye[0], top - eye[1], square[1] * 2 + 1 - eye[2] };
        float ahead = from[0] * camera->forward[0] + from[1] * camera->forward[1] + from[2] * camera->forward[2];
        if (ahead > -4) {
            memcpy(drawn[look.clumps_drawn++], square, sizeof *drawn);
        }
    }
    if (look.clumps_drawn > 0) {
        size_t bytes = (size_t)look.clumps_drawn * sizeof *drawn;
        sg_write_buffer_transient(&(sg_write_buffer_desc){
            .src.data = { drawn, bytes }, .dst.buffer = look.clump_buffer, .size = bytes,
        });
    }
}

static void upload_columns(void)
{
    look.clumps_stale = true;
    size_t bytes = (size_t)SIDE * SIDE * sizeof *look.columns;
    sg_write_buffer_transient(&(sg_write_buffer_desc){
        .src.data = { look.columns, bytes }, .dst.buffer = look.ground_staging, .size = bytes,
    });
    sg_copy_buffer_to_buffer(&(sg_copy_buffer_to_buffer_desc){
        .src.buffer = look.ground_staging, .dst.buffer = look.ground, .size = bytes,
    });
}

/* --- The field's ground (core/src/look_ground), in place of the terrain. --- */

bool look_field_on(void)
{
    static int on = -1;
    on = on < 0 ? getenv("MORK_LOOK_FIELD") != nullptr : on;
    return on;
}

/* Builds the field's ground by `options`, unless it stands so already. */
static void take_field(const char *options)
{
    if (look.field.corner_count == 0 || strcmp(options, look.field_options) != 0) {
        snprintf(look.field_options, sizeof look.field_options, "%s", options);
        look.field = mork_look_ground(options);
        sg_destroy_buffer(look.field_corners);
        look.field_corners = sg_make_buffer(&(sg_buffer_desc){
            .data = { look.field.corners, (size_t)look.field.corner_count * 16 * sizeof(float) },
            .label = "look field",
        });
        printf("look: the field (%s) in %u triangles\n", options, (unsigned)look.field.corner_count / 3);
    }
    look.field_new = true;
}

/* The ground map's columns, the shadows and where the figures stand, by the field's ground. */
static void map_field(void)
{
    look.field_new = false;
    look.heights = look.heights != nullptr ? look.heights : malloc((size_t)SIDE * SIDE * sizeof *look.heights);
    /* The stage's middle, from where the shadows are swept over all of it. */
    look.eye_chunk[0] = 6;
    look.eye_chunk[2] = 23;
    for (int i = 0; look.heights != nullptr && i < SIDE * SIDE; i++) {
        look.heights[i] = look.field.heights[i];
        look.tops[i] = (int)floorf(look.field.heights[i]);
        look.whats[i] = look.field.grown[i] == 255 ? 0 : NATURAL_BIT | GRASS_BIT;
        look.columns[i] = (Column){ .top = look.field.heights[i], .what = look.whats[i] };
        memcpy(look.columns[i].moved, &look.field.moved[(size_t)i * 4], sizeof look.columns[i].moved);
    }
    for (int i = 0; i < look.placed_count; i++) {
        const Figure *figure = &look.placed[i];
        double from = figure->floor > NO_FLOOR ? (double)figure->floor * 2 + 0.5 : 1e6;
        look.stands[i] = (float)mork_look_floor((double)figure->x * 2, (double)figure->z * 2, from) / 2;
        printf("look: figure %d at %.2f %.2f stands at %.2f\n", i, (double)figure->x, (double)figure->z, (double)look.stands[i]);
    }
    sweep_shadows();
    fflush(stdout);
}

void look_field_draw(const Camera *camera, float aspect, const SkyUniforms *sky, const Fog *fog,
                     const LightCurve *curve)
{
    if (look.field.corner_count == 0) {
        return;
    }
    Draw draw = {};
    camera_view_projection(camera, aspect, draw.view_proj);
    for (int i = 0; i < 3; i++) {
        draw.place[i] = (float)(camera->eye.chunk[i] * MORK_CHUNK_EDGE_VOXELS) + camera->eye.offset[i] * 2;
    }
    Surroundings around = {};
    memcpy(around.fog, fog->fog, sizeof around.fog);
    memcpy(around.curve, curve->curve, sizeof around.curve);
    sg_apply_pipeline(look.field_pipeline);
    sg_apply_bindings(&(sg_bindings){
        .vertex_buffers[0] = look.field_corners,
        .views = { look.surface_view, look.ground_view },
        .samplers[0] = look.surface_sampler,
    });
    sg_apply_uniforms(0, &SG_RANGE(draw));
    sg_apply_uniforms(1, &(sg_range){ sky, sizeof *sky });
    sg_apply_uniforms(2, &SG_RANGE(around));
    sg_apply_uniforms(3, &SG_RANGE(look.uniforms));
    sg_draw(0, (int)look.field.corner_count, 1);
}

void look_ground(const MorkTerrain *terrain, const Camera *camera)
{
    if (!look_on()) {
        return;
    }
    if (look_field_on()) {
        /* In play the field is as MORK_LOOK_FIELD says; the lab's asks say it otherwise. */
        if (look.field.corner_count == 0 && !look_lab_on()) {
            take_field(getenv("MORK_LOOK_FIELD"));
        }
        if (look.field_new) {
            map_field();
            upload_columns();
        }
        return;
    }
    const int32_t *chunk = camera->eye.chunk;
    bool changed = !look.built || chunk[0] != look.eye_chunk[0] || chunk[2] != look.eye_chunk[2] || terrain->dirty_count > 0;
    if (changed) {
        map_ground(terrain, chunk);
        map_moved();
    }
    if (terrain->dirty_count > 0 || look.began_ms == 0) {
        look.stale = true;
        look.changed_ms = now_ms();
        look.began_ms = look.began_ms == 0 ? look.changed_ms : look.began_ms;
    }
    for (uint32_t i = 0; look.runs.runs != nullptr && i < terrain->dirty_count; i++) {
        facets_forget(&look.runs, terrain->dirty[i]);
    }
    look.pages_new = false;
    /* The faceted ground costs far more than a frame: it is built once the view is whole and its pages
       rest, and now and then while they do not. */
    constexpr uint64_t REST_MS = 400;
    constexpr uint64_t AT_LEAST_MS = 20000;
    if (look.moved != nullptr && look.parts[LOOK_FACETS] && look.stale
        && (look.due || (look.whole && now_ms() - look.changed_ms > REST_MS)
            || now_ms() - (look.facets_ms > look.began_ms ? look.facets_ms : look.began_ms) > AT_LEAST_MS)) {
        build_facets(terrain);
        changed = true;
    }
    look.due = false;
    if (look.restand) {
        stand_figures();
        sweep_shadows();
        look.restand = false;
        changed = true;
    }
    if (!changed) {
        return;
    }
    upload_columns();
}

/* --- The frame. --- */

static bool figure_shown(int i)
{
    const int *only = look.only;
    return only[2] == 0 || i >= only[1] || (i >= only[0] && (i - only[0]) % only[2] == 0);
}

/* Where a figure stands, from the eye, in metres: on the drawn ground of its column. */
static void figure_place(const Figure *figure, const Camera *camera, float out[3])
{
    float vx = figure->x * 2, vz = figure->z * 2;
    int x = (int)floorf(vx), z = (int)floorf(vz);
    const Column *column = &look.columns[at_column(x, z)];
    float rise = 0;
    if (look.parts[LOOK_RAMPS]) {
        float fx = vx - (float)x, fz = vz - (float)z, r[4];
        for (int k = 0; k < 4; k++) {
            r[k] = (float)(column->corner[k] & 255) / 255;
        }
        rise = (r[0] * (1 - fx) + r[3] * fx) * (1 - fz) + (r[1] * (1 - fx) + r[2] * fx) * fz;
    }
    float stands_at = figure->floor > NO_FLOOR ? figure->floor : (column->top + rise) / 2;
    float stand = look.stands[figure - look.placed];
    if (look.parts[LOOK_FACETS] && stand > NO_FLOOR) {
        stands_at = stand;
    }
    const float at[3] = { figure->x, stands_at + figure->lift, figure->z };
    for (int i = 0; i < 3; i++) {
        out[i] = at[i] - (float)camera->eye.chunk[i] * MORK_CHUNK_EDGE_METRES - camera->eye.offset[i];
    }
}

/* The sky's light where a figure of the field's ground stands, at its chest. */
static float figure_sky(const Figure *figure)
{
    float up = figure->height > 0 ? 0.6f * figure->height : 0.5f;
    double y = (double)(look.stands[figure - look.placed] + figure->lift + up);
    return mork_look_sky((double)figure->x * 2, y * 2, (double)figure->z * 2);
}

void look_frame(const Camera *camera, const SkyUniforms *sky)
{
    if (!look_on()) {
        return;
    }
    LookUniforms *u = &look.uniforms;
    *u = (LookUniforms){};
    const bool *on = look.parts;
    float parts[2][4] = {
        { on[LOOK_RAMPS], on[LOOK_SUN], on[LOOK_TEXTURE] ? 1.0f : on[LOOK_MUTED] ? -1.0f : 0.0f, on[LOOK_SHADOW] },
        { on[LOOK_HAZE], on[LOOK_SKY], on[LOOK_COARSE_EASED] ? 2 : on[LOOK_COARSE_LIT], on[LOOK_WARM] },
    };
    memcpy(u->parts, parts, sizeof parts);
    memcpy(u->tune, look.tune, sizeof u->tune);
    u->more[0] = on[LOOK_FACETS];
    u->more[1] = on[LOOK_TORCH_FACING];
    u->more[2] = on[LOOK_COLD_BLEAK];
    u->more[3] = on[LOOK_ACTOR] && look.placed_count > 0 && look.placed[0].floor > NO_FLOOR;
    sun_toward(u->sun);
    u->sun[3] = fminf(fmaxf((sky->sky[3] - 0.35f) / 0.5f, 0), 1);
    for (int i = 0; i < 3; i++) {
        int chunk = i == 1 ? camera->eye.chunk[i] : camera->eye.chunk[i] & (SIDE / MORK_CHUNK_EDGE_VOXELS - 1);
        u->eye[i] = (float)chunk * MORK_CHUNK_EDGE_VOXELS + camera->eye.offset[i] * 2;
    }
    u->eye[3] = u->eye[1] > (float)look.tops[at_column((int)u->eye[0], (int)u->eye[2])];
    if (on[LOOK_FACETS] && on[LOOK_TUFTS]) {
        take_clumps(camera);
    }
    int bodies = 0;
    for (int i = 0; on[LOOK_ACTOR] && i < look.placed_count && bodies < LOOK_BODIES; i++) {
        if (look.placed[i].height > 0 && figure_shown(i)) {
            figure_place(&look.placed[i], camera, u->bodies[bodies]);
            if (i == 0) {
                memcpy(u->torch, u->bodies[0], sizeof u->torch);
                float c = cosf(look.placed[0].yaw), s = sinf(look.placed[0].yaw);
                const float *flame = look.flame;
                bool burns = on[LOOK_FACETS] && flame[1] > 0;
                u->torch[0] += burns ? c * flame[0] + s * flame[2] : 0.6f * sinf(look.placed[0].yaw + 0.4f);
                u->torch[1] += burns ? flame[1] : 1.55f;
                u->torch[2] += burns ? c * flame[2] - s * flame[0] : 0.6f * cosf(look.placed[0].yaw + 0.4f);
                u->torch[3] = burns || !look_field_on() ? 13 : 0;
            }
            u->bodies[bodies++][3] = look.placed[i].height;
        }
    }
    /* Figures left undrawn have no blob shadow, but the first one's torch burns on. */
    if (look.figures_hidden) {
        memset(u->bodies, 0, sizeof u->bodies);
    }
    if (look.torch_out) {
        u->torch[3] = 0;
    }
    if (look_field_on()) {
        /* A torch lights a tunnel as the study's lit its cave, and nothing by day in the open. */
        bool dark = look.placed_count > 0 && figure_sky(&look.placed[0]) < 8;
        u->more[3] = u->torch[3] > 0 && (dark || u->sun[3] < 0.5f) ? 2 : 0;
        u->torch[3] = u->more[3] > 0 ? u->torch[3] : 0;
    }
}

const LookUniforms *look_uniforms(void)
{
    return &look.uniforms;
}

sg_view look_ground_view(void)
{
    return look.ground_view;
}

sg_view look_surface_view(void)
{
    return look.surface_view;
}

sg_view look_moved_view(void)
{
    return look.moved_view;
}

sg_sampler look_surface_sampler(void)
{
    return look.surface_sampler;
}

static Surroundings surroundings_of(const Fog *fog, const LightCurve *curve)
{
    Surroundings around = {};
    memcpy(around.fog, fog->fog, sizeof around.fog);
    memcpy(around.curve, curve->curve, sizeof around.curve);
    return around;
}

void look_draw_figures(const Camera *camera, float aspect, const SkyUniforms *sky, const Fog *fog,
                       const LightCurve *curve)
{
    look.drawn = (LookDrawn){};
    if (look.placed_count == 0 || look.figures_hidden) {
        return;
    }
    Draw draw = {};
    camera_view_projection(camera, aspect, draw.view_proj);
    Surroundings around = surroundings_of(fog, curve);
    sg_apply_pipeline(look.figures);
    sg_apply_bindings(&(sg_bindings){
        .vertex_buffers[0] = look.figure_vertices,
        .views = { look.surface_view, look.ground_view, look.poses_view },
        .samplers = { look.surface_sampler, look.nearest },
    });
    sg_apply_uniforms(1, &(sg_range){ sky, sizeof *sky });
    sg_apply_uniforms(2, &SG_RANGE(around));
    sg_apply_uniforms(3, &SG_RANGE(look.uniforms));
    for (int i = 0; i < look.placed_count; i++) {
        const Figure *figure = &look.placed[i];
        if (!look.parts[figure->height > 0 ? LOOK_ACTOR : LOOK_TREES] || !figure_shown(i)) {
            continue;
        }
        figure_place(figure, camera, draw.place);
        draw.place[3] = figure->yaw;
        draw.pose[0] = figure->pose;
        draw.pose[1] = look_field_on() ? figure_sky(figure) : look.uniforms.more[3] > 0 ? 0 : 15;
        sg_apply_uniforms(0, &SG_RANGE(draw));
        sg_draw((int)figure->first, (int)figure->count, 1);
        look.drawn.draws++;
        look.drawn.vertices += (uint64_t)figure->count;
    }
    const Dress *dress = &look.dress;
    if (dress->shown_count > 0 && dress->buffer.id != SG_INVALID_ID) {
        sg_apply_bindings(&(sg_bindings){
            .vertex_buffers[0] = dress->buffer,
            .views = { look.surface_view, look.ground_view, look.poses_view },
            .samplers = { look.surface_sampler, look.nearest },
        });
        for (int i = 0; i < 3; i++) {
            draw.place[i] = dress->origin[i] - (float)camera->eye.chunk[i] * MORK_CHUNK_EDGE_METRES - camera->eye.offset[i];
        }
        draw.place[3] = 0;
        draw.pose[0] = 0;
        draw.pose[1] = 15;
        sg_apply_uniforms(0, &SG_RANGE(draw));
        sg_draw(0, (int)dress->shown_count, 1);
        look.drawn.draws++;
        look.drawn.vertices += (uint64_t)dress->shown_count;
    }
}

void look_draw_after(const Camera *camera, float aspect, const SkyUniforms *sky, const Fog *fog,
                     const LightCurve *curve)
{
    bool facets = look_has(LOOK_FACETS);
    gpu_span_begin(GPU_SPAN_TUFTS);
    if (look_has(facets ? LOOK_TUFTS : LOOK_GRASS)) {
        Draw draw = {};
        camera_view_projection(camera, aspect, draw.view_proj);
        Surroundings around = surroundings_of(fog, curve);
        sg_apply_pipeline(look.grass);
        sg_bindings bound = {
            .views = { look.surface_view, look.ground_view, look.ground_view },
            .samplers[0] = look.surface_sampler,
        };
        if (facets) {
            bound.vertex_buffers[0] = look.clump_buffer;
        }
        sg_apply_bindings(&bound);
        sg_apply_uniforms(0, &SG_RANGE(draw));
        sg_apply_uniforms(1, &(sg_range){ sky, sizeof *sky });
        sg_apply_uniforms(2, &SG_RANGE(around));
        sg_apply_uniforms(3, &SG_RANGE(look.uniforms));
        sg_apply_uniforms(4, &SG_RANGE(look.uniforms));
        if (facets) {
            sg_draw(0, CLUMP_VERTICES, look.clumps_drawn);
        } else {
            sg_draw(0, GRASS_VERTICES, GRASS_CELLS * GRASS_CELLS * GRASS_TUFTS);
        }
    }
    gpu_span_end(GPU_SPAN_TUFTS);
    gpu_span_begin(GPU_SPAN_SKY);
    if (look_has(LOOK_SKY)) {
        const float *f = camera->forward;
        float length = sqrtf(f[0] * f[0] + f[2] * f[2]);
        float right[3] = { -f[2] / length, 0, f[0] / length };
        float up[3] = { right[1] * f[2] - right[2] * f[1], right[2] * f[0] - right[0] * f[2],
                        right[0] * f[1] - right[1] * f[0] };
        float tall = tanf(camera->fov_y / 2);
        SkyView view = {};
        for (int i = 0; i < 3; i++) {
            view.right[i] = right[i] * tall * aspect;
            view.up[i] = up[i] * tall;
            view.forward[i] = f[i];
        }
        sg_apply_pipeline(look.sky);
        sg_apply_bindings(&(sg_bindings){
            .views = { look.surface_view, look.ground_view },
            .samplers[0] = look.surface_sampler,
        });
        sg_apply_uniforms(0, &SG_RANGE(view));
        sg_apply_uniforms(1, &(sg_range){ sky, sizeof *sky });
        sg_apply_uniforms(2, &SG_RANGE(look.uniforms));
        sg_draw(0, 3, 1);
    }
    gpu_span_end(GPU_SPAN_SKY);
}

static void draw_over(sg_pipeline pipeline, sg_view from, sg_view glow, const float step_by[4], bool toned)
{
    sg_apply_pipeline(pipeline);
    sg_apply_bindings(&(sg_bindings){ .views = { from, glow }, .samplers[0] = look.linear });
    if (step_by != nullptr) {
        sg_apply_uniforms(0, &(sg_range){ step_by, 16 });
    }
    if (toned) {
        sg_apply_uniforms(1, &SG_RANGE(look.uniforms));
    }
    sg_draw(0, 3, 1);
}

static void begin_post(sg_view to)
{
    sg_begin_pass(&(sg_pass){
        .action.colors[0].load_action = SG_LOADACTION_DONTCARE,
        .attachments.colors[0] = to,
        .label = "look post",
    });
}

static void draw_composed(sg_pipeline pipeline, const WorldTarget *target)
{
    draw_over(pipeline, target->colour_texture, look.glow_texture[0],
              (float[4]){ look.parts[LOOK_BLOOM], look.parts[LOOK_TONE], 1.0f / (float)target->width,
                          1.0f / (float)target->height }, true);
}

/* Whether something is laid on the picture as the window takes it. */
static bool look_posts(void)
{
    return look_has(LOOK_BLOOM) || look_has(LOOK_TONE) || look_has(LOOK_SMOOTH_EDGES);
}

void look_post(const WorldTarget *target)
{
    gpu_span_begin(GPU_SPAN_POST);
    if (look_has(LOOK_BLOOM)) {
        begin_post(look.glow_attachment[0]);
        draw_over(look.bright, target->colour_texture, (sg_view){}, nullptr, false);
        sg_end_pass();
        begin_post(look.glow_attachment[1]);
        draw_over(look.blur, look.glow_texture[0], (sg_view){}, (float[4]){ GLOW_SHARE / (float)target->width, 0, 0, 0 }, false);
        sg_end_pass();
        begin_post(look.glow_attachment[0]);
        draw_over(look.blur, look.glow_texture[1], (sg_view){}, (float[4]){ 0, GLOW_SHARE / (float)target->height, 0, 0 }, false);
        sg_end_pass();
    }
    gpu_span_end(GPU_SPAN_POST);
}

/* --- What it costs. --- */

constexpr int FIRST_SPAN = GPU_SPAN_TUFTS;
constexpr int OWN_SPANS = GPU_SPANS - FIRST_SPAN;
constexpr int MOST_TIMES = 8192;
static struct {
    float us[OWN_SPANS][MOST_TIMES];
    int count[OWN_SPANS];
} times_of;

void look_take_times(const GpuTimes *times)
{
    for (int span = 0; look_on() && span < OWN_SPANS; span++) {
        if (times->timed[FIRST_SPAN + span] && times_of.count[span] < MOST_TIMES) {
            times_of.us[span][times_of.count[span]++] = (float)times->ns[FIRST_SPAN + span] / 1000;
        }
    }
}

void look_forget_times(void)
{
    memset(times_of.count, 0, sizeof times_of.count);
}

static int compare_times(const void *a, const void *b)
{
    float x = *(const float *)a, y = *(const float *)b;
    return (x > y) - (x < y);
}

void look_report_times(void)
{
    static const char *const SPANS[] = { "tufts", "sky", "post", "figures" };
    for (int span = 0; span < OWN_SPANS; span++) {
        int count = times_of.count[span];
        if (count == 0) {
            continue;
        }
        float *us = times_of.us[span], sum = 0;
        qsort(us, (size_t)count, sizeof *us, compare_times);
        for (int i = 0; i < count; i++) {
            sum += us[i];
        }
        printf("look: gpu-%s mean %.0f p99 %.0f us, %d counted\n", SPANS[span], (double)(sum / (float)count),
               (double)us[(count - 1) * 99 / 100], count);
    }
}

sg_image look_shown(const WorldTarget *target)
{
    if (!look_posts()) {
        return target->colour;
    }
    begin_post(look.shown_attachment);
    draw_composed(look.compose, target);
    sg_end_pass();
    return look.shown;
}

bool look_show(const WorldTarget *target)
{
    if (look_posts()) {
        draw_composed(look.window, target);
    }
    return look_posts();
}

/* --- The lab. --- */

enum { LAB_SHOTS = 32 };

static struct {
    const char *dir;
    bool read;
    /* What was asked and is not done: the shots, which is at hand and since when. */
    bool working;
    struct {
        char path[512];
        float eye[3], target[3];
        float fov_y; /* in radians, or 0 for the view's own */
        int only[3]; /* of the figures before the second, only the first and each so many-th after it are drawn; 0 for all */
    } shots[LAB_SHOTS];
    int count, at, frames;
    uint64_t since_ms;
    uint64_t wait_ms;
    bool draws;
} lab;

bool look_lab_on(void)
{
    if (!lab.read) {
        lab.read = true;
        lab.dir = getenv("MORK_LOOK_LAB");
    }
    return lab.dir != nullptr;
}

bool look_lab_idle(void)
{
    return look_lab_on() && !lab.working && lab.frames > 0;
}

/* A height of a shot: in metres, or with a leading `+` over the field's drawn ground at the place. */
static float lab_height(const char *word, float x, float z)
{
    float value = strtof(word, nullptr);
    return word[0] == '+' ? value + (float)mork_look_floor((double)x * 2, (double)z * 2, 1e6) / 2 : value;
}

static bool lab_take(bool *quit)
{
    char path[1024], line[4096];
    snprintf(path, sizeof path, "%s/ask", lab.dir);
    FILE *file = fopen(path, "r");
    if (file == nullptr) {
        return false;
    }
    char parts[1024] = "", tune[4096] = "";
    static char field[256];
    static char kept_parts[1024];
    static char heights[LAB_SHOTS][2][32];
    int only[3] = {};
    lab.count = lab.at = 0;
    lab.wait_ms = 400;
    while (fgets(line, sizeof line, file) != nullptr) {
        line[strcspn(line, "\n")] = '\0';
        if (strncmp(line, "parts ", 6) == 0) {
            snprintf(kept_parts, sizeof kept_parts, "%s", line + 6);
        } else if (strncmp(line, "tune ", 5) == 0) {
            snprintf(tune, sizeof tune, "%s", line + 5);
        } else if (strncmp(line, "figures ", 8) == 0) {
            load_figures(line + 8);
        } else if (strncmp(line, "field", 5) == 0) {
            snprintf(field, sizeof field, "%s", line + 5 + (line[5] == ' '));
        } else if (strncmp(line, "wait ", 5) == 0) {
            lab.wait_ms = strtoull(line + 5, nullptr, 10);
        } else if (strncmp(line, "only ", 5) == 0) {
            sscanf(line + 5, "%d %d %d", &only[0], &only[1], &only[2]);
        } else if (strcmp(line, "quit") == 0) {
            *quit = true;
        } else if (strncmp(line, "shot ", 5) == 0 && lab.count < LAB_SHOTS) {
            float *e = lab.shots[lab.count].eye, *t = lab.shots[lab.count].target;
            float degrees = 0;
            if (sscanf(line + 5, "%511s %f %31s %f %f %31s %f %f", lab.shots[lab.count].path, &e[0],
                       heights[lab.count][0], &e[2], &t[0], heights[lab.count][1], &t[2], &degrees) >= 7) {
                lab.shots[lab.count].fov_y = degrees * 3.14159265f / 180;
                memcpy(lab.shots[lab.count].only, only, sizeof only);
                lab.count++;
            }
        }
    }
    fclose(file);
    remove(path);
    snprintf(path, sizeof path, "%s/done", lab.dir);
    remove(path);
    snprintf(parts, sizeof parts, "%s", kept_parts);
    if (parts[0] != '\0') {
        take_parts(parts);
    }
    look_tune_take(look.tune, look.parts[LOOK_COLD_BLEAK], tune);
    if (look_field_on() && !*quit) {
        take_field(field);
    }
    for (int i = 0; i < lab.count; i++) {
        float *e = lab.shots[i].eye, *t = lab.shots[i].target;
        e[1] = lab_height(heights[i][0], e[0], e[2]);
        t[1] = lab_height(heights[i][1], t[0], t[2]);
    }
    return true;
}

/* The study's pipelines anew, from the shaders as they are now. */
static void remake(void)
{
    const sg_pipeline old[] = { look.sky, look.grass, look.figures, look.compose, look.window, look.field_pipeline };
    for (size_t i = 0; i < sizeof old / sizeof *old - (look_field_on() ? 0 : 1); i++) {
        sg_destroy_shader(sg_query_pipeline_desc(old[i]).shader);
        sg_destroy_pipeline(old[i]);
    }
    if (!make_world_pipelines()) {
        fprintf(stderr, "look: a shader of the lab's does not build\n");
    }
    look.compose = make_compose(WORLD_COLOUR_FORMAT);
    look.window = make_compose(_SG_PIXELFORMAT_DEFAULT);
    look.built = false;
    look.facets_ms = look.began_ms = 0;
}

void look_lab_place(Camera *camera, bool playable, bool *remade, bool *quit)
{
    if (!lab.working) {
        if (!playable || !lab_take(quit)) {
            sleep_ms(playable ? 60 : 5);
            return;
        }
        remake();
        *remade = true;
        lab.working = lab.count > 0;
        lab.frames = 0;
        lab.since_ms = now_ms();
    }
    if (!lab.working) {
        return;
    }
    const float *eye = lab.shots[lab.at].eye, *target = lab.shots[lab.at].target;
    memcpy(look.only, lab.shots[lab.at].only, sizeof look.only);
    float length = 0;
    static float own_fov_y;
    own_fov_y = own_fov_y == 0 ? camera->fov_y : own_fov_y;
    camera->fov_y = lab.shots[lab.at].fov_y > 0 ? lab.shots[lab.at].fov_y : own_fov_y;
    for (int i = 0; i < 3; i++) {
        float chunk = floorf(eye[i] / MORK_CHUNK_EDGE_METRES);
        camera->eye.chunk[i] = (int32_t)chunk;
        camera->eye.offset[i] = eye[i] - chunk * MORK_CHUNK_EDGE_METRES;
        camera->forward[i] = target[i] - eye[i];
        length += camera->forward[i] * camera->forward[i];
    }
    for (int i = 0; i < 3; i++) {
        camera->forward[i] /= sqrtf(length);
    }
    lab.frames++;
}

bool look_lab_draws(void)
{
    /* Once the view is whole, its pages have rested for the wait and the facets stand on them. */
    uint64_t rested = look.changed_ms > lab.since_ms ? look.changed_ms : lab.since_ms;
    lab.draws = lab.working && lab.frames >= 3 && now_ms() - rested >= lab.wait_ms
             && (look.whole || look_field_on()) && !look_unbuilt();
    return lab.draws;
}

const char *look_lab_shot(void)
{
    if (!lab.draws) {
        return nullptr;
    }
    lab.draws = false;
    static char path[512];
    memcpy(path, lab.shots[lab.at].path, sizeof path);
    lab.at++;
    lab.since_ms = now_ms();
    lab.frames = 1;
    if (lab.at == lab.count) {
        lab.working = false;
    }
    return path;
}

void look_lab_done(void)
{
    char path[1024];
    snprintf(path, sizeof path, "%s/done", lab.dir);
    FILE *file = lab.working ? nullptr : fopen(path, "w");
    if (file != nullptr) {
        fclose(file);
    }
}
