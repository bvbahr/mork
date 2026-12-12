#include "actors_scene.h"

#include <inttypes.h>
#include <stdckdint.h>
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

bool actors_scene_assets(const Options *options, bool wanted, bool world, const char **assets_dir)
{
    *assets_dir = nullptr;
    bool there = is_directory(options->assets_dir);
    if (options->assets_given && !there) {
        fprintf(stderr, "--assets %s is no folder of unpacked assets (mork-assets unpack makes one)\n",
                options->assets_dir);
        return false;
    }
    if (!wanted) {
        return true;
    }
    if (!world) {
        printf("actors: left out, as they stand in the world, which this client does not draw\n");
    } else if (!actors_render_supported()) {
        printf("actors: left out, as this graphics backend has no actor shaders yet\n");
    } else if (!there) {
        printf("actors: left out, as there are no unpacked assets at %s (mork-assets unpack makes them)\n",
               options->assets_dir);
    } else {
        *assets_dir = options->assets_dir;
    }
    return true;
}

bool actors_scene_init(ActorsScene *scene, MorkCore *core, uint32_t count, uint32_t kind, uint32_t remotes,
                       const MorkViewSettings *view, LightCheckShading check)
{
    memset(scene, 0, sizeof *scene);
    scene->core = core;
    /* --actors can replace the crowd size after content validation. */
    if (ckd_add(&scene->capacity, count, remotes)) {
        fprintf(stderr, "actors: the crowd and players overflow the session's actor count\n");
        return false;
    }
    scene->lit_as = view;
    scene->check = check;
    return crowd_alloc(&scene->crowd, count, kind);
}

void actors_scene_rekind(ActorsScene *scene, uint32_t kind)
{
    scene->crowd.kind = kind;
}

/* The renderer is made to the table's palette row, which only a session's view gives. */
static bool start(ActorsScene *scene, MorkPosition corner)
{
    MorkActorsView view = {};
    if (core_failed(mork_core_actors_view(scene->core, &view), "the actors' view")
        || !actors_render_init(&scene->renderer, scene->core, scene->capacity, view.row_floats, scene->lit_as,
                               scene->check)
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

bool actors_scene_update(ActorsScene *scene, MorkPosition corner, float dt, const MorkPosition *eye,
                         const MorkFirstPersonEye *first_person)
{
    if (!scene->started && !start(scene, corner)) {
        return false;
    }
    CpuScope script = cpu_scope_begin();
    bool scripted = crowd_script(&scene->crowd, dt);
    cpu_scope_end(scene->core, MorkTiming_ActorsScript, script);
    if (!scripted || core_failed(mork_core_actors_pump(scene->core, dt, eye, first_person), "the actors' pump")) {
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

void actors_scene_draw(const ActorsScene *scene, const Camera *camera, float aspect, const SkyUniforms *sky,
                       const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                       const BeamUniforms *beamed)
{
    if (!scene->started) {
        return;
    }
    gpu_span_begin(GPU_SPAN_ACTORS);
    actors_render_draw(&scene->renderer, camera, aspect, sky, carried, seen, beams, beamed);
    gpu_span_end(GPU_SPAN_ACTORS);
}

void actors_scene_release(ActorsScene *scene)
{
    actors_render_shutdown(&scene->renderer);
    crowd_free(&scene->crowd);
    memset(scene, 0, sizeof *scene);
}
