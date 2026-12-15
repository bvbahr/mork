#ifndef MORK_CLIENT_VISIT_LOG_H
#define MORK_CLIENT_VISIT_LOG_H

#include <stddef.h>

#include "mork_core.h"

/* A visit's log, made here so that what it shows and what it only keeps can be tested without a
   core or a server (unit-test). Every line goes to its output, which is kept: the client's standard
   output, where an operator or a player finds it. A line that is shown is also held for the client
   to show on screen, the last VISIT_LOG_LINES of them; a line that is only kept is not, as for
   what a player is not shown, but can find (D-WKXBE4UQWRSC7MZS). */

constexpr int VISIT_LOG_LINES = 16;
/* Wide enough for a decline's text, which is what a player most needs to read whole, and for its
   detail after the words that name it. */
constexpr int VISIT_LOG_WIDTH = 280;
static_assert((size_t)VISIT_LOG_WIDTH >= sizeof "decline detail: " - 1 + MORK_DECLINE_DETAIL_BYTES,
              "a decline's detail fits a log line after the words that name it");

typedef struct {
    /* Where every line goes, without its newline. */
    void (*output)(const char *line);
    int shown_count;
    int next_line;
    char shown[VISIT_LOG_LINES][VISIT_LOG_WIDTH];
} VisitLog;

/* A log whose output is the client's standard output. */
VisitLog visit_log_to_stdout(void);
/* Logs a line that is shown and kept. */
[[gnu::format(printf, 2, 3)]] void visit_log_show(VisitLog *log, const char *format, ...);
/* Logs a line that is kept and not shown. */
[[gnu::format(printf, 2, 3)]] void visit_log_keep(VisitLog *log, const char *format, ...);
/* Logs a declined join: shows `told`, the plain words the player is told, and keeps `detail`, what
   differed. */
void visit_log_declined(VisitLog *log, const char *told, const MorkDeclineDetail *detail);
/* Keeps the line a client prints of itself once it has read its own content: its build, which the core
   names (mork_core_build_id), and whether its devtools panel is on. It is for whoever reads the log,
   as the server's line of its own build is. */
void visit_log_client(VisitLog *log, const char *build_id, bool devtools_on);
/* The text of shown line `i` counted from the oldest held line, or nullptr past the end. */
const char *visit_log_shown(const VisitLog *log, int i);

#endif
