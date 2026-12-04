#include "crowd.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>

static const char *const mob_names[CROWD_MOB_COUNT] = {"shambler", "bogling", "gorehorn"};

// The crowd's make-up. Shares are of the whole crowd; ranges are drawn per actor.
static const struct {
    float spacing;              // m between grid neighbours, before jitter
    float standing_share;
    float speed_min, speed_max; // m/s
    float circle_min, circle_max; // m: radius of a walker's circle
    float attacker_share;
    float attack_every_min, attack_every_max; // s
    float attack_windup;        // s
    float flincher_share;
    float flinch_every_min, flinch_every_max; // s
} scenario = {
    .spacing = 2.6f,
    .standing_share = 0.2f,
    .speed_min = 0.2f, .speed_max = 1.6f,
    .circle_min = 1.0f, .circle_max = 2.2f,
    .attacker_share = 0.25f,
    .attack_every_min = 2.2f, .attack_every_max = 4.0f,
    .attack_windup = 0.4f,
    .flincher_share = 0.2f,
    .flinch_every_min = 2.5f, .flinch_every_max = 5.0f,
};

static const float pi = 3.14159265358979f;

// A stable stream of uniform numbers in [0, 1) per actor.
static float uniform(uint32_t *state) {
    *state = *state * 1664525u + 1013904223u;
    uint32_t x = *state ^ (*state >> 16);
    x *= 0x7feb352du;
    x ^= x >> 15;
    return (float)(x >> 8) / 16777216.0f;
}

static float between(uint32_t *state, float lo, float hi) { return lo + (hi - lo) * uniform(state); }

static bool check(const Crowd *crowd, ActorsResult result, const char *what) {
    if (result == ActorsResult_Ok) return true;
    fprintf(stderr, "crowd: %s failed with %d %s\n", what, (int)result,
            result == ActorsResult_LoadFailed ? actors_last_error(crowd->core) : "");
    return false;
}

bool crowd_create(Crowd *crowd, const char *mobs_dir, int count, ActorsPosition origin) {
    *crowd = (Crowd){.count = count, .origin = origin};
    ActorsConfig config = {
        .api_version = ACTORS_API_VERSION,
        .capacity = (uint32_t)count,
        .max_kinds = CROWD_MOB_COUNT,
        .max_bones = CROWD_MAX_BONES,
    };
    if (!check(crowd, actors_core_create(&config, &crowd->core), "creating the core")) return false;
    for (int m = 0; m < CROWD_MOB_COUNT; m++) {
        uint32_t kind;
        if (!check(crowd, actors_load_kind(crowd->core, mobs_dir, mob_names[m], &kind), mob_names[m])) return false;
    }
    crowd->actors = calloc((size_t)count, sizeof *crowd->actors);
    if (!crowd->actors) return false;
    int columns = (int)ceilf(sqrtf((float)count));
    crowd->side = (float)columns * scenario.spacing;
    for (int i = 0; i < count; i++) {
        CrowdActor *actor = &crowd->actors[i];
        uint32_t state = 0x9e3779b9u * (uint32_t)(i + 1);
        actor->kind = (uint32_t)(uniform(&state) * CROWD_MOB_COUNT);
        float jitter_x = between(&state, -0.3f, 0.3f), jitter_z = between(&state, -0.3f, 0.3f);
        float delta[3] = {
            ((float)(i % columns) + 0.5f) * scenario.spacing + jitter_x,
            0,
            ((float)(i / columns) + 0.5f) * scenario.spacing + jitter_z,
        };
        actors_position_moved(&origin, delta, &actor->spawned_at);
        actor->heading0 = between(&state, -pi, pi);
        actor->phase = between(&state, 0, 10);
        if (uniform(&state) >= scenario.standing_share) {
            actor->speed = between(&state, scenario.speed_min, scenario.speed_max);
            float radius = between(&state, scenario.circle_min, scenario.circle_max);
            actor->turn_rate = (uniform(&state) < 0.5f ? -1.0f : 1.0f) * actor->speed / radius;
        }
        if (uniform(&state) < scenario.attacker_share) {
            actor->attack_every = between(&state, scenario.attack_every_min, scenario.attack_every_max);
        }
        if (uniform(&state) < scenario.flincher_share) {
            actor->flinch_every = between(&state, scenario.flinch_every_min, scenario.flinch_every_max);
        }
        if (!check(crowd, actors_spawn(crowd->core, actor->kind, state, &actor->spawned_at, actor->heading0, &actor->handle), "spawning")) {
            return false;
        }
    }
    return true;
}

void crowd_destroy(Crowd *crowd) {
    actors_core_destroy(&crowd->core);
    free(crowd->actors);
    crowd->actors = NULL;
}

// Whether a periodic event `every` seconds apart falls in (from, to].
static bool fires(float every, double from, double to) {
    return every > 0 && floor(to / every) > floor(from / every);
}

static float wrap_angle(float radians) { return radians - 2 * pi * floorf((radians + pi) / (2 * pi)); }

void crowd_script(Crowd *crowd, float dt) {
    double now = crowd->time, next = crowd->time + dt;
    for (int i = 0; i < crowd->count; i++) {
        const CrowdActor *actor = &crowd->actors[i];
        double from = now + actor->phase, to = next + actor->phase;
        ActorsLocomotion locomotion = {
            .speed = actor->speed,
            .heading = wrap_angle(actor->heading0 + actor->turn_rate * (float)next),
            .chasing = actor->attack_every > 0,
        };
        actors_set_locomotion(crowd->core, actor->handle, &locomotion);
        if (fires(actor->attack_every, from, to)) actors_start_attack(crowd->core, actor->handle, scenario.attack_windup);
        if (fires(actor->flinch_every, from, to)) actors_start_flinch(crowd->core, actor->handle);
    }
    // Heads toward the camera, from where the last pump placed everyone relative to it. The core
    // clamps and rate-limits the turn as the body allows.
    ActorsView view = crowd_view(crowd);
    for (uint32_t row = 0; row < view.rows; row++) {
        const ActorsPlacement *p = &view.placements[row];
        float bearing = atan2f(-p->offset[0], -p->offset[2]);
        actors_set_head_yaw(crowd->core, view.handles[row], wrap_angle(bearing - p->yaw));
    }
}

bool crowd_pump(Crowd *crowd, float dt, ActorsPosition camera) {
    crowd->time += dt;
    return check(crowd, actors_pump(crowd->core, dt, &camera), "pumping");
}

ActorsView crowd_view(const Crowd *crowd) {
    ActorsView view = {0};
    actors_view(crowd->core, &view);
    return view;
}

// The core numbers the kinds in the order they load.
const char *crowd_kind_name(uint32_t kind) {
    return kind < CROWD_MOB_COUNT ? mob_names[kind] : "?";
}

int crowd_first_standing(const Crowd *crowd, uint32_t kind) {
    for (int i = 0; i < crowd->count; i++) {
        const CrowdActor *actor = &crowd->actors[i];
        if (actor->kind == kind && actor->speed == 0 && actor->attack_every == 0 && actor->flinch_every == 0) return i;
    }
    return 0;
}
