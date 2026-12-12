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
                if (keys->asked_count < DEVTOOLS_KEYS_PENDING) {
                    keys->asked[keys->asked_count++] = (UiAsk){ .intent = UI_INTENT_TOOL, .tool = (uint8_t)i };
                }
            }
            return true;
        }
    }
    return false;
}

UiAsk devtools_keys_take(DevtoolsKeys *keys)
{
    if (!keys->in_world) {
        keys->asked_count = 0;
    }
    if (keys->asked_count == 0) {
        return (UiAsk){};
    }
    UiAsk oldest = keys->asked[0];
    keys->asked_count--;
    for (uint32_t i = 0; i < keys->asked_count; i++) {
        keys->asked[i] = keys->asked[i + 1];
    }
    return oldest;
}

UiAsk devtools_keys_arbitrate(DevtoolsKeys *keys, UiAsk rendered)
{
    return rendered.intent != UI_INTENT_NONE ? rendered : devtools_keys_take(keys);
}
