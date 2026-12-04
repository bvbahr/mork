#include "walk.h"

#include <math.h>
#include <stdio.h>

constexpr int8_t FULL = 127;
constexpr float YAW_STEPS = 65536.0f;

void walk_key(Walk *walk, WalkKey key, bool down)
{
    walk->held[key] = down;
}

static int8_t axis(bool positive, bool negative)
{
    return (int8_t)((positive ? FULL : 0) - (negative ? FULL : 0));
}

bool walk_step(Walk *walk, MorkCore *core, const MorkView *view, float dt)
{
    /* Looking along +z, +x is on the left: the facing turns from +z toward +x, so turning right is
       the way it decreases. */
    walk->turns += walk->turn_rate * dt * (float)((int)walk->held[WALK_TURN_LEFT] - (int)walk->held[WALK_TURN_RIGHT]);
    walk->turns -= floorf(walk->turns);
    /* A server that has not said where the player is has not put it in the world. */
    if (view->state != MorkConnState_Connected || view->player.tick == 0) {
        return true;
    }
    uint64_t tick = view->last_server_tick + 1;
    if (tick <= walk->sent_for) {
        return true;
    }
    /* A turn lands exactly on 65536, which the facing wraps to 0. */
    uint16_t yaw = (uint16_t)(uint32_t)(walk->turns * YAW_STEPS);
    uint32_t seq = 0;
    MorkResult sent = mork_core_send_input(core, tick, axis(walk->held[WALK_FORWARD], walk->held[WALK_BACK]),
                                           axis(walk->held[WALK_LEFT], walk->held[WALK_RIGHT]), yaw,
                                           walk->held[WALK_JUMP] ? 1 : 0, &seq);
    /* A full queue is the link's backlog: the input is skipped and the next tick's goes. */
    if (sent != MorkResult_Ok && sent != MorkResult_QueueFull) {
        fprintf(stderr, "walk: the core refused an input (result %u)\n", (unsigned)sent);
        return false;
    }
    walk->sent_for = tick;
    return true;
}
