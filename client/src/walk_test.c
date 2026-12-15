/* The walk over a made-up view and a core that only records what it is told (unit_test.h): while a
   newer placement of the player is heard and not yet published nothing is sent or gated; the
   placement published starts the walk over once, with the server's facing and no choice of the last
   placement; a join after a session begins as the first did. */

#include <math.h>
#include <string.h>

#include "test_check.h"
#include "unit_test.h"
#include "walk.h"

/* What the walk last offered the core, in place of the core, which says what came of it: `outcome`, as the
   test sets it. `calls` counts the inputs sent; `offers` every offer. */
static struct {
    int calls;
    int offers;
    int8_t forward;
    int8_t strafe;
    uint16_t yaw;
    int16_t pitch;
    bool hand;
    bool build;
    bool mode;
    uint32_t seq;
    MorkWalkOutcome outcome;
} sent;

MorkResult mork_core_walk(struct MorkCore *core, int8_t forward, int8_t strafe, uint16_t yaw, int16_t pitch,
                          uint8_t jump, uint8_t descend, const uint8_t *hand, const struct MorkBuild *build,
                          const uint32_t *mode, struct MorkWalked *out)
{
    (void)core;
    (void)jump;
    (void)descend;
    sent.offers++;
    sent.forward = forward;
    sent.strafe = strafe;
    sent.yaw = yaw;
    sent.pitch = pitch;
    sent.hand = hand != nullptr;
    sent.build = build != nullptr;
    sent.mode = mode != nullptr;
    *out = (MorkWalked){ .outcome = sent.outcome };
    if (sent.outcome == MorkWalkOutcome_Sent) {
        sent.calls++;
        sent.seq++;
        out->seq = sent.seq;
    }
    return MorkResult_Ok;
}

static const MorkContent CONTENT = { .kit_slots = 9 };

/* One step of the walk at the view's clock, with no turn asked and no time passing. */
static void step(Walk *walk, MorkView *view, uint64_t clock)
{
    view->clock_tick = clock;
    check(walk_step(walk, nullptr, view, &CONTENT, (Turn){}, 0.0f), "the walk takes a step");
}

static MorkView connected(uint64_t tick, uint16_t yaw)
{
    MorkView view = { .state = MorkConnState_Connected };
    view.player = (MorkPlayer){ .tick = tick, .yaw = yaw, .grounded = 1 };
    return view;
}

static bool near(float a, float b)
{
    return fabsf(a - b) < 1e-6f;
}

static void a_newer_placement_bars_the_walk_until_it_is_published(void)
{
    Walk walk;
    walk_init(&walk, 0.5f);
    walk_script(&walk, 1u << WALK_FORWARD);
    MorkView view = connected(10, 16384);
    memset(&sent, 0, sizeof sent);

    step(&walk, &view, 1);
    check(sent.calls == 1 && sent.forward == 0 && sent.seq == 1,
          "a script waits for its first input to be applied, and sends neutral keys: %d calls, forward %d", sent.calls,
          sent.forward);
    view.player.applied_seq = 1;
    step(&walk, &view, 2);
    check(sent.calls == 2 && sent.forward == 127, "applied and standing, the script walks: %d calls, forward %d",
          sent.calls, sent.forward);

    /* A build, a hand and a mode wait for a tick that is not yet. */
    MorkBuild build = { .place = 1 };
    walk_build(&walk, &build);
    walk_hand(&walk, 2);
    walk_mode(&walk, MorkMovementMode_Fly);
    sent.outcome = MorkWalkOutcome_Skipped;
    step(&walk, &view, 2);
    sent.outcome = MorkWalkOutcome_Sent;
    check(sent.calls == 2 && walk.building && walk.choosing && walk.switching, "they wait");

    /* The server's header of a newer placement is heard, and the view still shows the last publication. A turn is
       spent, and nothing is sent. */
    view.player.barred = 1;
    float before = walk.turns;
    check(walk_step(&walk, nullptr, &view, &CONTENT, (Turn){ .turns = 0.01f }, 0.0f) && near(walk.turns, before + 0.01f),
          "the player can still look about: %g", (double)walk.turns);
    step(&walk, &view, 3);
    step(&walk, &view, 4);
    check(sent.calls == 2, "no input is made while barred: %d calls", sent.calls);
    check(walk.building && walk.choosing && walk.switching, "what waits is not sent, nor dropped before the placement");
    check(walk.first_seq == 1 && !walk.script_waits && walk.held[WALK_FORWARD], "the old placement's script gate stands");
}

