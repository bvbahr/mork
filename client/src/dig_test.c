/* The player's builds over a made-up core, whose aim hits a voxel that tells the facing it was asked along: the
   aim left for the frame is along the facing after the step's turn, and a build is of what the frame before
   showed, with that aim's own look. */

#include <inttypes.h>
#include <math.h>
#include <string.h>

#include "camera.h"
#include "dig.h"
#include "sent_input.h"
#include "test_check.h"
#include "unit_test.h"

/* Finer than any two facings these tests tell apart. */
constexpr float STEPS = 1000.0f;

/* How often the core was asked, whether what it is asked for is in reach, and what it answers. */
static struct {
    int calls;
    bool nothing;
    bool plant;
    MorkResult result;
} aims;

/* The voxel hit is the direction asked along, in STEPS; the one before it is one higher. */
static MorkAim aim_along(const float direction[3])
{
    MorkAim aim = { .hits = 1, .places = 1 };
    for (int axis = 0; axis < 3; axis++) {
        int32_t step = (int32_t)lrintf(direction[axis] * STEPS);
        aim.hit[axis] = step;
        aim.before[axis] = step + (axis == 1 ? 1 : 0);
        aim.look[axis] = (int16_t)step;
    }
    return aim;
}

static MorkAim plant_aim_along(const float direction[3])
{
    MorkAim aim = { .hits_plant = 1, .plant_col = { -3, 7 }, .plant_cell = 2 };
    for (int axis = 0; axis < 3; axis++) {
        aim.look[axis] = (int16_t)lrintf(direction[axis] * STEPS);
    }
    return aim;
}

MorkResult mork_core_aim(struct MorkCore *core, const float *direction, struct MorkAim *out)
{
    (void)core;
    aims.calls++;
    if (aims.result == MorkResult_Ok) {
        *out = aims.nothing ? (MorkAim){} : (aims.plant ? plant_aim_along(direction) : aim_along(direction));
    }
    return aims.result;
}

static const MorkContent CONTENT = {
    .kit_slots = 9,
    .place_block = 5,
    .strike_after_break_ms = 500,
};

constexpr uint64_t STRIKE_TICKS = 15;

typedef struct Player {
    Dig dig;
    Walk walk;
    MorkView view;
} Player;

/* A player the server has placed, which has taken a step and been shown what it looks at. */
static Player shown_player(void)
{
    Player player = { .view = {
        .state = MorkConnState_Connected, .clock_tick = 1, .strike_interval_ticks = STRIKE_TICKS,
    } };
    player.view.player = (MorkPlayer){ .tick = 1, .yaw = 8192, .grounded = 1 };
    walk_init(&player.walk, 0.5f, 500);
    memset(&sent, 0, sizeof sent);
    memset(&aims, 0, sizeof aims);
    check(dig_step(&player.dig, &player.walk, nullptr, &player.view, &CONTENT, (Turn){}, 0.0f, 0),
          "the player takes its first step");
    return player;
}

static bool step_at(Player *player, Turn asked, uint64_t now_ms)
{
    player->view.clock_tick++;
    return dig_step(&player->dig, &player->walk, nullptr, &player->view, &CONTENT, asked, 0.0f, now_ms);
}

static bool step(Player *player, Turn asked)
{
    return step_at(player, asked, 0);
}

/* What the walk's facing now, which the frame's camera takes, aims at. */
static MorkAim aim_of_facing(const Walk *walk)
{
    float looking[3];
    camera_facing(walk_yaw_radians(walk), walk_pitch_radians(walk), looking);
    return aim_along(looking);
}

static bool same(const int32_t a[3], const int32_t b[3])
{
    return a[0] == b[0] && a[1] == b[1] && a[2] == b[2];
}

/* Whether the build last sent is of `aim`, broken there or placed against it, along its look. */
static bool built_at(const MorkAim *aim, bool places)
{
    const MorkBuild *build = &sent.built;
    return sent.build && build->place == (places ? 1 : 0) && same(build->at, places ? aim->before : aim->hit)
        && memcmp(build->look, aim->look, sizeof build->look) == 0;
}

