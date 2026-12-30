/* The actors of one session after another (unit_test.h): what the renderer makes from the content and the slots is
   that session's, over a made-up core and a made-up GPU that keeps what was made of it and what is alive. */

#include <stdlib.h>
#include <string.h>

#include "actors_scene.h"
#include "gpu.h"
#include "gpu_errors.h"
#include "made_up_gpu.h"
#include "test_check.h"
#include "unit_test.h"

enum {
    MOST_RESOURCES = 4096,
    MOST_BONES = 8,
    KINDS = 3,
    LEVELS = 2,
    VERTICES = 8,
    INDICES = 96,
};

/* A content the made-up core can hold: its identity, and each kind's bones and level 0 indices. */
typedef struct Content {
    uint64_t identity;
    uint32_t kinds;
    uint32_t bones[KINDS];
    uint32_t indices[KINDS];
    /* Whether each kind's mesh at level 0 is drawn depth first. */
    uint8_t depth_first[KINDS];
    /* The levels its meshes are derived at, which the client's own files state; LEVELS when 0. */
    uint32_t levels;
} Content;

static const Content FIRST = { .identity = 1, .kinds = 2, .bones = { 4, 4 }, .indices = { 3, 6 } };
/* More kinds than FIRST, other meshes and a narrower palette row. */
static const Content NARROWER = { .identity = 2, .kinds = 3, .bones = { 2, 2, 2 }, .indices = { 9, 12, 15 } };
/* FIRST's counts and kinds, with a narrower palette row: a read by FIRST's bones runs past the last row. */
static const Content NARROWED = { .identity = 5, .kinds = 2, .bones = { 2, 2 }, .indices = { 27, 30 } };
/* Fewer kinds, and a wider palette row. */
static const Content WIDER = { .identity = 3, .kinds = 1, .bones = { MOST_BONES }, .indices = { 18 } };
/* FIRST's counts, kinds and bones alike, with other meshes. */
static const Content REMESHED = { .identity = 4, .kinds = 2, .bones = { 4, 4 }, .indices = { 21, 24 } };

/* FIRST's content as the server knows it, of the same identity, loaded with other local levels and so other meshes. */
static const Content RELEVELLED = {
    .identity = 1, .kinds = 2, .bones = { 4, 4 }, .indices = { 33, 36 }, .levels = 1,
};

static uint32_t levels_of(const Content *content)
{
    return content->levels != 0 ? content->levels : LEVELS;
}

typedef enum { FREE_SLOT, BUFFER, IMAGE, VIEW, SAMPLER, SHADER, PIPELINE, RESOURCE_KINDS } ResourceKind;

typedef struct Resource {
    ResourceKind kind;
    bool alive;
    bool failed;
    bool storage_buffer;
    size_t bytes;
    int width, height;
    /* The index count an index buffer was made with. */
    size_t indices;
    /* A shader's vertex stage. */
    const char *vertex;
    /* What a pipeline was made of. */
    uint32_t shader;
    sg_compare_func compare;
    bool writes_depth;
    sg_color_mask colours;
} Resource;

static struct {
    Resource made[MOST_RESOURCES];
    uint32_t count;
    /* The make, counted from 1, that the GPU refuses; 0 for none. */
    uint32_t refuses;
    /* Whether it refuses as GL does under sokol, which calls the resource valid and leaves an error. */
    bool refuses_storage;
    /* The error GL holds, GPU_NO_ERROR for none. */
    unsigned error;
    /* The index counts of the draws since the last reset, and the instances each drew. */
    size_t drawn[KINDS * LEVELS];
    /* The pipeline applied, and the one each draw was drawn by. */
    uint32_t applied;
    uint32_t drawn_by[KINDS * LEVELS];
    uint32_t draws;
    /* Writes to storage buffers (actor shades) since the last reset. */
    uint32_t shade_writes;
    size_t last_shade_write_bytes;
    uint32_t last_shade_words[64];
    const sg_bindings *bound;
    sg_bindings bindings;
} gpu;

static struct {
    MorkContent content;
    const Content *held;
    uint32_t slots;
    /* Heap blocks of exactly the pumped rows, so that a read past a row's end is the sanitizer's. */
    float *palette;
    MorkPlacement placements[KINDS];
    MorkActorLight lights[KINDS];
    MorkKindRange ranges[KINDS * LEVELS];
    MorkActorVertex vertices[VERTICES];
    uint32_t indices[INDICES];
    /* Stub control for mork_core_actor_shades. */
    uint32_t shade_calls;
    uint32_t shade_return_used;
    uint32_t shade_return_walked;
    /* What mork_core_told_near_own answers. */
    uint32_t told_near_own;
    /* What mork_core_told_carried answers. */
    uint32_t told_carried;
    /* How many of the pumped rows, from the last, stand behind the eye. */
    uint32_t behind;
    /* How many of them, from the last, are drawn at level 1. */
    uint32_t coarser;
} core;

MadeUpDraws made_up_draws;

static uint32_t make(ResourceKind kind, size_t bytes, int width, int height)
{
    if (!check(gpu.count + 1 < MOST_RESOURCES, "the made-up GPU is out of room")) {
        return 0;
    }
    uint32_t id = ++gpu.count;
    bool refused = gpu.refuses == id || (made_up_draws.refuses != 0 && --made_up_draws.refuses == 0);
    if (refused && gpu.refuses_storage) {
        gpu.error = GPU_OUT_OF_MEMORY;
    }
    gpu.made[id] = (Resource){
        .kind = kind, .alive = true, .failed = refused && !gpu.refuses_storage, .bytes = bytes, .width = width,
        .height = height,
    };
    return id;
}

