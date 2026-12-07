#include "ui_view_model.h"

#include <string.h>

const char *const UI_STAGE_NAMES[UI_STAGES] = {
    [UI_STAGE_PLAYING] = "playing",
    [UI_STAGE_CONNECTING] = "connecting",
    [UI_STAGE_REFUSED] = "refused",
    [UI_STAGE_FAILED] = "failed",
    [UI_STAGE_TRUST] = "trust",
    [UI_STAGE_CHANGED] = "changed",
    [UI_STAGE_UNTRUSTED] = "untrusted",
};

const char *const UI_REFUSAL_NAMES[MORK_REFUSAL_TEXTS] = {
    [MorkRefusal_ProtocolVersion] = "protocol-version",
    [MorkRefusal_WorldgenVersion] = "worldgen-version",
    [MorkRefusal_StructuralContent] = "structural-content",
    [MorkRefusal_FullContent] = "full-content",
    [MorkRefusal_ServerFull] = "server-full",
};

void ui_key_text(const uint8_t key[MORK_FINGERPRINT_BYTES], char out[UI_KEY_BYTES])
{
    static const char DIGITS[] = "0123456789abcdef";
    char *at = out;
    for (int i = 0; i < MORK_FINGERPRINT_BYTES; i++) {
        if (i > 0 && i % UI_KEY_GROUP_BYTES == 0) {
            *at++ = ' ';
        }
        *at++ = DIGITS[key[i] >> 4];
        *at++ = DIGITS[key[i] & 0xf];
    }
    *at = '\0';
}

bool ui_view_model_same(const UiViewModel *a, const UiViewModel *b)
{
    return a->stage == b->stage && a->refusal == b->refusal && strcmp(a->address, b->address) == 0
        && strcmp(a->reason, b->reason) == 0 && strcmp(a->key, b->key) == 0 && strcmp(a->pinned, b->pinned) == 0;
}
