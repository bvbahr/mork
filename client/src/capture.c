#include "capture.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "crack_pattern.h"
#include "measure.h"
#include "platform.h"

/* The flight goes this far along the level part of the viewpoint's look, which takes the view past
   what is held at the start and streams new chunks in, and swings its look to either side once. */
constexpr float CAPTURE_FLIGHT_METRES = 120.0f;
constexpr float CAPTURE_SWING_RADIANS = 0.5f;
constexpr uint32_t CAPTURE_FLIGHT_FRAMES = 300;
/* Every frame this many apart is pictured, the first and last among them. */
constexpr uint32_t CAPTURE_SHOT_EVERY = 100;
/* The view has been whole this long before frame 0, so what streams in has settled. */
constexpr uint64_t CAPTURE_WHOLE_NS = 3 * NANOS_PER_SECOND;
constexpr uint64_t CAPTURE_LONGEST_WAIT_NS = 180 * NANOS_PER_SECOND;

constexpr uint32_t CAPTURE_MAGIC = 0x50434b4d; /* "MKCP" */
constexpr uint32_t CAPTURE_VERSION = 1;
constexpr size_t CAPTURE_PATH = 1024;
static_assert(CAPTURE_FLIGHT_FRAMES % CAPTURE_SHOT_EVERY == 0, "the last frame is pictured");

/* The files are these structs' bytes. */
static_assert(sizeof(Camera) == 48 && sizeof(MorkTerrainSector) == 24, "as the README lays them out");
static_assert(sizeof(TerrainLight) == 64 && sizeof(SkyUniforms) == 32, "as the README lays them out");
static_assert(sizeof(CarriedUniforms) == 32 + 48 * MORK_LIGHT_SLOTS
                  && sizeof(BeamUniforms) == 16 + 80 * MORK_LIGHT_SLOTS,
              "as the README lays them out");
static_assert(sizeof(TerrainPaint) == (size_t)32 * MORK_BLOCK_KINDS
                  && sizeof(TerrainTrim) == (size_t)16 * MORK_TRIM_COLOURS
                  && sizeof(TerrainCracks) == 16 + (size_t)16 * MORK_CRACK_STAGES,
              "as the README lays them out");

/* setup.bin, whole. */
typedef struct CaptureSetup {
    uint32_t magic;
    uint32_t version;
    uint32_t render_width, render_height;
    uint32_t window_width, window_height;
    uint32_t page_count, page_quads, quad_words, run_quads, header_ints;
    uint32_t sector_capacity;
    uint32_t light_slots, light_bytes;
    uint32_t block_kinds, trim_colours, crack_stages;
    uint32_t crack_grids, crack_grid_words;
    uint32_t crack_side, crack_layers;
    uint32_t frames;
    float letterbox[3];
} CaptureSetup;
static_assert(sizeof(CaptureSetup) == 100, "as the README lays it out");

static struct {
    const char *dir;
    bool failed;
    bool done;
    /* Whether frame 0 has come, and so the camera flies. */
    bool flying;
    /* The frame being captured, the one the capture ends with, and what of the former has been
       written. */
    uint32_t frame;
    uint32_t last_frame;
    bool terrain_written;
    bool drawn;
    uint64_t waiting_since_ns;
    uint64_t whole_since_ns;
    Camera first;
    FILE *frames;
    FILE *terrain;
    FILE *lights;
    CaptureSetup setup;
    /* The next live pages as last written, and the slots the lights file holds. */
    uint32_t *next_live;
    uint64_t lights_live;
    char shot[CAPTURE_PATH];
} capture;

static void fail(const char *why)
{
    if (!capture.failed) {
        fprintf(stderr, "capture: %s\n", why);
    }
    capture.failed = true;
}

bool capture_on(void)
{
    return capture.dir != nullptr;
}

static bool capturing(void)
{
    return capture.flying && !capture.done && !capture.failed;
}

bool capture_running(void)
{
    return capture_on() && !capture.done && !capture.failed;
}

bool capture_failed(void)
{
    return capture_on() && (capture.failed || !capture.done);
}