static Resource *live(uint32_t id, ResourceKind kind, const char *what)
{
    bool there = id != 0 && id <= gpu.count && gpu.made[id].alive && gpu.made[id].kind == kind;
    check(there, "%s names a resource that is not alive", what);
    return there ? &gpu.made[id] : nullptr;
}

static sg_resource_state state(uint32_t id)
{
    if (id == 0 || id > gpu.count || !gpu.made[id].alive) {
        return SG_RESOURCESTATE_INVALID;
    }
    return gpu.made[id].failed ? SG_RESOURCESTATE_FAILED : SG_RESOURCESTATE_VALID;
}

static void destroy(uint32_t id, ResourceKind kind)
{
    if (id != 0 && live(id, kind, "a destroy") != nullptr) {
        gpu.made[id].alive = false;
    }
}

static uint32_t alive(ResourceKind kind)
{
    uint32_t found = 0;
    for (uint32_t id = 1; id <= gpu.count; id++) {
        found += gpu.made[id].alive && gpu.made[id].kind == kind;
    }
    return found;
}

/* What is alive of what belongs to a session. */
static uint32_t session_resources(void)
{
    return alive(BUFFER) + alive(IMAGE) + alive(VIEW);
}

sg_limits sg_query_limits(void)
{
    return (sg_limits){ .max_image_size_2d = 4096 };
}

sg_buffer sg_make_buffer(const sg_buffer_desc *desc)
{
    uint32_t id = make(BUFFER, desc->size != 0 ? desc->size : desc->data.size, 0, 0);
    if (desc->usage.index_buffer) {
        gpu.made[id].indices = desc->data.size / sizeof(uint32_t);
    }
    gpu.made[id].storage_buffer = desc->usage.storage_buffer;
    return (sg_buffer){ id };
}

sg_image sg_make_image(const sg_image_desc *desc)
{
    return (sg_image){ make(IMAGE, 0, desc->width, desc->height) };
}

sg_view sg_make_view(const sg_view_desc *desc)
{
    if (desc->storage_buffer.buffer.id != 0) {
        live(desc->storage_buffer.buffer.id, BUFFER, "a view's storage buffer");
    } else {
        live(desc->texture.image.id, IMAGE, "a view's image");
    }
    return (sg_view){ make(VIEW, 0, 0, 0) };
}

sg_sampler sg_make_sampler(const sg_sampler_desc *desc)
{
    (void)desc;
    return (sg_sampler){ make(SAMPLER, 0, 0, 0) };
}

sg_shader sg_make_shader(const sg_shader_desc *desc)
{
    uint32_t id = make(SHADER, 0, 0, 0);
    gpu.made[id].vertex = desc->vertex_func.source;
    return (sg_shader){ id };
}

sg_pipeline sg_make_pipeline(const sg_pipeline_desc *desc)
{
    const Resource *shader = live(desc->shader.id, SHADER, "a pipeline's shader");
    sg_pipeline pipeline = { make(PIPELINE, 0, 0, 0) };
    if (shader != nullptr && shader->failed) {
        gpu.made[pipeline.id].failed = true;
    }
    gpu.made[pipeline.id].shader = desc->shader.id;
    gpu.made[pipeline.id].compare = desc->depth.compare;
    gpu.made[pipeline.id].writes_depth = desc->depth.write_enabled;
    gpu.made[pipeline.id].colours = desc->colors[0].write_mask;
    return pipeline;
}

unsigned gpu_next_error(void)
{
    unsigned error = gpu.error;
    gpu.error = GPU_NO_ERROR;
    return error;
}

sg_resource_state sg_query_buffer_state(sg_buffer buffer)
{
    return state(buffer.id);
}

sg_resource_state sg_query_image_state(sg_image image)
{
    return state(image.id);
}

sg_resource_state sg_query_view_state(sg_view view)
{
    return state(view.id);
}

sg_resource_state sg_query_sampler_state(sg_sampler sampler)
{
    return state(sampler.id);
}

sg_resource_state sg_query_pipeline_state(sg_pipeline pipeline)
{
    return state(pipeline.id);
}

void sg_destroy_buffer(sg_buffer buffer)
{
    destroy(buffer.id, BUFFER);
}

void sg_destroy_image(sg_image image)
{
    destroy(image.id, IMAGE);
}

void sg_destroy_view(sg_view view)
{
    destroy(view.id, VIEW);
}

void sg_destroy_sampler(sg_sampler sampler)
{
    destroy(sampler.id, SAMPLER);
}

void sg_destroy_shader(sg_shader shader)
{
    destroy(shader.id, SHADER);
}

void sg_destroy_pipeline(sg_pipeline pipeline)
{
    destroy(pipeline.id, PIPELINE);
}

void sg_write_image_transient(const sg_write_image_desc *desc)
{
    const Resource *image = live(desc->dst.image.id, IMAGE, "an image write");
    if (image != nullptr) {
        check(desc->size.width <= image->width && desc->size.height <= image->height,
              "a write of %dx%d into an image of %dx%d", desc->size.width, desc->size.height, image->width,
              image->height);
    }
}

void sg_write_buffer_transient(const sg_write_buffer_desc *desc)
{
    const Resource *buffer = live(desc->dst.buffer.id, BUFFER, "a buffer write");
    if (buffer != nullptr) {
        check(desc->src.data.size <= buffer->bytes, "a write of %zu bytes into a buffer of %zu", desc->src.data.size,
              buffer->bytes);
        if (buffer->storage_buffer) {
            gpu.shade_writes++;
            gpu.last_shade_write_bytes = desc->src.data.size;
            size_t copy = desc->src.data.size < sizeof gpu.last_shade_words ? desc->src.data.size
                                                                            : sizeof gpu.last_shade_words;
            memcpy(gpu.last_shade_words, desc->src.data.ptr, copy);
        }
    }
}

