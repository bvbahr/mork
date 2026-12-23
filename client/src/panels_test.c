/* Routing keyboard events for the panels against live panel state, including back-to-back
   event sequences with no frame between them (unit_test.h). */

#include "panels.h"
#include "test_check.h"
#include "unit_test.h"
#include "walk.h"

constexpr uint32_t DEVTOOLS_KEY = 301; /* sokol's F12 */
constexpr uint32_t VIEW_KEY = 297;     /* sokol's F8 */
constexpr PanelKeys KEYS = { .devtools = DEVTOOLS_KEY, .view_settings = VIEW_KEY };

static Panels in_world_panels(MorkModeAdmission fly_admission, bool open)
{
    const MorkModeAdmission admissions[MORK_MOVEMENT_MODES] = {
        [MorkMovementMode_Walk] = MorkModeAdmission_Admitted,
        [MorkMovementMode_Fly] = fly_admission,
    };
    Panels panels = {};
    panels_observe(&panels, true, admissions);
    panels.open = open ? PANEL_DEVTOOLS : PANEL_NONE;
    return panels;
}

/* The view settings pane: its key and Escape, one panel open at a time, and the close the client is
   told of once, however the pane closed. */
static void view_settings_checks(const MorkDevtools *devtools)
{
    Panels panels = in_world_panels(MorkModeAdmission_Admitted, false);
    bool taken = panels_event(&panels, devtools, KEYS, VIEW_KEY, true);
    check(taken && panels.open == PANEL_VIEW_SETTINGS && !panels_take_view_closed(&panels),
          "the view key opens the pane: taken=%d open=%d", taken, (int)panels.open);
    taken = panels_event(&panels, devtools, KEYS, VIEW_KEY, false);
    check(taken && panels.open == PANEL_VIEW_SETTINGS, "letting the view key go leaves the pane open: open=%d",
          (int)panels.open);
    taken = panels_event(&panels, devtools, KEYS, 'F', true);
    check(!taken && panels_take(&panels).intent == UI_INTENT_NONE, "a tool's key is not the pane's: taken=%d", taken);
    taken = panels_event(&panels, devtools, KEYS, VIEW_KEY, true);
    check(taken && panels.open == PANEL_NONE && panels_take_view_closed(&panels) && !panels_take_view_closed(&panels),
          "the view key closes the pane, which is told once: open=%d", (int)panels.open);

    (void)panels_event(&panels, devtools, KEYS, VIEW_KEY, true);
    taken = panels_event(&panels, devtools, KEYS, (uint32_t)MorkHeldKey_Escape, true);
    check(taken && panels.open == PANEL_NONE && panels_take_view_closed(&panels), "Escape closes the pane: open=%d",
          (int)panels.open);

    (void)panels_event(&panels, devtools, KEYS, VIEW_KEY, true);
    (void)panels_event(&panels, devtools, KEYS, DEVTOOLS_KEY, true);
    check(panels.open == PANEL_DEVTOOLS && panels_take_view_closed(&panels),
          "the devtools key opens its panel in the pane's place, which closes the pane: open=%d", (int)panels.open);
    (void)panels_event(&panels, devtools, KEYS, VIEW_KEY, true);
    check(panels.open == PANEL_VIEW_SETTINGS && !panels_take_view_closed(&panels),
          "the view key opens the pane in the devtools panel's place, which closes no pane: open=%d",
          (int)panels.open);

    panels_observe(&panels, false, nullptr);
    check(panels.open == PANEL_NONE && panels_take_view_closed(&panels), "leaving the world closes the pane: open=%d",
          (int)panels.open);
    taken = panels_event(&panels, devtools, KEYS, VIEW_KEY, true);
    check(taken && panels.open == PANEL_NONE, "out of the world the view key opens nothing: taken=%d open=%d", taken,
          (int)panels.open);

    MorkDevtools disabled = *devtools;
    disabled.enabled = 0;
    panels = in_world_panels(MorkModeAdmission_Admitted, false);
    (void)panels_event(&panels, &disabled, KEYS, VIEW_KEY, true);
    check(panels.open == PANEL_VIEW_SETTINGS, "the pane opens with devtools off: open=%d", (int)panels.open);
    taken = panels_event(&panels, &disabled, KEYS, DEVTOOLS_KEY, true);
    check(!taken && panels.open == PANEL_VIEW_SETTINGS, "with devtools off its key passes through: taken=%d", taken);
}

