#include "walk.h"

#include <math.h>
#include <stdio.h>

constexpr int8_t FULL = 127;
constexpr float RADIANS_PER_TURN = 6.2831853f;
/* Short of straight up or down, where the camera would have no way up left. */
constexpr float PITCH_LIMIT_TURNS = 0.24f;

void walk_key(Walk *walk, WalkKey key, bool down)
{
    walk->held[key] = down;
}

void walk_look(Walk *walk, float turns)
{
    walk->pitch_turns = fminf(fmaxf(turns, -PITCH_LIMIT_TURNS), PITCH_LIMIT_TURNS);
}

float walk_pitch_radians(const Walk *walk)
{
    return walk->pitch_turns * RADIANS_PER_TURN;
}

void walk_build(Walk *walk, const MorkBuild *build)
{
    walk->build = *build;
    walk->building = true;
}

static int8_t axis(bool positive, bool negative)
{
    return (int8_t)((positive ? FULL : 0) - (negative ? FULL : 0));
}

/* How far the keys held turn the camera in `dt` seconds, in turns: +1 for `more`, -1 for `less`. */
static float turned(const Walk *walk, WalkKey more, WalkKey less, float dt)
{
    return walk->turn_rate * dt * (float)((int)walk->held[more] - (int)walk->held[less]);
}

bool walk_step(Walk *walk, MorkCore *core, const MorkView *view, float dt)
{
    /* Looking along +z, +x is on the left: the facing turns from +z toward +x, so turning right is
       the way it decreases. */
    walk->turns += turned(walk, WALK_TURN_LEFT, WALK_TURN_RIGHT, dt);
    walk->turns -= floorf(walk->turns);
    walk_look(walk, walk->pitch_turns + turned(walk, WALK_LOOK_UP, WALK_LOOK_DOWN, dt));
    /* A server that has not said where the player is has not put it in the world. A build asked
       for meanwhile was aimed at a world the player is not in, so it is dropped, not carried. */
    if (view->state != MorkConnState_Connected || view->player.tick == 0) {
        walk->building = false;
        return true;
    }
    uint64_t tick = view->last_server_tick + 1;
    if (tick <= walk->sent_for) {
        return true;
    }
    /* A turn lands exactly on a whole turn of steps, which the facing wraps to 0. */
    uint16_t yaw = (uint16_t)(uint32_t)(walk->turns * (float)MORK_YAW_STEPS);
    /* Within the limit, short of straight up or down, so within MORK_MAX_PITCH. */
    int16_t pitch = (int16_t)lrintf(walk->pitch_turns * (float)MORK_YAW_STEPS);
    uint32_t seq = 0;
    MorkResult sent = mork_core_send_input(core, tick, axis(walk->held[WALK_FORWARD], walk->held[WALK_BACK]),
                                           axis(walk->held[WALK_LEFT], walk->held[WALK_RIGHT]), yaw, pitch,
                                           walk->held[WALK_JUMP] ? 1 : 0, walk->building ? &walk->build : nullptr,
                                           &seq);
    /* A full queue is the link's backlog: the input is skipped and the next tick's goes, with the
       build this one would have carried. */
    if (sent == MorkResult_QueueFull) {
        walk->sent_for = tick;
        return true;
    }
    walk->building = false;
    if (sent != MorkResult_Ok) {
        fprintf(stderr, "walk: the core gave an error for an input (result %u)\n", (unsigned)sent);
        return false;
    }
    walk->sent_for = tick;
    return true;
}