void sg_apply_pipeline(sg_pipeline pipeline)
{
    live(pipeline.id, PIPELINE, "the pipeline applied");
    gpu.applied = pipeline.id;
}

void sg_apply_uniforms(int slot, const sg_range *data)
{
    (void)slot;
    (void)data;
}

void sg_apply_bindings(const sg_bindings *bindings)
{
    if (made_up_draws.kept) {
        return;
    }
    gpu.bindings = *bindings;
    for (int i = 0; i < 3; i++) {
        live(bindings->vertex_buffers[i].id, BUFFER, "a bound vertex buffer");
    }
    live(bindings->views[0].id, VIEW, "the bound palette");
    if (gpu.made[gpu.applied].colours != SG_COLORMASK_NONE) {
        live(bindings->views[3].id, VIEW, "the bound shades");
    }
    live(bindings->samplers[0].id, SAMPLER, "the bound sampler");
}

void sg_draw(int base_element, int num_elements, int num_instances)
{
    if (made_up_draws.kept) {
        if (check(made_up_draws.count < MADE_UP_DRAWS_KEPT, "more draws than are kept")) {
            made_up_draws.drawn[made_up_draws.count].first = base_element;
            made_up_draws.drawn[made_up_draws.count].elements = num_elements;
            made_up_draws.drawn[made_up_draws.count++].instances = num_instances;
        }
        return;
    }
    const Resource *indices = live(gpu.bindings.index_buffer.id, BUFFER, "the bound index buffer");
    if (indices != nullptr && gpu.draws < KINDS * LEVELS) {
        check(indices->indices == (size_t)num_elements, "a draw of %d indices from a mesh of %zu", num_elements,
              indices->indices);
        gpu.drawn_by[gpu.draws] = gpu.applied;
        gpu.drawn[gpu.draws++] = indices->indices;
    }
}

void gpu_span_begin(GpuSpan span)
{
    (void)span;
}

void gpu_span_end(GpuSpan span)
{
    (void)span;
}

const char *light_check_head(char *out, size_t capacity, const char *head, LightCheckShading shading)
{
    (void)out;
    (void)capacity;
    (void)shading;
    return head;
}

const char *beams_shader(char *out, size_t capacity, bool shaded, const char *after)
{
    (void)out;
    (void)capacity;
    (void)shaded;
    return after;
}

const char *carried_shader(char *out, size_t capacity, const char *before, const char *after)
{
    (void)out;
    (void)capacity;
    (void)before;
    return after;
}

const MorkContent *mork_core_content(const struct MorkCore *handle)
{
    (void)handle;
    return &core.content;
}

MorkResult mork_core_actor_kinds(struct MorkCore *handle, uint32_t *out)
{
    (void)handle;
    *out = core.held->kinds;
    return MorkResult_Ok;
}

MorkResult mork_core_actor_levels(struct MorkCore *handle, uint32_t *out)
{
    (void)handle;
    *out = levels_of(core.held);
    return MorkResult_Ok;
}

MorkResult mork_core_actor_mesh(struct MorkCore *handle, uint32_t kind, uint32_t level, MorkActorMesh *out)
{
    (void)handle;
    if (kind >= core.held->kinds || level >= levels_of(core.held)) {
        return MorkResult_BadArgument;
    }
    for (uint32_t i = 0; i < VERTICES; i++) {
        core.vertices[i] = (MorkActorVertex){ .position = { (float)i / VERTICES, 0, 0 },
                                              .bone = i % core.held->bones[kind] };
    }
    *out = (MorkActorMesh){ .vertices = core.vertices,
                            .vertex_count = VERTICES,
                            .indices = core.indices,
                            .index_count = core.held->indices[kind],
                            .bones = core.held->bones[kind],
                            .depth_first = level == 0 ? core.held->depth_first[kind] : 0 };
    return MorkResult_Ok;
}

/* A row of each kind, at its level 0 but for the last `core.coarser` and ahead of the eye but for the last
   `core.behind`. */
MorkResult mork_core_actors_view(struct MorkCore *handle, MorkActorsView *out)
{
    (void)handle;
    /* The visit's checks run with no content held, and so no table. */
    if (core.held == nullptr) {
        return MorkResult_BadState;
    }
    uint32_t bones = 0;
    for (uint32_t kind = 0; kind < core.held->kinds; kind++) {
        bones = core.held->bones[kind] > bones ? core.held->bones[kind] : bones;
    }
    uint32_t rows = core.held->kinds;
    uint32_t row_floats = bones * MORK_FLOATS_PER_BONE;
    if (rows == 0 || row_floats == 0) {
        return MorkResult_BadState;
    }
    free(core.palette);
    core.palette = calloc((size_t)rows * row_floats, sizeof *core.palette);
    memset(core.ranges, 0, sizeof core.ranges);
    for (uint32_t row = 0; row < rows; row++) {
        for (uint32_t bone = 0; bone < bones; bone++) {
            float *transform = &core.palette[(size_t)row * row_floats + (size_t)bone * MORK_FLOATS_PER_BONE];
            transform[0] = transform[5] = transform[10] = 1.0f;
        }
        core.placements[row] = (MorkPlacement){ .offset = { 0, 0, row + core.behind < rows ? 10 : -10 } };
        uint32_t level = row + core.coarser < rows ? 0 : 1;
        core.ranges[(size_t)row * levels_of(core.held) + level] = (MorkKindRange){ .first_row = row, .rows = 1 };
    }
    *out = (MorkActorsView){ .capacity = core.slots,
                             .rows = rows,
                             .row_floats = row_floats,
                             .palette = core.palette,
                             .placements = core.placements,
                             .lights = core.lights,
                             .kind_count = core.held->kinds,
                             .level_count = levels_of(core.held),
                             .ranges = core.ranges };
    return MorkResult_Ok;
}

