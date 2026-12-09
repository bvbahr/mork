#ifndef MORK_CLIENT_SCREEN_TEXT_H
#define MORK_CLIENT_SCREEN_TEXT_H

/* The window's own text, which no UI window holds: lines down from the top left corner, and marks
   at the middle of the screen. It is drawn as the UI's text is, through Dear ImGui in the client's
   one font at the UI's text size, behind the UI's windows. Each line is drawn over the backing the
   UI's windows are (ui_render_configure), so that it reads over pale sky and terrain alike; the
   mark is not, as a backing would hide what it aims at. Every call falls between
   ui_window_update and ui_window_flush, in the frame they make. */

#include <stddef.h>

/* The longest line, with its NUL: a visit log line and its prefix fit. */
constexpr size_t SCREEN_TEXT_LINE_BYTES = 512;

typedef struct ScreenText {
    /* Where the next line starts, in pixels from the top left corner, and its colour. */
    float x;
    float y;
    float colour[3];
} ScreenText;

/* Lines from a character's width and a line's height in from the top left corner, in white. */
ScreenText screen_text_begin(void);
/* The colour of the lines after, sRGB from 0 to 1. */
void screen_text_colour(ScreenText *text, const float colour[3]);
/* One line over its backing, formatted as printf does; a line longer than SCREEN_TEXT_LINE_BYTES
   is cut there. */
[[gnu::format(printf, 2, 3)]] void screen_text_line(ScreenText *text, const char *format, ...);
/* A blank line. */
void screen_text_gap(ScreenText *text);
/* `mark` centred on the middle of the screen, in `colour`. */
void screen_text_mark(const char *mark, const float colour[3]);

#endif
