# The capture: what the client gives the GPU

The port's window draws mork's ground before Blood can make a mesh. The shaders read more than a
mesh (pages and headers made in the core, runs chosen by the client's cull, light and colours that
arrive as uniforms), so this folder holds all of it, and `replay.c` is the least program that draws
from it. The window is timed against that program.

What a capture holds is the game's private content: it is never committed. The port's scratch folder
keeps the ones it is judged against, and `SHA256SUMS*` name their files. A new capture does not
repeat those bytes: which frame a streamed chunk arrives in, and which pages it takes, vary from run
to run.

## Taking and drawing one

    MORK_MEASURED_VIEW=reference-machine mise x -- mise run build
    mise x -- tools/blood/capture/capture.sh <folder>
    mise x -- tools/blood/capture/replay.sh <folder> <output folder>
    mise x -- tools/blood/capture/replay.sh <folder> <output folder> --wrong faces

The stills, which are compared and not timed:

    sets=$MORK_OUT/content-reference-machine
    cp -r $sets/glow-slates <noon set>
    mise x -- jq '.day.start_hour = 12' $sets/glow-slates/time.json > <noon set>/time.json
    mise x -- tools/blood/capture/capture.sh <folder> glow-slates --still
    mise x -- tools/blood/capture/capture.sh <folder> <noon set> --still
    mise x -- tools/blood/capture/capture.sh <folder> cracks-look-night --still

Both scripts draw in software under a virtual X server. `replay` exits 1 where a picture is more than
2 of 255 from the client's. Three switches show what it sees: `--wrong <uniform>` sets one uniform
wrongly (the first three numbers of each of its vectors times 0.9, or less one for integers),
`--without <program>` leaves out a program's draw, and `--unlit <program>` gives a program no carried
light. A program is named as its files are, as `terrain_ladders`.

To time the flight on a real GPU, copy `<output folder>/replay` and the capture there and run
`replay <folder> <output folder>`. It asks for a swap interval of 1, as the port's window is timed
paced by the display, or of 0 with `--unpaced`. It prints the one in force at the start and again
with the medians, marked where it is not the one asked for or not known: Mesa's `vblank_mode`
variable overrides either, and a virtual X server has no extension that sets or tells it.

| Capture | Set and viewpoint | Frames |
|---|---|---|
| `new-ground` | `trial-new-ground`, its measured viewpoint `horizon` (the one `harness run frame-unsynced trial-new-ground` times) | 301 |
| `glow-slates` | `glow-slates`, `near`: a roof's slates at midnight under the player's glowstick | 1 |
| `glow-slates-noon` | the same at noon | 1 |
| `cracks-look-night` | `cracks-look-night`, `ladder-near`: a ladder and brick walls at midnight under the player's lamp. Its cracks are given by a client's `--cracks`, and so it has none here | 1 |

All are at the reference machine's view of 128 m, 1280 by 720. Frame 0 is the camera at the
viewpoint once the view is whole. Frames 1 to 300 fly 120 m along the level part of that look while
it swings 0.5 rad to either side once (`flown` in `client/src/capture.c`).

Left out of both pictures: plants, actors, beams, the mark on the block aimed at and the UI. A world
with cracks is refused, as its runs and grids are not captured frame by frame.

## The Blood client beside it

    mise x -- tools/blood/capture/window.sh <folder of the four captures> <output folder>

It draws every capture with the Blood client, and with the faults that the table below calls red. `client replay` takes
`replay`'s own switches and prints its lines, so that the two are timed by the same words.

To time it elsewhere, copy `client` from the folder `mise run blood:build client.main` names, beside `replay` and the
capture. It needs glibc 2.38 and SDL 3 (`libSDL3.so.0`), which Debian 13 has as `libsdl3-0`. Set
`SDL_VIDEO_DRIVER=x11` there: the C program is an X program, and a Wayland window is paced another way.

## What the pictures cover

