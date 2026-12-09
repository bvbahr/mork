#ifndef MORK_CLIENT_UI_WINDOW_H
#define MORK_CLIENT_UI_WINDOW_H

#include <stddef.h>

#include "launch.h"
#include "mork_core.h"
#include "sokol_app.h"
#include "ui_host.h"
#include "ui_pool.h"
#include "ui_render.h"
#include "ui_view_model.h"
#include "visit.h"

/* The windowed client's UI: the content's UI mod run by the UI host, drawn through Dear ImGui over
   the frame. It lives in one block, sized by its footprint and fixed once open: the script's
   thread, its heap and Dear ImGui's. It shows the visit, and turns the buttons the player presses
   into what the client does next. */

typedef struct UiWindow {
    void *block;
    size_t block_bytes;
    UiHost *host;
    UiPool draw_pool;
    MorkUiLook look;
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
    /* The last frame's: where its buttons were, whether the player's input is the UI's, the
       revision of the view model its list showed, and whether the script was stopped. */
    UiRendered rendered;
    uint64_t rendered_revision;
    bool stopped;
    /* The clicks the client is still to make by itself (Options.ui_clicks), and whether the one
       under way has pressed the button and releases it this frame. The next waits for a list that
       shows what the last one did: one drawn past the model's revision when it was let go. */
    const char *clicks;
    /* Frames the next click's button is to stand still before it is pressed, and has so far. */
    uint32_t hold;
    uint32_t held;
    bool pressing;
    uint64_t clicked_revision;
    /* Where the button to press stood the frame before. */
    float aim[2];
} UiWindow;

/* Loads the UI mod from the content and starts it; after sokol_gfx is set up, and before the core,
   so that it can say why the core did not start. False, after saying why on stderr, when the mod
   cannot run. */
bool ui_window_open(UiWindow *ui, const Options *options);

/* Shows why the core did not start, for good, in place of any visit: the player can only quit.
   `start_failure_texts` are the settings' words for each failure, and `player_folder` the folder
   whose key the core was given; both must outlive the window. */
void ui_window_show_not_started(UiWindow *ui, const HostFailure *failure, const MorkText *start_failure_texts,
                                const char *player_folder);

/* Gives the UI the player's input while it shows a button the player can press; true when it took
   `event`, which the rest of the client then leaves alone. */
bool ui_window_event(UiWindow *ui, const sapp_event *event);

/* Shows the visit and begins this frame's Dear ImGui frame with the UI laid out in it; returns what
   the player asked for. Counts the main thread's CPU on it, and the script's on each frame it
   finished, in `core`'s timings. Once the window shows why the core did not start, `core` and
   `visit` are nullptr. The frame stays open for the window's own text (screen_text.h) until
   ui_window_flush. */
UiIntent ui_window_update(UiWindow *ui, MorkCore *core, const Visit *visit);
/* Shows the known server in place of the screen of its changed key, or that screen again. */
void ui_window_show_known_server(UiWindow *ui, bool shown);

/* Ends the frame ui_window_update began and readies it to draw, outside any pass. */
void ui_window_flush(const UiWindow *ui);

/* Draws the UI and the window's text, inside the pass to the window. */
void ui_window_draw(const UiWindow *ui);

/* Whether every click the command line asked for is made, and the UI shows the visit as it last
   saw it, or never will as its script is stopped. */
bool ui_window_settled(const UiWindow *ui);

/* Stops the script and Dear ImGui, and frees the block unless the script's thread kept it. */
void ui_window_close(UiWindow *ui);

#endif