static void a_script_waiting_on_its_first_input_is_not_gated_by_an_acknowledgement_heard_while_barred(void)
{
    Walk walk;
    walk_init(&walk, 0.5f);
    walk_script(&walk, 1u << WALK_FORWARD);
    MorkView view = connected(10, 0);
    memset(&sent, 0, sizeof sent);
    step(&walk, &view, 1);
    view.player.applied_seq = sent.seq;
    view.player.barred = 1;
    step(&walk, &view, 2);
    check(walk.script_waits && !walk.held[WALK_FORWARD], "applied, standing and barred: the gate stays shut");
    view.player.barred = 0;
    step(&walk, &view, 3);
    check(!walk.script_waits && walk.held[WALK_FORWARD], "unbarred: it opens");
}

static void a_published_placement_starts_the_walk_over_once(void)
{
    Walk walk;
    walk_init(&walk, 0.5f);
    walk_script(&walk, 1u << WALK_FORWARD);
    MorkView view = connected(10, 16384);
    memset(&sent, 0, sizeof sent);
    step(&walk, &view, 1);
    view.player.applied_seq = 1;
    step(&walk, &view, 2);
    MorkBuild build = { .place = 1 };
    walk_build(&walk, &build);
    walk_hand(&walk, 2);
    walk_mode(&walk, MorkMovementMode_Fly);
    view.player.barred = 1;
    step(&walk, &view, 3);
    int calls = sent.calls;

    /* The own actor of the new placement is heard: the server faced the player in place. */
    view.player = (MorkPlayer){ .tick = 12, .yaw = 40000, .pitch = -1000, .grounded = 1, .placement = 1, .resets = 1 };
    check(walk_step(&walk, nullptr, &view, &CONTENT, (Turn){ .turns = 0.1f, .pitch_turns = 0.1f }, 0.0f),
          "the walk takes a step");
    check(near(walk.turns, 40000.0f / 65536.0f) && near(walk.pitch_turns, -1000.0f / 65536.0f),
          "it faces as the server says, the turn asked in the last placement dropped: %g, %g", (double)walk.turns,
          (double)walk.pitch_turns);
    check(!walk.building && !walk.choosing && !walk.switching, "the choices of the last placement are dropped");
    check(sent.calls == calls + 1 && !sent.hand && !sent.build && !sent.mode && sent.forward == 0,
          "the first input of the new placement carries none of them, and the script waits: %d calls, forward %d",
          sent.calls, sent.forward);
    check(sent.yaw == 40000 && sent.pitch == -1000, "it tells the facing the server gave: %u, %d", (unsigned)sent.yaw,
          (int)sent.pitch);
    check(walk.script_waits && !walk.held[WALK_FORWARD] && walk.first_seq == sent.seq,
          "a fresh gate waits for that input: first %u", (unsigned)walk.first_seq);

    step(&walk, &view, 5);
    check(walk.script_waits, "applied nothing yet of the new placement");
    view.player.applied_seq = walk.first_seq;
    step(&walk, &view, 6);
    check(!walk.script_waits && walk.held[WALK_FORWARD], "the script goes on once it is applied");
    step(&walk, &view, 7);
    check(near(walk.turns, 40000.0f / 65536.0f), "the facing is the server's still, restarted once");
}

static void a_focus_loss_lets_go_of_every_held_key(void)
{
    Walk walk;
    walk_init(&walk, 0.25f);
    for (size_t key = 0; key < WALK_KEYS; key++) {
        walk_key_event(&walk, (WalkKey)key, true, false);
    }
    walk_release_keys(&walk);
    for (size_t key = 0; key < WALK_KEYS; key++) {
        check(!walk.held[key], "key %zu is let go", key);
    }
    walk_key_event(&walk, WALK_FORWARD, true, true);
    check(!walk.held[WALK_FORWARD], "a repeat of a key let go starts no walking");
    walk_key_event(&walk, WALK_FORWARD, true, false);
    check(walk.held[WALK_FORWARD], "a fresh press after the focus is back walks again");
}

