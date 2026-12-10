#ifndef MORK_CLIENT_CARRIED_H
#define MORK_CLIENT_CARRIED_H

#include <stdint.h>

#include "camera.h"
#include "carried_tiles.h"
#include "mork_core.h"
#include "sokol_gfx.h"

/* The carried lights (slice/night DESIGN part 3, "The picture"): the GPU mirrors the core's light
   slots one to one in a storage buffer, each slot's grid and its pooled copies, copying through a
   staging buffer only the slots the core says were published since it last took them. Each frame
   the client lists the slots whose grid meets the view, with their corners relative to the
   camera's chunk, bins them by tile of the picture (carried_tiles.h) past the slots in the same
   buffer, and the world's shaders sample the grids of the lights their tile holds. The mirror is
   sized for every slot and every tile at init (D-PSG42SGCEEZ762OS). GL only, as the terrain is: its
   shaders read storage buffers. */

/* The most tiles the picture takes, CARRIED_TILE pixels square each: a picture 4096 pixels square. */
#define CARRIED_TILES_MOST (256 * 256)

/* The storage buffer's binding in each shader that samples the grids, past the terrain's three. */
#define CARRIED_BINDING 3

/* The frame's carried lights as the fragment stages take them: one uniform block, laid out as
   CARRIED_GLSL declares it. */
typedef struct CarriedUniforms {
    /* The camera's offset in its chunk, in voxels. */
    float eye[4];
    /* How many lights are listed, then the tiles across the picture. */
    int32_t count[4];
    /* Each listed light's grid's lowest corner, in voxels from the camera's chunk's lowest corner,
       and its slot. */
    int32_t at[MORK_LIGHT_SLOTS][4];
    /* Each listed light's colour, sRGB, of full value. */
    float colour[MORK_LIGHT_SLOTS][4];
    /* Each listed light's reach: the middle of its grid's centre voxel, in voxels from the camera's
       chunk's lowest corner, and the most voxels any lit one is from the centre voxel, counted along
       the axes. A fragment farther than that, with the margin its reads take, is left dark by the
       light without reading its grid: one test of a vector a light. */
    float reach[MORK_LIGHT_SLOTS][4];
} CarriedUniforms;

/* The uniform block's members, for a shader's description. */
#define CARRIED_UNIFORMS(first)                                                                                        \
    [(first)] = { .type = SG_UNIFORMTYPE_FLOAT4, .glsl_name = "carried_eye" },                                        \
    [(first) + 1] = { .type = SG_UNIFORMTYPE_INT4, .glsl_name = "carried_count" },                                    \
    [(first) + 2] = { .type = SG_UNIFORMTYPE_INT4, .array_count = MORK_LIGHT_SLOTS, .glsl_name = "carried_at" },      \
    [(first) + 3] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_LIGHT_SLOTS, .glsl_name = "carried_colour" }, \
    [(first) + 4] = { .type = SG_UNIFORMTYPE_FLOAT4, .array_count = MORK_LIGHT_SLOTS, .glsl_name = "carried_reach" }

#define CARRIED_TEXT(x) #x
#define CARRIED_VALUE(x) CARRIED_TEXT(x)

/* The grids' storage and the frame's lights, and how a fragment samples them; after SKY_GLSL, whose
   `brightness` it uses. `carried_cell` is a light's level at a cell of its copy pooled `pooled`
   steps coarser than every voxel (0 the grid itself), cells counted from the copy's first, and 0
   past the copy. `carried_tint` gathers a source of light at `level` in `colour` into the brightest
   colour drawn (`tint`) and the brightest light's encoded brightness (`most`): divided by `most`,
   `tint` is the hue each channel takes, the brightest source's channels, or another's where it is
   brighter in that channel. Every colour has a full channel, so the hue never darkens the brightest
   level: the picture takes the sources' brightest light channel by channel. The listed lights come
   by colour, so a shader gathers a run of one colour once, at the run's brightest level: brightness
   rises with the level, so that is what gathering each light gives. `carried_mask` is the lights the
   fragment's tile may show, a bit each, lowest first, so a run of one colour is still together. */
