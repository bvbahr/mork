/* How the client's frames reach the screen, asked of the window system once (display.h). */

#include "display.h"

#include <stdio.h>
#include <string.h>

#include "sokol_app.h"

#if defined(_WIN32)

void display_report(void)
{
    /* Since Windows 8 the desktop window manager composites every window, and cannot be turned off. */
    printf("display: windows, compositor on, window manager dwm, window %dx%d\n", sapp_width(), sapp_height());
    fflush(stdout);
}

#else

#include <X11/Xatom.h>
#include <X11/Xlib.h>

#include "display_line.h"

/* Enough for a window manager's name as the report gives it, and for an atom's name. */
constexpr size_t NAME_CAPACITY = 64;

/* A property of `window` of `type`, as X gives it, for the caller to XFree; nullptr when the window
   has none of that type. */
static unsigned char *property(Display *display, Window window, const char *name, Atom type, unsigned long *items)
{
    Atom actual = None;
    int format = 0;
    unsigned long after = 0;
    unsigned char *value = nullptr;
    *items = 0;
    Atom atom = XInternAtom(display, name, True);
    if (atom == None
        || XGetWindowProperty(display, window, atom, 0, NAME_CAPACITY, False, type, &actual, &format, items, &after,
                              &value)
               != Success) {
        return nullptr;
    }
    if (actual != type || *items == 0) {
        if (value != nullptr) {
            XFree(value);
        }
        return nullptr;
    }
    return value;
}

/* Whether an X request failed since it was last cleared, while note_x_error handles X's errors. */
static bool x_failed;

static int note_x_error(Display *display, XErrorEvent *error)
{
    (void)display;
    (void)error;
    x_failed = true;
    return 0;
}

/* The window manager's name, by the EWMH check window it says it runs, into `out`: "none" when no
   window manager says so, or when the check window is gone or does not name itself, as one left by
   a window manager that died; "unnamed" when one does and gives no name. */
static void window_manager(Display *display, Window root, char out[NAME_CAPACITY])
{
    snprintf(out, NAME_CAPACITY, "none");
    unsigned long items = 0;
    unsigned char *check = property(display, root, "_NET_SUPPORTING_WM_CHECK", XA_WINDOW, &items);
    if (check == nullptr) {
        return;
    }
    Window manager = *(Window *)check;
    XFree(check);
    /* X answers a request on a window that is gone with an error, which by default ends the client:
       caught here instead, with every error of these requests in before the handler is put back. */
    XSync(display, False);
    int (*previous)(Display *, XErrorEvent *) = XSetErrorHandler(note_x_error);
    x_failed = false;
    unsigned char *own = property(display, manager, "_NET_SUPPORTING_WM_CHECK", XA_WINDOW, &items);
    bool live = own != nullptr && *(Window *)own == manager;
    if (own != nullptr) {
        XFree(own);
    }
    Atom utf8 = XInternAtom(display, "UTF8_STRING", True);
    unsigned char *name = !live || utf8 == None ? nullptr : property(display, manager, "_NET_WM_NAME", utf8, &items);
    XSync(display, False);
    XSetErrorHandler(previous);
    if (!live || x_failed) {
        if (name != nullptr) {
            XFree(name);
        }
        return;
    }
    if (name == nullptr) {
        snprintf(out, NAME_CAPACITY, "unnamed");
        return;
    }
    snprintf(out, NAME_CAPACITY, "%.*s", (int)items, (const char *)name);
    XFree(name);
    /* The report is a line of words: a name with spaces or controls is kept to its first word. */
    out[strcspn(out, " \t\r\n")] = '\0';
}

void display_report(void)
{
    Display *display = (Display *)sapp_x11_get_display();
    if (display == nullptr) {
        printf("display: unknown, compositor unknown, window manager unknown, window %dx%d\n", sapp_width(),
               sapp_height());
        fflush(stdout);
        return;
    }
    int screen = DefaultScreen(display);
    char selection[NAME_CAPACITY];
    snprintf(selection, sizeof selection, "_NET_WM_CM_S%d", screen);
    Atom compositing = XInternAtom(display, selection, False);
    int opcode = 0;
    int event = 0;
    int error = 0;
    char manager[NAME_CAPACITY];
    window_manager(display, RootWindow(display, screen), manager);
    DisplayX11 found = {
        /* Xwayland, the X server a Wayland session runs, says so by an extension of its own; the
           session's environment would describe the shell the client was started from, which over ssh
           is not the display's. */
        .xwayland = XQueryExtension(display, "XWAYLAND", &opcode, &event, &error),
        .selection_owned = XGetSelectionOwner(display, compositing) != None,
        .window_manager = manager,
        .width = sapp_width(),
        .height = sapp_height(),
    };
    char line[DISPLAY_LINE_CAPACITY];
    display_x11_line(&found, line, sizeof line);
    printf("%s\n", line);
    fflush(stdout);
}

#endif
