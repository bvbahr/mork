#ifndef MORK_CLIENT_UI_WINDOW_H
#define MORK_CLIENT_UI_WINDOW_H

#include <stddef.h>

#include "launch.h"
#include "mork_core.h"
#include "sokol_app.h"
#include "ui_host.h"
#include "ui_input.h"
#include "ui_pool.h"
#include "ui_render.h"
#include "ui_view_model.h"
#include "visit.h"

/* The windowed client's UI: the content's UI mod run by the UI host, drawn through Dear ImGui over
   the frame. It lives in one block, sized by its footprint and fixed once open: the script's
   thread, its heap and Dear ImGui's. It shows the visit, and turns the controls the player presses
   into what the client does next. */

typedef struct UiWindow {
    void *block;
    size_t block_bytes;
    UiHost *host;
    UiPool draw_pool;
    MorkUiLook look;
    /* How long after a join a view distance short of the player's is told of. */
    uint32_t view_notice_ms;
    bool imgui;
    UiViewModel model;
    /* Whether the player asked to see the known server: what their known servers say of the server
       whose key changed, in place of the screen that told them so. */
    bool known_server_shown;
    /* Why the core did not start, which is shown in place of any visit, in the content's words for
       it, and the player's folder, once ui_window_show_not_started says so. */
    bool not_started;
    HostFailure host_failure;
    const MorkText *start_failure_texts;
    const char *player_folder;
    /* The devtools content offers and the keys that open the panels, from the settings; and the
       live input gate (whether the player is in the world, which panel is open, mode admissions, any
       pending tool intent, and the last rendered frame's interactivity). */
    const MorkDevtools *devtools;
    PanelKeys keys;
    /* The last trouble of the view settings file still to be told, why, and when it was met. */
    UiSettingsTrouble settings_trouble;
    char settings_why[MORK_TEXT_BYTES];
    uint64_t settings_met_ms;
    UiInput input;
    /* The last frame's: where its buttons were, whether the player's input is the UI's and it drew
       a window, the revision of the view model its list showed, for how many frames in a row it has
       shown it, and whether the script was stopped. */
    UiRendered rendered;
    uint64_t rendered_revision;
    uint32_t rendered_frames;
    bool stopped;
    /* The steps the client is still to take by itself (Options.ui_clicks), how many it has taken,
       and whether the one under way has pressed its button or key and releases it this frame. The
       next step waits for a list that shows what the last one did: one drawn past the model's
       revision when it was pressed; or, when the last one asked the client for nothing, as a key
       that moves between controls, a few frames at most. */
    const char *clicks;
    uint32_t step;
    /* Frames the next click's button is to stand still before it is pressed, and has so far; and
       frames since the last step was let go. */
    uint32_t hold;
    uint32_t held;
    uint32_t since_step;
    bool pressing;
    uint64_t clicked_revision;
    bool step_asked;
    /* Whether a `stand` step asked for the walk's scripted keys to be let go, until the window takes it. */
    bool stand;
    /* Where the button to press stood the frame before. */
    float aim[2];
} UiWindow;

/* Whether the view settings pane has closed since this was last asked, however it closed. */
bool ui_window_take_view_closed(UiWindow *ui);

/* True once after a scripted `stand` step: the window then lets the walk's scripted keys go. */
bool ui_window_take_stand(UiWindow *ui);

/* Loads the UI mod from the content and starts it; after sokol_gfx is set up, and before the core,
   so that it can say why the core did not start. `settings` give the devtools and their key, and
   must outlive the window. False, after saying why on stderr, when the mod cannot run. */
bool ui_window_open(UiWindow *ui, const Options *options, const MorkSettings *settings);

/* Shows why the core did not start, for good, in place of any visit: the player can only quit.
   `start_failure_texts` are the settings' words for each failure, and `player_folder` the folder
   whose key the core was given; both must outlive the window. */
void ui_window_show_not_started(UiWindow *ui, const HostFailure *failure, const MorkText *start_failure_texts,
                                const char *player_folder);

/* Whether the player's input is the UI's: while it shows a control the player can press, or a
   panel is open. A panel the screen does not show, as a UI mod that draws nothing for it
   or a stopped script, is closed, so that it never holds the input unseen. */
bool ui_window_holds_input(const UiWindow *ui);

/* Takes the panels' keys, which open and close them while the player is in the world,
   Escape, which closes the open one, and each tool's key while the panel is open, down and up; and gives the
   UI the rest of the player's input while it holds it. True when it took `event`, which the rest
   of the client then leaves alone. */
bool ui_window_event(UiWindow *ui, const sapp_event *event);

/* Shows the visit, and the player in `view`, and begins this frame's Dear ImGui frame with the UI
   laid out in it; returns what the player asked for. `view` is the player's while they are in the
   world, and nullptr otherwise, which closes any panel. Counts the main thread's CPU on it,
   and the script's on each frame it finished, in `core`'s timings. Once the window shows why the
   core did not start, `core`, `visit` and `view` are nullptr. The frame stays open for the window's
   own text (screen_text.h) until ui_window_flush. */
UiAsk ui_window_update(UiWindow *ui, MorkCore *core, const Visit *visit, const MorkView *view);
/* What a shot of the UI taken this frame is named: the stage it shows, and for a step that presses
   a key, the step's place among them and the key, as a key's steps share a stage. */
void ui_window_shot_name(const UiWindow *ui, char *name, size_t bytes);
/* Shows the known server in place of the screen of its changed key, or that screen again. */
/* Tells the player, once they hold a session, what went wrong with their view settings file. */
void ui_window_view_settings_trouble(UiWindow *ui, UiSettingsTrouble trouble, const char *why);

void ui_window_show_known_server(UiWindow *ui, bool shown);

/* Ends the frame ui_window_update began and readies it to draw, outside any pass. */
void ui_window_flush(const UiWindow *ui);

/* Draws the UI and the window's text, inside the pass to the window. */
void ui_window_draw(const UiWindow *ui);

/* Whether every step the command line asked for is taken, and the UI shows the visit as it last
   saw it, or never will as its script is stopped. */
bool ui_window_settled(const UiWindow *ui);
/* Whether steps the command line asked for are still to be taken: a visit keeps its session for
   them, as the keys of the devtools panel are pressed in the world. */
bool ui_window_steps_left(const UiWindow *ui);

/* Stops the script and Dear ImGui, and frees the block unless the script's thread kept it. */
void ui_window_close(UiWindow *ui);

#endif
