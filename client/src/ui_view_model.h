#ifndef MORK_CLIENT_UI_VIEW_MODEL_H
#define MORK_CLIENT_UI_VIEW_MODEL_H

#include <stdint.h>

#include "launch.h"
#include "mork_core.h"
#include "visit.h"

/* What the UI script is shown of the client: plain data the main thread fills, which the script's
   thread turns into the table its `ui` takes (content/ui/types.luau names its fields). */

typedef enum : uint8_t {
    UI_STAGE_PLAYING,    /* nothing in the way of the world */
    UI_STAGE_CONNECTING, /* joining a server */
    UI_STAGE_DECLINED,   /* the server turned the join away, for `decline` */
    UI_STAGE_FAILED,     /* the join ended without the server's word on why */
    UI_STAGE_TRUST,      /* the server's `key` is new to the player, who is asked whether to trust it */
    UI_STAGE_CHANGED,    /* the server offered `key`, not the `pinned` one the player trusted, and was refused */
    UI_STAGE_UNTRUSTED,  /* the player would not trust the server's `key` */
    /* what the player's known servers say of the server whose key changed: the `pinned` key they
       trust at its address, which they may forget */
    UI_STAGE_KNOWN_SERVER,
    UI_STAGE_FORGETTING, /* that key is being forgotten */
    UI_STAGE_FORGOTTEN,  /* the player forgot that key: the next join is judged as on first use */
    /* the player's `known_servers` file could not be read or written, so no server could be judged */
    UI_STAGE_KNOWN_SERVERS_UNUSABLE,
    /* the client's content cache could not be written or read during the join; its output says which
       folder or file, and the system's error */
    UI_STAGE_CACHE_UNUSABLE,
    UI_STAGE_REPLACED,      /* the player joined the server again from another client, which plays on */
    UI_STAGE_OTHER_CONTENT, /* the content the client holds is not the content the server announced */
    UI_STAGE_NOT_STARTED, /* the game did not start, for `start_failure` */
} UiStage;

constexpr int UI_STAGES = UI_STAGE_NOT_STARTED + 1;
constexpr int UI_ADDRESS_BYTES = 64;

/* A tool of the devtools panel: content's id, words and key for it, whether the mode it drives is
   the player's now, and whether the server admits that mode for the player, or why not. */
typedef struct UiTool {
    char id[MORK_DEVTOOL_ID_BYTES];
    char words[MORK_TEXT_BYTES];
    char key[MORK_KEY_NAME_BYTES];
    bool on;
    MorkModeAdmission admission;
} UiTool;

/* The devtools panel: whether the player has it open, and content's tools, in content's order. */
typedef struct UiDevtools {
    bool open;
    uint32_t tool_count;
    UiTool tools[MORK_MAX_DEVTOOLS];
} UiDevtools;

typedef struct UiViewModel {
    /* Changes whenever anything else does, so the script's view of it is made again only then. */
    uint64_t revision;
    UiStage stage;
    MorkDecline decline;
    /* The server being joined; empty at the stage where the game did not start. */
    char address[UI_ADDRESS_BYTES];
    /* What the player is told of the decline: content's text for it. */
    char reason[MORK_TEXT_BYTES];
    /* The server's key, at the stages about it, and the key the player trusted at its address,
       when it changed, until they forget it; empty otherwise. Each is the core's text of the key. */
    char key[MORK_KEY_TEXT_BYTES];
    char pinned[MORK_KEY_TEXT_BYTES];
    /* The player's known servers file, at the stage that asks them to mend it; empty otherwise. */
    char known_servers[VISIT_PATH_BYTES];
    /* Why the game did not start, at the stage that says so, and what the player is told of it:
       the text named by start_failures.json; MorkStartFailure_None and empty otherwise. */
    MorkStartFailure start_failure;
    char start_reason[MORK_TEXT_BYTES];
    /* The player's folder, when it is their key that cannot be used, and what the core answered,
       where that code is all the player can pass on of why (config-error, core-not-started);
       empty and MorkResult_Ok otherwise. */
    char player_folder[PLAYER_FOLDER_BYTES];
    MorkResult start_result;
    /* Open, with its tools, while the player has the panel open at the playing stage; closed and
       empty otherwise, as a tool's intent is then no tool's. */
    UiDevtools devtools;
    /* What the player is told, for a while after a join, keeps their view distance short of what they asked for,
       and the session's view distance in metres; MorkViewBound_Nothing and zeros otherwise. */
    MorkViewBound notice;
    uint32_t seen_horizontal_m;
    uint32_t seen_vertical_m;
} UiViewModel;

/* The names a script reads them by. */
extern const char *const UI_STAGE_NAMES[UI_STAGES];
/* By decline code; nullptr for MorkDecline_None and for the codes no decline has any longer. */
extern const char *const UI_DECLINE_NAMES[MORK_DECLINE_TEXTS];
/* By start failure code; nullptr for MorkStartFailure_None. */
extern const char *const UI_START_FAILURE_NAMES[MORK_START_FAILURE_TEXTS];
/* Why a tool cannot be used, by admission; nullptr for MorkModeAdmission_Admitted. */
extern const char *const UI_DENIAL_NAMES[MORK_MODE_ADMISSIONS];

/* Whether the player's key is what failed to start the game, which they mend in their folder. */
bool ui_is_key_failure(MorkStartFailure failure);

/* The stage for a visit that is done. A join that ended for a cause is told as that cause, retry or
   not, and a visit that cannot be retried was a visit played; `can_retry` is visit_can_retry's answer
   for it, and `known_server_shown` whether the player has the server's pinned key open. */
UiStage ui_stage_of_ended_visit(const Visit *visit, bool can_retry, bool known_server_shown);

/* By view bound; nullptr for MorkViewBound_Nothing. */
constexpr int UI_VIEW_BOUNDS = MorkViewBound_Gpu + 1;
extern const char *const UI_VIEW_CAUSE_NAMES[UI_VIEW_BOUNDS];

/* Fills the view's notice as the visit stands at `now_ms`: what kept its session short, for `notice_ms` after the
   session opened. */
void ui_view_notice(UiViewModel *view, const Visit *visit, uint64_t now_ms, uint32_t notice_ms);

/* Whether the two show the same, whatever their revisions. */
bool ui_view_model_same(const UiViewModel *a, const UiViewModel *b);

#endif
