#include "devtools_keys.h"

void devtools_keys_observe(DevtoolsKeys *keys, bool in_world, const MorkModeAdmission *admissions)
{
    keys->in_world = in_world;
    if (!in_world || admissions == nullptr) {
        keys->open = false;
        for (uint32_t i = 0; i < MORK_MOVEMENT_MODES; i++) {
            keys->admissions[i] = MorkModeAdmission_NotGranted;
        }
        return;
    }
    for (uint32_t i = 0; i < MORK_MOVEMENT_MODES; i++) {
        keys->admissions[i] = admissions[i];
    }
}

bool devtools_keys_event(DevtoolsKeys *keys, const MorkDevtools *devtools, uint32_t devtools_key, uint32_t key_code,
                         bool pressed)
{
    if (!devtools->enabled || key_code == 0) {
        return false;
    }
    if (key_code == devtools_key) {
        if (pressed && keys->in_world) {
            keys->open = !keys->open;
        }
        return true;
    }
    if (key_code == (uint32_t)MorkHeldKey_Escape && keys->open) {
        if (pressed) {
            keys->open = false;
        }
        return true;
    }
    if (!keys->open) {
        return false;
    }
    uint32_t count = devtools->tool_count;
    if (count > MORK_MAX_DEVTOOLS) {
        count = MORK_MAX_DEVTOOLS;
    }
    for (uint32_t i = 0; i < count; i++) {
        if (devtools->tools[i].key_code == key_code) {
            uint32_t mode = (uint32_t)devtools->tools[i].mode;
            if (pressed && mode < MORK_MOVEMENT_MODES && keys->admissions[mode] == MorkModeAdmission_Admitted) {
                keys->asked = (UiAsk){ .intent = UI_INTENT_TOOL, .tool = (uint8_t)i };
            }
            return true;
        }
    }
    return false;
}

UiAsk devtools_keys_take(DevtoolsKeys *keys)
{
    UiAsk asked = keys->in_world ? keys->asked : (UiAsk){};
    keys->asked = (UiAsk){};
    return asked;
}
