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

bool actors_scene_assets(const Options *options, bool wanted, const char **assets_dir)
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
    if (!there) {
        printf("actors: left out, as there are no unpacked assets at %s (mork-assets unpack makes them)\n",
               options->assets_dir);
    } else {
        *assets_dir = options->assets_dir;
    }
    return true;
}

/* The crowd the counts by kind add up to; the content bounds it. */
static uint32_t counts_total(const uint32_t counts[static MORK_MAX_ACTOR_KINDS])
{
    uint32_t total = 0;
    for (size_t kind = 0; kind < MORK_MAX_ACTOR_KINDS; kind++) {
        total += counts[kind];
    }
    return total;
}

bool actors_scene_init(ActorsScene *scene, MorkCore *core, uint32_t count, const MorkContent *content,
                       const MorkViewSettings *view, LightCheckShading check)
{
    memset(scene, 0, sizeof *scene);
    scene->core = core;
    scene->lit_as = view;
    scene->check = check;
    scene->crowd_count = count;
    actors_scene_rekind(scene, content);
    uint32_t counted = counts_total(scene->crowd_counts);
    if (scene->crowd_counted && counted != count) {
        fprintf(stderr, "actors: the crowd's counts by kind add up to %" PRIu32 ", not to the crowd of %" PRIu32 "\n",
                counted, count);
        return false;
    }
    return true;
}

void actors_scene_rekind(ActorsScene *scene, const MorkContent *content)
{
    scene->crowd_kind = content->actor_kind;
    memcpy(scene->crowd_counts, content->actor_counts, sizeof scene->crowd_counts);
    scene->crowd_counted = counts_total(content->actor_counts) != 0;
}

/* Gives back the renderer's session, if it holds one, and the ledger's freeze of its arrays. */
static void let_go(ActorsScene *scene)
{
    if (scene->renderer.store.block != nullptr) {
        report_block_freed(scene->renderer.store.bytes);
        actors_render_let_go(&scene->renderer);
    }
}

bool actors_scene_limits(ActorsScene *scene, MorkSessionLimits *limits, uint64_t *held)
{
    *held = scene->renderer.store.bytes;
    uint32_t kinds = 0;
    uint32_t bones[MORK_MAX_ACTOR_KINDS];
    if (!actors_render_kinds(scene->core, &kinds, bones)) {
        return false;
    }
    uint32_t max_bones = actors_max_bones(kinds, bones);
    limits->client_bytes_per_actor = (uint32_t)actors_store_slot_bytes(max_bones);
    limits->client_bytes_of_kinds = actors_store_kinds_bytes(kinds, bones);
    return true;
}

bool actors_scene_hold(ActorsScene *scene, uint32_t slots)
{
    if (actors_render_made_for(&scene->renderer, scene->core, slots)) {
        return true;
    }
    let_go(scene);
    if (!actors_render_hold(&scene->renderer, scene->core, slots, scene->lit_as, scene->check)) {
        return false;
    }
    report_block_frozen("actors", scene->renderer.store.bytes);
    return true;
}

/* Whether the renderer holds a session's resources. */
static bool made(const ActorsScene *scene)
{
    return scene->renderer.store.block != nullptr;
}

/* The renderer was made before the session opened, to the slots its plan gave and the rows its content takes, which
   the table of the session must have. */
static bool fits(const ActorsScene *scene, const MorkActorsView *view)
{
    if (view->capacity == scene->renderer.capacity && view->row_floats == scene->renderer.row_floats) {
        return true;
    }
    fprintf(stderr,
            "actors: the session holds %" PRIu32 " slots of %" PRIu32 " palette floats, and the renderer was made for "
            "%" PRIu32 " of %" PRIu32 "\n",
            view->capacity, view->row_floats, scene->renderer.capacity, scene->renderer.row_floats);
    return false;
}

/* Stands the crowd in the session's table. */
static bool start(ActorsScene *scene, MorkPosition corner)
{
    MorkActorsView view = {};
    if (core_failed(mork_core_actors_view(scene->core, &view), "the actors' view")
        || !fits(scene, &view)
        || core_failed(scene->crowd_counted
                           ? mork_core_crowd_stand_counts(scene->core, scene->crowd_counts, MORK_MAX_ACTOR_KINDS, &corner,
                                                          &scene->crowd_side)
                           : mork_core_crowd_stand(scene->core, scene->crowd_count, scene->crowd_kind, &corner,
                                                   &scene->crowd_side),
                       "the crowd")) {
        return false;
    }
    printf("actors: %" PRIu32 " spawned over %.0f m\n", scene->crowd_count, (double)scene->crowd_side);
    scene->stood = true;
    return true;
}

