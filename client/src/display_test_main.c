/* The `display:` line's tests, without a display, in the variants that draw on X:
     display-test
   what the line says for each of what display_report can find of an X server: a bare X server,
   one with a compositing manager, and Xwayland with and without an owner of the X selection,
   which is composited either way. */

#include <stdio.h>
#include <string.h>

#include "display_line.h"

static int checks;
static int failures;

/* Fails unless the line made from `found` is `expected`. */
static void check_line(const char *what, DisplayX11 found, const char *expected)
{
    checks++;
    char line[DISPLAY_LINE_CAPACITY];
    display_x11_line(&found, line, sizeof line);
    if (strcmp(line, expected) != 0) {
        failures++;
        printf("FAIL: %s: `%s`, not `%s`\n", what, line, expected);
    }
}

int main(void)
{
    check_line("a bare X server", (DisplayX11){.window_manager = "i3", .width = 1920, .height = 1080},
               "display: x11, compositor off, window manager i3, window 1920x1080");
    check_line("an X server with a compositing manager",
               (DisplayX11){.selection_owned = true, .window_manager = "xfwm4", .width = 1920, .height = 1080},
               "display: x11, compositor on, window manager xfwm4, window 1920x1080");
    check_line("Xwayland with no owner of the X selection",
               (DisplayX11){.xwayland = true, .window_manager = "none", .width = 1280, .height = 720},
               "display: xwayland, compositor on, window manager none, window 1280x720");
    check_line("Xwayland with an owner of the X selection",
               (DisplayX11){.xwayland = true, .selection_owned = true, .window_manager = "KWin", .width = 1280,
                            .height = 720},
               "display: xwayland, compositor on, window manager KWin, window 1280x720");
    printf("display: %d of %d checks passed\n", checks - failures, checks);
    return failures == 0 ? 0 : 1;
}
