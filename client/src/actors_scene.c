#include "actors_scene.h"

#include <inttypes.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "gpu.h"
#include "platform.h"
#include "report.h"

/* The camera circles the crowd slowly, seeing all of it from a little above. */
constexpr float ORBIT_RADIANS_PER_SECOND = 0.1f;
constexpr float ORBIT_START = 0.6f;
constexpr float CAMERA_FOV_Y = 1.0f;
constexpr float LOOK_AT_HEIGHT = 1.0f;
/* Where a player's eyes are above its feet, in metres: the body is 1.8 high. */
constexpr float EYE_HEIGHT = 1.6f;
/* A facing is in 65536ths of a turn; the actors turn in radians. */
constexpr float YAW_RADIANS = 6.2831853f / 65536.0f;
constexpr size_t REASON_CAPACITY = 256;

static bool refused(MorkResult result, const char *what)
{
    if (result == MorkResult_Ok) {
        return false;
    }
    fprintf(stderr, "actors: the core refused %s (result %u)\n", what, (unsigned)result);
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
                       uint32_t remotes)
{
    memset(scene, 0, sizeof *scene);
    scene->core = core;
    scene->capacity = count + remotes;
    char why[REASON_CAPACITY] = "";
    MorkFootprint footprint = {};
    if (mork_core_content_footprint(options->content_dir, options->assets_dir, &footprint, why, sizeof why)
        != MorkResult_Ok) {
        fprintf(stderr, "actors: the content is unusable: %s\n", why);
        return false;
    }
    scene->content_block = block_alloc(footprint.bytes, footprint.alignment);
    if (scene->content_block == nullptr) {
        fprintf(stderr, "actors: no memory for the content block\n");
        return false;
    }
    if (mork_core_content_load(core, scene->content_block, footprint.bytes, options->content_dir,
                               options->assets_dir, why, sizeof why)
        != MorkResult_Ok) {
        fprintf(stderr, "actors: the kinds did not load: %s\n", why);
        return false;
    }
    scene->content_bytes = footprint.bytes;
    report_block_frozen("content", scene->content_bytes);
    return crowd_alloc(&scene->crowd, count);
}

/* The renderer is made to the table's palette row, which only a session's view gives. */
static bool start(ActorsScene *scene, MorkPosition corner)
{
    MorkActorsView view = {};
    if (refused(mork_core_actors_view(scene->core, &view), "the actors' view")
        || !actors_render_init(&scene->renderer, scene->core, scene->capacity, view.row_floats)
        || !crowd_spawn(&scene->crowd, scene->core, corner)) {
        return false;
    }
    printf("actors: %" PRIu32 " spawned over %.0f m\n", scene->crowd.count, (double)scene->crowd.side);
    scene->started = true;
    return true;
}

/* Circles the crowd's centre, looking at it from a little above. */
static bool place_camera(ActorsScene *scene)
{
    const Crowd *crowd = &scene->crowd;
    float angle = ORBIT_START + ORBIT_RADIANS_PER_SECOND * (float)crowd->time;
    float radius = crowd->side * 0.8f + 10.0f;
    float height = crowd->side * 0.35f + 4.0f;
    float away[3] = { sinf(angle) * radius, height, cosf(angle) * radius };
    if (refused(mork_position_moved(&crowd->centre, away[0], away[1], away[2], &scene->camera.eye), "the camera")) {
        return false;
    }
    float toward[3] = { -away[0], LOOK_AT_HEIGHT - away[1], -away[2] };
    float length = sqrtf(toward[0] * toward[0] + toward[1] * toward[1] + toward[2] * toward[2]);
    for (int axis = 0; axis < 3; axis++) {
        scene->camera.forward[axis] = toward[axis] / length;
    }
    scene->camera.fov_y = CAMERA_FOV_Y;
    return true;
}

/* Looks out from the player's own eyes, along the way it faces. */
static bool place_camera_on_player(ActorsScene *scene, const MorkPlayer *player)
{
    float up[3] = { 0.0f, EYE_HEIGHT, 0.0f };
    float heading = (float)player->yaw * YAW_RADIANS;
    if (refused(mork_position_moved(&player->position, up[0], up[1], up[2], &scene->camera.eye), "the camera")) {
        return false;
    }
    scene->camera.forward[0] = sinf(heading);
    scene->camera.forward[1] = 0.0f;
    scene->camera.forward[2] = cosf(heading);
    scene->camera.fov_y = CAMERA_FOV_Y;
    scene->ground = player->position;
    return true;
}

bool actors_scene_update(ActorsScene *scene, MorkPosition corner, float dt, const MorkPlayer *player)
{
    if (!scene->started && !start(scene, corner)) {
        return false;
    }
    CpuScope script = cpu_scope_begin();
    bool scripted = crowd_script(&scene->crowd, dt);
    cpu_scope_end(scene->core, MorkTiming_ActorsScript, script);
    bool placed = false;
    if (player->tick > 0) {
        placed = place_camera_on_player(scene, player);
    } else {
        scene->ground = scene->crowd.centre;
        placed = place_camera(scene);
    }
    if (!scripted || !placed
        || refused(mork_core_actors_pump(scene->core, dt, &scene->camera.eye), "the actors' pump")) {
        return false;
    }
    scene->composed = !refused(mork_core_actors_view(scene->core, &scene->view), "the actors' view");
    return scene->composed;
}

void actors_scene_draw(ActorsScene *scene, float aspect)
{
    if (!scene->started) {
        return;
    }
    if (scene->composed) {
        gpu_span_begin(GPU_SPAN_UPLOAD);
        actors_render_upload(&scene->renderer, &scene->view);
        gpu_span_end(GPU_SPAN_UPLOAD);
        scene->composed = false;
    }
    actors_render_ground(&scene->renderer, &scene->camera, scene->ground, aspect);
    gpu_span_begin(GPU_SPAN_ACTORS);
    actors_render_draw(&scene->renderer, &scene->camera, aspect);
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
