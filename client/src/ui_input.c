#include "ui_input.h"

void ui_input_rendered(UiInput *input, bool interactive, bool devtools_open)
{
    input->rendered_interactive = interactive;
    input->rendered_devtools_open = devtools_open;
}

bool ui_input_holds(const UiInput *input)
{
    return input->devtools.open || (input->rendered_interactive && !input->rendered_devtools_open);
}

UiEventRoute ui_input_event(UiInput *input, const MorkDevtools *devtools, uint32_t devtools_key, bool is_key,
                            uint32_t key_code, bool pressed)
{
    if (is_key && devtools_keys_event(&input->devtools, devtools, devtools_key, key_code, pressed)) {
        return UI_EVENT_DEVTOOLS;
    }
    return ui_input_holds(input) ? UI_EVENT_IMGUI : UI_EVENT_PASS;
}