#define CARRIED_GLSL                                                                                                   \
    "const int CARRIED_SIDE = " CARRIED_VALUE(MORK_CARRIED_GRID_SIDE) ";\n"                                            \
    "const uint CARRIED_WORDS = " CARRIED_VALUE(MORK_CARRIED_LIGHT_BYTES) "u / 4u;\n"                                             \
    "const int POOLED_SIDES[3] = int[3](CARRIED_SIDE, " CARRIED_VALUE(MORK_POOLED_SIDE_1) ", " CARRIED_VALUE(          \
        MORK_POOLED_SIDE_2) ");\n"                                                                                     \
    "const uint POOLED_AT[3] = uint[3](0u, " CARRIED_VALUE(MORK_POOLED_OFFSET_1) "u, " CARRIED_VALUE(                  \
        MORK_POOLED_OFFSET_2) "u);\n"                                                                                  \
    "layout(std430, binding = " CARRIED_VALUE(CARRIED_BINDING) ") readonly buffer Carried { uint carried[]; };\n"      \
    "uniform vec4 carried_eye;\n"                                                                                      \
    "uniform ivec4 carried_count;\n"                                                                                   \
    "uniform ivec4 carried_at[" CARRIED_VALUE(MORK_LIGHT_SLOTS) "];\n"                                                 \
    "uniform vec4 carried_colour[" CARRIED_VALUE(MORK_LIGHT_SLOTS) "];\n"                                              \
    "uniform vec4 carried_reach[" CARRIED_VALUE(MORK_LIGHT_SLOTS) "];\n"                                              \
    "const int CARRIED_TILE = " CARRIED_VALUE(CARRIED_TILE) ";\n"                                                       \
    "const uint CARRIED_TILES = " CARRIED_VALUE(MORK_LIGHT_SLOTS) "u * CARRIED_WORDS;\n"                               \
    "uint carried_mask() {\n"                                                                                          \
    "  ivec2 tile = ivec2(gl_FragCoord.xy) / CARRIED_TILE;\n"                                                         \
    "  return carried[CARRIED_TILES + uint(tile.x + carried_count.y * tile.y)];\n"                                     \
    "}\n"                                                                                                              \
    "float carried_cell(int light, int pooled, ivec3 cell) {\n"                                                        \
    "  int side = POOLED_SIDES[pooled];\n"                                                                             \
    "  if (any(lessThan(cell, ivec3(0))) || any(greaterThanEqual(cell, ivec3(side)))) {\n"                             \
    "    return 0.0;\n"                                                                                                \
    "  }\n"                                                                                                            \
    "  uint at = POOLED_AT[pooled] + uint(cell.x + side * (cell.z + side * cell.y));\n"                                \
    "  uint word = carried[uint(carried_at[light].w) * CARRIED_WORDS + (at >> 2)];\n"                                  \
    "  return float(word >> (8u * (at & 3u)) & 255u);\n"                                                               \
    "}\n"                                                                                                              \
    "void carried_tint(inout vec3 tint, inout float most, vec4 curve, float level, vec3 colour) {\n"                   \
    "  if (level > 0.0) {\n"                                                                                           \
    "    float encoded = pow(brightness(curve, level), 1.0 / GAMMA);\n"                                                \
    "    tint = max(tint, colour * encoded);\n"                                                                        \
    "    most = max(most, encoded);\n"                                                                                 \
    "  }\n"                                                                                                            \
    "}\n"

typedef struct CarriedLights {
    sg_buffer grids;
    sg_buffer staging;
    sg_view grids_view;
    /* Each slot as last uploaded: the live ones, and their corners, colours and reach (`carried_reach`):
       the box of the grid's lit voxels from its corner, low then past high, and the most voxels a lit
       one is from the grid's centre along the axes, -1 when none is lit. */
    uint64_t live;
    int32_t corners[MORK_LIGHT_SLOTS][3];
    float colours[MORK_LIGHT_SLOTS][3];
    int32_t reach[MORK_LIGHT_SLOTS][7];
    /* The slots written to the staging buffer this frame, to copy once the tiles are written too. */
    uint64_t written;
    /* The picture's size, its tiles across and down, and the frame's lights by tile. */
    int32_t width, height, columns, rows;
    uint32_t masks[CARRIED_TILES_MOST];
} CarriedLights;

/* Makes room on the GPU for every slot's light and every tile of a picture `width` by `height`.
   False, after saying why on stderr, when the picture has more tiles than CARRIED_TILES_MOST or the
   GPU cannot hold them or refuses. */
bool carried_init(CarriedLights *lights, int32_t width, int32_t height);

/* Among the frame's uploads, outside any pass, while a session is held: writes the slots the core
   says were published to be copied by carried_frame, keeps which are live, and tells the core they
   are taken. They stay drawn after the session ends, as the terrain does. False, after saying why
   on stderr, when the core gives an error. */
bool carried_upload(CarriedLights *lights, MorkCore *core);

/* The source of a fragment stage that samples the grids: `before`, which ends with SKY_GLSL, then
   CARRIED_GLSL, then `after`, written into `out`, `capacity` bytes long. Joined at init, as C bounds
   the length of one string literal. Null, after saying why on stderr, when it does not fit. */
const char *carried_shader(char *out, size_t capacity, const char *before, const char *after);

/* A grid's reach, as CarriedLights keeps it, from its bytes. */
void carried_reach(const uint8_t *bytes, int32_t reach[7]);

/* The lights whose grid `camera` may see in a picture `aspect` times as wide as it is tall. */
CarriedUniforms carried_seen(const CarriedLights *lights, const Camera *camera, float aspect);

/* Among the frame's uploads, outside any pass, after carried_upload if it ran: the frame's lights
   (carried_seen), binned by tile, and the tiles and the slots written this frame copied to the GPU. */
CarriedUniforms carried_frame(CarriedLights *lights, const Camera *camera, float aspect);

#endif
