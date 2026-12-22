#ifndef MORK_CLIENT_UI_VIEW_MODEL_H
#define MORK_CLIENT_UI_VIEW_MODEL_H

#include <stdint.h>

#include "launch.h"
#include "mork_core.h"
#include "ui_draw_list.h"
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

/* One offer of the view settings pane, a toggle: what its words name, in metres (a view distance across the
   ground and up and down; where each of two coarser steps begins; where the fog begins, the second 0), whether it
   is the player's choice, whether it can be picked and, when it cannot, what keeps it from the player, and whether
   having it takes a rejoin. */
typedef struct UiViewOffer {
    uint32_t metres[2];
    bool on;
    bool usable;
    bool rejoins;
    MorkViewBound why;
} UiViewOffer;

/* The view settings pane: whether the player has it open, the three lists of offers in content's order, and
   whether closing it rejoins. */
typedef struct UiViewSettings {
    bool open;
    bool rejoin_owed;
    uint32_t distance_count, coarse_count, fog_count;
    UiViewOffer distances[MORK_MAX_VIEW_OFFERS];
    UiViewOffer coarse[MORK_MAX_COARSE_OPTIONS];
    UiViewOffer fog[MORK_MAX_FOG_OPTIONS];
} UiViewSettings;

/* What the player is told of their view settings file. */
typedef enum : uint8_t {
    UI_SETTINGS_KEPT,      /* nothing to say */
    UI_SETTINGS_UNREAD,    /* it could not be read, so content's defaults are used */
    UI_SETTINGS_UNWRITTEN, /* the choice could not be written to it */
} UiSettingsTrouble;

constexpr int UI_SETTINGS_TROUBLES = UI_SETTINGS_UNWRITTEN + 1;
extern const char *const UI_SETTINGS_TROUBLE_NAMES[UI_SETTINGS_TROUBLES];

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
    /* Open while the player has the pane open at the playing stage, and never beside the devtools panel. */
    UiViewSettings view_settings;
    /* What the player is told, for a while after a join, keeps their view distance short of what they asked for,
       and the session's view distance in metres; MorkViewBound_Nothing and zeros otherwise. */
    MorkViewBound notice;
    uint32_t seen_horizontal_m;
    uint32_t seen_vertical_m;
    /* What the player is told, for a while, of their view settings file, and why, as the core words it. */
    UiSettingsTrouble settings_trouble;
    char settings_why[MORK_TEXT_BYTES];
    /* At the connecting stage, whether the join is one again, to change the view distance. */
    bool rejoining;
} UiViewModel;

/* The panel `view` shows as open. */
Panel ui_view_panel(const UiViewModel *view);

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

/* The stage for a visit that holds a session, listening or leaving: playing, or connecting while it leaves to
   join again. */
UiStage ui_stage_of_session(const Visit *visit);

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

/* Fills the pane's lists and whether a rejoin is owed from the choices the core shows; `open` is left as it is. */
void ui_view_settings(UiViewSettings *pane, const MorkViewChoices *choices);

/* What a trouble of the view settings file, met at `met_ms`, is told in the visit as it stands: the trouble and
   why, for `notice_ms` from when it was met or the session opened, whichever is later, while a session is held.
   False once that time is past, when it is to be told no more. */
bool ui_view_settings_notice(UiViewModel *view, const Visit *visit, UiSettingsTrouble trouble, const char *why,
                             uint64_t met_ms, uint64_t now_ms, uint32_t notice_ms);

/* Whether the two show the same, whatever their revisions. */
bool ui_view_model_same(const UiViewModel *a, const UiViewModel *b);

#endif
