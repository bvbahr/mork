#include "ui_input.h"

void ui_input_rendered(UiInput *input, Panel panel, bool interactive)
{
    input->rendered_panel = panel;
    input->rendered_interactive = interactive;
}

bool ui_input_list_stale(const UiInput *input, Panel list_panel)
{
    return input->panels.open != list_panel;
}

bool ui_input_stale(const UiInput *input)
{
    return ui_input_list_stale(input, input->rendered_panel);
}

bool ui_input_holds(const UiInput *input)
{
    return input->panels.open != PANEL_NONE || (!ui_input_stale(input) && input->rendered_interactive);
}

static bool imgui_active(const UiInput *input)
{
    return !ui_input_stale(input) && ui_input_holds(input);
}

UiFocusChange ui_input_sync_focus(UiInput *input)
{
    bool active = imgui_active(input);
    if (input->imgui_focused == active) {
        return UI_FOCUS_NONE;
    }
    input->imgui_focused = active;
    return active ? UI_FOCUS_GAINED : UI_FOCUS_LOST;
}

UiInputAction ui_input_event(UiInput *input, const MorkDevtools *devtools, PanelKeys keys, bool is_key,
                             uint32_t key_code, bool pressed)
{
    UiEventRoute route = UI_EVENT_PASS;
    if (is_key && panels_event(&input->panels, devtools, keys, key_code, pressed)) {
        route = UI_EVENT_PANELS;
    } else if (imgui_active(input)) {
        route = UI_EVENT_IMGUI;
    } else if (ui_input_holds(input)) {
        route = UI_EVENT_HELD;
    }
    return (UiInputAction){ .route = route, .focus = ui_input_sync_focus(input) };
}
