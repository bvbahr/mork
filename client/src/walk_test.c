/* The walk over a made-up view and a core that only records what it is told (unit_test.h): while a
   newer placement of the player is heard and not yet published nothing is sent or gated; the
   placement published starts the walk over once, with the server's facing and no choice of the last
   placement; a join after a session begins as the first did. */

#include <math.h>
#include <string.h>

#include "sent_input.h"
#include "test_check.h"
#include "unit_test.h"
#include "walk.h"

static const MorkContent CONTENT = { .kit_slots = 9 };

constexpr uint32_t HOLD_MS = 500;

/* One step of the walk at the view's clock and the frame's time `now_ms`, with no turn asked and no
   time passing. */
static void step_at(Walk *walk, MorkView *view, uint64_t clock, uint64_t now_ms)
{
    view->clock_tick = clock;
    check(walk_step(walk, nullptr, view, &CONTENT, (Turn){}, 0.0f, now_ms), "the walk takes a step");
}

static void step(Walk *walk, MorkView *view, uint64_t clock)
{
    step_at(walk, view, clock, 0);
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
    walk_init(&walk, 0.5f, HOLD_MS);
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
    check(walk_step(&walk, nullptr, &view, &CONTENT, (Turn){ .turns = 0.01f }, 0.0f, 0) && near(walk.turns, before + 0.01f),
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
    walk_init(&walk, 0.5f, HOLD_MS);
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
    walk_init(&walk, 0.5f, HOLD_MS);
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
    check(walk_step(&walk, nullptr, &view, &CONTENT, (Turn){ .turns = 0.1f, .pitch_turns = 0.1f }, 0.0f, 0),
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
    walk_init(&walk, 0.25f, HOLD_MS);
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
    walk_init(&walk, 0.5f, HOLD_MS);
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
    walk_init(&walk, 0.5f, HOLD_MS);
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
    walk_init(&walk, 0.5f, HOLD_MS);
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
        check(walk_step(&walk, nullptr, &view, &CONTENT, (Turn){ .turns = 0.01f }, 0.0f, 0), "the walk takes a step");
        check(near(walk.turns, before + 0.01f), "the player turns whatever came of the attempt");
        check(sent.calls == 1 && walk.building && walk.choosing && walk.switching,
              "the build, the hand and the mode wait: attempt %zu", at);
        check(walk.build.look[0] == 1 && walk.build.look[1] == 2 && walk.build.look[2] == 3 && walk.build.place == 1,
              "the build is as it was asked, not aimed anew");
    }
    sent.outcome = MorkWalkOutcome_Sent;
    check(walk_step(&walk, nullptr, &view, &CONTENT, (Turn){ .turns = 0.01f }, 0.0f, 0), "the walk takes a step");
    check(sent.calls == 2 && sent.hand && sent.build && sent.mode, "the next input that goes carries all three, once");
    check(sent.yaw == (uint16_t)(uint32_t)(walk.turns * (float)MORK_YAW_STEPS), "and the facing of its own frame: %u",
          (unsigned)sent.yaw);
    check(!walk.building && !walk.choosing && !walk.switching, "and they are spent");
}

/* A walk in the world, nothing sent yet, for the key F's tests. */
static Walk standing(MorkView *view)
{
    Walk walk;
    walk_init(&walk, 0.5f, HOLD_MS);
    *view = connected(10, 0);
    memset(&sent, 0, sizeof sent);
    return walk;
}

static void f_event(Walk *walk, bool down, uint64_t now_ms)
{
    walk_code_event(walk, MorkHeldKey_F, down, false, now_ms);
}

/* Whether the inputs sent so far carried exactly these actions, in this order. */
static bool sent_actions(int count, const uint8_t *actions)
{
    return sent.calls == count && memcmp(sent.actions, actions, (size_t)count) == 0;
}

static void a_tap_fires_only_the_press_and_a_hold_only_the_hold_at_the_threshold(void)
{
    MorkView view;
    Walk walk = standing(&view);
    f_event(&walk, true, 1000);
    step_at(&walk, &view, 1, 1000 + HOLD_MS - 1);
    f_event(&walk, false, 1000 + HOLD_MS - 1);
    step_at(&walk, &view, 2, 1000 + HOLD_MS);
    step_at(&walk, &view, 3, 3000);
    check(sent_actions(3, (uint8_t[]){ MORK_ACTION_NONE, MORK_ACTION_LET_GO, MORK_ACTION_NONE }),
          "a release a millisecond before the threshold lets go, once: %u %u %u", (unsigned)sent.actions[0],
          (unsigned)sent.actions[1], (unsigned)sent.actions[2]);
    check(sent.levels[0] == 0 && sent.levels[1] == 0 && sent.levels[2] == 0, "and the player grabs at no moment");

    memset(&sent, 0, sizeof sent);
    f_event(&walk, true, 5000);
    step_at(&walk, &view, 4, 5000 + HOLD_MS - 1);
    step_at(&walk, &view, 5, 5000 + HOLD_MS);
    step_at(&walk, &view, 6, 6000);
    f_event(&walk, false, 6500);
    step_at(&walk, &view, 7, 6500);
    check(sent_actions(4, (uint8_t[]){ MORK_ACTION_NONE, MORK_ACTION_GRAB, MORK_ACTION_NONE, MORK_ACTION_NONE }),
          "held to the threshold the key grabs, once, and its release lets go of nothing: %u %u %u %u",
          (unsigned)sent.actions[0], (unsigned)sent.actions[1], (unsigned)sent.actions[2], (unsigned)sent.actions[3]);
    check(sent.levels[0] == 0 && sent.levels[1] == 1 && sent.levels[2] == 1 && sent.levels[3] == 0,
          "the level is up from the grab to the release: %u %u %u %u", (unsigned)sent.levels[0],
          (unsigned)sent.levels[1], (unsigned)sent.levels[2], (unsigned)sent.levels[3]);
}

static void a_release_past_the_threshold_before_the_next_update_fires_one_hold_not_a_tap(void)
{
    MorkView view;
    Walk walk = standing(&view);
    f_event(&walk, true, 100);
    f_event(&walk, false, 100 + HOLD_MS + 40);
    step_at(&walk, &view, 1, 100 + HOLD_MS + 50);
    step_at(&walk, &view, 2, 2000);
    check(sent_actions(2, (uint8_t[]){ MORK_ACTION_GRAB, MORK_ACTION_NONE }), "one grab and no let go: %u %u",
          (unsigned)sent.actions[0], (unsigned)sent.actions[1]);
    check(sent.levels[0] == 0, "the key is up, so the level is not");
}

static void a_repeat_down_after_the_panel_closes_starts_nothing(void)
{
    MorkView view;
    Walk walk = standing(&view);
    walk_code_event(&walk, MorkHeldKey_F, true, true, 100);
    step_at(&walk, &view, 1, 100 + HOLD_MS);
    step_at(&walk, &view, 2, 2000);
    f_event(&walk, false, 2100);
    step_at(&walk, &view, 3, 2100);
    check(sent_actions(3, (uint8_t[]){ MORK_ACTION_NONE, MORK_ACTION_NONE, MORK_ACTION_NONE })
              && sent.levels[1] == 0 && sent.levels[2] == 0,
          "the repeat, held past the threshold, then its release, ask for nothing: %u %u %u",
          (unsigned)sent.actions[0], (unsigned)sent.actions[1], (unsigned)sent.actions[2]);
}

static void a_focus_loss_during_a_fired_hold_clears_the_level_and_fires_nothing(void)
{
    MorkView view;
    Walk walk = standing(&view);
    f_event(&walk, true, 0);
    step_at(&walk, &view, 1, HOLD_MS);
    check(sent.levels[0] == 1 && sent.actions[0] == MORK_ACTION_GRAB, "the hold fired and the level is up");
    walk_release_keys(&walk);
    step_at(&walk, &view, 2, 1500);
    check(sent.calls == 2 && sent.actions[1] == MORK_ACTION_NONE && sent.levels[1] == 0,
          "the focus lost, the next input has the level down, before any release: %d inputs, action %u, level %u",
          sent.calls, (unsigned)sent.actions[1], (unsigned)sent.levels[1]);
    f_event(&walk, false, 2000);
    step_at(&walk, &view, 3, 2000);
    check(sent.actions[2] == MORK_ACTION_NONE && sent.levels[2] == 0,
          "and the release that comes late lets go of nothing: action %u, level %u", (unsigned)sent.actions[2],
          (unsigned)sent.levels[2]);

    f_event(&walk, true, 3000);
    walk_release_keys(&walk);
    f_event(&walk, false, 3100);
    step_at(&walk, &view, 4, 3100);
    check(sent.actions[3] == MORK_ACTION_NONE, "a press under way when the focus was lost fires nothing: %u",
          (unsigned)sent.actions[3]);
}

static void a_press_cancelled_under_the_panel_does_not_run_on_into_a_hold(void)
{
    MorkView view;
    Walk walk = standing(&view);
    f_event(&walk, true, 0);
    walk_cancel_presses(&walk);
    /* No further key event: the panel's scripted key came by no event of the window's. */
    step_at(&walk, &view, 1, HOLD_MS + HOLD_MS);
    check(sent.actions[0] == MORK_ACTION_NONE && sent.levels[0] == 0 && walk.firings_queued == 0,
          "held past the threshold under the panel, nothing fires: action %u, level %u", (unsigned)sent.actions[0],
          (unsigned)sent.levels[0]);
    f_event(&walk, false, HOLD_MS + HOLD_MS + HOLD_MS);
    step_at(&walk, &view, 2, HOLD_MS + HOLD_MS + HOLD_MS);
    check(sent.actions[1] == MORK_ACTION_NONE, "and its release is no let go: %u", (unsigned)sent.actions[1]);
}

static void a_release_with_no_press_seen_is_ignored(void)
{
    MorkView view;
    Walk walk = standing(&view);
    f_event(&walk, false, 100);
    step_at(&walk, &view, 1, 100);
    check(sent.actions[0] == MORK_ACTION_NONE && walk.firings_queued == 0, "nothing was fired");
}

/* A hold then a tap while the link takes no input, `refused` as it says so (skipped for no attempt left, or
   full for its backlog): both wait, the head offered again and again, and go in order, one an input. */
static void a_hold_then_a_tap_across_refused_sends_both_go_in_order_one_an_input(MorkWalkOutcome refused)
{
    MorkView view;
    Walk walk = standing(&view);
    sent.outcome = refused;
    f_event(&walk, true, 0);
    step_at(&walk, &view, 1, HOLD_MS);
    check(sent.action == MORK_ACTION_GRAB && sent.grabbing == 1, "the hold is offered the core: action %u",
          (unsigned)sent.action);
    f_event(&walk, false, HOLD_MS + 10);
    f_event(&walk, true, HOLD_MS + 50);
    f_event(&walk, false, HOLD_MS + 90);
    for (uint64_t attempt = 0; attempt < 3; attempt++) {
        int offered = sent.offers;
        sent.action = MORK_ACTION_NONE;
        step_at(&walk, &view, 2 + attempt, HOLD_MS + 100 + attempt);
        check(sent.offers == offered + 1 && sent.calls == 0 && walk.firings_queued == 2
                  && sent.action == MORK_ACTION_GRAB,
              "two firings wait and the head is offered again, attempt %u: %d offers, %d queued, offered %u",
              (unsigned)attempt, sent.offers - offered, (int)walk.firings_queued, (unsigned)sent.action);
    }

    sent.outcome = MorkWalkOutcome_Sent;
    step_at(&walk, &view, 5, HOLD_MS + 110);
    step_at(&walk, &view, 6, HOLD_MS + 120);
    step_at(&walk, &view, 7, HOLD_MS + 130);
    check(sent_actions(3, (uint8_t[]){ MORK_ACTION_GRAB, MORK_ACTION_LET_GO, MORK_ACTION_NONE }),
          "the grab goes, then the let go, each in an input, and no more: %u %u %u", (unsigned)sent.actions[0],
          (unsigned)sent.actions[1], (unsigned)sent.actions[2]);
}

static void a_full_queue_drops_and_counts_the_new_firing(void)
{
    MorkView view;
    Walk walk = standing(&view);
    sent.outcome = MorkWalkOutcome_Full;
    for (size_t tap = 0; tap < WALK_FIRINGS + 2; tap++) {
        f_event(&walk, true, tap * 10);
        f_event(&walk, false, tap * 10 + 5);
        int offered = sent.offers;
        sent.action = MORK_ACTION_NONE;
        step_at(&walk, &view, 1 + tap, tap * 10 + 6);
        check(sent.offers == offered + 1 && sent.calls == 0 && sent.action == MORK_ACTION_LET_GO,
              "the head is offered afresh and not sent, tap %zu: %d offers", tap, sent.offers - offered);
    }
    check(walk.firings_queued == WALK_FIRINGS && walk.firings_dropped == 2, "four wait and two are lost: %d, %u",
          (int)walk.firings_queued, (unsigned)walk.firings_dropped);
    sent.outcome = MorkWalkOutcome_Sent;
    step(&walk, &view, 10);
    check(sent.actions[0] == MORK_ACTION_LET_GO && walk.firings_queued == WALK_FIRINGS - 1,
          "the oldest goes first, and one a send");
}

static void a_placement_and_a_session_end_with_firings_queued_send_none_of_them(void)
{
    MorkView view;
    Walk walk = standing(&view);
    step(&walk, &view, 1);
    sent.outcome = MorkWalkOutcome_Skipped;
    f_event(&walk, true, 0);
    step_at(&walk, &view, 2, HOLD_MS);
    f_event(&walk, false, HOLD_MS + 10);
    f_event(&walk, true, HOLD_MS + 20);
    f_event(&walk, false, HOLD_MS + 30);
    f_event(&walk, true, HOLD_MS + 40);
    check(walk.firings_queued == 2, "a grab and a let go wait, and a press is under way");

    sent.outcome = MorkWalkOutcome_Sent;
    view.player.resets = 1;
    step_at(&walk, &view, 3, HOLD_MS + 50);
    f_event(&walk, false, HOLD_MS + 60);
    step_at(&walk, &view, 4, HOLD_MS + 70);
    check(sent_actions(3, (uint8_t[]){ MORK_ACTION_NONE, MORK_ACTION_NONE, MORK_ACTION_NONE }),
          "the new placement sends none of the old one's actions, nor the release of its press: %u %u",
          (unsigned)sent.actions[1], (unsigned)sent.actions[2]);

    memset(&sent, 0, sizeof sent);
    sent.outcome = MorkWalkOutcome_Skipped;
    f_event(&walk, true, 2000);
    f_event(&walk, false, 2010);
    check(walk.firings_queued == 1, "a let go waits");
    sent.outcome = MorkWalkOutcome_Sent;
    MorkView closed = { .state = MorkConnState_Closed };
    step_at(&walk, &closed, 5, 2020);
    view = connected(3, 0);
    step_at(&walk, &view, 3, 2030);
    check(sent_actions(1, (uint8_t[]){ MORK_ACTION_NONE }) && walk.firings_queued == 0,
          "a session that ended with it queued sends none of it, in the next: %u", (unsigned)sent.actions[0]);
}

static void a_barred_script_walks_once_it_is_let(void)
{
    Walk walk;
    walk_init(&walk, 0.5f, HOLD_MS);
    walk_script(&walk, 1u << WALK_FORWARD);
    walk_bar_script(&walk, true);
    MorkView view = connected(10, 0);
    memset(&sent, 0, sizeof sent);
    step(&walk, &view, 1);
    view.player.applied_seq = sent.seq;
    step(&walk, &view, 2);
    check(walk.script_waits && sent.forward == 0, "applied and standing, and barred: it stands: forward %d", sent.forward);
    walk_bar_script(&walk, false);
    step(&walk, &view, 3);
    check(!walk.script_waits && sent.forward == 127, "let, it walks: forward %d", sent.forward);
}

/* Every key the core says the client holds, the one that frees the pointer among them. */
static const MorkHeldKey HELD_KEYS[] = {
    MorkHeldKey_W,    MorkHeldKey_A,     MorkHeldKey_S,    MorkHeldKey_D,  MorkHeldKey_Left, MorkHeldKey_Right,
    MorkHeldKey_Up,   MorkHeldKey_Down,  MorkHeldKey_Space, MorkHeldKey_C, MorkHeldKey_F,    MorkHeldKey_Escape,
};
static_assert(sizeof HELD_KEYS / sizeof HELD_KEYS[0] == MORK_HELD_KEYS, "the test names every key the core holds");

static void each_of_the_cores_held_keys_has_exactly_one_row(void)
{
    for (size_t at = 0; at < MORK_HELD_KEYS; at++) {
        size_t rows = walk_key_rows((uint32_t)HELD_KEYS[at]);
        size_t wanted = HELD_KEYS[at] == MorkHeldKey_Escape ? 0 : 1;
        check(rows == wanted, "key %u has %zu rows, wanted %zu", (unsigned)HELD_KEYS[at], rows, wanted);
    }
    check(walk_key_rows(0) == 0 && walk_key_rows('Q') == 0, "a key the client does not hold has none");
}

/* Facing +x, a quarter turn: the shuttle measures along the way it set out, walks back with the back key
   once it has gone its length, and forward again at where it set out. */
static void a_shuttling_script_turns_back_at_its_length_and_again_at_its_start(void)
{
    Walk walk;
    walk_init(&walk, 0.5f, HOLD_MS);
    walk_script(&walk, 1u << WALK_FORWARD);
    walk_shuttle(&walk, 20.0f);
    MorkView view = connected(10, 16384);
    view.player.position = (MorkPosition){ .chunk = { -6, 0, 3 } };
    memset(&sent, 0, sizeof sent);
    step(&walk, &view, 1);
    view.player.applied_seq = sent.seq;
    step(&walk, &view, 2);
    check(sent.forward == 127, "let go, it walks forward: %d", sent.forward);
    view.player.position = (MorkPosition){ .chunk = { -4, 0, 3 }, .offset = { 3.0f, 0.0f, 5.0f } };
    step(&walk, &view, 3);
    check(sent.forward == 127 && near(walk.along_m, 19.0f), "short of its length it goes on: %g m",
          (double)walk.along_m);
    view.player.position.offset[0] = 4.5f;
    step(&walk, &view, 4);
    check(sent.forward == -127 && walk.leg == 1 && near(walk.turns, 0.25f),
          "at its length it walks back, facing as it did: %d, leg %u", sent.forward, (unsigned)walk.leg);
    view.player.position = (MorkPosition){ .chunk = { -6, 0, 3 }, .offset = { 0.5f, 0.0f, 0.0f } };
    step(&walk, &view, 5);
    check(sent.forward == -127, "short of its start it goes on back: %d", sent.forward);
    view.player.position.chunk[0] = -7;
    step(&walk, &view, 6);
    check(sent.forward == 127 && walk.leg == 2, "at its start it walks forward again: %d, leg %u", sent.forward,
          (unsigned)walk.leg);
}

/* Facing +x, a quarter turn: once the player has walked its distance along that way, forward is let go
   and stays clear at every step after — even after walk_release_keys puts the script's keys back — until
   a new placement starts it over. */
static void a_script_with_stop_after_lets_go_of_forward_and_keeps_it_clear(void)
{
    Walk walk;
    walk_init(&walk, 0.5f, HOLD_MS);
    walk_script(&walk, 1u << WALK_FORWARD);
    walk_stop_after(&walk, 9.0f);
    MorkView view = connected(10, 16384);
    view.player.position = (MorkPosition){ .chunk = { -6, 0, 3 }, .offset = { 1.0f, 0.0f, 2.0f } };
    memset(&sent, 0, sizeof sent);
    step(&walk, &view, 1);
    view.player.applied_seq = sent.seq;
    step(&walk, &view, 2);
    check(sent.forward == 127, "let go, it walks forward: %d", sent.forward);
    /* 8.5 m along +x and 4 m sideways: still short of 9 m. */
    view.player.position = (MorkPosition){ .chunk = { -5, 0, 3 }, .offset = { 1.5f, 0.0f, 6.0f } };
    step(&walk, &view, 3);
    check(sent.forward == 127 && !walk.stopped, "short of its distance it walks on: %d", sent.forward);
    /* 9.25 m along +x: stops and stays stopped. */
    view.player.position.offset[0] = 2.25f;
    step(&walk, &view, 4);
    check(sent.forward == 0 && walk.stopped, "at its distance forward is let go: %d", sent.forward);
    /* Even after a focus loss puts the script's keys back, or if pushed short of the mark, forward stays clear. */
    walk_release_keys(&walk);
    view.player.position.offset[0] = 1.0f;
    step(&walk, &view, 5);
    check(sent.forward == 0 && !walk.held[WALK_FORWARD], "after walk_release_keys forward stays clear: %d",
          sent.forward);
    /* A new placement starts the walk over. */
    view.player.resets = 1;
    view.player.position = (MorkPosition){ .chunk = { 0, 0, 0 } };
    step(&walk, &view, 6);
    check(walk.script_waits && !walk.stopped && !walk.stopping, "a new placement restarts stop-after");
    view.player.applied_seq = walk.first_seq;
    step(&walk, &view, 7);
    check(sent.forward == 127, "and it walks forward again from the new place: %d", sent.forward);
}

void walk_checks(void)
{
    a_tap_fires_only_the_press_and_a_hold_only_the_hold_at_the_threshold();
    a_release_past_the_threshold_before_the_next_update_fires_one_hold_not_a_tap();
    a_repeat_down_after_the_panel_closes_starts_nothing();
    a_focus_loss_during_a_fired_hold_clears_the_level_and_fires_nothing();
    a_press_cancelled_under_the_panel_does_not_run_on_into_a_hold();
    a_release_with_no_press_seen_is_ignored();
    a_hold_then_a_tap_across_refused_sends_both_go_in_order_one_an_input(MorkWalkOutcome_Skipped);
    a_hold_then_a_tap_across_refused_sends_both_go_in_order_one_an_input(MorkWalkOutcome_Full);
    a_full_queue_drops_and_counts_the_new_firing();
    a_placement_and_a_session_end_with_firings_queued_send_none_of_them();
    each_of_the_cores_held_keys_has_exactly_one_row();
    what_a_skipped_or_full_attempt_would_have_carried_waits_for_the_next_input();
    a_newer_placement_bars_the_walk_until_it_is_published();
    a_script_waiting_on_its_first_input_is_not_gated_by_an_acknowledgement_heard_while_barred();
    a_barred_script_walks_once_it_is_let();
    a_published_placement_starts_the_walk_over_once();
    a_join_after_a_session_begins_as_the_first_did();
    a_focus_loss_lets_go_of_every_held_key();
    a_focus_loss_leaves_a_script_to_its_course();
    a_shuttling_script_turns_back_at_its_length_and_again_at_its_start();
    a_script_with_stop_after_lets_go_of_forward_and_keeps_it_clear();
}