static void a_focus_loss_leaves_a_script_to_its_course(void)
{
    Walk walk;
    walk_init(&walk, 0.5f);
    walk_script(&walk, 1u << WALK_FORWARD);
    MorkView view = connected(10, 16384);
    memset(&sent, 0, sizeof sent);

    step(&walk, &view, 1);
    walk_release_keys(&walk);
    check(walk.script_waits, "a script waiting stays gated");
    view.player.applied_seq = 1;
    step(&walk, &view, 2);
    check(sent.forward == 127, "and walks once the server steps it: forward %d", sent.forward);

    walk_key_event(&walk, WALK_LEFT, true, false);
    walk_release_keys(&walk);
    step(&walk, &view, 3);
    check(sent.forward == 127 && sent.strafe == 0, "a script walking walks on, the keyboard's key let go: %d, %d",
          sent.forward, sent.strafe);
}

static void a_join_after_a_session_begins_as_the_first_did(void)
{
    Walk walk;
    walk_init(&walk, 0.5f);
    walk_script(&walk, 1u << WALK_FORWARD);
    MorkView view = connected(10, 100);
    memset(&sent, 0, sizeof sent);
    step(&walk, &view, 40);
    view.player.applied_seq = 1;
    view.player.resets = 2;
    step(&walk, &view, 41);

    /* The session ends, the player who is not in the world turns, and a new join welcomes at tick 3. */
    view = (MorkView){ .state = MorkConnState_Closed };
    step(&walk, &view, 41);
    view = connected(3, 30000);
    view.player.applied_seq = 0;
    int calls = sent.calls;
    step(&walk, &view, 3);
    check(sent.calls == calls + 1 && sent.forward == 0, "it sends at the new session's early ticks: %d calls", sent.calls);
    check(near(walk.turns, 30000.0f / 65536.0f), "and faces as the server has the player");
    check(walk.script_waits && walk.first_seq == sent.seq, "a script waits for the new session's first input");
}

static void what_a_skipped_or_full_attempt_would_have_carried_waits_for_the_next_input(void)
{
    Walk walk;
    walk_init(&walk, 0.5f);
    MorkView view = connected(10, 0);
    memset(&sent, 0, sizeof sent);
    step(&walk, &view, 1);
    MorkBuild build = { .place = 1, .look = { 1, 2, 3 } };
    walk_build(&walk, &build);
    walk_hand(&walk, 2);
    walk_mode(&walk, MorkMovementMode_Fly);
    walk_key_event(&walk, WALK_FORWARD, true, false);

    MorkWalkOutcome spent[] = { MorkWalkOutcome_Skipped, MorkWalkOutcome_Full, MorkWalkOutcome_Skipped };
    for (size_t at = 0; at < sizeof spent / sizeof spent[0]; at++) {
        sent.outcome = spent[at];
        float before = walk.turns;
        check(walk_step(&walk, nullptr, &view, &CONTENT, (Turn){ .turns = 0.01f }, 0.0f), "the walk takes a step");
        check(near(walk.turns, before + 0.01f), "the player turns whatever came of the attempt");
        check(sent.calls == 1 && walk.building && walk.choosing && walk.switching,
              "the build, the hand and the mode wait: attempt %zu", at);
        check(walk.build.look[0] == 1 && walk.build.look[1] == 2 && walk.build.look[2] == 3 && walk.build.place == 1,
              "the build is as it was asked, not aimed anew");
    }
    sent.outcome = MorkWalkOutcome_Sent;
    check(walk_step(&walk, nullptr, &view, &CONTENT, (Turn){ .turns = 0.01f }, 0.0f), "the walk takes a step");
    check(sent.calls == 2 && sent.hand && sent.build && sent.mode, "the next input that goes carries all three, once");
    check(sent.yaw == (uint16_t)(uint32_t)(walk.turns * (float)MORK_YAW_STEPS), "and the facing of its own frame: %u",
          (unsigned)sent.yaw);
    check(!walk.building && !walk.choosing && !walk.switching, "and they are spent");
}

void walk_checks(void)
{
    what_a_skipped_or_full_attempt_would_have_carried_waits_for_the_next_input();
    a_newer_placement_bars_the_walk_until_it_is_published();
    a_script_waiting_on_its_first_input_is_not_gated_by_an_acknowledgement_heard_while_barred();
    a_published_placement_starts_the_walk_over_once();
    a_join_after_a_session_begins_as_the_first_did();
    a_focus_loss_lets_go_of_every_held_key();
    a_focus_loss_leaves_a_script_to_its_course();
}
