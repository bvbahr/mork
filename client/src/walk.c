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

/* The walk's keys, named by the core's list of the keys the client holds (MorkHeldKey), which content
   keeps its controls clear of: every one of them once, but the one that frees the pointer. A row has
   either a level it holds while its key is down (`key`) or actions it asks for: its `press` when the key
   is let go before the hold time and its `hold` once it has been down that long (press_hold.h). A row
   with an action has no level, and its `key` is not read. */
static const struct Bind {
    MorkHeldKey code;
    WalkKey key;
    WalkAction press;
    WalkAction hold;
} KEYS[] = {
    { .code = MorkHeldKey_W, .key = WALK_FORWARD },
    { .code = MorkHeldKey_S, .key = WALK_BACK },
    { .code = MorkHeldKey_A, .key = WALK_LEFT },
    { .code = MorkHeldKey_D, .key = WALK_RIGHT },
    { .code = MorkHeldKey_Left, .key = WALK_TURN_LEFT },
    { .code = MorkHeldKey_Right, .key = WALK_TURN_RIGHT },
    { .code = MorkHeldKey_Up, .key = WALK_PITCH_UP },
    { .code = MorkHeldKey_Down, .key = WALK_PITCH_DOWN },
    { .code = MorkHeldKey_Space, .key = WALK_JUMP },
    { .code = MorkHeldKey_C, .key = WALK_DESCEND },
    { .code = MorkHeldKey_F, .press = WALK_LET_GO, .hold = WALK_GRAB },
};
static_assert(sizeof KEYS / sizeof KEYS[0] == WALK_BINDS, "the walk's table names as many keys as it has room for");
static_assert(WALK_BINDS + 1 == MORK_HELD_KEYS,
              "the walk and the pointer hold every key the core says the client holds");

static bool asks_for_actions(const struct Bind *bind)
{
    return bind->press != WALK_NO_ACTION || bind->hold != WALK_NO_ACTION;
}

void walk_init(Walk *walk, float turn_rate, uint32_t hold_ms)
{
    *walk = (Walk){ .turn_rate = turn_rate, .pace = 1.0f };
    for (size_t at = 0; at < WALK_BINDS; at++) {
        press_hold_init(&walk->binds[at], KEYS[at].hold != WALK_NO_ACTION, hold_ms);
    }
}

size_t walk_key_rows(uint32_t code)
{
    size_t rows = 0;
    for (size_t at = 0; at < WALK_BINDS; at++) {
        rows += (uint32_t)KEYS[at].code == code ? 1 : 0;
    }
    return rows;
}

/* Has the next input carry `action`: the oldest waits its turn, and a full queue loses the new one. */
static void fire(Walk *walk, WalkAction action)
{
    if (walk->firings_queued == WALK_FIRINGS) {
        walk->firings_dropped++;
        return;
    }
    walk->firings[walk->firings_queued++] = action;
}

/* Queues what the key `bind` resolved to, if it resolved to something. */
static void fire_resolved(Walk *walk, const struct Bind *bind, PressHoldFiring firing)
{
    if (firing == PRESS_HOLD_PRESS) {
        fire(walk, bind->press);
    } else if (firing == PRESS_HOLD_HOLD) {
        fire(walk, bind->hold);
    }
}

void walk_code_event(Walk *walk, uint32_t code, bool down, bool repeat, uint64_t now_ms)
{
    for (size_t at = 0; at < WALK_BINDS; at++) {
        const struct Bind *bind = &KEYS[at];
        if ((uint32_t)bind->code != code) {
            continue;
        }
        if (!asks_for_actions(bind)) {
            walk_key_event(walk, bind->key, down, repeat);
        } else if (down && !repeat) {
            fire_resolved(walk, bind, press_hold_down(&walk->binds[at], now_ms));
        } else if (!down) {
            fire_resolved(walk, bind, press_hold_up(&walk->binds[at], now_ms));
        }
    }
}

