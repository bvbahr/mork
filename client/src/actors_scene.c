#include "actors_scene.h"

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#include "gpu.h"
#include "platform.h"
#include "report.h"


static bool core_failed(MorkResult result, const char *what)
{
    if (result == MorkResult_Ok) {
        return false;
    }
    fprintf(stderr, "actors: the core gave an error for %s (result %u)\n", what, (unsigned)result);
    return true;
}

bool actors_scene_possible(const Options *options)
{
    if (!actors_render_supported()) {
        printf("actors: left out, as this graphics backend has no actor shaders yet\n");
        return false;
    }
    if (!is_directory(options->assets_dir)) {
        printf("actors: left out, as there are no unpacked assets at %s (mork-assets unpack makes them)\n",
               options->assets_dir);
        return false;
    }
    return true;
}

bool actors_scene_load(ActorsScene *scene, MorkCore *core, const Options *options, uint32_t count,
                       uint32_t kind, uint32_t remotes, const MorkViewSettings *view)
{
    memset(scene, 0, sizeof *scene);
    scene->core = core;
    scene->capacity = count + remotes;
    scene->lit_as = view;
    char why[REASON_CAPACITY] = "";
    MorkFootprint footprint = {};
    uint64_t sizing_ns = now_ns();
    if (mork_core_content_footprint(options->content_dir, options->assets_dir, &footprint, why, sizeof why)
        != MorkResult_Ok) {
        fprintf(stderr, "actors: the content is unusable: %s\n", why);
        return false;
    }
    report_mark("content-footprint", sizing_ns);
    scene->content_block = block_alloc(footprint.bytes, footprint.alignment);
    if (scene->content_block == nullptr) {
        fprintf(stderr, "actors: no memory for the content block\n");
        return false;
    }
    uint64_t loading_ns = now_ns();
    if (mork_core_content_load(core, scene->content_block, footprint.bytes, options->content_dir,
                               options->assets_dir, why, sizeof why)
        != MorkResult_Ok) {
        fprintf(stderr, "actors: the kinds did not load: %s\n", why);
        return false;
    }
    report_mark("content-load", loading_ns);
    scene->content_bytes = footprint.bytes;
    report_block_frozen("content", scene->content_bytes);
    return crowd_alloc(&scene->crowd, count, kind);
}

/* The renderer is made to the table's palette row, which only a session's view gives. */
static bool start(ActorsScene *scene, MorkPosition corner)
{
    MorkActorsView view = {};
    if (core_failed(mork_core_actors_view(scene->core, &view), "the actors' view")
        || !actors_render_init(&scene->renderer, scene->core, scene->capacity, view.row_floats, scene->lit_as)
        || !crowd_spawn(&scene->crowd, scene->core, corner)) {
        return false;
    }
    printf("actors: %" PRIu32 " spawned over %.0f m\n", scene->crowd.count, (double)scene->crowd.side);
    scene->started = true;
    return true;
}

void actors_scene_report(const ActorsScene *scene)
{
    if (!scene->started) {
        return;
    }
    ActorsLoad load = actors_render_load(&scene->renderer);
    printf("actors: %" PRIu64 " drawn, %" PRIu64 " triangles, %" PRIu64 " bones\n", load.actors, load.triangles,
           load.bones);
}

bool actors_scene_update(ActorsScene *scene, MorkPosition corner, float dt, const MorkPosition *eye)
{
    if (!scene->started && !start(scene, corner)) {
        return false;
    }
    CpuScope script = cpu_scope_begin();
    bool scripted = crowd_script(&scene->crowd, dt);
    cpu_scope_end(scene->core, MorkTiming_ActorsScript, script);
    if (!scripted || core_failed(mork_core_actors_pump(scene->core, dt, eye), "the actors' pump")) {
        return false;
    }
    scene->composed = !core_failed(mork_core_actors_view(scene->core, &scene->view), "the actors' view");
    return scene->composed;
}

void actors_scene_upload(ActorsScene *scene)
{
    if (scene->composed) {
        actors_render_upload(&scene->renderer, &scene->view);
        scene->composed = false;
    }
}

void actors_scene_draw(const ActorsScene *scene, const Camera *camera, float aspect)
{
    if (!scene->started) {
        return;
    }
    gpu_span_begin(GPU_SPAN_ACTORS);
    actors_render_draw(&scene->renderer, camera, aspect);
    gpu_span_end(GPU_SPAN_ACTORS);
}

void actors_scene_release(ActorsScene *scene)
{
    actors_render_shutdown(&scene->renderer);
    crowd_free(&scene->crowd);
    if (scene->content_block != nullptr) {
        block_free(scene->content_block);
        report_block_freed(scene->content_bytes);
    }
    memset(scene, 0, sizeof *scene);
}
