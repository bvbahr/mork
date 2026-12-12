#include "ui_input.h"

void ui_input_rendered(UiInput *input, bool other_interactive)
{
    input->rendered_other_interactive = other_interactive;
}

bool ui_input_holds(const UiInput *input)
{
    return input->devtools.open || input->rendered_other_interactive;
}

UiFocusChange ui_input_sync_focus(UiInput *input)
{
    bool now_held = ui_input_holds(input);
    if (input->imgui_focused == now_held) {
        return UI_FOCUS_NONE;
    }
    input->imgui_focused = now_held;
    return now_held ? UI_FOCUS_GAINED : UI_FOCUS_LOST;
}

UiInputAction ui_input_event(UiInput *input, const MorkDevtools *devtools, uint32_t devtools_key, bool is_key,
                             uint32_t key_code, bool pressed)
{
    UiEventRoute route = UI_EVENT_PASS;
    if (is_key && devtools_keys_event(&input->devtools, devtools, devtools_key, key_code, pressed)) {
        route = UI_EVENT_DEVTOOLS;
    } else if (ui_input_holds(input)) {
        route = UI_EVENT_IMGUI;
    }
    return (UiInputAction){ .route = route, .focus = ui_input_sync_focus(input) };
}
