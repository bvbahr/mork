#include "devtools_keys.h"

UiAsk devtools_key_ask(const MorkDevtools *devtools, const UiDevtools *shown, uint32_t key_code, bool *matched)
{
    if (matched != nullptr) {
        *matched = false;
    }
    if (!devtools->enabled || !shown->open || key_code == 0) {
        return (UiAsk){};
    }
    uint32_t count = devtools->tool_count < shown->tool_count ? devtools->tool_count : shown->tool_count;
    if (count > MORK_MAX_DEVTOOLS) {
        count = MORK_MAX_DEVTOOLS;
    }
    for (uint32_t i = 0; i < count; i++) {
        if (devtools->tools[i].key_code == key_code) {
            if (matched != nullptr) {
                *matched = true;
            }
            if (shown->tools[i].admission != MorkModeAdmission_Admitted) {
                return (UiAsk){};
            }
            return (UiAsk){ .intent = UI_INTENT_TOOL, .tool = (uint8_t)i };
        }
    }
    return (UiAsk){};
}
