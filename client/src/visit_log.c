#include "visit_log.h"

#include <stdarg.h>
#include <stdio.h>

static void print_line(const char *line)
{
    printf("%s\n", line);
    fflush(stdout);
}

VisitLog visit_log_to_stdout(void)
{
    return (VisitLog){.output = print_line};
}

/* Writes the line into `into` and to the output. */
static void log_into(VisitLog *log, char into[VISIT_LOG_WIDTH], const char *format, va_list args)
{
    vsnprintf(into, VISIT_LOG_WIDTH, format, args);
    log->output(into);
}

void visit_log_show(VisitLog *log, const char *format, ...)
{
    va_list args;
    va_start(args, format);
    log_into(log, log->shown[log->next_line], format, args);
    va_end(args);
    log->next_line = (log->next_line + 1) % VISIT_LOG_LINES;
    if (log->shown_count < VISIT_LOG_LINES) {
        log->shown_count++;
    }
}

void visit_log_keep(VisitLog *log, const char *format, ...)
{
    char line[VISIT_LOG_WIDTH];
    va_list args;
    va_start(args, format);
    log_into(log, line, format, args);
    va_end(args);
}

void visit_log_declined(VisitLog *log, const char *told, const MorkDeclineDetail *detail)
{
    visit_log_show(log, "declined: %s", told);
    visit_log_keep(log, "decline detail: %s", (const char *)detail->text);
}

void visit_log_client(VisitLog *log, const char *build_id, bool devtools_on)
{
    visit_log_keep(log, "client: build %s, devtools %s", build_id, devtools_on ? "on" : "off");
}

const char *visit_log_shown(const VisitLog *log, int i)
{
    if (i < 0 || i >= log->shown_count) {
        return nullptr;
    }
    int oldest = log->shown_count == VISIT_LOG_LINES ? log->next_line : 0;
    return log->shown[(oldest + i) % VISIT_LOG_LINES];
}
