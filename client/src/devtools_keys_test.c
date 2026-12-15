/* Routing keyboard events for the devtools panel against live panel state, including back-to-back
   event sequences with no frame between them (unit_test.h). */

#include "devtools_keys.h"
#include "test_check.h"
#include "unit_test.h"
#include "walk.h"

constexpr uint32_t DEVTOOLS_KEY = 301; /* sokol's F12 */

static DevtoolsKeys in_world_keys(MorkModeAdmission fly_admission, bool open)
{
    const MorkModeAdmission admissions[MORK_MOVEMENT_MODES] = {
        [MorkMovementMode_Walk] = MorkModeAdmission_Admitted,
        [MorkMovementMode_Fly] = fly_admission,
    };
    DevtoolsKeys keys = {};
    devtools_keys_observe(&keys, true, admissions);
    keys.open = open;
    return keys;
}

void devtools_keys_checks(void)
{
    const MorkDevtools devtools = {
        .enabled = 1,
        .tool_count = 4,
        .tools = {
            { .id = "flight", .key_code = 'F', .mode = MorkMovementMode_Fly },
            /* Overlaps a walk key and a kit slot key: live only while the panel is open. */
            { .id = "walk_overlap", .key_code = 'W', .mode = MorkMovementMode_Fly },
            { .id = "kit_overlap", .key_code = '1', .mode = MorkMovementMode_Fly },
            { .id = "noclip", .key_code = 'N', .mode = MorkMovementMode_FlyThrough },
        },
    };

    /* Open panel with flight admitted: tool keys (including walk/kit overlaps) raise their tool. */
    DevtoolsKeys keys = in_world_keys(MorkModeAdmission_Admitted, true);
    bool taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'F', true);
    UiAsk ask = devtools_keys_take(&keys);
    check(taken && ask.intent == UI_INTENT_TOOL && ask.tool == 0,
          "while open, flight's key raises tool 0: taken=%d intent=%d tool=%u", taken, (int)ask.intent,
          (unsigned)ask.tool);

    taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'W', true);
    ask = devtools_keys_take(&keys);
    check(taken && ask.intent == UI_INTENT_TOOL && ask.tool == 1,
          "while open, a tool key overlapping the walk raises its tool: taken=%d intent=%d tool=%u", taken,
          (int)ask.intent, (unsigned)ask.tool);

    taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, '1', true);
    ask = devtools_keys_take(&keys);
    check(taken && ask.intent == UI_INTENT_TOOL && ask.tool == 2,
          "while open, a tool key overlapping a kit slot raises its tool: taken=%d intent=%d tool=%u", taken,
          (int)ask.intent, (unsigned)ask.tool);

    taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'Q', true);
    ask = devtools_keys_take(&keys);
    check(!taken && ask.intent == UI_INTENT_NONE, "an unbound key is not claimed while open: taken=%d intent=%d", taken,
          (int)ask.intent);

    taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 0, true);
    ask = devtools_keys_take(&keys);
    check(!taken && ask.intent == UI_INTENT_NONE, "key code 0 is not claimed: taken=%d intent=%d", taken,
          (int)ask.intent);

    /* Denied tools (NotGranted and KindCannot) claim their key while open and ask for nothing. */
    keys = in_world_keys(MorkModeAdmission_NotGranted, true);
    taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'F', true);
    ask = devtools_keys_take(&keys);
    check(taken && ask.intent == UI_INTENT_NONE,
          "a tool not granted claims its key and asks for nothing: taken=%d intent=%d", taken, (int)ask.intent);

    keys = in_world_keys(MorkModeAdmission_KindCannot, true);
    taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'F', true);
    ask = devtools_keys_take(&keys);
    check(taken && ask.intent == UI_INTENT_NONE,
          "a tool the kind cannot use claims its key and asks for nothing: taken=%d intent=%d", taken, (int)ask.intent);

    /* While closed, every tool key passes through untouched. */
    keys = in_world_keys(MorkModeAdmission_Admitted, false);
    for (uint32_t i = 0; i < 3; i++) {
        uint32_t key = (const uint32_t[]){ 'F', 'W', '1' }[i];
        taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, key, true);
        ask = devtools_keys_take(&keys);
        check(!taken && ask.intent == UI_INTENT_NONE, "while closed, key %u passes through: taken=%d intent=%d", key,
              taken, (int)ask.intent);
    }

    /* With devtools disabled in content, nothing is claimed even if marked open. */
    MorkDevtools disabled = devtools;
    disabled.enabled = 0;
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    taken = devtools_keys_event(&keys, &disabled, DEVTOOLS_KEY, 'F', true);
    ask = devtools_keys_take(&keys);
    check(!taken && ask.intent == UI_INTENT_NONE, "with devtools disabled, keys pass through: taken=%d intent=%d",
          taken, (int)ask.intent);

    /* F12 then a kit-overlapping tool key with no frame between them: the panel opens immediately
       and the tool key is claimed and routed rather than reaching the kit. */
    keys = in_world_keys(MorkModeAdmission_Admitted, false);
    bool f12_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, DEVTOOLS_KEY, true);
    bool tool_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, '1', true);
    ask = devtools_keys_take(&keys);
    check(f12_taken && keys.open && tool_taken && ask.intent == UI_INTENT_TOOL && ask.tool == 2,
          "F12 then tool key with no frame between claims and routes the tool: f12=%d open=%d tool=%d intent=%d id=%u",
          f12_taken, keys.open, tool_taken, (int)ask.intent, (unsigned)ask.tool);

    /* Tool key then Escape with no frame between them: Escape closes the panel, and the accepted
       tool intent is still delivered on the next frame while the player remains in the world. */
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    tool_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'F', true);
    bool esc_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true);
    ask = devtools_keys_take(&keys);
    check(tool_taken && esc_taken && !keys.open && ask.intent == UI_INTENT_TOOL && ask.tool == 0,
          "tool key then Escape with no frame between still delivers the intent: tool=%d esc=%d open=%d intent=%d",
          tool_taken, esc_taken, keys.open, (int)ask.intent);
    ask = devtools_keys_take(&keys);
    check(ask.intent == UI_INTENT_NONE, "taking the intent clears it for the following frame: intent=%d",
          (int)ask.intent);

    /* An accepted intent is discarded if the player leaves the world before the next frame. */
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    tool_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'F', true);
    devtools_keys_observe(&keys, false, nullptr);
    ask = devtools_keys_take(&keys);
    check(tool_taken && !keys.open && ask.intent == UI_INTENT_NONE,
          "leaving the world closes the panel and discards any pending intent: open=%d intent=%d", keys.open,
          (int)ask.intent);

    /* A press made in a world the player left stays gone when the world is entered again, even if a
       rendered action kept the queue from being taken in between. */
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'F', true);
    devtools_keys_observe(&keys, false, nullptr);
    ask = devtools_keys_arbitrate(&keys, (UiAsk){ .intent = UI_INTENT_QUIT });
    devtools_keys_observe(&keys, true,
                          (const MorkModeAdmission[MORK_MOVEMENT_MODES]){
                              [MorkMovementMode_Walk] = MorkModeAdmission_Admitted,
                              [MorkMovementMode_Fly] = MorkModeAdmission_Admitted,
                          });
    UiAsk reentered = devtools_keys_take(&keys);
    check(ask.intent == UI_INTENT_QUIT && reentered.intent == UI_INTENT_NONE,
          "a press from the world left is gone on re-entry: intent=%d", (int)reentered.intent);

    /* Escape then a tool key with no frame between them: Escape closes the panel immediately, so
       the following tool key passes through. */
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    esc_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true);
    tool_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, '1', true);
    ask = devtools_keys_take(&keys);
    check(esc_taken && !keys.open && !tool_taken && ask.intent == UI_INTENT_NONE,
          "Escape then tool key with no frame between lets the key pass through: esc=%d open=%d tool=%d intent=%d",
          esc_taken, keys.open, tool_taken, (int)ask.intent);

    /* A tool key held across Escape: the panel took the press, so the OS repeats that follow the
       close are no press the walk may start moving on; the release and a fresh press still count. */
    Walk walk = {};
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    bool down_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'W', true);
    esc_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true);
    bool repeat_taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'W', false);
    walk_key_event(&walk, WALK_FORWARD, true, true);
    check(down_taken && esc_taken && !repeat_taken && !walk.held[WALK_FORWARD],
          "a key repeat after the panel closed starts no walking: forward=%d", walk.held[WALK_FORWARD]);
    walk_key_event(&walk, WALK_FORWARD, true, false);
    check(walk.held[WALK_FORWARD], "a fresh press starts walking");
    walk_key_event(&walk, WALK_FORWARD, true, true);
    check(walk.held[WALK_FORWARD], "a repeat of a held key leaves it held");
    walk_key_event(&walk, WALK_FORWARD, false, false);
    check(!walk.held[WALK_FORWARD], "a release stops walking");

    /* Several presses between two updates all reach dispatch, one a frame, in the order made. */
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, '1', true);
    (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'F', true);
    (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, (uint32_t)MorkHeldKey_Escape, true);
    (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, DEVTOOLS_KEY, true);
    (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'W', true);
    UiAsk first = devtools_keys_take(&keys);
    UiAsk second = devtools_keys_take(&keys);
    UiAsk third = devtools_keys_take(&keys);
    UiAsk fourth = devtools_keys_take(&keys);
    check(first.tool == 2 && second.tool == 0 && third.tool == 1 && fourth.intent == UI_INTENT_NONE,
          "presses between updates keep their order across Escape and reopening: %u %u %u intent=%d",
          (unsigned)first.tool, (unsigned)second.tool, (unsigned)third.tool, (int)fourth.intent);

    /* A press beside a rendered action: the action goes first and the press waits for the next frame. */
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'F', true);
    UiAsk rendered = { .intent = UI_INTENT_QUIT };
    UiAsk now = devtools_keys_arbitrate(&keys, rendered);
    UiAsk later = devtools_keys_arbitrate(&keys, (UiAsk){});
    check(now.intent == UI_INTENT_QUIT && later.intent == UI_INTENT_TOOL && later.tool == 0,
          "a rendered action leaves the pending key press for the next frame: now=%d later=%d tool=%u",
          (int)now.intent, (int)later.intent, (unsigned)later.tool);

    /* A full queue drops the newest presses and keeps the earlier ones in order. */
    keys = in_world_keys(MorkModeAdmission_Admitted, true);
    for (uint32_t i = 0; i < DEVTOOLS_KEYS_PENDING; i++) {
        (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, i % 2 == 0 ? 'F' : 'W', true);
    }
    (void)devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, '1', true);
    uint32_t taken_count = 0;
    bool in_order = true;
    for (UiAsk next = devtools_keys_take(&keys); next.intent != UI_INTENT_NONE; next = devtools_keys_take(&keys)) {
        in_order = in_order && next.tool == (taken_count % 2 == 0 ? 0 : 1);
        taken_count++;
    }
    check(taken_count == DEVTOOLS_KEYS_PENDING && in_order,
          "a full queue keeps the earlier presses in order and drops the newest: taken=%u", taken_count);

    /* Each mode is admitted on its own: flight admitted does not admit passing through blocks. */
    MorkModeAdmission apart[MORK_MOVEMENT_MODES] = {
        [MorkMovementMode_Walk] = MorkModeAdmission_Admitted,
        [MorkMovementMode_Fly] = MorkModeAdmission_Admitted,
        [MorkMovementMode_FlyThrough] = MorkModeAdmission_NotGranted,
    };
    keys = (DevtoolsKeys){};
    devtools_keys_observe(&keys, true, apart);
    keys.open = true;
    taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'N', true);
    ask = devtools_keys_take(&keys);
    check(taken && ask.intent == UI_INTENT_NONE,
          "noclip not granted claims its key beside an admitted flight and asks for nothing: taken=%d intent=%d", taken,
          (int)ask.intent);
    apart[MorkMovementMode_FlyThrough] = MorkModeAdmission_Admitted;
    devtools_keys_observe(&keys, true, apart);
    taken = devtools_keys_event(&keys, &devtools, DEVTOOLS_KEY, 'N', true);
    ask = devtools_keys_take(&keys);
    check(taken && ask.intent == UI_INTENT_TOOL && ask.tool == 3,
          "noclip admitted raises its tool: taken=%d intent=%d tool=%u", taken, (int)ask.intent, (unsigned)ask.tool);
}