A picture compares only what can be seen in it. A program that draws no run, runs that are hidden
behind others or out of view, and a light never listed or falling on nothing in view are not
compared, however many `replay` counts. A part is compared where leaving it out turns a picture red.

A red cell gives the largest difference of 255 and the pixels, of 921,600, over the bound.

| | `new-ground` | `glow-slates` | `glow-slates-noon` | `cracks-look-night` |
|---|---|---|---|---|
| `--without terrain_plain` | red: 200, 276,631 to 288,462 | red: 16, 125 | red: 160, 135 | red: 36, 882,360 |
| `--without terrain_ladders` | green | green | green | red: 36, 39,240 |
| `--without terrain_trim` | green | red: 15, 386,346 | red: 67, 768,497 | green |
| `--unlit terrain_plain` | green | green (2 of 255) | green | red: 7, 5,032 |
| `--unlit terrain_ladders` | green | green | green | red: 7, 1,726 |
| `--unlit terrain_trim` | green | red: 13, 64,521 | green | green |
| `--wrong`, red | `faces`, `fog` | `carried_count` | `trim_colours` | `carried_count` |

So ladders, and carried light on plain faces, are compared by `cracks-look-night` alone, and carried
light on trim by `glow-slates` alone. A trim colour 10 % wrong is too little to see in the night's
trim, and the glowstick is lost in the noon's light. Only `new-ground` flies, and so only it compares
pages streamed and the cull as the camera moves.

No capture draws cracks (the cracked and cracked trim programs, `crack_faces`, grids other than the
empty one) or beams, so a fault there stays green.

## Files

Everything is little-endian and packed, `u32`, `i32`, `f32` and `u8`. `client/src/capture.c` writes
every file; `replay.c` reads every file. "Made in" is where the bytes come from, "read by" what the
client does with them.

### `setup.bin`, 100 bytes

| Offset | Type | Field | Here |
|---|---|---|---|
| 0 | u32 | magic `MKCP` | |
| 4 | u32 | version | 1 |
| 8 | u32 2 | render width, height | 1280, 720 |
| 16 | u32 2 | window width, height | 1280, 720 |
| 24 | u32 | `page_count`, pages in each terrain buffer | 33232 |
| 28 | u32 | `page_quads`, quads a page | 64 |
| 32 | u32 | `quad_words`, u32s a quad | 4 |
| 36 | u32 | `run_quads`, quads a run | 16 |
| 40 | u32 | `header_ints`, i32s a page header | 4 |
| 44 | u32 | `sector_capacity`, most sectors | 15925 |
| 48 | u32 | `light_slots` | 31 |
| 52 | u32 | `light_bytes`, a slot's grid | 17388 |
| 56 | u32 | `block_kinds` | 64 |
| 60 | u32 | `trim_colours` | 64 |
| 64 | u32 | `crack_stages` | 3 |
| 68 | u32 | `crack_grids` | 129 |
| 72 | u32 | `crack_grid_words`, u32s a grid | 256 |
| 76 | u32 | `crack_side`, a crack texture's edge | 64 |
| 80 | u32 | `crack_layers` | 192 |
| 84 | u32 | `frames` | 301; a still's 1 |
| 88 | f32 3 | letterbox colour, round the world in the window | |

Made in: `capture_init`, `capture_screen`, `capture_terrain`, `capture_draw`,
`capture_crack_faces`. The constants are those of `mork_core.h`.

### `program_<name>.vert.glsl`, `.frag.glsl`

Each stage's source as it is joined at run time, its `#version` line first; compile it as it is.

| `<name>` | Draws | Made in | Read by |
|---|---|---|---|
| `terrain_plain` | every other page | `make_pipeline` in `terrain.c`, from its own literals, `sky.h`, `carried.h`, `beams.h`, `light_check.h` and the generated header's constants | `sg_make_shader` there |
| `terrain_cracked` | pages of chunks with cracks | as above | |
| `terrain_ladders` | ladders' faces, with `discard` | as above | |
| `terrain_trim` | buildings' trim | as above | |
| `terrain_cracked_trim` | trim of chunks with cracks | as above | |
| `window` | the world onto the window | `BLIT_VS`, `BLIT_FS` in `world_target.c` | `make_blit_pipeline` |

