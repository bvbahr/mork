/* Routing a tool's key to its `tool` intent while the devtools panel is open, and letting every
   key pass through while it is closed (unit_test.h). */

#include "devtools_keys.h"
#include "test_check.h"
#include "unit_test.h"

void devtools_keys_checks(void)
{
    const MorkDevtools devtools = {
        .enabled = 1,
        .tool_count = 5,
        .tools = {
            { .id = "flight", .key_code = 'F', .mode = MorkMovementMode_Fly },
            /* Overlaps a walk key and a kit slot key: live only while the panel is open. */
            { .id = "walk_overlap", .key_code = 'W', .mode = MorkMovementMode_Fly },
            { .id = "kit_overlap", .key_code = '1', .mode = MorkMovementMode_Fly },
            { .id = "not_granted", .key_code = 'N', .mode = MorkMovementMode_Fly },
            { .id = "kind_cannot", .key_code = 'K', .mode = MorkMovementMode_Fly },
        },
    };
    const UiDevtools open = {
        .open = true,
        .tool_count = 5,
        .tools = {
            { .id = "flight", .key = "F", .admission = MorkModeAdmission_Admitted },
            { .id = "walk_overlap", .key = "W", .admission = MorkModeAdmission_Admitted },
            { .id = "kit_overlap", .key = "1", .admission = MorkModeAdmission_Admitted },
            { .id = "not_granted", .key = "N", .admission = MorkModeAdmission_NotGranted },
            { .id = "kind_cannot", .key = "K", .admission = MorkModeAdmission_KindCannot },
        },
    };
    bool matched = false;
    UiAsk ask = devtools_key_ask(&devtools, &open, 'F', &matched);
    check(matched && ask.intent == UI_INTENT_TOOL && ask.tool == 0,
          "while open, flight's key raises tool 0: matched=%d intent=%d tool=%u", matched, (int)ask.intent,
          (unsigned)ask.tool);

    ask = devtools_key_ask(&devtools, &open, 'W', &matched);
    check(matched && ask.intent == UI_INTENT_TOOL && ask.tool == 1,
          "while open, a tool key overlapping the walk raises its tool: matched=%d intent=%d tool=%u", matched,
          (int)ask.intent, (unsigned)ask.tool);

    ask = devtools_key_ask(&devtools, &open, '1', &matched);
    check(matched && ask.intent == UI_INTENT_TOOL && ask.tool == 2,
          "while open, a tool key overlapping a kit slot raises its tool: matched=%d intent=%d tool=%u", matched,
          (int)ask.intent, (unsigned)ask.tool);

    ask = devtools_key_ask(&devtools, &open, 'N', &matched);
    check(matched && ask.intent == UI_INTENT_NONE,
          "a tool not granted claims its key and asks for nothing: matched=%d intent=%d", matched, (int)ask.intent);

    ask = devtools_key_ask(&devtools, &open, 'K', &matched);
    check(matched && ask.intent == UI_INTENT_NONE,
          "a tool the kind cannot use claims its key and asks for nothing: matched=%d intent=%d", matched,
          (int)ask.intent);

    ask = devtools_key_ask(&devtools, &open, 'Q', &matched);
    check(!matched && ask.intent == UI_INTENT_NONE,
          "an unbound key is not claimed while open: matched=%d intent=%d", matched, (int)ask.intent);

    ask = devtools_key_ask(&devtools, &open, 0, &matched);
    check(!matched && ask.intent == UI_INTENT_NONE,
          "key code 0 is not claimed: matched=%d intent=%d", matched, (int)ask.intent);

    /* While closed, every tool key passes through untouched. */
    UiDevtools closed = open;
    closed.open = false;
    for (uint32_t code = 0; code < 4; code++) {
        uint32_t key = (const uint32_t[]){ 'F', 'W', '1', 'N' }[code];
        ask = devtools_key_ask(&devtools, &closed, key, &matched);
        check(!matched && ask.intent == UI_INTENT_NONE,
              "while closed, key %u passes through: matched=%d intent=%d", key, matched, (int)ask.intent);
    }

    /* With devtools disabled in content, nothing is claimed even if marked open. */
    MorkDevtools disabled = devtools;
    disabled.enabled = 0;
    ask = devtools_key_ask(&disabled, &open, 'F', &matched);
    check(!matched && ask.intent == UI_INTENT_NONE,
          "with devtools disabled, keys pass through: matched=%d intent=%d", matched, (int)ask.intent);
}
