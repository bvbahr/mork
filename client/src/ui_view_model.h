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
} UiStage;

constexpr int UI_STAGES = UI_STAGE_FAILED + 1;
constexpr int UI_ADDRESS_BYTES = 64;

typedef struct UiViewModel {
    /* Changes whenever anything else does, so the script's view of it is made again only then. */
    uint64_t revision;
    UiStage stage;
    MorkRefusal refusal;
    char address[UI_ADDRESS_BYTES];
    /* What the player is told of the refusal: content's text for it. */
    char reason[MORK_REFUSAL_TEXT_BYTES];
} UiViewModel;

/* The names a script reads them by. */
extern const char *const UI_STAGE_NAMES[UI_STAGES];
/* By refusal code; nullptr for MorkRefusal_None. */
extern const char *const UI_REFUSAL_NAMES[MORK_REFUSAL_TEXTS];

/* Whether the two show the same, whatever their revisions. */
bool ui_view_model_same(const UiViewModel *a, const UiViewModel *b);

#endif