No stage has a vertex attribute: a vertex stage reads `gl_VertexID`, `gl_InstanceID` and storage
buffers. There is no sky program: the sky is the world pass's clear colour, and the terrain's fog
reads the sky's uniforms.

### The blocks that hold still

Each is set whole, as the uniforms named, each `vec4` (`glUniform4fv`) unless said.

| File | Uniform | Count | Holds | Made in (`terrain.c`) |
|---|---|---|---|---|
| `paint.bin` | `colours` at 0 | 64 | a block kind's colour, linear, and alpha | `paint_of` |
| | `dirts` at 1024 | 64 | its dirt colour, linear, and its tone spread | `paint_of` |
| `trim.bin` | `trim_colours` | 64 | a trim colour, linear | `trim_of` |
| `cracks.bin` | `crack_colour` at 0 | 1 | linear | `cracks_of` |
| | `crack_stages` at 16 | 3 | opacity, half line width in voxels, density, 0 | `cracks_of` |

A program gets each of these, as each uniform below, where it has a location for it
(`glGetUniformLocation`). Read by: the fragment stages.

`crack_grids.bin`: `crack_grids` grids of `crack_grid_words` u32s, the storage buffer at binding 5.
Made in `upload_cracks` from `mork_core_crack_grids` (`capi/src/ffi.rs`); here all zero, and read by
the ladders' fragment stage all the same, which looks up the empty grid 0.

`crack_faces.bin`: `crack_side` by `crack_side` RGBA8 texels for each of `crack_layers` layers, the
texture `crack_faces`. Made in `crack_pattern_make` (`crack_pattern.c`), read by the crack code of
the cracked, ladders and cracked trim fragment stages.

### `terrain.bin`, a record a frame

What the core's terrain changed by (`MorkTerrain`, made in `core/src/session.rs` and given by
`mork_core_terrain`; read by `terrain_cull_take` and `terrain_upload`). Frame 0 holds every live
page as if it had changed, so a reader starts from empty buffers.

| Type | Field |
|---|---|
| u32 | frame number |
| u32 | `count` of pages that changed |
| u32 | `sector_count` |
| u32 | `live_count` |
| u32 | 1 if `next_live` follows, which it does where it changed |
| u32 `count` | the pages' numbers, in no order |
| i32 `count` by 4 | their headers, in the same order |
| u32 `count` by 64 by 4 | their quads, in the same order |
| `sector_count` of 24 bytes | every sector: i32 `low[3]` (a chunk), u32 `first` (a page), u32 `pages`, u32 `trim_pages` |
| u32 `page_count` | `next_live`, the page after each in its sector's chain (only where flagged) |

A header is i32 x, y, z, the page's chunk, and a word: bits 0 to 5 one less than its quads; then six
bits for each of its four runs, a bit for each facing the run has (bit 6 + 6 run + face); bit 30, a
page of trim; bit 31, of ladders' faces (`page_header` in `core/src/session.rs`). A quad's four
words are the vertex stages' to decode (`core/src/world/mesh.rs`).

Pages and headers go to the storage buffers at bindings 0 and 1, each at its page's number. Sectors
and `next_live` stay on the CPU: the cull walks them.

### `lights.bin`, a record a frame

| Type | Field |
|---|---|
| u32 | frame number |
| u32 | `count` of slots to upload |
| `count` of 4 + `light_bytes` | u32 slot, then its grid |

A slot's grid goes to the storage buffer at binding 3, at slot times `light_bytes`. Made in
`mork_core_light_slots`; read by `carried_upload` and, on the GPU, `CARRIED_GLSL` in `carried.h`.

### `frames.bin`, a record a frame

