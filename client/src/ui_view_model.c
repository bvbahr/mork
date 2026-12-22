#include "ui_view_model.h"

#include <string.h>

const char *const UI_STAGE_NAMES[UI_STAGES] = {
    [UI_STAGE_PLAYING] = "playing",
    [UI_STAGE_CONNECTING] = "connecting",
    [UI_STAGE_DECLINED] = "declined",
    [UI_STAGE_FAILED] = "failed",
    [UI_STAGE_TRUST] = "trust",
    [UI_STAGE_CHANGED] = "changed",
    [UI_STAGE_UNTRUSTED] = "untrusted",
    [UI_STAGE_KNOWN_SERVER] = "known-server",
    [UI_STAGE_FORGETTING] = "forgetting",
    [UI_STAGE_FORGOTTEN] = "forgotten",
    [UI_STAGE_KNOWN_SERVERS_UNUSABLE] = "known-servers-unusable",
    [UI_STAGE_CACHE_UNUSABLE] = "cache-unusable",
    [UI_STAGE_REPLACED] = "replaced",
    [UI_STAGE_OTHER_CONTENT] = "other-content",
    [UI_STAGE_NOT_STARTED] = "not-started",
};

const char *const UI_DECLINE_NAMES[MORK_DECLINE_TEXTS] = {
    [MorkDecline_ProtocolDigest] = "protocol-digest",
    [MorkDecline_WorldgenVersion] = "worldgen-version",
    [MorkDecline_ServerFull] = "server-full",
    [MorkDecline_AssetPackMissing] = "asset-pack-missing",
    [MorkDecline_ContentUnusable] = "content-unusable",
    [MorkDecline_ContentMismatch] = "content-mismatch",
    [MorkDecline_TooManyActors] = "too-many-actors",
    [MorkDecline_NoViewDistanceFits] = "no-view-distance-fits",
};

const char *const UI_START_FAILURE_NAMES[MORK_START_FAILURE_TEXTS] = {
    [MorkStartFailure_KeyUnreadable] = "key-unreadable",
    [MorkStartFailure_NoMemory] = "no-memory",
    [MorkStartFailure_ConfigError] = "config-error",
    [MorkStartFailure_CoreNotStarted] = "core-not-started",
    [MorkStartFailure_CacheUnusable] = "cache-unusable",
    [MorkStartFailure_KeyMalformed] = "key-malformed",
    [MorkStartFailure_KeyExposed] = "key-exposed",
    [MorkStartFailure_PlayerFolderNotPrivate] = "player-folder-not-private",
    [MorkStartFailure_GpuUnfit] = "gpu-unfit",
};

bool ui_is_key_failure(MorkStartFailure failure)
{
    return failure == MorkStartFailure_KeyUnreadable || failure == MorkStartFailure_KeyMalformed
        || failure == MorkStartFailure_KeyExposed || failure == MorkStartFailure_PlayerFolderNotPrivate;
}

UiStage ui_stage_of_ended_visit(const Visit *visit, bool can_retry, bool known_server_shown)
{
    if (visit->cause == VISIT_CAUSE_REPLACED) {
        return UI_STAGE_REPLACED;
    }
    if (visit->cause == VISIT_CAUSE_OTHER_CONTENT) {
        return UI_STAGE_OTHER_CONTENT;
    }
    if (!can_retry) {
        return UI_STAGE_PLAYING;
    }
    /* A known servers file that could not be read or written comes first: forgetting a key
       can fail for it too, and the player is to mend it before anything else. */
    if (visit->failure == MorkFailure_Pins) {
        return UI_STAGE_KNOWN_SERVERS_UNUSABLE;
    }
    if (visit->failure == MorkFailure_Cache) {
        return UI_STAGE_CACHE_UNUSABLE;
    }
    if (visit->trust.verdict == MorkTrustVerdict_Changed) {
        if (visit->forgotten) {
            return UI_STAGE_FORGOTTEN;
        }
        return known_server_shown ? UI_STAGE_KNOWN_SERVER : UI_STAGE_CHANGED;
    }
    if (visit->trust.verdict == MorkTrustVerdict_Refused) {
        return UI_STAGE_UNTRUSTED;
    }
    return visit->decline != MorkDecline_None ? UI_STAGE_DECLINED : UI_STAGE_FAILED;
}

const char *const UI_DENIAL_NAMES[MORK_MODE_ADMISSIONS] = {
    [MorkModeAdmission_NotGranted] = "not-granted",
    [MorkModeAdmission_KindCannot] = "kind-cannot",
};

const char *const UI_VIEW_CAUSE_NAMES[UI_VIEW_BOUNDS] = {
    [MorkViewBound_Server] = "server",
    [MorkViewBound_Memory] = "memory",
    [MorkViewBound_Gpu] = "gpu",
};

void ui_view_notice(UiViewModel *view, const Visit *visit, uint64_t now_ms, uint32_t notice_ms)
{
    if (visit->stage != VISIT_LISTEN || visit->plan.bound == MorkViewBound_Nothing
        || now_ms - visit->opened_ms >= notice_ms) {
        return;
    }
    view->notice = visit->plan.bound;
    view->seen_horizontal_m = visit->plan.view.horizontal;
    view->seen_vertical_m = visit->plan.view.vertical;
}

static bool same_devtools(const UiDevtools *a, const UiDevtools *b)
{
    if (a->open != b->open || a->tool_count != b->tool_count) {
        return false;
    }
    for (uint32_t i = 0; i < a->tool_count; i++) {
        const UiTool *x = &a->tools[i];
        const UiTool *y = &b->tools[i];
        if (x->on != y->on || x->admission != y->admission || strcmp(x->id, y->id) != 0
            || strcmp(x->words, y->words) != 0 || strcmp(x->key, y->key) != 0) {
            return false;
        }
    }
    return true;
}

bool ui_view_model_same(const UiViewModel *a, const UiViewModel *b)
{
    return a->stage == b->stage && a->decline == b->decline && strcmp(a->address, b->address) == 0
        && strcmp(a->reason, b->reason) == 0 && strcmp(a->key, b->key) == 0 && strcmp(a->pinned, b->pinned) == 0
        && strcmp(a->known_servers, b->known_servers) == 0 && a->start_failure == b->start_failure
        && strcmp(a->start_reason, b->start_reason) == 0 && strcmp(a->player_folder, b->player_folder) == 0
        && a->start_result == b->start_result && same_devtools(&a->devtools, &b->devtools) && a->notice == b->notice
        && a->seen_horizontal_m == b->seen_horizontal_m && a->seen_vertical_m == b->seen_vertical_m;
}
