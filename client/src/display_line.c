/* The `display:` line for an X server, from what display_report found (display_line.h). */

#include "display_line.h"

#include <stdio.h>

void display_x11_line(const DisplayX11 *found, char *out, size_t capacity)
{
    bool composited = found->xwayland || found->selection_owned;
    snprintf(out, capacity, "display: %s, compositor %s, window manager %s, window %dx%d",
             found->xwayland ? "xwayland" : "x11", composited ? "on" : "off", found->window_manager, found->width,
             found->height);
}
