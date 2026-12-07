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
    [UI_STAGE_KNOWN_SERVER] = "known-server",
    [UI_STAGE_FORGETTING] = "forgetting",
    [UI_STAGE_FORGOTTEN] = "forgotten",
    [UI_STAGE_KNOWN_SERVERS_UNUSABLE] = "known-servers-unusable",
    [UI_STAGE_KEY_UNUSABLE] = "key-unusable",
    [UI_STAGE_NOT_STARTED] = "not-started",
};

const char *const UI_REFUSAL_NAMES[MORK_REFUSAL_TEXTS] = {
    [MorkRefusal_ProtocolVersion] = "protocol-version",
    [MorkRefusal_WorldgenVersion] = "worldgen-version",
    [MorkRefusal_StructuralContent] = "structural-content",
    [MorkRefusal_FullContent] = "full-content",
    [MorkRefusal_ServerFull] = "server-full",
};

bool ui_view_model_same(const UiViewModel *a, const UiViewModel *b)
{
    return a->stage == b->stage && a->refusal == b->refusal && strcmp(a->address, b->address) == 0
        && strcmp(a->reason, b->reason) == 0 && strcmp(a->key, b->key) == 0 && strcmp(a->pinned, b->pinned) == 0
        && strcmp(a->known_servers, b->known_servers) == 0 && strcmp(a->start_reason, b->start_reason) == 0
        && strcmp(a->player_folder, b->player_folder) == 0;
}
