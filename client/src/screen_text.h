#ifndef MORK_CLIENT_SCREEN_TEXT_H
#define MORK_CLIENT_SCREEN_TEXT_H

/* The window's own text, which no UI window holds: lines down from the top left corner, and the
   crosshair at the middle of the screen. It is drawn as the UI's text is, through Dear ImGui in the
   client's one font at the UI's text size, behind the UI's windows, in the look's colours. Each line
   is drawn over the look's line backing, the windows' colour at an opacity of its own, so that it
   reads over pale sky and terrain alike; the crosshair is not, as a backing would hide what it aims
   at. Every call falls between ui_window_update and ui_window_flush, in the frame they make. */

#include <stddef.h>

#include "mork_core.h"

/* The longest line, with its NUL: a visit log line and its prefix fit. */
constexpr size_t SCREEN_TEXT_LINE_BYTES = 512;

typedef struct ScreenText {
    /* Where the next line starts, in pixels from the top left corner, and its colour. */
    float x;
    float y;
    float colour[3];
    /* The backing behind each line, its opacity last, and how far it reaches past the line's ends. */
    float backing[4];
    float backing_pad;
} ScreenText;

/* Lines from a character's width and a line's height in from the top left corner, in `look`'s line
   colour, over its line backing. */
ScreenText screen_text_begin(const MorkUiLook *look);
/* The colour of the lines after, sRGB from 0 to 1. */
void screen_text_colour(ScreenText *text, const float colour[3]);
/* One line over its backing, formatted as printf does; a line longer than SCREEN_TEXT_LINE_BYTES
   is cut there. */
[[gnu::format(printf, 2, 3)]] void screen_text_line(ScreenText *text, const char *format, ...);
/* A blank line, with no backing: a block's lines are backed, the gaps between blocks are not. */
void screen_text_gap(ScreenText *text);
/* `look`'s crosshair, when it is shown, centred on the middle of the screen in its colour while a
   block is in reach or while none is, as `aimed` says. */
void screen_text_crosshair(const MorkUiLook *look, bool aimed);

#endif
