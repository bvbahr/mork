#include "panels.h"

/* Opens `panel` in place of whatever is open, or closes it all for PANEL_NONE. */
static void show(Panels *panels, Panel panel)
{
    if (panels->open == PANEL_VIEW_SETTINGS && panel != PANEL_VIEW_SETTINGS) {
        panels->view_closed = true;
    }
    panels->open = panel;
}

void panels_close(Panels *panels)
{
    show(panels, PANEL_NONE);
}

bool panels_take_view_closed(Panels *panels)
{
    bool closed = panels->view_closed;
    panels->view_closed = false;
    return closed;
}

void panels_observe(Panels *panels, bool in_world, const MorkModeAdmission *admissions)
{
    panels->in_world = in_world;
    if (!in_world || admissions == nullptr) {
        panels_close(panels);
        panels->asked_count = 0;
        for (uint32_t i = 0; i < MORK_MOVEMENT_MODES; i++) {
            panels->admissions[i] = MorkModeAdmission_NotGranted;
        }
        return;
    }
    for (uint32_t i = 0; i < MORK_MOVEMENT_MODES; i++) {
        panels->admissions[i] = admissions[i];
    }
}

/* The key that opens and closes `panel`: true, as it is always the panel's. */
static bool toggle(Panels *panels, Panel panel, bool pressed)
{
    if (pressed && panels->in_world) {
        show(panels, panels->open == panel ? PANEL_NONE : panel);
    }
    return true;
}

/* A key pressed or let go while the devtools panel is open: true when it is a tool's. */
static bool tool_event(Panels *panels, const MorkDevtools *devtools, uint32_t key_code, bool pressed)
{
    uint32_t count = devtools->tool_count;
    if (count > MORK_MAX_DEVTOOLS) {
        count = MORK_MAX_DEVTOOLS;
    }
    for (uint32_t i = 0; i < count; i++) {
        if (devtools->tools[i].key_code == key_code) {
            uint32_t mode = (uint32_t)devtools->tools[i].mode;
            if (pressed && mode < MORK_MOVEMENT_MODES && panels->admissions[mode] == MorkModeAdmission_Admitted
                && panels->asked_count < PANELS_PENDING) {
                panels->asked[panels->asked_count++] = (UiAsk){ .intent = UI_INTENT_TOOL, .tool = (uint8_t)i };
            }
            return true;
        }
    }
    return false;
}

bool panels_event(Panels *panels, const MorkDevtools *devtools, PanelKeys keys, uint32_t key_code, bool pressed)
{
    if (key_code == 0) {
        return false;
    }
    if (key_code == keys.view_settings) {
        return toggle(panels, PANEL_VIEW_SETTINGS, pressed);
    }
    if (devtools->enabled && key_code == keys.devtools) {
        return toggle(panels, PANEL_DEVTOOLS, pressed);
    }
    if (key_code == (uint32_t)MorkHeldKey_Escape && panels->open != PANEL_NONE) {
        if (pressed) {
            panels_close(panels);
        }
        return true;
    }
    return devtools->enabled && panels->open == PANEL_DEVTOOLS && tool_event(panels, devtools, key_code, pressed);
}

UiAsk panels_take(Panels *panels)
{
    if (panels->asked_count == 0) {
        return (UiAsk){};
    }
    UiAsk oldest = panels->asked[0];
    panels->asked_count--;
    for (uint32_t i = 0; i < panels->asked_count; i++) {
        panels->asked[i] = panels->asked[i + 1];
    }
    return oldest;
}

UiAsk panels_arbitrate(Panels *panels, UiAsk rendered)
{
    return rendered.intent != UI_INTENT_NONE ? rendered : panels_take(panels);
}