void walk_cancel_presses(Walk *walk)
{
    for (size_t at = 0; at < WALK_BINDS; at++) {
        press_hold_cancel(&walk->binds[at]);
    }
}

void walk_release_keys(Walk *walk)
{
    for (size_t key = 0; key < WALK_KEYS; key++) {
        bool scripted = !walk->script_waits && (walk->scripted_keys & (1u << key)) != 0;
        walk->held[key] = scripted;
    }
    walk_cancel_presses(walk);
}

/* Fires the holds that have been held for the hold time at `now_ms`. */
static void update_holds(Walk *walk, uint64_t now_ms)
{
    for (size_t at = 0; at < WALK_BINDS; at++) {
        fire_resolved(walk, &KEYS[at], press_hold_update(&walk->binds[at], now_ms));
    }
}

/* Whether a key whose hold asks for `action` is held past its hold time: the level the server hears with
   every input. */
static bool holding(const Walk *walk, WalkAction action)
{
    for (size_t at = 0; at < WALK_BINDS; at++) {
        if (KEYS[at].hold == action && press_hold_holding(&walk->binds[at])) {
            return true;
        }
    }
    return false;
}

/* Forgets the actions asked for and the presses under way, which are of a place the player has left. */
static void drop_actions(Walk *walk)
{
    walk->firings_queued = 0;
    walk_cancel_presses(walk);
}