static void check_turned(const char *what, Turn turn)
{
    Player player = shown_player();
    MorkAim before = player.dig.aim;
    check(step(&player, turn), "%s: the player steps", what);
    MorkAim faced = aim_of_facing(&player.walk);
    check(!same(before.hit, faced.hit) && same(player.dig.aim.hit, faced.hit),
          "%s: the aim is along the facing the frame is drawn with: at %" PRId32 " %" PRId32 " %" PRId32
          ", for %" PRId32 " %" PRId32 " %" PRId32, what, player.dig.aim.hit[0], player.dig.aim.hit[1],
          player.dig.aim.hit[2], faced.hit[0], faced.hit[1], faced.hit[2]);
    check(aims.calls == 2, "%s: the core is asked for one aim a step: %d", what, aims.calls);
}

static void check_facing_heard(void)
{
    Player player = shown_player();
    MorkAim faced = aim_of_facing(&player.walk);
    check(player.walk.turns == 0.125f && same(player.dig.aim.hit, faced.hit),
          "the first aim is along the facing the server gave the player");
}

static void check_built(DigAct act)
{
    const char *what = act == DIG_PLACE ? "a placing" : "a break";
    Player player = shown_player();
    MorkAim clicked = player.dig.aim;
    dig_want(&player.dig, act);
    check(step(&player, (Turn){ .turns = 0.1f, .pitch_turns = -0.05f }), "%s while turning: the player steps", what);
    check(built_at(&clicked, act == DIG_PLACE) && player.dig.asked == 1,
          "%s while turning is of what the frame clicked on showed, along that look, in the same step's input", what);
    check(act != DIG_PLACE || sent.built.block == CONTENT.place_block, "a placing is of the content's block");
    MorkAim faced = aim_of_facing(&player.walk);
    check(same(player.dig.aim.hit, faced.hit) && !same(clicked.hit, faced.hit), "%s: the frame shows the new aim",
          what);
    check(step(&player, (Turn){}) && !sent.build && player.dig.asked == 1, "%s is asked for once", what);
}

static void check_nothing_in_reach(void)
{
    Player player = shown_player();
    aims.nothing = true;
    check(step(&player, (Turn){}) && !player.dig.aim.hits, "nothing in reach is no hit");
    aims.nothing = false;
    dig_want(&player.dig, DIG_BREAK);
    check(step(&player, (Turn){}) && !sent.build && player.dig.aim.hits, "a click on nothing builds nothing");
    check(step(&player, (Turn){}) && !sent.build, "nor is it kept for what comes into reach");
}

static void check_rests(void)
{
    Player player = shown_player();
    dig_want(&player.dig, DIG_BREAK);
    player.view.player.barred = 1;
    check(step(&player, (Turn){ .turns = 0.1f }) && !player.dig.aim.hits && aims.calls == 1,
          "a player being placed elsewhere aims at nothing, and the core is not asked");
    player.view.player.barred = 0;
    check(step(&player, (Turn){}) && !sent.build && player.dig.aim.hits, "nor is what it clicked on before built");
    check(step(&player, (Turn){}) && !sent.build, "or built later");

    dig_want(&player.dig, DIG_BREAK);
    dig_rest(&player.dig);
    check(!player.dig.aim.hits && step(&player, (Turn){}) && !sent.build, "a rest drops the aim and the click");
}

/* A script's build due before the player has been shown anything is made at the step after. */
static void check_script(void)
{
    Player player = shown_player();
    dig_script(&player.dig, &player.walk, 10, 0);
    dig_rest(&player.dig);
    player.view.clock_tick = 19;
    check(step(&player, (Turn){}) && !sent.build, "a script builds nothing before its first aim");
    MorkAim shown = player.dig.aim;
    check(step(&player, (Turn){}) && built_at(&shown, false), "and makes the build due at the step after");
    check(step(&player, (Turn){}) && !sent.build, "once");
    player.view.clock_tick = 29;
    check(step(&player, (Turn){}) && sent.build && player.dig.asked == 2, "and the next one when it falls due");
}

static void check_refused(void)
{
    Player player = shown_player();
    aims.result = MorkResult_BadState;
    check(!step(&player, (Turn){}) && !player.dig.aim.hits, "a core that gives an error for the aim fails the step");
}

