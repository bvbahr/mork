#ifndef MORK_CLIENT_DISPLAY_LINE_H
#define MORK_CLIENT_DISPLAY_LINE_H

#include <stddef.h>

/* What display_report found of an X server, for the `display:` line it prints, made here so that
   what the line says can be tested without a display (display-test). */
typedef struct {
    /* The X server is Xwayland, a Wayland session's. */
    bool xwayland;
    /* A compositing manager owns the screen's _NET_WM_CM_S<n> selection. */
    bool selection_owned;
    /* The window manager's name, "none" or "unnamed" (display.c). */
    const char *window_manager;
    int width;
    int height;
} DisplayX11;

/* Enough for the line with any window manager's name display.c gives. */
constexpr size_t DISPLAY_LINE_CAPACITY = 160;

/* Writes the line,without its newline, into `out`. Its compositor is on always under Xwayland,
   whose Wayland compositor composites every window, whatever the X selection says; otherwise when
   a compositing manager owns the selection. */
void display_x11_line(const DisplayX11 *found, char *out, size_t capacity);

#endif
