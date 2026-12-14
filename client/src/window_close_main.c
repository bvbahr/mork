/* window-close TITLE: closes the one window named TITLE on the X display that DISPLAY names, as a
   window manager does when its player closes a window: by the ICCCM's WM_DELETE_WINDOW message,
   which the window must list among its WM_PROTOCOLS. A script ends a played windowed client with
   it the way its player would (`tools/harness/src/window.rs`), rather than by a signal. On a busy real display a
   window destroyed while the tree is walked raises BadWindow, which ends it; under Xvfb, where the
   client's is the only window, that cannot happen.
   It exits 0 once the message is sent, 1 when the display cannot be opened, when not exactly one
   window has that name, or when that window does not take the message, and 2 on a command line it
   cannot read. */

#include <stdio.h>
#include <string.h>

#include <X11/Xlib.h>

/* named: counts the windows named `title` at and under `window` into *count, the last into *match.
   Under a window manager the window is its frame's child, not the root's, so the whole tree is
   searched. */
static void named(Display *display, Window window, const char *title, unsigned int *count, Window *match)
{
    char *name = nullptr;
    if (XFetchName(display, window, &name) != 0 && name != nullptr) {
        if (strcmp(name, title) == 0) {
            ++*count;
            *match = window;
        }
        XFree(name);
    }
    Window root = None;
    Window parent = None;
    Window *children = nullptr;
    unsigned int child_count = 0;
    if (XQueryTree(display, window, &root, &parent, &children, &child_count) == 0) {
        return;
    }
    for (unsigned int i = 0; i < child_count; i++) {
        named(display, children[i], title, count, match);
    }
    if (children != nullptr) {
        XFree(children);
    }
}

/* Whether `window` lists `protocol` among its WM_PROTOCOLS. */
static bool takes(Display *display, Window window, Atom protocol)
{
    Atom *protocols = nullptr;
    int protocol_count = 0;
    if (XGetWMProtocols(display, window, &protocols, &protocol_count) == 0) {
        return false;
    }
    bool listed = false;
    for (int i = 0; i < protocol_count; i++) {
        listed = listed || protocols[i] == protocol;
    }
    if (protocols != nullptr) {
        XFree(protocols);
    }
    return listed;
}

int main(int argc, char *argv[])
{
    if (argc != 2) {
        fprintf(stderr, "usage: window-close TITLE\n");
        return 2;
    }
    const char *title = argv[1];
    Display *display = XOpenDisplay(nullptr);
    if (display == nullptr) {
        fprintf(stderr, "window-close: cannot open the X display\n");
        return 1;
    }
    unsigned int count = 0;
    Window window = None;
    named(display, DefaultRootWindow(display), title, &count, &window);
    if (count != 1) {
        fprintf(stderr, "window-close: %u windows are named %s, not one\n", count, title);
        XCloseDisplay(display);
        return 1;
    }
    Atom wm_protocols = XInternAtom(display, "WM_PROTOCOLS", False);
    Atom wm_delete_window = XInternAtom(display, "WM_DELETE_WINDOW", False);
    if (!takes(display, window, wm_delete_window)) {
        fprintf(stderr, "window-close: the window named %s does not take WM_DELETE_WINDOW\n", title);
        XCloseDisplay(display);
        return 1;
    }
    /* Sent to the window with no event mask, X delivers it to the client that made the window. */
    XEvent message = { .xclient = {
                         .type = ClientMessage,
                         .window = window,
                         .message_type = wm_protocols,
                         .format = 32,
                         .data.l = { (long)wm_delete_window, CurrentTime },
                     } };
    bool sent = XSendEvent(display, window, False, NoEventMask, &message) != 0;
    XSync(display, False);
    XCloseDisplay(display);
    if (!sent) {
        fprintf(stderr, "window-close: X did not take the message for the window named %s\n", title);
        return 1;
    }
    return 0;
}