MorkResult mork_core_actors_pump(struct MorkCore *handle, float dt, const MorkPosition *eye,
                                 const MorkFirstPersonEye *first_person)
{
    (void)handle;
    (void)dt;
    (void)eye;
    (void)first_person;
    return MorkResult_Ok;
}

MorkResult mork_core_crowd_stand(struct MorkCore *handle, uint32_t count, uint32_t kind, const MorkPosition *corner,
                                 float *out_side_m)
{
    (void)handle;
    (void)count;
    (void)kind;
    (void)corner;
    *out_side_m = 1.0f;
    return MorkResult_Ok;
}

MorkResult mork_core_crowd_stand_counts(struct MorkCore *handle, const uint32_t *counts, uint32_t kinds,
                                        const MorkPosition *corner, float *out_side_m)
{
    (void)handle;
    (void)counts;
    (void)kinds;
    (void)corner;
    *out_side_m = 1.0f;
    return MorkResult_Ok;
}

MorkResult mork_core_near_crowd_beamed(struct MorkCore *handle, const MorkPosition *camera, const uint32_t *submitted,
                                       uint32_t rows, uint32_t *out, uint32_t *out_left_out)
{
    (void)handle;
    (void)camera;
    (void)submitted;
    (void)rows;
    *out = 0;
    *out_left_out = 0;
    return MorkResult_Ok;
}

MorkResult mork_core_told_near_own(struct MorkCore *handle, float metres, uint32_t *out)
{
    (void)handle;
    /* The server's test of the bench's horde (server/src/sim/arms_length.rs) holds it to the same 3 m. */
    check(metres == 3.0f, "the actors that arrived are asked for within %g m, not 3", (double)metres);
    *out = core.told_near_own;
    return MorkResult_Ok;
}

MorkResult mork_core_told_carried(struct MorkCore *handle, uint32_t *out)
{
    (void)handle;
    *out = core.told_carried;
    return MorkResult_Ok;
}

MorkResult mork_core_actor_shades(struct MorkCore *handle, const MorkPosition *camera, const MorkBounds *boxes,
                                  const uint32_t *submitted, uint32_t rows, uint32_t *words, uint32_t capacity,
                                  uint32_t *out_used, uint32_t *out_walked)
{
    (void)handle;
    (void)camera;
    (void)boxes;
    (void)submitted;
    core.shade_calls++;
    bool valid = rows > 0 && words != nullptr && capacity >= rows * 2u;
    check(valid, "actor_shades called with valid buffer");
    if (!valid) {
        return MorkResult_BadArgument;
    }
    uint32_t used = core.shade_return_used;
    if (used > capacity) {
        return MorkResult_NoRoom;
    }
    for (uint32_t i = 0; i < used; i++) {
        words[i] = 0x100u + i;
    }
    *out_used = used;
    *out_walked = core.shade_return_walked;
    return MorkResult_Ok;
}

/* The client as window_main.c drives it, one window over one session after another. */
typedef struct Window {
    ActorsScene scene;
    LightCheckShading check;
    bool opened;
    /* The ledger's frozen bytes before the window's first join. */
    uint64_t frozen_before;
} Window;

static const MorkViewSettings VIEW_SETTINGS;

/* The core loads `content`, unless it holds it. */
static void hold_content(const Content *content)
{
    if (core.held != content) {
        core.content.load++;
    }
    core.held = content;
    core.content.identity = (MorkContentIdentity){ .structural = content->identity, .full = content->identity };
}

/* A join of a server with `content` and `slots`, as far as the session's open: the content held, the plan counted
   and the actors held. */
static bool join(Window *window, const Content *content, uint32_t slots)
{
    bool other = core.held != content;
    hold_content(content);
    core.slots = slots;
    if (!window->opened) {
        window->opened = true;
        window->frozen_before = unit_test_frozen_bytes();
        if (!check(actors_scene_init(&window->scene, nullptr, 1, &core.content, &VIEW_SETTINGS, window->check),
                   "the scene is initialised")) {
            return false;
        }
    } else {
        actors_scene_new_session(&window->scene);
        if (other) {
            actors_scene_rekind(&window->scene, &core.content);
        }
    }
    MorkSessionLimits limits = {};
    uint64_t held = 0;
    if (!actors_scene_limits(&window->scene, &limits, &held)) {
        return false;
    }
    /* The plan is told the new content's bytes, and that those held are free to it. */
    uint32_t max_bones = actors_max_bones(content->kinds, content->bones);
    check(limits.client_bytes_of_kinds == actors_store_kinds_bytes(content->kinds, content->bones)
              && limits.client_bytes_per_actor == actors_store_slot_bytes(max_bones),
          "the plan is told %llu bytes of kinds and %u a slot", (unsigned long long)limits.client_bytes_of_kinds,
          (unsigned)limits.client_bytes_per_actor);
    check(held == unit_test_frozen_bytes() - window->frozen_before, "the plan is told %llu bytes are held",
          (unsigned long long)held);
    return actors_scene_hold(&window->scene, slots);
}

