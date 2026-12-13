#include "walk.h"

#include <math.h>
#include <stdio.h>
#include <string.h>

constexpr int8_t FULL = 127;
constexpr float RADIANS_PER_TURN = 6.2831853f;

/* Each key's name, in WalkKey's order. */
static const char *const KEY_NAMES[WALK_KEYS] = {
    "forward", "back", "left", "right", "turn-left", "turn-right", "pitch-up", "pitch-down", "jump", "descend",
};

void walk_init(Walk *walk, float turn_rate)
{
    *walk = (Walk){ .turn_rate = turn_rate, .pace = 1.0f };
}

bool walk_key_named(const char *name, size_t length, WalkKey *key)
{
    for (int i = 0; i < WALK_KEYS; i++) {
        if (strlen(KEY_NAMES[i]) == length && memcmp(KEY_NAMES[i], name, length) == 0) {
            *key = (WalkKey)i;
            return true;
        }
    }
    return false;
}

void walk_pace(Walk *walk, float share)
{
    walk->pace = fminf(fmaxf(share, 0.0f), 1.0f);
}

void walk_pitch(Walk *walk, float turns)
{
    walk->pitch_turns = fminf(fmaxf(turns, -WALK_PITCH_LIMIT_TURNS), WALK_PITCH_LIMIT_TURNS);
}

float walk_yaw_radians(const Walk *walk)
{
    return walk->turns * RADIANS_PER_TURN;
}

float walk_pitch_radians(const Walk *walk)
{
    return walk->pitch_turns * RADIANS_PER_TURN;
}

void walk_script(Walk *walk, uint32_t keys)
{
    walk->scripted_keys = keys;
    walk->script_waits = keys != 0;
}

void walk_build(Walk *walk, const MorkBuild *build)
{
    walk->build = *build;
    walk->building = true;
}

void walk_hand(Walk *walk, uint8_t slot)
{
    walk->hand = slot;
    walk->choosing = true;
}

void walk_mode(Walk *walk, MorkMovementMode mode)
{
    walk->mode = mode;
    walk->switching = true;
}

/* The axis the keys held make, pushed `pace` of the way. */
static int8_t axis(bool positive, bool negative, float pace)
{
    return (int8_t)lrintf((float)((positive ? FULL : 0) - (negative ? FULL : 0)) * pace);
}

/* How far the keys held turn the player in `dt` seconds, in turns: +1 for `more`, -1 for `less`. */
static float turned(const Walk *walk, WalkKey more, WalkKey less, float dt)
{
    return walk->turn_rate * dt * (float)((int)walk->held[more] - (int)walk->held[less]);
}

/* The turn the turn keys held ask for over `dt` seconds. Looking along +z, +x is on the left: the
   facing turns from +z toward +x, so turning right is the way it decreases. */
static Turn keys_turn(const Walk *walk, float dt)
{
    return (Turn){ .turns = turned(walk, WALK_TURN_LEFT, WALK_TURN_RIGHT, dt),
                   .pitch_turns = turned(walk, WALK_PITCH_UP, WALK_PITCH_DOWN, dt) };
}

/* Turns the facing by `turn`, wrapped within one turn, and the pitch, held within its limit. */
static void spend_turn(Walk *walk, Turn turn)
{
    walk->turns += turn.turns;
    walk->turns -= floorf(walk->turns);
    walk_pitch(walk, walk->pitch_turns + turn.pitch_turns);
}

/* A scripted player's keys wait, as at a join, for the server to apply an input of its own, which
   is the first the walk sends from here. */
static void await_first_input(Walk *walk)
{
    walk->first_seq = 0;
    if (walk->scripted_keys != 0) {
        memset(walk->held, 0, sizeof walk->held);
        walk->script_waits = true;
    }
}

/* Starts the walk over for the player's new placement: it faces and looks as the server has it, and
   what it was about to do is of the place it left. */