static bool path_of(char out[CAPTURE_PATH], const char *name)
{
    int written = snprintf(out, CAPTURE_PATH, "%s/%s", capture.dir, name);
    if (written < 0 || (size_t)written >= CAPTURE_PATH) {
        fail("the folder's path is too long");
        return false;
    }
    return true;
}

static FILE *create(const char *name)
{
    char path[CAPTURE_PATH];
    FILE *file = path_of(path, name) ? open_file(path, "wb") : nullptr;
    if (file == nullptr) {
        fail("a file cannot be made in the folder");
    }
    return file;
}

static void put(FILE *file, const void *data, size_t bytes)
{
    if (file != nullptr && bytes > 0 && fwrite(data, 1, bytes, file) != bytes) {
        fail("a file could not be written");
    }
}

static void put_u32(FILE *file, uint32_t value)
{
    put(file, &value, sizeof value);
}

static void finish(FILE **file)
{
    if (*file != nullptr && fclose(*file) != 0) {
        fail("a file could not be written");
    }
    *file = nullptr;
}

static void write_file(const char *name, const void *data, size_t bytes)
{
    FILE *file = create(name);
    put(file, data, bytes);
    finish(&file);
}

void capture_init(const char *dir, bool still)
{
    capture.dir = dir;
    if (dir == nullptr) {
        return;
    }
    capture.last_frame = still ? 0 : CAPTURE_FLIGHT_FRAMES;
    capture.frames = create("frames.bin");
    capture.terrain = create("terrain.bin");
    capture.lights = create("lights.bin");
    capture.setup = (CaptureSetup){
        .magic = CAPTURE_MAGIC,
        .version = CAPTURE_VERSION,
        .page_quads = MORK_PAGE_QUADS,
        .quad_words = MORK_QUAD_WORDS,
        .run_quads = MORK_RUN_QUADS,
        .header_ints = TERRAIN_HEADER_INTS,
        .light_slots = MORK_LIGHT_SLOTS,
        .light_bytes = MORK_CARRIED_LIGHT_BYTES,
        .block_kinds = MORK_BLOCK_KINDS,
        .trim_colours = MORK_TRIM_COLOURS,
        .crack_stages = MORK_CRACK_STAGES,
        .crack_grids = MORK_CRACK_GRIDS,
        .crack_grid_words = MORK_CRACK_GRID_WORDS,
        .frames = capture.last_frame + 1,
    };
}

void capture_program(const char *name, const char *vertex, const char *fragment)
{
    if (!capture_on()) {
        return;
    }
    char file[CAPTURE_PATH];
    snprintf(file, sizeof file, "program_%s.vert.glsl", name);
    write_file(file, vertex, strlen(vertex));
    snprintf(file, sizeof file, "program_%s.frag.glsl", name);
    write_file(file, fragment, strlen(fragment));
}

void capture_crack_faces(const void *texels, uint32_t side, uint32_t layers)
{
    if (!capture_on()) {
        return;
    }
    capture.setup.crack_side = side;
    capture.setup.crack_layers = layers;
    write_file("crack_faces.bin", texels, (size_t)side * side * layers * 4);
}

/* The camera of the flight's frame `frame` from the first's, with the lens of `camera`. */
static bool flown(uint32_t frame, Camera *camera)
{
    float share = (float)frame / (float)CAPTURE_FLIGHT_FRAMES;
    const float *look = capture.first.forward;
    float level = sqrtf(look[0] * look[0] + look[2] * look[2]);
    float along = level > 0.0f ? CAPTURE_FLIGHT_METRES * share / level : 0.0f;
    float turn = CAPTURE_SWING_RADIANS * sinf(2.0f * 3.14159265f * share);
    camera->forward[0] = look[0] * cosf(turn) + look[2] * sinf(turn);
    camera->forward[1] = look[1];
    camera->forward[2] = look[2] * cosf(turn) - look[0] * sinf(turn);
    return mork_position_moved(&capture.first.eye, look[0] * along, 0.0f, look[2] * along, &camera->eye)
        == MorkResult_Ok;
}