/* One frame of the open session, drawn with `beams_live`. Whether every step of it went. */
static bool frame_with_beams(Window *window, uint64_t beams_live)
{
    const Camera camera = { .forward = { 0, 0, 1 }, .fov_y = 1.2f, .near = 0.1f, .far = 100.0f };
    const CarriedLights carried = {};
    const CarriedUniforms seen = {};
    const BeamLights beams = { .live = beams_live };
    const BeamUniforms beamed = {};
    const SkyUniforms sky = {};
    if (!actors_scene_update(&window->scene, (MorkPosition){}, 0.1f, &camera.eye, nullptr)
        || !actors_scene_upload(&window->scene, &camera, 1.0f, beams.live)) {
        return false;
    }
    gpu.draws = 0;
    actors_scene_draw(&window->scene, &camera, 1.0f, &sky, &carried, &seen, &beams, &beamed, nullptr);
    return true;
}

/* One frame of the open session, drawn with no live beams. */
static bool frame(Window *window)
{
    return frame_with_beams(window, 0);
}

/* The draws of the last frame are each kind of `content`, from its own mesh, and what was made for them fits it. */
static void check_drawn(const Content *content, uint32_t slots, const char *joined)
{
    check(gpu.draws == content->kinds, "%s: %u kinds drawn of %u", joined, (unsigned)gpu.draws,
          (unsigned)content->kinds);
    for (uint32_t kind = 0; kind < content->kinds && kind < gpu.draws; kind++) {
        check(gpu.drawn[kind] == content->indices[kind], "%s: kind %u drawn with %zu indices, not %u", joined,
              (unsigned)kind, gpu.drawn[kind], (unsigned)content->indices[kind]);
    }
    uint32_t bones = 0;
    for (uint32_t kind = 0; kind < content->kinds; kind++) {
        bones = content->bones[kind] > bones ? content->bones[kind] : bones;
    }
    check(alive(IMAGE) == 1, "%s: %u palettes alive", joined, (unsigned)alive(IMAGE));
    for (uint32_t id = 1; id <= gpu.count; id++) {
        const Resource *resource = &gpu.made[id];
        if (resource->alive && resource->kind == IMAGE) {
            check(resource->width == (int)(bones * MORK_FLOATS_PER_BONE / 4) && resource->height == (int)slots,
                  "%s: the palette is %dx%d", joined, resource->width, resource->height);
        }
    }
}

/* The bytes of the actors' arrays for `content` and `slots`. */
static uint64_t arrays_bytes(const Content *content, uint32_t slots)
{
    uint32_t max_bones = actors_max_bones(content->kinds, content->bones);
    return actors_store_kinds_bytes(content->kinds, content->bones) + slots * actors_store_slot_bytes(max_bones);
}

/* The window closes, and the ledger is as it was before its first join. */
static void close_window(Window *window)
{
    actors_scene_release(&window->scene);
    check(unit_test_frozen_bytes() == window->frozen_before, "%llu bytes of the actors stay frozen after the window",
          (unsigned long long)(unit_test_frozen_bytes() - window->frozen_before));
    free(core.palette);
    core.palette = nullptr;
    core.held = nullptr;
}

static void a_join_of_other_content_or_slots_draws_that_server_s_actors(void)
{
    static const struct {
        const char *name;
        const Content *content;
        uint32_t slots;
    } NEXT[] = {
        { "other local levels", &RELEVELLED, 5 },
        { "narrower rows", &NARROWED, 5 },    { "narrower content", &NARROWER, 5 }, { "wider content", &WIDER, 5 }, { "other meshes", &REMESHED, 5 },
        { "more slots", &FIRST, 9 },          { "fewer slots", &FIRST, 3 },   { "content and slots", &NARROWER, 9 },
    };
    for (size_t i = 0; i < sizeof NEXT / sizeof *NEXT; i++) {
        memset(&gpu, 0, sizeof gpu);
        Window window = {};
        uint64_t before = unit_test_frozen_bytes();
        if (check(join(&window, &FIRST, 5) && frame(&window), "%s: the first join plays", NEXT[i].name)) {
            check_drawn(&FIRST, 5, NEXT[i].name);
            bool joined = join(&window, NEXT[i].content, NEXT[i].slots) && frame(&window);
            check(joined, "%s: the rejoin does not play on", NEXT[i].name);
            if (joined) {
                check_drawn(NEXT[i].content, NEXT[i].slots, NEXT[i].name);
                check(unit_test_frozen_bytes() - before == arrays_bytes(NEXT[i].content, NEXT[i].slots),
                      "%s: %llu bytes are frozen for the actors", NEXT[i].name,
                      (unsigned long long)(unit_test_frozen_bytes() - before));
            }
        }
        close_window(&window);
    }
}

static void a_rejoin_of_the_same_remakes_nothing(void)
{
    memset(&gpu, 0, sizeof gpu);
    Window window = {};
    check(join(&window, &FIRST, 5) && frame(&window), "the first join plays");
    uint32_t made = gpu.count;
    uint64_t frozen = unit_test_frozen_bytes();
    check(join(&window, &FIRST, 5) && frame(&window), "a rejoin of the same plays");
    check(gpu.count == made, "a rejoin of the same made %u GPU resources", (unsigned)(gpu.count - made));
    check(unit_test_frozen_bytes() == frozen, "a rejoin of the same froze anew");
    check_drawn(&FIRST, 5, "the same again");
    close_window(&window);
}

