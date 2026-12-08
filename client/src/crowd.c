#include "crowd.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* The crowd's make-up, the actor spike's, so its numbers stay comparable. Shares are of the whole
   crowd; ranges are drawn per actor. */
static const struct {
    float spacing;  /* metres between grid neighbours, before jitter */
    float jitter;   /* metres either way */
    float standing_share;
    float speed_min, speed_max;   /* metres a second */
    float circle_min, circle_max; /* metres: the radius of a walker's circle */
    float attacker_share;
    float attack_every_min, attack_every_max; /* seconds */
    float attack_windup;                      /* seconds */
    float flincher_share;
    float flinch_every_min, flinch_every_max; /* seconds */
} scenario = {
    .spacing = 2.6f,
    .jitter = 0.3f,
    .standing_share = 0.2f,
    .speed_min = 0.2f,
    .speed_max = 1.6f,
    .circle_min = 1.0f,
    .circle_max = 2.2f,
    .attacker_share = 0.25f,
    .attack_every_min = 2.2f,
    .attack_every_max = 4.0f,
    .attack_windup = 0.4f,
    .flincher_share = 0.2f,
    .flinch_every_min = 2.5f,
    .flinch_every_max = 5.0f,
};

constexpr float PI = 3.14159265358979f;

/* A stable stream of uniform numbers in [0, 1) per actor. */
static float uniform(uint32_t *state)
{
    *state = *state * 1664525u + 1013904223u;
    uint32_t x = *state ^ (*state >> 16);
    x *= 0x7feb352du;
    x ^= x >> 15;
    return (float)(x >> 8) / 16777216.0f;
}

static float between(uint32_t *state, float low, float high)
{
    return low + (high - low) * uniform(state);
}

static float wrap_angle(float radians)
{
    return radians - 2 * PI * floorf((radians + PI) / (2 * PI));
}

static bool check(MorkResult result, const char *what)
{
    if (result != MorkResult_Ok) {
        fprintf(stderr, "crowd: the core gave an error for %s (result %u)\n", what, (unsigned)result);
        return false;
    }
    return true;
}

bool crowd_alloc(Crowd *crowd, uint32_t count, uint32_t kind)
{
    memset(crowd, 0, sizeof *crowd);
    /* A crowd of none, beside other players only, still holds arrays: calloc may answer none for an empty
       one, and qsort and bsearch want valid ones even when they are empty. */
    size_t room = count > 0 ? count : 1;
    crowd->actors = calloc(room, sizeof *crowd->actors);
    crowd->glances = calloc(room, sizeof *crowd->glances);
    if (crowd->actors == nullptr || crowd->glances == nullptr) {
        fprintf(stderr, "crowd: no memory for %u actors\n", (unsigned)count);
        crowd_free(crowd);
        return false;
    }
    crowd->count = count;
    crowd->kind = kind;
    return true;
}

/* Orders the crowd by its actors' slots, which finds one by its handle. */
static int by_slot(const void *left, const void *right)
{
    uint32_t a = ((const CrowdActor *)left)->handle.slot;
    uint32_t b = ((const CrowdActor *)right)->handle.slot;
    return (a > b) - (a < b);
}