bool capture_camera(const MorkView *view, Camera *camera)
{
    if (!capture_running()) {
        return !capture.failed;
    }
    if (capture.flying) {
        if (!flown(capture.frame, camera)) {
            fail("the core gave an error for the flight's position");
        }
        return !capture.failed;
    }
    uint64_t now = now_ns();
    if (capture.waiting_since_ns == 0) {
        capture.waiting_since_ns = now;
    }
    if (!measure_view_whole(&view->world)) {
        capture.whole_since_ns = 0;
        if (now - capture.waiting_since_ns > CAPTURE_LONGEST_WAIT_NS) {
            fail("the view was never whole");
        }
    } else if (capture.whole_since_ns == 0) {
        capture.whole_since_ns = now;
    } else if (now - capture.whole_since_ns >= CAPTURE_WHOLE_NS) {
        capture.flying = true;
        capture.first = *camera;
        printf("capture: the view is whole, frame 0 of %" PRIu32 " chunks\n", view->world.view_distance_chunks);
        fflush(stdout);
    }
    return !capture.failed;
}

void capture_screen(int width, int height, int window_width, int window_height, const float letterbox[3])
{
    if (!capturing()) {
        return;
    }
    capture.setup.render_width = (uint32_t)width;
    capture.setup.render_height = (uint32_t)height;
    capture.setup.window_width = (uint32_t)window_width;
    capture.setup.window_height = (uint32_t)window_height;
    memcpy(capture.setup.letterbox, letterbox, sizeof capture.setup.letterbox);
}

/* Lists in `pages` every live page of `terrain`, chain by chain; false when they are not
   `live_count` of them. */
static bool live_pages(const MorkTerrain *terrain, uint32_t *pages)
{
    uint32_t count = 0;
    for (uint32_t at = 0; at < terrain->sector_count; at++) {
        uint32_t page = terrain->sectors[at].first;
        for (uint32_t left = terrain->sectors[at].pages; left > 0; left--) {
            if (page >= terrain->page_count || count >= terrain->live_count) {
                return false;
            }
            pages[count++] = page;
            page = terrain->next_live[page];
        }
    }
    return count == terrain->live_count;
}

void capture_terrain(const MorkTerrain *terrain)
{
    if (!capturing()) {
        return;
    }
    size_t next_bytes = (size_t)terrain->page_count * sizeof *terrain->next_live;
    /* Frame 0 holds every live page, as a program that begins there has none; each later frame the
       pages the core says changed. */
    const uint32_t *pages = terrain->dirty;
    uint32_t count = terrain->dirty_count;
    uint32_t *all = nullptr;
    bool next_changed = capture.frame == 0;
    if (capture.frame == 0) {
        all = malloc((size_t)terrain->live_count * sizeof *all);
        capture.next_live = malloc(next_bytes);
        if (all == nullptr || capture.next_live == nullptr || !live_pages(terrain, all)) {
            fail("the live pages could not be listed");
            free(all);
            return;
        }
        pages = all;
        count = terrain->live_count;
        capture.setup.page_count = terrain->page_count;
    } else {
        next_changed = memcmp(capture.next_live, terrain->next_live, next_bytes) != 0;
    }
    if (next_changed) {
        memcpy(capture.next_live, terrain->next_live, next_bytes);
    }
    put_u32(capture.terrain, capture.frame);
    put_u32(capture.terrain, count);
    put_u32(capture.terrain, terrain->sector_count);
    put_u32(capture.terrain, terrain->live_count);
    put_u32(capture.terrain, next_changed ? 1 : 0);
    put(capture.terrain, pages, (size_t)count * sizeof *pages);
    for (uint32_t at = 0; at < count; at++) {
        put(capture.terrain, &terrain->page_headers[(size_t)pages[at] * TERRAIN_HEADER_INTS],
            TERRAIN_HEADER_INTS * sizeof *terrain->page_headers);
    }
    constexpr size_t PAGE_WORDS = (size_t)MORK_PAGE_QUADS * MORK_QUAD_WORDS;
    for (uint32_t at = 0; at < count; at++) {
        put(capture.terrain, &terrain->pages[(size_t)pages[at] * PAGE_WORDS], PAGE_WORDS * sizeof *terrain->pages);
    }
    put(capture.terrain, terrain->sectors, (size_t)terrain->sector_count * sizeof *terrain->sectors);
    if (next_changed) {
        put(capture.terrain, terrain->next_live, next_bytes);
    }
    free(all);
    capture.terrain_written = true;
}