static void many_joins_leak_nothing(void)
{
    memset(&gpu, 0, sizeof gpu);
    Window window = {};
    uint64_t before = unit_test_frozen_bytes();
    check(join(&window, &FIRST, 5) && frame(&window), "the first join plays");
    uint32_t first = session_resources();
    for (int i = 0; i < 20; i++) {
        bool other = i % 2 == 0;
        if (!check(join(&window, other ? &NARROWER : &FIRST, other ? 9 : 5) && frame(&window), "join %d plays", i)) {
            break;
        }
    }
    check(session_resources() == first, "%u resources are alive after many joins, %u after one",
          (unsigned)session_resources(), (unsigned)first);
    check(alive(PIPELINE) == 3 && alive(SAMPLER) == 1 && alive(SHADER) == 2,
          "the pipelines at once, of depth and of what is seen, their two shaders and the sampler are not what is kept");
    check(unit_test_frozen_bytes() - before == arrays_bytes(&FIRST, 5), "the arrays of one session are not frozen");
    close_window(&window);
    for (ResourceKind kind = BUFFER; kind < RESOURCE_KINDS; kind++) {
        check(alive(kind) == 0, "%u resources of kind %d outlive the window", (unsigned)alive(kind), (int)kind);
    }
}

/* A GPU that refuses any one of the resources a join makes fails that join with nothing of it held, whether sokol
   says so or only GL does, and the next join makes what it needs. `first` is the window's first join, which makes
   what is kept over sessions too, else a rejoin of other content. */
static void a_refused_resource_fails_the_join(bool first, bool storage)
{
    const char *how = storage ? "its storage refused" : "refused";
    memset(&gpu, 0, sizeof gpu);
    Window window = {};
    check(join(&window, &FIRST, 5) && frame(&window), "the first join plays");
    uint32_t before_other = first ? 0 : gpu.count;
    if (!first) {
        check(join(&window, &NARROWER, 9) && frame(&window), "the rejoin plays");
    }
    uint32_t makes = gpu.count - before_other;
    check(makes > 0, "a join of other content made nothing");
    close_window(&window);
    for (uint32_t k = 1; k <= makes; k++) {
        memset(&gpu, 0, sizeof gpu);
        window = (Window){};
        uint64_t before = unit_test_frozen_bytes();
        const Content *content = first ? &FIRST : &NARROWER;
        uint32_t slots = first ? 5 : 9;
        if (!first) {
            check(join(&window, &FIRST, 5) && frame(&window), "the first join plays");
        }
        uint32_t refused = gpu.count + k;
        gpu.refuses = refused;
        gpu.refuses_storage = storage;
        check(!join(&window, content, slots), "a join with resource %u %s does not fail", (unsigned)k, how);
        check(session_resources() == 0, "%u resources are left of the join with resource %u %s",
              (unsigned)session_resources(), (unsigned)k, how);
        check(unit_test_frozen_bytes() == before, "arrays are left of the join with resource %u %s", (unsigned)k, how);
        check(join(&window, content, slots) && frame(&window), "the join after resource %u was %s plays", (unsigned)k,
              how);
        check(!gpu.made[refused].alive, "resource %u, %s, is used again", (unsigned)k, how);
        check_drawn(content, slots, "after a refusal");
        close_window(&window);
    }
}

static void a_join_that_fails_half_way_can_be_made_again(void)
{
    for (int first = 0; first < 2; first++) {
        for (int storage = 0; storage < 2; storage++) {
            a_refused_resource_fails_the_join(first != 0, storage != 0);
        }
    }
}

/* An error an earlier call left is not a join's. */
static void an_earlier_error_does_not_fail_a_join(void)
{
    memset(&gpu, 0, sizeof gpu);
    Window window = {};
    gpu.error = GPU_OUT_OF_MEMORY;
    check(join(&window, &FIRST, 5) && frame(&window), "a join after an earlier call's error fails");
    close_window(&window);
}

/* Without a flashlight nothing is asked of the core or uploaded to the shades SSBO; with a live
   beam the packed words and walked count travel through, and an empty core response zeroes headers
   so frozen beams fall back to exact GPU walks. */
static void shades_upload_only_when_beams_are_live_and_zero_headers_when_core_returns_none(void)
{
    memset(&gpu, 0, sizeof gpu);
    core.shade_calls = 0;
    core.shade_return_used = 0;
    core.shade_return_walked = 0;
    Window window = {};
    if (check(join(&window, &FIRST, 5) && frame_with_beams(&window, 0), "frame without beams plays")) {
        check(core.shade_calls == 0 && gpu.shade_writes == 0,
              "no beams: expected 0 shade calls and writes, got %u and %u", (unsigned)core.shade_calls,
              (unsigned)gpu.shade_writes);
        check(actors_render_load(&window.scene.renderer).walked == 0, "no beams: walked is 0");
        check(window.scene.walked_frames == 0, "no beams: walked spread untouched");

        /* With a live beam and packed words returned, only those words upload and walked is kept. */
        core.shade_return_used = 6;
        core.shade_return_walked = 1;
        check(frame_with_beams(&window, 1), "frame with live beam plays");
        check(core.shade_calls == 1 && gpu.shade_writes == 1,
              "live beam: expected 1 shade call and write, got %u and %u", (unsigned)core.shade_calls,
              (unsigned)gpu.shade_writes);
        check(gpu.last_shade_write_bytes == 6 * sizeof(uint32_t), "live beam: uploaded %zu bytes, expected %zu",
              gpu.last_shade_write_bytes, 6 * sizeof(uint32_t));
        check(actors_render_load(&window.scene.renderer).walked == 1, "live beam: walked count carried");
        check(window.scene.walked_frames == 1 && window.scene.walked_total == 1
                  && window.scene.walked.fewest == 1 && window.scene.walked.most == 1,
              "scene walked spread tracks frames with live beams");

        /* Frozen beams with 0 words from core: zeroes 2 * rows headers and uploads them. */
        core.shade_return_used = 0;
        core.shade_return_walked = 0;
        memset(gpu.last_shade_words, 0xff, sizeof gpu.last_shade_words);
        check(frame_with_beams(&window, 1), "frame with frozen beam plays");
        uint32_t expected_headers = FIRST.kinds * 2u;
        check(gpu.shade_writes == 2 && gpu.last_shade_write_bytes == expected_headers * sizeof(uint32_t),
              "frozen beam: uploaded %zu header bytes, expected %zu", gpu.last_shade_write_bytes,
              (size_t)expected_headers * sizeof(uint32_t));
        check(window.scene.walked_frames == 2 && window.scene.walked_total == 1
                  && window.scene.walked.fewest == 0 && window.scene.walked.most == 1,
              "scene walked spread widens across live-beam frames");
        for (uint32_t i = 0; i < expected_headers; i++) {
            check(gpu.last_shade_words[i] == 0, "frozen beam: header word %u not zeroed (%u)", (unsigned)i,
                  (unsigned)gpu.last_shade_words[i]);
        }
    }
    close_window(&window);
}

