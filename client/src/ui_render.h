#ifndef MORK_CLIENT_UI_RENDER_H
#define MORK_CLIENT_UI_RENDER_H

#include "mork_core.h"
#include "ui_draw_list.h"
#include "ui_host.h"
#include "ui_pool.h"

/* Lowers the UI host's draw list into Dear ImGui's frame, on the main thread. Its cost is bounded
   by the list's, whatever the script. */

/* Makes Dear ImGui allocate from `pool` alone; before its context is made. */
void ui_render_allocate_from(UiPool *pool);
/* Sets what the client's UI wants of a fresh context: no settings file, no log, keyboard navigation
   on every window but no Ctrl+Tab between them, and the client's one font (ui_font.h) at `look`'s text size as the font of every
   text, and `look`'s style (ui_render_style). False, after saying why, when the font does not load. */
bool ui_render_configure(const MorkUiLook *look);
/* Makes `look` the windows' style: their backing, the colours of every part a script's window draws,
   and the opacity of what cannot be pressed. */
void ui_render_style(const MorkUiLook *look);

typedef struct UiRendered {
    /* What a press this frame asked for. */
    UiAsk asked;
    /* Whether the screen holds a control the player can press: the UI then takes the input. */
    bool interactive;
    /* Whether the screen holds a pressable control outside the devtools panel (any control whose
       intent is not UI_INTENT_TOOL): such controls keep holding input if the panel closes. */
    bool other_interactive;
    /* Whether the screen drew a window. */
    bool windowed;
    /* The middle of the last pressable button asking for each intent, where one was drawn: where a
       scripted click lands. A tool's are left out, toggle or button: the tools share a verb, which
       names none alone, and a scripted run presses them by key. */
    bool pressable[UI_INTENTS];
    float at[UI_INTENTS][2];
} UiRendered;

/* Between Dear ImGui's NewFrame and Render; `look` is the content's for what the client draws. */
UiRendered ui_render(const UiHostView *view, const MorkUiLook *look);

/* Applies a change in whether Dear ImGui holds the player's input: losing focus clears any queued
   and held input immediately so a key pressed before loss and released into play does not stay
   stuck if focus returns before the next frame. */
void ui_render_focus(bool focused);

#endif