void panels_checks(void)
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
    Panels panels = in_world_panels(MorkModeAdmission_Admitted, true);
    bool taken = panels_event(&panels, &devtools, KEYS, 'F', true);
    UiAsk ask = panels_take(&panels);
    check(taken && ask.intent == UI_INTENT_TOOL && ask.tool == 0,
          "while open, flight's key raises tool 0: taken=%d intent=%d tool=%u", taken, (int)ask.intent,
          (unsigned)ask.tool);

    taken = panels_event(&panels, &devtools, KEYS, 'W', true);
    ask = panels_take(&panels);
    check(taken && ask.intent == UI_INTENT_TOOL && ask.tool == 1,
          "while open, a tool key overlapping the walk raises its tool: taken=%d intent=%d tool=%u", taken,
          (int)ask.intent, (unsigned)ask.tool);

    taken = panels_event(&panels, &devtools, KEYS, '1', true);
    ask = panels_take(&panels);
    check(taken && ask.intent == UI_INTENT_TOOL && ask.tool == 2,
          "while open, a tool key overlapping a kit slot raises its tool: taken=%d intent=%d tool=%u", taken,
          (int)ask.intent, (unsigned)ask.tool);

    taken = panels_event(&panels, &devtools, KEYS, 'Q', true);
    ask = panels_take(&panels);
    check(!taken && ask.intent == UI_INTENT_NONE, "an unbound key is not claimed while open: taken=%d intent=%d", taken,
          (int)ask.intent);

    taken = panels_event(&panels, &devtools, KEYS, 0, true);
    ask = panels_take(&panels);
    check(!taken && ask.intent == UI_INTENT_NONE, "key code 0 is not claimed: taken=%d intent=%d", taken,
          (int)ask.intent);

    /* Denied tools (NotGranted and KindCannot) claim their key while open and ask for nothing. */
    panels = in_world_panels(MorkModeAdmission_NotGranted, true);
    taken = panels_event(&panels, &devtools, KEYS, 'F', true);
    ask = panels_take(&panels);
    check(taken && ask.intent == UI_INTENT_NONE,
          "a tool not granted claims its key and asks for nothing: taken=%d intent=%d", taken, (int)ask.intent);

    panels = in_world_panels(MorkModeAdmission_KindCannot, true);
    taken = panels_event(&panels, &devtools, KEYS, 'F', true);
    ask = panels_take(&panels);
    check(taken && ask.intent == UI_INTENT_NONE,
          "a tool the kind cannot use claims its key and asks for nothing: taken=%d intent=%d", taken, (int)ask.intent);

    /* While closed, every tool key passes through untouched. */
    panels = in_world_panels(MorkModeAdmission_Admitted, false);
    for (uint32_t i = 0; i < 3; i++) {
        uint32_t key = (const uint32_t[]){ 'F', 'W', '1' }[i];
        taken = panels_event(&panels, &devtools, KEYS, key, true);
        ask = panels_take(&panels);
        check(!taken && ask.intent == UI_INTENT_NONE, "while closed, key %u passes through: taken=%d intent=%d", key,
              taken, (int)ask.intent);
    }

    /* With devtools disabled in content, nothing is claimed even if marked open. */
    MorkDevtools disabled = devtools;
    disabled.enabled = 0;
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    taken = panels_event(&panels, &disabled, KEYS, 'F', true);
    ask = panels_take(&panels);
    check(!taken && ask.intent == UI_INTENT_NONE, "with devtools disabled, keys pass through: taken=%d intent=%d",
          taken, (int)ask.intent);

    /* F12 then a kit-overlapping tool key with no frame between them: the panel opens immediately
       and the tool key is claimed and routed rather than reaching the kit. */
    panels = in_world_panels(MorkModeAdmission_Admitted, false);
    bool f12_taken = panels_event(&panels, &devtools, KEYS, DEVTOOLS_KEY, true);
    bool tool_taken = panels_event(&panels, &devtools, KEYS, '1', true);
    ask = panels_take(&panels);
    check(f12_taken && panels.open == PANEL_DEVTOOLS && tool_taken && ask.intent == UI_INTENT_TOOL && ask.tool == 2,
          "F12 then tool key with no frame between claims and routes the tool: f12=%d open=%d tool=%d intent=%d id=%u",
          f12_taken, panels.open, tool_taken, (int)ask.intent, (unsigned)ask.tool);

    /* Tool key then Escape with no frame between them: Escape closes the panel, and the accepted
       tool intent is still delivered on the next frame while the player remains in the world. */
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    tool_taken = panels_event(&panels, &devtools, KEYS, 'F', true);
    bool esc_taken = panels_event(&panels, &devtools, KEYS, (uint32_t)MorkHeldKey_Escape, true);
    ask = panels_take(&panels);
    check(tool_taken && esc_taken && !panels.open && ask.intent == UI_INTENT_TOOL && ask.tool == 0,
          "tool key then Escape with no frame between still delivers the intent: tool=%d esc=%d open=%d intent=%d",
          tool_taken, esc_taken, panels.open, (int)ask.intent);
    ask = panels_take(&panels);
    check(ask.intent == UI_INTENT_NONE, "taking the intent clears it for the following frame: intent=%d",
          (int)ask.intent);

    /* An accepted intent is discarded if the player leaves the world before the next frame. */
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    tool_taken = panels_event(&panels, &devtools, KEYS, 'F', true);
    panels_observe(&panels, false, nullptr);
    ask = panels_take(&panels);
    check(tool_taken && !panels.open && ask.intent == UI_INTENT_NONE,
          "leaving the world closes the panel and discards any pending intent: open=%d intent=%d", panels.open,
          (int)ask.intent);

    /* A press made in a world the player left stays gone when the world is entered again, even if a
       rendered action kept the queue from being taken in between. */
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    (void)panels_event(&panels, &devtools, KEYS, 'F', true);
    panels_observe(&panels, false, nullptr);
    ask = panels_arbitrate(&panels, (UiAsk){ .intent = UI_INTENT_QUIT });
    panels_observe(&panels, true,
                          (const MorkModeAdmission[MORK_MOVEMENT_MODES]){
                              [MorkMovementMode_Walk] = MorkModeAdmission_Admitted,
                              [MorkMovementMode_Fly] = MorkModeAdmission_Admitted,
                          });
    UiAsk reentered = panels_take(&panels);
    check(ask.intent == UI_INTENT_QUIT && reentered.intent == UI_INTENT_NONE,
          "a press from the world left is gone on re-entry: intent=%d", (int)reentered.intent);

    /* Escape then a tool key with no frame between them: Escape closes the panel immediately, so
       the following tool key passes through. */
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    esc_taken = panels_event(&panels, &devtools, KEYS, (uint32_t)MorkHeldKey_Escape, true);
    tool_taken = panels_event(&panels, &devtools, KEYS, '1', true);
    ask = panels_take(&panels);
    check(esc_taken && !panels.open && !tool_taken && ask.intent == UI_INTENT_NONE,
          "Escape then tool key with no frame between lets the key pass through: esc=%d open=%d tool=%d intent=%d",
          esc_taken, panels.open, tool_taken, (int)ask.intent);

    /* A tool key held across Escape: the panel took the press, so the OS repeats that follow the
       close are no press the walk may start moving on; the release and a fresh press still count. */
    Walk walk = {};
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    bool down_taken = panels_event(&panels, &devtools, KEYS, 'W', true);
    esc_taken = panels_event(&panels, &devtools, KEYS, (uint32_t)MorkHeldKey_Escape, true);
    bool repeat_taken = panels_event(&panels, &devtools, KEYS, 'W', false);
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
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    (void)panels_event(&panels, &devtools, KEYS, '1', true);
    (void)panels_event(&panels, &devtools, KEYS, 'F', true);
    (void)panels_event(&panels, &devtools, KEYS, (uint32_t)MorkHeldKey_Escape, true);
    (void)panels_event(&panels, &devtools, KEYS, DEVTOOLS_KEY, true);
    (void)panels_event(&panels, &devtools, KEYS, 'W', true);
    UiAsk first = panels_take(&panels);
    UiAsk second = panels_take(&panels);
    UiAsk third = panels_take(&panels);
    UiAsk fourth = panels_take(&panels);
    check(first.tool == 2 && second.tool == 0 && third.tool == 1 && fourth.intent == UI_INTENT_NONE,
          "presses between updates keep their order across Escape and reopening: %u %u %u intent=%d",
          (unsigned)first.tool, (unsigned)second.tool, (unsigned)third.tool, (int)fourth.intent);

    /* A press beside a rendered action: the action goes first and the press waits for the next frame. */
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    (void)panels_event(&panels, &devtools, KEYS, 'F', true);
    UiAsk rendered = { .intent = UI_INTENT_QUIT };
    UiAsk now = panels_arbitrate(&panels, rendered);
    UiAsk later = panels_arbitrate(&panels, (UiAsk){});
    check(now.intent == UI_INTENT_QUIT && later.intent == UI_INTENT_TOOL && later.tool == 0,
          "a rendered action leaves the pending key press for the next frame: now=%d later=%d tool=%u",
          (int)now.intent, (int)later.intent, (unsigned)later.tool);

    /* A full queue drops the newest presses and keeps the earlier ones in order. */
    panels = in_world_panels(MorkModeAdmission_Admitted, true);
    for (uint32_t i = 0; i < PANELS_PENDING; i++) {
        (void)panels_event(&panels, &devtools, KEYS, i % 2 == 0 ? 'F' : 'W', true);
    }
    (void)panels_event(&panels, &devtools, KEYS, '1', true);
    uint32_t taken_count = 0;
    bool in_order = true;
    for (UiAsk next = panels_take(&panels); next.intent != UI_INTENT_NONE; next = panels_take(&panels)) {
        in_order = in_order && next.tool == (taken_count % 2 == 0 ? 0 : 1);
        taken_count++;
    }
    check(taken_count == PANELS_PENDING && in_order,
          "a full queue keeps the earlier presses in order and drops the newest: taken=%u", taken_count);

    /* Each mode is admitted on its own: flight admitted does not admit passing through blocks. */
    MorkModeAdmission apart[MORK_MOVEMENT_MODES] = {
        [MorkMovementMode_Walk] = MorkModeAdmission_Admitted,
        [MorkMovementMode_Fly] = MorkModeAdmission_Admitted,
        [MorkMovementMode_FlyThrough] = MorkModeAdmission_NotGranted,
    };
    panels = (Panels){};
    panels_observe(&panels, true, apart);
    panels.open = PANEL_DEVTOOLS;
    taken = panels_event(&panels, &devtools, KEYS, 'N', true);
    ask = panels_take(&panels);
    check(taken && ask.intent == UI_INTENT_NONE,
          "noclip not granted claims its key beside an admitted flight and asks for nothing: taken=%d intent=%d", taken,
          (int)ask.intent);
    apart[MorkMovementMode_FlyThrough] = MorkModeAdmission_Admitted;
    panels_observe(&panels, true, apart);
    taken = panels_event(&panels, &devtools, KEYS, 'N', true);
    ask = panels_take(&panels);
    check(taken && ask.intent == UI_INTENT_TOOL && ask.tool == 3,
          "noclip admitted raises its tool: taken=%d intent=%d tool=%u", taken, (int)ask.intent, (unsigned)ask.tool);

    view_settings_checks(&devtools);
}