/* The actors of a kind drawn depth first are drawn after those drawn at once: their depth alone, then their light
   where that very depth stands, by one vertex stage that puts a vertex at the same place in both; in a check run their
   marks before it, which leave the depth alone. */
static void a_kind_drawn_depth_first_lays_its_depth_and_then_its_light(void)
{
    static const Content MIXED = {
        .identity = 6, .kinds = 2, .bones = { 4, 4 }, .indices = { 3, 6 }, .depth_first = { 1, 0 },
    };
    for (int checked = 0; checked < 2; checked++) {
        memset(&gpu, 0, sizeof gpu);
        Window window = { .check = { .on = checked != 0, .darken = 1.0f } };
        uint32_t draws = checked != 0 ? 4 : 3;
        if (check(join(&window, &MIXED, 5) && frame(&window), "the join plays")
            && check(gpu.draws == draws, "%u draws, not %u", (unsigned)gpu.draws, (unsigned)draws)) {
            const Resource *by[4] = {};
            for (uint32_t i = 0; i < draws; i++) {
                by[i] = &gpu.made[gpu.drawn_by[i]];
                check(gpu.drawn[i] == (i == 0 ? 6 : 3), "draw %u is of %zu indices", (unsigned)i, gpu.drawn[i]);
                const char *vertex = gpu.made[by[i]->shader].vertex;
                check(vertex == gpu.made[by[0]->shader].vertex && strstr(vertex, "invariant gl_Position;") != nullptr,
                      "draw %u places its vertices apart from the others", (unsigned)i);
            }
            const Resource *depth = by[draws - 2], *seen = by[draws - 1];
            check(by[0]->compare == SG_COMPAREFUNC_LESS_EQUAL && by[0]->writes_depth
                      && by[0]->colours != SG_COLORMASK_NONE,
                  "the kind drawn at once is not drawn whole");
            check(depth->compare == SG_COMPAREFUNC_LESS_EQUAL && depth->writes_depth
                      && depth->colours == SG_COLORMASK_NONE,
                  "the first draw of a kind drawn depth first lays more or less than its depth");
            check(seen->compare == SG_COMPAREFUNC_EQUAL && !seen->writes_depth && seen->colours != SG_COLORMASK_NONE
                      && seen->shader == by[0]->shader,
                  "the last draw of a kind drawn depth first does not light what is seen of it");
            check(checked == 0 || !by[1]->writes_depth, "a check run's marks lay depth");
            check(actors_render_load(&window.scene.renderer).draws == 3, "the load counts %llu draws, not 3",
                  (unsigned long long)actors_render_load(&window.scene.renderer).draws);
        }
        close_window(&window);
    }
}

/* A horde has arrived once nine in ten of the drawn actors but the player's own have come. */
static void a_horde_has_arrived_with_nine_in_ten_come(void)
{
    check(!actors_scene_arrived(223, 249) && actors_scene_arrived(224, 249), "of 248, 224 are nine in ten");
    check(!actors_scene_arrived(0, 0) && !actors_scene_arrived(0, 1), "nobody has not arrived");
}

/* The window's report says the fewest and the most of the horde that had come to the player over its frames, and not
   the last frame's alone. */
static void a_window_holds_the_fewest_and_the_most_that_arrived(void)
{
    static const uint32_t ARRIVED[] = { 7, 3, 12, 9 };
    memset(&gpu, 0, sizeof gpu);
    Window window = {};
    if (check(join(&window, &FIRST, 5) && frame(&window), "the join plays")) {
        for (size_t i = 0; i < sizeof ARRIVED / sizeof *ARRIVED; i++) {
            core.told_near_own = ARRIVED[i];
            check(frame(&window) && actors_scene_window_frame(&window.scene, &(MorkPosition){}), "frame %zu plays", i);
        }
        check(window.scene.window_arrived.fewest == 3 && window.scene.window_arrived.most == 12,
              "%llu to %llu arrived, not 3 to 12", (unsigned long long)window.scene.window_arrived.fewest,
              (unsigned long long)window.scene.window_arrived.most);
        core.told_near_own = 0;
        check(frame(&window) && actors_scene_window_frame(&window.scene, &(MorkPosition){}), "the last frame plays");
        check(window.scene.window_arrived_frames == 4, "%llu frames with the horde arrived, not 4 of 5",
              (unsigned long long)window.scene.window_arrived_frames);
    }
    core.told_near_own = 0;
    close_window(&window);
}