bool crowd_spawn(Crowd *crowd, MorkCore *core, MorkPosition corner)
{
    crowd->core = core;
    uint32_t kinds = 0;
    if (!check(mork_core_actor_kinds(core, &kinds), "the kinds") || kinds == 0) {
        return false;
    }
    uint32_t count = crowd->count;
    uint32_t columns = (uint32_t)ceilf(sqrtf((float)count));
    crowd->side = (float)columns * scenario.spacing;
    if (!check(mork_position_moved(&corner, crowd->side / 2, 0, crowd->side / 2, &crowd->centre), "the centre")) {
        return false;
    }
    for (uint32_t i = 0; i < count; i++) {
        CrowdActor *actor = &crowd->actors[i];
        uint32_t state = 0x9e3779b9u * (i + 1);
        /* Drawn either way, so that a crowd of one kind moves as the mixed one of its count. */
        uint32_t kind = (uint32_t)(uniform(&state) * (float)kinds);
        if (crowd->kind != MORK_ACTOR_KIND_MIXED) {
            kind = crowd->kind;
        }
        float x = ((float)(i % columns) + 0.5f) * scenario.spacing + between(&state, -scenario.jitter, scenario.jitter);
        float z = ((float)(i / columns) + 0.5f) * scenario.spacing + between(&state, -scenario.jitter, scenario.jitter);
        MorkPosition at = {};
        if (!check(mork_position_moved(&corner, x, 0, z, &at), "a spawn position")) {
            return false;
        }
        actor->heading = between(&state, -PI, PI);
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
        if (!check(mork_core_actor_spawn(core, kind, state, &at, actor->heading, &actor->handle), "a spawn")) {
            return false;
        }
    }
    qsort(crowd->actors, count, sizeof *crowd->actors, by_slot);
    return true;
}

/* Whether the actor is one of the crowd's: the table also holds the other players, who are not the
   crowd's to turn, and who leave when they please. */
static bool is_ours(const Crowd *crowd, MorkActorHandle handle)
{
    const CrowdActor key = { .handle = handle };
    const CrowdActor *found = bsearch(&key, crowd->actors, crowd->count, sizeof *crowd->actors, by_slot);
    return found != nullptr && found->handle.generation == handle.generation;
}

void crowd_free(Crowd *crowd)
{
    free(crowd->actors);
    free(crowd->glances);
    memset(crowd, 0, sizeof *crowd);
}

/* Whether an event `every` seconds apart falls in (from, to]. */
static bool fires(float every, double from, double to)
{
    return every > 0 && floor(to / every) > floor(from / every);
}

bool crowd_script(Crowd *crowd, float dt)
{
    MorkCore *core = crowd->core;
    double now = crowd->time;
    double next = now + dt;
    crowd->time = next;
    for (uint32_t i = 0; i < crowd->count; i++) {
        const CrowdActor *actor = &crowd->actors[i];
        float heading = wrap_angle(actor->heading + actor->turn_rate * (float)next);
        uint8_t chasing = actor->attack_every > 0 ? 1 : 0;
        if (!check(mork_core_actor_set_motion(core, actor->handle, actor->speed, heading, chasing), "a motion")) {
            return false;
        }
        double from = now + actor->phase;
        double to = next + actor->phase;
        if (fires(actor->attack_every, from, to)
            && !check(mork_core_actor_start_attack(core, actor->handle, scenario.attack_windup), "an attack")) {
            return false;
        }
        if (fires(actor->flinch_every, from, to) && !check(mork_core_actor_start_flinch(core, actor->handle), "a flinch")) {
            return false;
        }
    }
    /* Heads toward the camera, which sits at the origin of the placements. The core clamps and
       rate-limits the turn as the body allows. The view is read whole before the first call, which
       may invalidate it. */
    MorkActorsView view = {};
    if (!check(mork_core_actors_view(core, &view), "the view")) {
        return false;
    }
    uint32_t glances = 0;
    for (uint32_t row = 0; row < view.rows && glances < crowd->count; row++) {
        if (!is_ours(crowd, view.handles[row])) {
            continue;
        }
        const MorkPlacement *placement = &view.placements[row];
        float bearing = atan2f(-placement->offset[0], -placement->offset[2]);
        crowd->glances[glances++] = (CrowdGlance){ .handle = view.handles[row], .yaw = wrap_angle(bearing - placement->yaw) };
    }
    for (uint32_t glance = 0; glance < glances; glance++) {
        if (!check(mork_core_actor_set_head_yaw(core, crowd->glances[glance].handle, crowd->glances[glance].yaw), "a glance")) {
            return false;
        }
    }
    return true;
}