void actors_scene_new_session(ActorsScene *scene)
{
    scene->stood = false;
    scene->composed = false;
}

void actors_scene_report(const ActorsScene *scene)
{
    if (!made(scene)) {
        return;
    }
    ActorsLoad load = actors_render_load(&scene->renderer);
    printf("actors: %" PRIu64 " drawn, %" PRIu64 " vertices, %" PRIu64 " triangles, %" PRIu64 " draws, %" PRIu64
           " bones\n",
           load.actors, load.vertices, load.triangles, load.draws, load.bones);
    printf("actors: %" PRIu64 " submitted\n", load.submitted);
    if (scene->walked_frames != 0) {
        printf("actors: walked %" PRIu64 " to %" PRIu64 " (%" PRIu64 " over %" PRIu64 " frames)\n",
               scene->walked.fewest, scene->walked.most, scene->walked_total, scene->walked_frames);
    }
    for (uint32_t kind = 0; kind < MORK_MAX_ACTOR_KINDS; kind++) {
        if (load.by_kind[kind] != 0) {
            printf("actors: kind %" PRIu32 " drawn %" PRIu64 "\n", kind, load.by_kind[kind]);
        }
    }
    for (uint32_t level = 0; level < MORK_MAX_ACTOR_LEVELS; level++) {
        if (load.by_level[level] != 0) {
            printf("actors: level %" PRIu32 " drawn %" PRIu64 "\n", level, load.by_level[level]);
        }
    }
    if (scene->window_frames != 0) {
        printf("actors: window drawn %" PRIu64 " to %" PRIu64 " over %" PRIu64 " frames\n",
               scene->window_drawn.fewest, scene->window_drawn.most, scene->window_frames);
        for (uint32_t level = 0; level < MORK_MAX_ACTOR_LEVELS; level++) {
            if (scene->window_levels[level].most != 0) {
                printf("actors: window level %" PRIu32 " drawn %" PRIu64 " to %" PRIu64 "\n", level,
                       scene->window_levels[level].fewest, scene->window_levels[level].most);
                printf("actors: window level %" PRIu32 " submitted %" PRIu64 " to %" PRIu64 "\n", level,
                       scene->window_submitted_levels[level].fewest, scene->window_submitted_levels[level].most);
            }
        }
        printf("actors: window submitted %" PRIu64 " to %" PRIu64 "\n", scene->window_submitted.fewest,
               scene->window_submitted.most);
        printf("actors: window vertices %" PRIu64 " to %" PRIu64 "\n", scene->window_vertices.fewest,
               scene->window_vertices.most);
        printf("actors: window triangles %" PRIu64 " to %" PRIu64 "\n", scene->window_triangles.fewest,
               scene->window_triangles.most);
        printf("actors: window left out %" PRIu64 " to %" PRIu64 "\n", scene->window_left_out.fewest,
               scene->window_left_out.most);
        printf("actors: window walked %" PRIu64 " to %" PRIu64 "\n", scene->window_walked.fewest,
               scene->window_walked.most);
        printf("actors: window posed %" PRIu64 " to %" PRIu64 "\n", scene->window_posed.fewest,
               scene->window_posed.most);
        printf("actors: window carried %" PRIu64 " to %" PRIu64 "\n", scene->window_carried.fewest,
               scene->window_carried.most);
        printf("actors: window beamed %" PRIu64 " to %" PRIu64 "\n", scene->window_beamed.fewest,
               scene->window_beamed.most);
        printf("actors: window beamed-left-out %" PRIu64 " to %" PRIu64 "\n", scene->window_beamed_left_out.fewest,
               scene->window_beamed_left_out.most);
        printf("actors: window arrived %" PRIu64 " to %" PRIu64 " with %" PRIu32 " in 10 over %" PRIu64 " frames\n",
               scene->window_arrived.fewest, scene->window_arrived.most, ARRIVED_IN_TEN,
               scene->window_arrived_frames);
    }
}

bool actors_scene_update(ActorsScene *scene, MorkPosition corner, float dt, const MorkPosition *eye,
                         const MorkFirstPersonEye *first_person)
{
    if (!scene->stood && !start(scene, corner)) {
        return false;
    }
    if (core_failed(mork_core_actors_pump(scene->core, dt, eye, first_person), "the actors' pump")) {
        return false;
    }
    scene->composed = !core_failed(mork_core_actors_view(scene->core, &scene->view), "the actors' view");
    return scene->composed;
}