/* The core holds the last pump's count on: a frame that makes no pump carried nobody. */
static void a_window_holds_the_fewest_and_the_most_carried_and_none_in_a_frame_without_a_pump(void)
{
    static const uint32_t CARRIED[] = { 7, 3, 12, 9 };
    memset(&gpu, 0, sizeof gpu);
    Window window = {};
    if (check(join(&window, &FIRST, 5) && frame(&window), "the join plays")) {
        const ActorsSpread *carried = &window.scene.window_carried;
        for (size_t i = 0; i < sizeof CARRIED / sizeof *CARRIED; i++) {
            core.told_carried = CARRIED[i];
            check(frame(&window) && actors_scene_window_frame(&window.scene, &(MorkPosition){}), "frame %zu plays", i);
        }
        check(carried->fewest == 3 && carried->most == 12, "%llu to %llu carried, not 3 to 12",
              (unsigned long long)carried->fewest, (unsigned long long)carried->most);
        const Camera camera = { .forward = { 0, 0, 1 }, .fov_y = 1.2f, .near = 0.1f, .far = 100.0f };
        check(actors_scene_upload(&window.scene, &camera, 1.0f, 0)
                  && actors_scene_window_frame(&window.scene, &(MorkPosition){}),
              "a frame without a pump plays");
        check(carried->fewest == 0 && carried->most == 12, "%llu to %llu carried, not 0 to 12",
              (unsigned long long)carried->fewest, (unsigned long long)carried->most);
    }
    core.told_carried = 0;
    close_window(&window);
}

/* Of two actors at two levels, the farther behind the eye in one frame: it is drawn at its level and not submitted
   there, and the nearer's level is submitted whole. */
static void a_window_holds_the_fewest_and_the_most_submitted_at_each_level(void)
{
    static const uint32_t BEHIND[] = { 0, 1, 0 };
    memset(&gpu, 0, sizeof gpu);
    Window window = {};
    core.coarser = 1;
    if (check(join(&window, &FIRST, 5) && frame(&window), "the join plays")) {
        for (size_t i = 0; i < sizeof BEHIND / sizeof *BEHIND; i++) {
            core.behind = BEHIND[i];
            check(frame(&window) && actors_scene_window_frame(&window.scene, &(MorkPosition){}), "frame %zu plays", i);
        }
        const ActorsSpread *drawn = window.scene.window_levels;
        const ActorsSpread *submitted = window.scene.window_submitted_levels;
        for (uint32_t level = 0; level < 2; level++) {
            check(drawn[level].fewest == 1 && drawn[level].most == 1, "level %u: %llu to %llu drawn", (unsigned)level,
                  (unsigned long long)drawn[level].fewest, (unsigned long long)drawn[level].most);
            check(submitted[level].fewest == 1 - level && submitted[level].most == 1,
                  "level %u: %llu to %llu submitted", (unsigned)level, (unsigned long long)submitted[level].fewest,
                  (unsigned long long)submitted[level].most);
        }
    }
    core.coarser = 0;
    core.behind = 0;
    close_window(&window);
}

/* The window's vertices and triangles are those of the actors submitted, the fewest and the most over its frames: with
   one of the two kinds behind the eye, the other's mesh alone. */
static void a_window_holds_the_fewest_and_the_most_vertices_and_triangles_submitted(void)
{
    static const uint32_t BEHIND[] = { 0, 1, 0 };
    memset(&gpu, 0, sizeof gpu);
    Window window = {};
    if (check(join(&window, &FIRST, 5) && frame(&window), "the join plays")) {
        for (size_t i = 0; i < sizeof BEHIND / sizeof *BEHIND; i++) {
            core.behind = BEHIND[i];
            check(frame(&window) && actors_scene_window_frame(&window.scene, &(MorkPosition){}), "frame %zu plays", i);
        }
        const ActorsScene *scene = &window.scene;
        check(scene->window_submitted.fewest == 1 && scene->window_submitted.most == 2, "%llu to %llu submitted",
              (unsigned long long)scene->window_submitted.fewest, (unsigned long long)scene->window_submitted.most);
        check(scene->window_vertices.fewest == VERTICES && scene->window_vertices.most == UINT64_C(2) * VERTICES,
              "%llu to %llu vertices", (unsigned long long)scene->window_vertices.fewest,
              (unsigned long long)scene->window_vertices.most);
        check(scene->window_triangles.fewest == FIRST.indices[0] / 3
                  && scene->window_triangles.most == (FIRST.indices[0] + FIRST.indices[1]) / 3,
              "%llu to %llu triangles", (unsigned long long)scene->window_triangles.fewest,
              (unsigned long long)scene->window_triangles.most);
    }
    core.behind = 0;
    close_window(&window);
}

void actors_scene_checks(void)
{
    a_join_of_other_content_or_slots_draws_that_server_s_actors();
    a_rejoin_of_the_same_remakes_nothing();
    many_joins_leak_nothing();
    a_join_that_fails_half_way_can_be_made_again();
    an_earlier_error_does_not_fail_a_join();
    shades_upload_only_when_beams_are_live_and_zero_headers_when_core_returns_none();
    a_kind_drawn_depth_first_lays_its_depth_and_then_its_light();
    a_horde_has_arrived_with_nine_in_ten_come();
    a_window_holds_the_fewest_and_the_most_that_arrived();
    a_window_holds_the_fewest_and_the_most_carried_and_none_in_a_frame_without_a_pump();
    a_window_holds_the_fewest_and_the_most_submitted_at_each_level();
    a_window_holds_the_fewest_and_the_most_vertices_and_triangles_submitted();
}
