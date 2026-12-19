/* A key that pairs a press with a hold, resolved at the frame's clock: the bind that fires depends on
   how long the key stayed down, and exactly one fires for each press of it. */

#include "press_hold.h"
#include "test_check.h"
#include "unit_test.h"

constexpr uint32_t HOLD_MS = 500;

static PressHold paired(void)
{
    PressHold key;
    press_hold_init(&key, true, HOLD_MS);
    return key;
}

static void a_release_before_the_hold_time_is_the_press_and_the_key_fires_nothing_before(void)
{
    PressHold key = paired();
    check(press_hold_down(&key, 100) == PRESS_HOLD_NOTHING, "the key down fires nothing yet");
    check(press_hold_update(&key, 100 + HOLD_MS - 1) == PRESS_HOLD_NOTHING, "nor does a frame before the threshold");
    check(press_hold_up(&key, 100 + HOLD_MS - 1) == PRESS_HOLD_PRESS, "its release before the threshold is the press");
    check(press_hold_update(&key, 5000) == PRESS_HOLD_NOTHING && !press_hold_holding(&key),
          "and nothing is held or fires after it");
}

static void a_key_held_to_the_hold_time_fires_the_hold_once_and_not_the_press(void)
{
    PressHold key = paired();
    (void)press_hold_down(&key, 100);
    check(press_hold_update(&key, 100 + HOLD_MS) == PRESS_HOLD_HOLD, "the frame at the threshold fires the hold");
    check(press_hold_holding(&key), "the hold's level is up");
    check(press_hold_update(&key, 100 + 2 * HOLD_MS) == PRESS_HOLD_NOTHING, "it fires once");
    check(press_hold_up(&key, 100 + 3 * HOLD_MS) == PRESS_HOLD_NOTHING, "the release fires no press");
    check(!press_hold_holding(&key), "and takes the level down");
}

static void a_release_past_the_hold_time_that_no_update_saw_fires_one_hold(void)
{
    PressHold key = paired();
    (void)press_hold_down(&key, 100);
    check(press_hold_up(&key, 100 + HOLD_MS) == PRESS_HOLD_HOLD, "the release at the threshold is the hold");
    check(press_hold_update(&key, 100 + HOLD_MS + 20) == PRESS_HOLD_NOTHING && !press_hold_holding(&key),
          "and no frame after it fires another, or holds anything");
}

static void a_key_with_no_hold_bind_fires_its_press_on_key_down(void)
{
    PressHold key;
    press_hold_init(&key, false, HOLD_MS);
    check(press_hold_down(&key, 100) == PRESS_HOLD_PRESS, "the key down is the press");
    check(press_hold_update(&key, 100 + 2 * HOLD_MS) == PRESS_HOLD_NOTHING, "held long, it fires no hold");
    check(!press_hold_holding(&key), "and holds nothing");
    check(press_hold_up(&key, 100 + 3 * HOLD_MS) == PRESS_HOLD_NOTHING, "its release fires nothing");
    check(press_hold_down(&key, 5000) == PRESS_HOLD_PRESS, "and the next press fires again");
}

static void a_key_down_again_before_its_release_is_no_new_press(void)
{
    PressHold key = paired();
    (void)press_hold_down(&key, 100);
    check(press_hold_down(&key, 400) == PRESS_HOLD_NOTHING, "a second down while one is pending");
    check(press_hold_update(&key, 100 + HOLD_MS) == PRESS_HOLD_HOLD, "does not move the first's clock");
    check(press_hold_down(&key, 5000) == PRESS_HOLD_NOTHING && press_hold_up(&key, 5001) == PRESS_HOLD_NOTHING,
          "nor does a down while the hold is held start a press");
}

static void a_release_with_no_press_seen_is_ignored(void)
{
    PressHold key = paired();
    check(press_hold_up(&key, 100) == PRESS_HOLD_NOTHING && !press_hold_holding(&key), "nothing fires");
    check(press_hold_up(&key, 100 + 2 * HOLD_MS) == PRESS_HOLD_NOTHING, "however long after");
}

static void cancelling_forgets_a_press_and_a_hold_and_fires_nothing(void)
{
    PressHold key = paired();
    (void)press_hold_down(&key, 100);
    press_hold_cancel(&key);
    check(press_hold_update(&key, 100 + HOLD_MS) == PRESS_HOLD_NOTHING && press_hold_up(&key, 200) == PRESS_HOLD_NOTHING,
          "a press under way fires neither bind");
    (void)press_hold_down(&key, 1000);
    check(press_hold_update(&key, 1000 + HOLD_MS) == PRESS_HOLD_HOLD && press_hold_holding(&key), "a hold fired");
    press_hold_cancel(&key);
    check(!press_hold_holding(&key) && press_hold_up(&key, 3000) == PRESS_HOLD_NOTHING,
          "its level is down and its release fires nothing");
}

void press_hold_checks(void)
{
    a_release_before_the_hold_time_is_the_press_and_the_key_fires_nothing_before();
    a_key_held_to_the_hold_time_fires_the_hold_once_and_not_the_press();
    a_release_past_the_hold_time_that_no_update_saw_fires_one_hold();
    a_key_with_no_hold_bind_fires_its_press_on_key_down();
    a_key_down_again_before_its_release_is_no_new_press();
    a_release_with_no_press_seen_is_ignored();
    cancelling_forgets_a_press_and_a_hold_and_fires_nothing();
}