static void restart(Walk *walk, const MorkView *view)
{
    walk->resets_seen = view->player.resets;
    walk->turns = (float)view->player.yaw / (float)MORK_YAW_STEPS;
    walk_pitch(walk, (float)view->player.pitch / (float)MORK_YAW_STEPS);
    walk->building = false;
    walk->choosing = false;
    walk->switching = false;
    await_first_input(walk);
}

bool walk_step(Walk *walk, MorkCore *core, const MorkView *view, const MorkContent *content, Turn asked, float dt)
{
    /* A server that has not said where the player is has not put it in the world. */
    bool placed = view->state == MorkConnState_Connected && view->player.tick != 0;
    if (placed && !walk->facing_heard) {
        walk->turns = (float)view->player.yaw / (float)MORK_YAW_STEPS;
        walk->facing_heard = true;
    }
    /* Before the turn is spent, so that the turn asked in the placement the server left is not spent in the
       one it put the player in. */
    if (placed && view->player.resets != walk->resets_seen) {
        restart(walk, view);
        asked = (Turn){};
    }
    spend_turn(walk, turn_add(asked, keys_turn(walk, dt)));
    /* The server has told of a newer placement than the player's state is of: what the walk would
       gate on or send is of the old one. */
    if (placed && view->player.barred != 0) {
        return true;
    }
    /* A build or a mode asked for while the player is not placed was asked of a world it is not in,
       before it joined or after it left, so it is dropped, not carried into the next; and the next
       join counts its inputs and its ticks afresh, takes the server's facing and has a script wait
       again. */
    if (!placed) {
        walk->building = false;
        walk->switching = false;
        walk->facing_heard = false;
        walk->resets_seen = view->player.resets;
        walk->sent_for = 0;
        await_first_input(walk);
        return true;
    }
    bool stepped = walk->first_seq != 0 && view->player.applied_seq >= walk->first_seq;
    if (walk->script_waits && stepped && view->player.grounded != 0) {
        for (int key = 0; key < WALK_KEYS; key++) {
            walk->held[key] = (walk->scripted_keys & (1u << key)) != 0;
        }
        walk->script_waits = false;
    }
    uint64_t tick = view->clock_tick + 1;
    if (tick <= walk->sent_for) {
        return true;
    }
    if (walk->choosing && walk->hand >= content->kit_slots) {
        fprintf(stderr, "walk: slot %u is past this world's kit of %u slots: the hand stays\n", (unsigned)walk->hand,
                (unsigned)content->kit_slots);
        walk->choosing = false;
    }
    /* A turn lands exactly on a whole turn of steps, which the facing wraps to 0. */
    uint16_t yaw = (uint16_t)(uint32_t)(walk->turns * (float)MORK_YAW_STEPS);
    /* Within the limit, short of straight up or down, so within MORK_MAX_PITCH. */
    int16_t pitch = (int16_t)lrintf(walk->pitch_turns * (float)MORK_YAW_STEPS);
    uint32_t seq = 0;
    uint32_t mode = (uint32_t)walk->mode;
    MorkResult sent = mork_core_send_input(
        core, tick, axis(walk->held[WALK_FORWARD], walk->held[WALK_BACK], walk->pace),
        axis(walk->held[WALK_LEFT], walk->held[WALK_RIGHT], walk->pace), yaw, pitch, walk->held[WALK_JUMP] ? 1 : 0,
        walk->held[WALK_DESCEND] ? 1 : 0, walk->choosing ? &walk->hand : nullptr,
        walk->building ? &walk->build : nullptr, walk->switching ? &mode : nullptr, &seq);
    /* A full queue is the link's backlog: the input is skipped and the next tick's goes, with the
       hand, the build and the mode this one would have carried. */
    if (sent == MorkResult_QueueFull) {
        walk->sent_for = tick;
        return true;
    }
    walk->building = false;
    walk->choosing = false;
    walk->switching = false;
    if (sent != MorkResult_Ok) {
        fprintf(stderr, "walk: the core gave an error for an input (result %u)\n", (unsigned)sent);
        return false;
    }
    walk->sent_for = tick;
    if (walk->first_seq == 0) {
        walk->first_seq = seq;
    }
    return true;
}