/* Widens `spread` to take in `count`, the first of the window's frames setting it. */
static void spread_over(ActorsSpread *spread, uint64_t count, bool first)
{
    if (first || count < spread->fewest) {
        spread->fewest = count;
    }
    if (first || count > spread->most) {
        spread->most = count;
    }
}

bool actors_scene_upload(ActorsScene *scene, const Camera *camera, float aspect, uint64_t beams_live)
{
    /* A frame that keeps the last composition drawn posed nobody. */
    scene->posed = 0;
    scene->pumped = scene->composed;
    if (scene->composed) {
        actors_render_upload(&scene->renderer, &scene->view);
        scene->posed = scene->view.posed;
        scene->composed = false;
    }
    if (!made(scene)) {
        return true;
    }
    if (!actors_render_cull(&scene->renderer, scene->core, camera, aspect, beams_live)) {
        return false;
    }
    if (beams_live != 0) {
        spread_over(&scene->walked, scene->renderer.walked, scene->walked_frames == 0);
        scene->walked_total += scene->renderer.walked;
        scene->walked_frames++;
    }
    return true;
}

bool actors_scene_arrived(uint32_t arrived, uint64_t drawn)
{
    return arrived != 0 && drawn > 1 && (uint64_t)arrived * 10 >= (drawn - 1) * ARRIVED_IN_TEN;
}

bool actors_scene_window_frame(ActorsScene *scene, const MorkPosition *eye)
{
    if (!made(scene)) {
        return true;
    }
    uint32_t beamed = 0;
    uint32_t beamed_left_out = 0;
    if (core_failed(mork_core_near_crowd_beamed(scene->core, eye, scene->renderer.store.row_submitted,
                                                scene->renderer.capacity, &beamed, &beamed_left_out),
                    "the beamed actors")) {
        return false;
    }
    uint32_t arrived = 0;
    if (core_failed(mork_core_told_near_own(scene->core, ARRIVED_M, &arrived), "the arrived actors")) {
        return false;
    }
    /* The core keeps the last pump's count, which a frame that made none did not carry. */
    uint32_t carried = 0;
    if (scene->pumped && core_failed(mork_core_told_carried(scene->core, &carried), "the carried actors")) {
        return false;
    }
    ActorsLoad load = actors_render_load(&scene->renderer);
    bool first = scene->window_frames == 0;
    spread_over(&scene->window_drawn, load.actors, first);
    for (uint32_t level = 0; level < MORK_MAX_ACTOR_LEVELS; level++) {
        spread_over(&scene->window_levels[level], load.by_level[level], first);
        spread_over(&scene->window_submitted_levels[level], load.submitted_by_level[level], first);
    }
    spread_over(&scene->window_carried, carried, first);
    spread_over(&scene->window_submitted, load.submitted, first);
    spread_over(&scene->window_vertices, load.vertices, first);
    spread_over(&scene->window_triangles, load.triangles, first);
    spread_over(&scene->window_left_out, load.left_out, first);
    spread_over(&scene->window_walked, load.walked, first);
    spread_over(&scene->window_posed, scene->posed, first);
    spread_over(&scene->window_beamed, beamed, first);
    spread_over(&scene->window_beamed_left_out, beamed_left_out, first);
    spread_over(&scene->window_arrived, arrived, first);
    scene->window_arrived_frames += actors_scene_arrived(arrived, load.actors) ? 1 : 0;
    scene->window_frames++;
    return true;
}

void actors_scene_draw(const ActorsScene *scene, const Camera *camera, float aspect, const SkyUniforms *sky,
                       const CarriedLights *carried, const CarriedUniforms *seen, const BeamLights *beams,
                       const BeamUniforms *beamed, const ShadeUniforms *shade)
{
    if (!made(scene)) {
        return;
    }
    gpu_span_begin(GPU_SPAN_ACTORS);
    actors_render_draw(&scene->renderer, camera, aspect, sky, carried, seen, beams, beamed, shade);
    gpu_span_end(GPU_SPAN_ACTORS);
}

void actors_scene_release(ActorsScene *scene)
{
    let_go(scene);
    actors_render_shutdown(&scene->renderer);
    memset(scene, 0, sizeof *scene);
}
