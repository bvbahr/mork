#ifndef MORK_CLIENT_DISPLAY_H
#define MORK_CLIENT_DISPLAY_H

/* Prints the one line, starting `display: `, that says how the client's frames reach the screen,
   for the render path of the run's stamp (tools/harness/src/report.rs, window.rs):
     display: <x11|xwayland|windows>, compositor <on|off>, window manager <name|none>, window <w>x<h>
   A compositor on means frames pass through one before they show: under Xwayland always, as its
   Wayland compositor composites every window; on another X server when a compositing manager owns
   the screen's _NET_WM_CM_S<n> selection (display_line.h); on Windows always. Call once the window
   exists. A run cannot check the display it draws on, so this says what it can detect
   (D-NBONQOCRU2UWE2FN). */
void display_report(void);

#endif
