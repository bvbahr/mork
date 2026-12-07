#ifndef MORK_CLIENT_UI_VIEW_MODEL_H
#define MORK_CLIENT_UI_VIEW_MODEL_H

#include <stdint.h>

#include "mork_core.h"

/* What the UI script is shown of the client: plain data the main thread fills, which the script's
   thread turns into the table its `ui` takes (content/ui/types.luau names its fields). */

typedef enum : uint8_t {
    UI_STAGE_PLAYING,    /* nothing in the way of the world */
    UI_STAGE_CONNECTING, /* joining a server */
    UI_STAGE_REFUSED,    /* the server turned the join away, for `refusal` */
    UI_STAGE_FAILED,     /* the join ended without the server's word on why */
    UI_STAGE_TRUST,      /* the server's `key` is new to the player, who is asked whether to trust it */
    UI_STAGE_CHANGED,    /* the server offered `key`, not the `pinned` one the player trusted, and was refused */
    UI_STAGE_UNTRUSTED,  /* the player would not trust the server's `key` */
} UiStage;

constexpr int UI_STAGES = UI_STAGE_UNTRUSTED + 1;
constexpr int UI_ADDRESS_BYTES = 64;
/* A key as the player reads it: in hex, a space between each group of this many bytes, so that two
   keys are compared a group at a time. The script has no string library to group it with. */
constexpr int UI_KEY_GROUP_BYTES = 4;
constexpr int UI_KEY_BYTES = 2 * MORK_FINGERPRINT_BYTES + MORK_FINGERPRINT_BYTES / UI_KEY_GROUP_BYTES;

typedef struct UiViewModel {
    /* Changes whenever anything else does, so the script's view of it is made again only then. */
    uint64_t revision;
    UiStage stage;
    MorkRefusal refusal;
    char address[UI_ADDRESS_BYTES];
    /* What the player is told of the refusal: content's text for it. */
    char reason[MORK_REFUSAL_TEXT_BYTES];
    /* The server's key, at the stages about it, and the key the player trusted at its address,
       when it changed; empty otherwise. */
    char key[UI_KEY_BYTES];
    char pinned[UI_KEY_BYTES];
} UiViewModel;

/* Writes `key` as the player reads it. */
void ui_key_text(const uint8_t key[MORK_FINGERPRINT_BYTES], char out[UI_KEY_BYTES]);

/* The names a script reads them by. */
extern const char *const UI_STAGE_NAMES[UI_STAGES];
/* By refusal code; nullptr for MorkRefusal_None. */
extern const char *const UI_REFUSAL_NAMES[MORK_REFUSAL_TEXTS];

/* Whether the two show the same, whatever their revisions. */
bool ui_view_model_same(const UiViewModel *a, const UiViewModel *b);

#endif