static void check_strike_plant(void)
{
    Player player = shown_player();
    aims.plant = true;
    check(step(&player, (Turn){}) && !player.dig.aim.hits && player.dig.aim.hits_plant,
          "aiming at a standing plant reports hits_plant without hits");
    MorkAim shown = player.dig.aim;

    dig_want(&player.dig, DIG_PLACE);
    check(step(&player, (Turn){}) && !sent.build, "right-click on a standing plant sends no build");

    dig_want(&player.dig, DIG_BREAK);
    check(step(&player, (Turn){}) && sent.build && player.dig.asked == 1,
          "left-click on a standing plant sends a strike build");
    check(sent.built.place == 2 && sent.built.at[0] == shown.plant_col[0] && sent.built.at[1] == shown.plant_cell
              && sent.built.at[2] == shown.plant_col[1]
              && memcmp(sent.built.look, shown.look, sizeof shown.look) == 0,
          "plant strike encodes place=2, [col.x, cell, col.z] and the shown look");
    check(step(&player, (Turn){}) && !sent.build && player.dig.asked == 1, "plant strike is sent once");
}

/* Steps with nothing sent of a build, up to the input before the next strike falls due. */
static void check_waits(Player *player, uint64_t now_ms)
{
    for (uint64_t tick = 1; tick < STRIKE_TICKS; tick++) {
        check(step_at(player, (Turn){}, now_ms) && !sent.build, "the held press waits: tick %" PRIu64, tick);
    }
}

/* Must fail without rule: a strike whose input goes late is followed by one its interval after it went, not after it
   was asked for, else the server, which counts from the first's tick, refuses the second. */
static void check_held_break_counts_from_what_was_sent(void)
{
    Player player = shown_player();
    aims.plant = true;
    check(step(&player, (Turn){}) && player.dig.aim.hits_plant, "aiming at a standing plant");
    dig_break_press(&player.dig, true);
    sent.outcome = MorkWalkOutcome_Full;
    for (uint64_t frame = 0; frame < 2 * STRIKE_TICKS; frame++) {
        check(step_at(&player, (Turn){}, 1000 * frame) && sent.build && player.dig.asked == 1,
              "the strike waits for room in the queue, and is asked for once");
    }
    sent.outcome = MorkWalkOutcome_Sent;
    check(step(&player, (Turn){}) && sent.build && player.dig.asked == 1, "the strike goes");
    uint64_t struck = sent.tick;
    check_waits(&player, 100000);
    check(step(&player, (Turn){}) && sent.build && sent.tick == struck + STRIKE_TICKS,
          "the next goes %" PRIu64 " ticks after it", sent.tick - struck);
}

/* Must fail without rule: once a panel has taken the input or the window has lost its focus, no break and no placing
   is sent, be it asked for since the last step or waiting for room in the queue; a break let go of in play still is. */
static void check_what_is_cancelled_is_not_sent(void)
{
    for (int plant = 0; plant < 2; plant++) {
        Player player = shown_player();
        aims.plant = plant != 0;
        check(step(&player, (Turn){}), "aiming");
        dig_break_press(&player.dig, true);
        dig_cancel(&player.dig, &player.walk);
        check(step(&player, (Turn){}) && !sent.build && player.dig.asked == 0, "a press no step has taken up is dropped");

        sent.outcome = MorkWalkOutcome_Full;
        dig_break_press(&player.dig, true);
        check(step(&player, (Turn){}) && sent.build && player.dig.asked == 1, "a break waits for room in the queue");
        dig_cancel(&player.dig, &player.walk);
        sent.outcome = MorkWalkOutcome_Sent;
        for (uint64_t tick = 0; tick < 2 * STRIKE_TICKS; tick++) {
            check(step(&player, (Turn){}) && !sent.build && player.dig.asked == 1, "it is dropped, and so is its hold");
        }

        sent.outcome = MorkWalkOutcome_Full;
        dig_break_press(&player.dig, true);
        dig_break_press(&player.dig, false);
        check(step(&player, (Turn){}) && sent.build && player.dig.asked == 2, "a click waits for room too");
        sent.outcome = MorkWalkOutcome_Sent;
        check(step(&player, (Turn){}) && sent.build && step(&player, (Turn){}) && !sent.build,
              "let go of in play, it is sent, once");
    }

    Player player = shown_player();
    check(step(&player, (Turn){}), "aiming");
    dig_want(&player.dig, DIG_PLACE);
    dig_cancel(&player.dig, &player.walk);
    check(step(&player, (Turn){}) && !sent.build && player.dig.asked == 0, "a placing no step has taken up is dropped");
    sent.outcome = MorkWalkOutcome_Full;
    dig_want(&player.dig, DIG_PLACE);
    check(step(&player, (Turn){}) && sent.build && sent.built.place == 1, "a placing waits for room");
    dig_cancel(&player.dig, &player.walk);
    sent.outcome = MorkWalkOutcome_Sent;
    check(step(&player, (Turn){}) && !sent.build && player.dig.asked == 1, "it is dropped too");

    Player scripted = shown_player();
    dig_script(&scripted.dig, &scripted.walk, 10, 0);
    sent.outcome = MorkWalkOutcome_Full;
    for (int tick = 0; tick < 20 && scripted.dig.asked == 0; tick++) {
        check(step(&scripted, (Turn){}), "the script's break falls due");
    }
    dig_cancel(&scripted.dig, &scripted.walk);
    sent.outcome = MorkWalkOutcome_Sent;
    check(step(&scripted, (Turn){}) && sent.build && scripted.dig.asked == 1, "a script's break that waits stays");
}