void capture_lights(const MorkLightSlots *slots)
{
    if (!capturing()) {
        return;
    }
    uint64_t wanted = capture.frame == 0 ? slots->live : slots->live & (slots->changed | ~capture.lights_live);
    capture.lights_live = slots->live;
    put_u32(capture.lights, capture.frame);
    put_u32(capture.lights, (uint32_t)__builtin_popcountll(wanted));
    for (uint32_t slot = 0; slot < MORK_LIGHT_SLOTS; slot++) {
        if ((wanted >> slot & 1) != 0) {
            put_u32(capture.lights, slot);
            put(capture.lights, slots->slots[slot].bytes, MORK_CARRIED_LIGHT_BYTES);
        }
    }
}

void capture_draw(const TerrainRenderer *renderer, const Camera *camera, float aspect, const void *placement,
                  size_t bytes, const SkyUniforms *sky, const CarriedUniforms *seen, const BeamUniforms *beamed)
{
    if (!capturing()) {
        return;
    }
    const TerrainCull *cull = &renderer->cull;
    if (cull->cracked_chunk_count > 0) {
        fail("the world has cracks, which are not captured");
        return;
    }
    if (capture.frame == 0) {
        capture.setup.sector_capacity = cull->sector_capacity;
        write_file("paint.bin", &renderer->paint, sizeof renderer->paint);
        write_file("trim.bin", &renderer->trim, sizeof renderer->trim);
        write_file("cracks.bin", &renderer->crack_look, sizeof renderer->crack_look);
        write_file("crack_grids.bin", renderer->grids_sent, sizeof renderer->grids_sent);
    }
    /* In the pipelines' order. */
    const uint32_t *runs[] = { cull->drawn_runs, cull->cracked_runs, cull->ladder_runs, cull->trim_runs,
                               cull->cracked_trim_runs };
    const uint32_t counts[] = { cull->drawn_count, cull->cracked_count, cull->ladder_count, cull->trim_count,
                                cull->cracked_trim_count };
    const float clear[4] = { sky->sky[0], sky->sky[1], sky->sky[2], 1.0f };
    put_u32(capture.frames, capture.frame);
    put(capture.frames, &aspect, sizeof aspect);
    put(capture.frames, camera, sizeof *camera);
    put(capture.frames, clear, sizeof clear);
    put(capture.frames, placement, bytes);
    put(capture.frames, &renderer->light, sizeof renderer->light);
    put(capture.frames, sky, sizeof *sky);
    put(capture.frames, seen, sizeof *seen);
    put(capture.frames, beamed, sizeof *beamed);
    put(capture.frames, counts, sizeof counts);
    for (size_t list = 0; list < sizeof counts / sizeof *counts; list++) {
        put(capture.frames, runs[list], (size_t)counts[list] * sizeof *runs[list]);
    }
    capture.drawn = true;
}

const char *capture_shot(void)
{
    if (!capturing() || capture.frame % CAPTURE_SHOT_EVERY != 0) {
        return nullptr;
    }
    char name[32];
    snprintf(name, sizeof name, "client_%04" PRIu32 ".png", capture.frame);
    return path_of(capture.shot, name) ? capture.shot : nullptr;
}

bool capture_frame_end(void)
{
    if (!capture_on() || capture.done) {
        return false;
    }
    if (capture.failed) {
        capture.done = true;
        return true;
    }
    if (!capture.flying) {
        return false;
    }
    if (!capture.terrain_written || !capture.drawn) {
        fail("a frame of the flight took no terrain or drew none, as once the session has ended");
    } else if (capture.frame < capture.last_frame) {
        capture.frame++;
        capture.terrain_written = false;
        capture.drawn = false;
        return false;
    }
    finish(&capture.frames);
    finish(&capture.terrain);
    finish(&capture.lights);
    write_file("setup.bin", &capture.setup, sizeof capture.setup);
    free(capture.next_live);
    capture.next_live = nullptr;
    capture.done = true;
    if (!capture.failed) {
        printf("capture: %" PRIu32 " frames written\n", capture.frame + 1);
        fflush(stdout);
    }
    return true;
}