/* The input that carried the oldest action went: the next goes with the next. */
static void take_oldest_action(Walk *walk)
{
    if (walk->firings_queued == 0) {
        return;
    }
    walk->firings_queued--;
    memmove(walk->firings, walk->firings + 1, walk->firings_queued * sizeof walk->firings[0]);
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

void walk_shuttle(Walk *walk, float metres)
{
    walk->shuttle_m = metres;
}

void walk_stop_after(Walk *walk, float metres)
{
    walk->stop_after_m = metres;
}

/* How far `at` lies from `from` along x and along z, in metres. */
static float metres_between(const MorkPosition *from, const MorkPosition *at, int axis)
{
    constexpr int32_t CHUNK_M = 8;
    return (float)((at->chunk[axis] - from->chunk[axis]) * CHUNK_M) + (at->offset[axis] - from->offset[axis]);
}

/* How far `at` lies from `from` along the unit direction `way` (x, z), in metres. */
static float along_way(const MorkPosition *from, const float way[2], const MorkPosition *at)
{
    return metres_between(from, at, 0) * way[0] + metres_between(from, at, 2) * way[1];
}

/* Turns a shuttling script's keys for where the player stands: back at the far end, forward again at the
   near one. */
static void shuttle(Walk *walk, const MorkPosition *at)
{
    if (walk->shuttle_m <= 0.0f || walk->script_waits || (walk->scripted_keys & (1u << WALK_FORWARD)) == 0) {
        return;
    }
    if (!walk->shuttling) {
        walk->shuttling = true;
        walk->shuttle_from = *at;
        walk->shuttle_way[0] = sinf(walk_yaw_radians(walk));
        walk->shuttle_way[1] = cosf(walk_yaw_radians(walk));
        walk->leg = 0;
    }
    walk->along_m = along_way(&walk->shuttle_from, walk->shuttle_way, at);
    bool outward = walk->leg % 2 == 0;
    if (outward ? walk->along_m >= walk->shuttle_m : walk->along_m <= 0.0f) {
        walk->leg++;
        outward = !outward;
    }
    walk->held[WALK_FORWARD] = outward;
    walk->held[WALK_BACK] = !outward;
}

/* Lets go of forward once a script with walk_stop_after has walked its distance, and keeps it clear at
   every step after (walk_release_keys puts the script's keys back). */
static void stop_after(Walk *walk, const MorkPosition *at)
{
    if (walk->stop_after_m <= 0.0f || walk->script_waits || (walk->scripted_keys & (1u << WALK_FORWARD)) == 0) {
        return;
    }
    if (!walk->stopping) {
        walk->stopping = true;
        walk->stop_from = *at;
        walk->stop_way[0] = sinf(walk_yaw_radians(walk));
        walk->stop_way[1] = cosf(walk_yaw_radians(walk));
    }
    if (!walk->stopped && along_way(&walk->stop_from, walk->stop_way, at) >= walk->stop_after_m) {
        walk->stopped = true;
    }
    if (walk->stopped) {
        walk->held[WALK_FORWARD] = false;
    }
}

void walk_bar_script(Walk *walk, bool barred)
{
    walk->script_barred = barred;
}

void walk_build(Walk *walk, const MorkBuild *build)
{
    walk->build = *build;
    walk->building = true;
}

void walk_drop_build(Walk *walk)
{
    walk->building = false;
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
    walk->shuttling = false;
    walk->stopping = false;
    walk->stopped = false;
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
    drop_actions(walk);
    await_first_input(walk);
}

bool walk_step(Walk *walk, MorkCore *core, const MorkView *view, const MorkContent *content, Turn asked, float dt,
               uint64_t now_ms)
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
    update_holds(walk, now_ms);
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
        drop_actions(walk);
        walk->facing_heard = false;
        walk->resets_seen = view->player.resets;
        await_first_input(walk);
        return true;
    }
    bool stepped = walk->first_seq != 0 && view->player.applied_seq >= walk->first_seq;
    if (walk->script_waits && !walk->script_barred && stepped && view->player.grounded != 0) {
        for (int key = 0; key < WALK_KEYS; key++) {
            walk->held[key] = (walk->scripted_keys & (1u << key)) != 0;
        }
        walk->script_waits = false;
    }
    shuttle(walk, &view->player.position);
    stop_after(walk, &view->player.position);
    if (walk->choosing && walk->hand >= content->kit_slots) {
        fprintf(stderr, "walk: slot %u is past this world's kit of %u slots: the hand stays\n", (unsigned)walk->hand,
                (unsigned)content->kit_slots);
        walk->choosing = false;
    }
    /* A turn lands exactly on a whole turn of steps, which the facing wraps to 0. */
    uint16_t yaw = (uint16_t)(uint32_t)(walk->turns * (float)MORK_YAW_STEPS);
    /* Within the limit, short of straight up or down, so within MORK_MAX_PITCH. */
    int16_t pitch = (int16_t)lrintf(walk->pitch_turns * (float)MORK_YAW_STEPS);
    uint32_t mode = (uint32_t)walk->mode;
    MorkWalked walked = {};
    MorkResult result = mork_core_walk(
        core, axis(walk->held[WALK_FORWARD], walk->held[WALK_BACK], walk->pace),
        axis(walk->held[WALK_LEFT], walk->held[WALK_RIGHT], walk->pace), yaw, pitch, walk->held[WALK_JUMP] ? 1 : 0,
        walk->held[WALK_DESCEND] ? 1 : 0, walk->firings_queued > 0 ? walk->firings[0] : WALK_NO_ACTION,
        holding(walk, WALK_GRAB) ? 1 : 0, walk->choosing ? &walk->hand : nullptr,
        walk->building ? &walk->build : nullptr, walk->switching ? &mode : nullptr, &walked);
    if (result != MorkResult_Ok) {
        fprintf(stderr, "walk: the core gave an error for an input (result %u)\n", (unsigned)result);
        return false;
    }
    /* No attempt this frame, or a full queue, the link's backlog: the input is skipped and a later frame's
       goes, with the hand, the build, the mode and the action this one would have carried, and the facing and keys of
       that frame. */
    if (walked.outcome != MorkWalkOutcome_Sent) {
        return true;
    }
    walk->sent_tick = walked.tick;
    if (walk->building) {
        walk->built_tick = walked.tick;
    }
    walk->building = false;
    walk->choosing = false;
    walk->switching = false;
    take_oldest_action(walk);
    if (walk->first_seq == 0) {
        walk->first_seq = walked.seq;
    }
    return true;
}