| Type | Field | Made in |
|---|---|---|
| u32 | frame number | |
| f32 | aspect | `world_aspect` |
| 48 bytes | camera: i32 `chunk[3]`, f32 `offset[3]` (metres from the chunk's lowest corner), f32 `forward[3]`, f32 `fov_y` (radians), f32 `near`, f32 `far` | `flown`, `see_to` |
| f32 4 | the world pass's clear colour | `draw_world` |
| 96 bytes | block of the vertex stage, below | `terrain_draw` |
| 64 bytes | block of the terrain's light | `light_of`, `see_to` |
| 32 bytes | block of the sky | `sky_uniforms` in `sky.c` |
| 1520 bytes | block of the carried lights | `carried_seen` |
| 2496 bytes | block of the beams, all zero | |
| u32 5 | runs listed: plain, cracked, ladders, trim, cracked trim | `terrain_cull_list` |
| u32 each | the five lists of runs, in that order, nearest first | `terrain_cull_list` |

The camera and aspect are the cull's input; the lists are its output, and `replay.c` checks its own
against them. A run is its page's number times 4 plus the run's number in the page, with the
chunk's grid of cracks from bit 20 up (0 here).

The blocks' uniforms, by byte offset in the block (`n` is `light_slots`):

| Block | Uniform | Type | Count | Offset | Holds |
|---|---|---|---|---|---|
| vertex | `view_proj` | mat4, column-major | 1 | 0 | from the eye, as `camera_view_projection` makes it |
| | `eye_chunk` | ivec4 | 1 | 64 | the camera's chunk |
| | `eye_offset` | vec4 | 1 | 80 | its place in it, metres |
| light | `fog` | vec4 | 1 | 0 | start and end in metres, the share of the depth over which haze turns to sky |
| | `curve` | vec4 | 1 | 16 | light curve's exponent, an occluded corner's share, most light |
| | `faces` | vec4 | 2 | 32 | each facing's shade; both stages read it |
| sky | `sky` | vec4 | 1 | 0 | colour, sRGB, and sky light's share |
| | `sky_light` | vec4 | 1 | 16 | hue, sRGB, and the sky's floor |
| carried | `carried_eye` | vec4 | 1 | 0 | camera's offset in voxels |
| | `carried_count` | ivec4 | 1 | 16 | lights listed |
| | `carried_at` | ivec4 | n | 32 | grid's lowest corner and slot |
| | `carried_colour` | vec4 | n | 32 + 16 n | |
| | `carried_reach` | vec4 | n | 32 + 32 n | |
| beams | `beam_count` | ivec4 | 1 | 0 | |
| | `beam_eye`, `beam_look` | vec4 | n | 16, 16 + 16 n | |
| | `beam_frame`, `beam_origin` | ivec4 | n | 16 + 32 n, 16 + 48 n | |
| | `beam_colour` | vec4 | n | 16 + 64 n | |

A uniform a program does not use has no location, and is passed over.

### `client_0000.png`, `client_0100.png`, `client_0200.png`, `client_0300.png`

The client's world target in those frames (a still has the first alone), read back and written as
`--viewpoint-shots` writes (`take_shots` in `window_main.c`, `png.c`): RGB, top row first, stored
blocks.

## The OpenGL a frame makes

A 4.3 core context. The client goes through sokol (`sg_*`); these are the calls its GL backend
makes for them, and `replay.c` makes them itself.

Once:

- One vertex array, bound, with no attribute. `GL_UNPACK_ALIGNMENT` 1.
- Storage buffers (`GL_DYNAMIC_COPY`), each with two staging buffers (`GL_STREAM_DRAW`), written in
  turn a frame at a time:

| Binding | Buffer | Bytes |
|---|---|---|
| 0 | quads | `page_count` 1024 |
| 1 | headers | `page_count` 16 |
| 2 | drawn runs, one buffer for each of the five programs | `page_count` 16 |
| 3 | carried lights' grids | `light_slots` `light_bytes` |
| 4 | beams' boxes: unread while `beam_count` is 0, so any buffer | |
| 5 | crack grids | `crack_grids` `crack_grid_words` 4 |

- `crack_faces`: `GL_TEXTURE_2D_ARRAY`, `GL_RGBA8`, one level; a sampler
  `GL_LINEAR_MIPMAP_NEAREST` / `GL_LINEAR`, clamp to edge; unit 0.
- The world target: a framebuffer with an `GL_RGBA8` texture and a `GL_DEPTH_COMPONENT32F` texture,
  one level each; a sampler for the colour as above; the window program's `world` is unit 0.

Each frame, in this order:

1. The window, cleared before anything else of the frame: a driver waits for the screen in the first
   call that draws to it, and so the wait cannot land inside the upload (`client/src/gpu.h`).
   Framebuffer 0, `GL_FRAMEBUFFER_SRGB` off, viewport and scissor whole, `glClearBufferfv` of the
   letterbox colour.
2. Upload. Sort the changed pages' numbers, then for each run of consecutive ones:
   `glBufferSubData` to the quads' and headers' staging at the pages' offset, all writes first, then
   `glCopyBufferSubData` to the same offset. The carried slots likewise, and in the first frame the
   crack grids. Then each list of runs the cull gave, from offset 0, where it is not empty (the
   client culls every frame). The client also makes `glMemoryBarrier(GL_BUFFER_UPDATE_BARRIER_BIT)`
   before each copy, as sokol does for a copy into a storage buffer (`_sg_gl_copy_buffer_to_buffer`
   in `sokol_gfx.h`). No shader writes a buffer, so `replay` leaves it out, and the window may.
3. The world pass: the world's framebuffer, viewport and scissor its size, colour mask all, depth
   mask on, clear colour to the frame's clear colour and depth to 1.
4. The terrain, programs in the order cracked trim, trim, cracked, plain, ladders, a program with no
   run skipped. State: depth test `GL_LESS` with writes; cull `GL_BACK`, front `GL_CCW`; no blend;
   the default (last) provoking vertex, which the flat outputs rest on. Bindings 0 to 4, binding 2
   that program's list; for cracked, ladders and cracked trim also binding 5, `crack_faces` and its
   sampler. Every uniform of the program's blocks. Then
   `glDrawArraysInstanced(GL_TRIANGLE_STRIP, 0, 4, runs run_quads)`, or for the trim programs
   `glDrawArraysInstanced(GL_TRIANGLES, 0, 3, runs run_quads)`.
5. The window pass: framebuffer 0, `GL_FRAMEBUFFER_SRGB` off, no clear. Viewport: the world as
   large as it fits with its shape kept, centred, its corner and size from the top left each
   truncated to whole pixels (`world_target_blit`). Depth `GL_ALWAYS` without
   writes, no cull, no blend. Unit 0 the world's colour and its sampler.
   `glDrawArrays(GL_TRIANGLES, 0, 3)`. The client then draws its UI, and swaps.

sokol also leaves enabled `GL_DEPTH_TEST`, `GL_SCISSOR_TEST`, `GL_DITHER`, `GL_MULTISAMPLE`,
`GL_PROGRAM_POINT_SIZE` and seamless cube maps, and enables `GL_FRAMEBUFFER_SRGB` for the world
pass; none changes a pixel of these targets.

## What `replay` times

A line a frame, in microseconds, then the median, 99th of 100, least and most of frames 1 to 300.
Frame 0 uploads every page and is left out. The queries are read after the last frame, so none holds
up the flight. The graphics card's times of a software renderer mean nothing (0.0 is among them).

| Column | What | Clock |
|---|---|---|
| cull | `terrain_cull_take` and `terrain_cull_list` | the thread's CPU |
| upload | step 2, the sort of the changed pages with it | the thread's CPU |
| draw calls | steps 1 and 3 to 5, without the swap | the thread's CPU; a software renderer runs vertex stages inside these calls |
| gpu terrain | step 4 | `GL_TIMESTAMP` |
| gpu window pass | step 5 | `GL_TIMESTAMP` |