static void check_held_break_pauses_after_plant_breaks(void)
{
    Player player = shown_player();
    aims.plant = true;
    check(step_at(&player, (Turn){}, 900) && player.dig.aim.hits_plant, "aiming at a standing plant");

    dig_break_press(&player.dig, true);
    check(step_at(&player, (Turn){}, 1000) && sent.build && sent.built.place == 2 && player.dig.asked == 1,
          "initial press strikes the plant at once");
    check_waits(&player, 1499);
    check(step_at(&player, (Turn){}, 1500) && sent.build && sent.built.place == 2 && player.dig.asked == 2,
          "held press repeats on the plant once its interval is over");
    check_waits(&player, 1550);

    /* Server confirms the plant broke; the ground behind comes into aim while the same press stays held. */
    player.view.player.plants_felled = 1;
    aims.plant = false;
    check(step_at(&player, (Turn){}, 1600) && !sent.build && player.dig.aim.hits,
          "no build when the plant breaks under a held press");
    check(step_at(&player, (Turn){}, 2000) && !sent.build,
          "held press strikes nothing though its interval is over inside strike_after_break_ms");
    check(step_at(&player, (Turn){}, 2099) && !sent.build,
          "held press still strikes nothing 1 ms before strike_after_break_ms ends");
    check(step_at(&player, (Turn){}, 2100) && sent.build && sent.built.place == 0 && player.dig.asked == 3,
          "held press resumes onto the ground behind once strike_after_break_ms has elapsed");

    dig_break_press(&player.dig, false);
    check(step_at(&player, (Turn){}, 2700) && !sent.build, "releasing stops held repeats");
}

static void check_new_press_strikes_at_once_after_plant_breaks(void)
{
    Player player = shown_player();
    aims.plant = true;
    check(step_at(&player, (Turn){}, 900) && player.dig.aim.hits_plant, "aiming at a standing plant");

    dig_break_press(&player.dig, true);
    check(step_at(&player, (Turn){}, 1000) && sent.build && sent.built.place == 2 && player.dig.asked == 1,
          "initial press strikes the plant");

    /* Plant breaks under the held press, starting the 500 ms hold pause. */
    player.view.player.plants_felled = 1;
    aims.plant = false;
    check(step_at(&player, (Turn){}, 1100) && !sent.build && player.dig.aim.hits,
          "held press pauses as the plant breaks");

    /* Releasing and pressing again well inside strike_after_break_ms strikes the ground behind at once. */
    dig_break_press(&player.dig, false);
    dig_break_press(&player.dig, true);
    check(step_at(&player, (Turn){}, 1120) && sent.build && sent.built.place == 0 && player.dig.asked == 2,
          "a new press strikes the ground behind at once without waiting out the post-break pause");
}

void dig_checks(void)
{
    check_facing_heard();
    check_turned("turning", (Turn){ .turns = 0.1f });
    check_turned("looking down", (Turn){ .pitch_turns = -0.05f });
    check_built(DIG_BREAK);
    check_built(DIG_PLACE);
    check_nothing_in_reach();
    check_rests();
    check_held_break_counts_from_what_was_sent();
    check_what_is_cancelled_is_not_sent();
    check_script();
    check_refused();
    check_strike_plant();
    check_held_break_pauses_after_plant_breaks();
    check_new_press_strikes_at_once_after_plant_breaks();
}
