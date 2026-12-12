#include "ui_input.h"

void ui_input_rendered(UiInput *input, bool devtools_open, bool interactive)
{
    input->rendered_devtools_open = devtools_open;
    input->rendered_interactive = interactive;
}

bool ui_input_list_stale(const UiInput *input, bool list_devtools_open)
{
    return input->devtools.open != list_devtools_open;
}

bool ui_input_stale(const UiInput *input)
{
    return ui_input_list_stale(input, input->rendered_devtools_open);
}

bool ui_input_holds(const UiInput *input)
{
    return input->devtools.open || (!ui_input_stale(input) && input->rendered_interactive);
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

UiInputAction ui_input_event(UiInput *input, const MorkDevtools *devtools, uint32_t devtools_key, bool is_key,
                             uint32_t key_code, bool pressed)
{
    UiEventRoute route = UI_EVENT_PASS;
    if (is_key && devtools_keys_event(&input->devtools, devtools, devtools_key, key_code, pressed)) {
        route = UI_EVENT_DEVTOOLS;
    } else if (imgui_active(input)) {
        route = UI_EVENT_IMGUI;
    } else if (ui_input_holds(input)) {
        route = UI_EVENT_HELD;
    }
    return (UiInputAction){ .route = route, .focus = ui_input_sync_focus(input) };
}
