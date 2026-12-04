// The core's C API as the client sees it: through the generated header, from C. `api_test <mobs dir>`
#include <math.h>
#include <stdio.h>
#include <string.h>

#include "actors_core.h"

static int failures;

#define CHECK(cond)                                                       \
    do {                                                                  \
        if (!(cond)) {                                                    \
            fprintf(stderr, "%s:%d: failed: %s\n", __FILE__, __LINE__, #cond); \
            failures++;                                                   \
        }                                                                 \
    } while (0)

static const char *const mobs[] = {"shambler", "bogling", "gorehorn"};
enum { MOB_COUNT = sizeof mobs / sizeof mobs[0], CAPACITY = 8, MAX_BONES = 24 };

static void creation_is_refused_when_misused(void) {
    ActorsCore *core = NULL;
    ActorsConfig config = {.api_version = ACTORS_API_VERSION + 1, .capacity = 4, .max_kinds = 4, .max_bones = 24};
    CHECK(actors_core_create(&config, &core) == ActorsResult_VersionMismatch && core == NULL);
    config.api_version = ACTORS_API_VERSION;
    config.capacity = 0;
    CHECK(actors_core_create(&config, &core) == ActorsResult_InvalidArgument && core == NULL);
    CHECK(actors_core_create(NULL, &core) == ActorsResult_NullArgument);
    CHECK(actors_core_create(&config, NULL) == ActorsResult_NullArgument);
    actors_core_destroy(NULL);
    actors_core_destroy(&core);
}

static void kinds_are_bounded(const char *dir) {
    ActorsCore *core = NULL;
    ActorsConfig config = {.api_version = ACTORS_API_VERSION, .capacity = 1, .max_kinds = 1, .max_bones = MAX_BONES};
    CHECK(actors_core_create(&config, &core) == ActorsResult_Ok);
    uint32_t kind;
    CHECK(actors_load_kind(core, dir, "no-such-mob", &kind) == ActorsResult_LoadFailed);
    CHECK(strstr(actors_last_error(core), "no-such-mob") != NULL);
    CHECK(actors_load_kind(core, dir, mobs[0], &kind) == ActorsResult_Ok);
    CHECK(actors_load_kind(core, dir, mobs[1], &kind) == ActorsResult_TooManyKinds);
    actors_core_destroy(&core);
    config = (ActorsConfig){.api_version = ACTORS_API_VERSION, .capacity = 1, .max_kinds = 1, .max_bones = 12};
    CHECK(actors_core_create(&config, &core) == ActorsResult_Ok);
    CHECK(actors_load_kind(core, dir, mobs[0], &kind) == ActorsResult_TooManyBones);
    actors_core_destroy(&core);
}

static void meshes_are_neutral_vertex_data(ActorsCore *core, uint32_t kind) {
    ActorsMeshView mesh;
    CHECK(actors_kind_mesh(core, kind, &mesh) == ActorsResult_Ok);
    CHECK(mesh.vertex_count > 0 && mesh.index_count % 3 == 0 && mesh.bones == 18);
    uint32_t bad_bones = 0, bad_indices = 0;
    for (uint32_t v = 0; v < mesh.vertex_count; v++) bad_bones += mesh.vertices[v].bone >= mesh.bones;
    for (uint32_t i = 0; i < mesh.index_count; i++) bad_indices += mesh.indices[i] >= mesh.vertex_count;
    CHECK(bad_bones == 0 && bad_indices == 0);
    CHECK(actors_kind_mesh(core, MOB_COUNT, &mesh) == ActorsResult_UnknownKind);
}

static void the_view_holds_every_actor_once(ActorsCore *core, const ActorsHandle *handles, uint32_t count) {
    ActorsView view;
    CHECK(actors_view(core, &view) == ActorsResult_Ok);
    CHECK(view.rows == count && view.kind_count == MOB_COUNT && view.row_floats == MAX_BONES * ACTORS_FLOATS_PER_BONE);
    uint32_t next_row = 0;
    for (uint32_t k = 0; k < view.kind_count; k++) {
        CHECK(view.kinds[k].first_row == next_row);
        next_row += view.kinds[k].rows;
    }
    CHECK(next_row == count);
    for (uint32_t h = 0; h < count; h++) {
        uint32_t seen = 0;
        for (uint32_t row = 0; row < view.rows; row++) {
            seen += view.handles[row].slot == handles[h].slot && view.handles[row].generation == handles[h].generation;
        }
        CHECK(seen == 1);
    }
    // Every bone's rotation is a rotation: unit rows.
    double worst = 0;
    for (uint32_t row = 0; row < view.rows; row++) {
        const float *bone = view.palette + (size_t)row * view.row_floats;
        for (int axis = 0; axis < 3; axis++) {
            const float *r = bone + axis * 4;
            worst = fmax(worst, fabs(sqrt(r[0] * r[0] + r[1] * r[1] + r[2] * r[2]) - 1.0));
        }
    }
    CHECK(worst < 1e-5);
}

static void handles_go_stale(ActorsCore *core, uint32_t kind) {
    ActorsPosition at = {{0, 0, 0}, {1, 0, 1}};
    ActorsHandle handle;
    CHECK(actors_spawn(core, kind, 7, &at, 0, &handle) == ActorsResult_Ok);
    CHECK(actors_despawn(core, handle) == ActorsResult_Ok);
    CHECK(actors_despawn(core, handle) == ActorsResult_StaleHandle);
    CHECK(actors_start_flinch(core, handle) == ActorsResult_StaleHandle);
    ActorsHandle null_handle = {0};
    CHECK(actors_set_head_yaw(core, null_handle, 0) == ActorsResult_StaleHandle);
    ActorsPosition outside = {{0, 0, 0}, {ACTORS_CHUNK_METRES, 0, 0}};
    CHECK(actors_spawn(core, kind, 7, &outside, 0, &handle) == ActorsResult_InvalidArgument);
}

static void positions_cross_chunks(void) {
    ActorsPosition from = {{100000, 0, -50000}, {7.5f, 0, 0.5f}}, to;
    const float delta[3] = {1.0f, 0, -1.0f};
    CHECK(actors_position_moved(&from, delta, &to) == ActorsResult_Ok);
    CHECK(to.chunk[0] == 100001 && to.chunk[2] == -50001 && to.offset[0] == 0.5f && to.offset[2] == 7.5f);
    float between[3];
    CHECK(actors_position_between(&from, &to, between) == ActorsResult_Ok);
    CHECK(between[0] == 1.0f && between[1] == 0 && between[2] == -1.0f);
    CHECK(actors_position_moved(&from, NULL, &to) == ActorsResult_NullArgument);
}

int main(int argc, char **argv) {
    if (argc != 2) {
        fprintf(stderr, "usage: api_test <mobs dir>\n");
        return 2;
    }
    creation_is_refused_when_misused();
    kinds_are_bounded(argv[1]);
    positions_cross_chunks();

    ActorsCore *core = NULL;
    ActorsConfig config = {.api_version = ACTORS_API_VERSION, .capacity = CAPACITY, .max_kinds = MOB_COUNT, .max_bones = MAX_BONES};
    if (actors_core_create(&config, &core) != ActorsResult_Ok) {
        fprintf(stderr, "api_test: cannot create a core\n");
        return 1;
    }
    for (uint32_t m = 0; m < MOB_COUNT; m++) {
        uint32_t kind = ~0u;
        ActorsResult loaded = actors_load_kind(core, argv[1], mobs[m], &kind);
        if (loaded != ActorsResult_Ok) fprintf(stderr, "%s: %s\n", mobs[m], actors_last_error(core));
        CHECK(loaded == ActorsResult_Ok && kind == m);
        meshes_are_neutral_vertex_data(core, kind);
    }
    handles_go_stale(core, 0);

    ActorsHandle handles[CAPACITY];
    for (uint32_t n = 0; n < CAPACITY; n++) {
        ActorsPosition at = {{100000, 0, -50000}, {(float)n, 0, 4}};
        CHECK(actors_spawn(core, n % MOB_COUNT, n, &at, 0.3f * (float)n, &handles[n]) == ActorsResult_Ok);
        ActorsLocomotion walk = {.speed = 0.25f * (float)n, .heading = 0.3f * (float)n, .chasing = n % 2};
        CHECK(actors_set_locomotion(core, handles[n], &walk) == ActorsResult_Ok);
    }
    ActorsPosition at = {{0}, {0}};
    ActorsHandle extra;
    CHECK(actors_spawn(core, 0, 99, &at, 0, &extra) == ActorsResult_TableFull);
    CHECK(actors_start_attack(core, handles[0], 0.4f) == ActorsResult_Ok);
    CHECK(actors_start_attack(core, handles[1], ACTORS_MAX_WINDUP_SECONDS * 2) == ActorsResult_InvalidArgument);
    CHECK(actors_start_flinch(core, handles[2]) == ActorsResult_Ok);
    CHECK(actors_set_head_yaw(core, handles[3], 0.5f) == ActorsResult_Ok);

    ActorsPosition camera = {{100000, 0, -50000}, {4, 1.7f, 0}};
    CHECK(actors_pump(core, -1.0f, &camera) == ActorsResult_InvalidArgument);
    CHECK(actors_pump(core, NAN, &camera) == ActorsResult_InvalidArgument);
    CHECK(actors_pump(core, 1.0f / 60, NULL) == ActorsResult_NullArgument);
    for (int frame = 0; frame < 30; frame++) CHECK(actors_pump(core, 1.0f / 60, &camera) == ActorsResult_Ok);
    the_view_holds_every_actor_once(core, handles, CAPACITY);
    ActorsView view;
    CHECK(actors_view(core, &view) == ActorsResult_Ok && view.pumps == 30);

    actors_core_destroy(&core);
    CHECK(core == NULL);
    CHECK(actors_pump(core, 0, &camera) == ActorsResult_NullArgument);
    if (failures) {
        fprintf(stderr, "api_test: %d failed\n", failures);
        return 1;
    }
    printf("api_test: ok\n");
    return 0;
}
