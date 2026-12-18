/* What a visit's log shows and what it only keeps (unit_test.h): a declined join shows the plain
   words the player is told and keeps what differed, for each reason a join is declined for, without
   showing it (D-WKXBE4UQWRSC7MZS); and a detail that fills its whole field is kept whole. */

#include <stdio.h>
#include <string.h>

#include "test_check.h"
#include "unit_test.h"
#include "visit_log.h"

/* What the log under test put out, one line after another. */
static char output[VISIT_LOG_LINES * VISIT_LOG_WIDTH];

static void keep_output(const char *line)
{
    size_t used = strlen(output);
    snprintf(output + used, sizeof output - used, "%s\n", line);
}

static MorkDeclineDetail detail_of(const char *text)
{
    MorkDeclineDetail detail = {};
    snprintf((char *)detail.text, sizeof detail.text, "%s", text);
    return detail;
}

/* Whether any line `log` shows holds `text`. */
static bool shows(const VisitLog *log, const char *text)
{
    for (int i = 0; visit_log_shown(log, i) != nullptr; i++) {
        if (strstr(visit_log_shown(log, i), text) != nullptr) {
            return true;
        }
    }
    return false;
}

/* Fails unless a join declined for `reason`, told as `told` with `detail`, shows the told words and
   not the detail, and puts out both, the detail on its own line. */
static void check_declined(const char *reason, const char *told, const char *detail)
{
    output[0] = '\0';
    VisitLog log = {.output = keep_output};
    MorkDeclineDetail said = detail_of(detail);
    visit_log_declined(&log, told, &said);

    char told_line[VISIT_LOG_WIDTH];
    char detail_line[VISIT_LOG_WIDTH + 2];
    snprintf(told_line, sizeof told_line, "declined: %s", told);
    snprintf(detail_line, sizeof detail_line, "decline detail: %s\n", detail);
    check(shows(&log, told_line), "%s: the told words are not shown", reason);
    check(!shows(&log, detail), "%s: the detail is shown", reason);
    check(strstr(output, told_line) != nullptr, "%s: the told words are not kept: %s", reason, output);
    check(strstr(output, detail_line) != nullptr, "%s: the detail is not kept whole: %s", reason, output);
}

static void check_declines(void)
{
    /* The details as the core's MorkAnnouncement::disagreement and the server's join make them. */
    check_declined("protocol_digest", "this server runs another version of the game",
                   "the protocol digest: client 0x1d2c3b4a59687706, server 0x1d2c3b4a59687707, server build "
                   "0123456789-abcdef01");
    check_declined("worldgen_version", "this server makes its world another way",
                   "the worldgen version: client 3, server 4");
    check_declined("content_mismatch", "This server sent other game content than it announced.",
                   "the content: announced structural 0x0000000000000001 full 0x00000000000000aa, sent "
                   "structural 0x0000000000000001 full 0x00000000000000ab");
    check_declined("server_full", "the server is full", "every seat is taken: capacity.players is 8");
    check_declined("too_many_actors", "This server has more creatures and players than your game can show.",
                   "the actor slots: server announces 300, client draws at most 256");

    char whole[MORK_DECLINE_DETAIL_BYTES] = {};
    memset(whole, 'x', sizeof whole - 1);
    check_declined("a detail that fills its field", "the server is full", whole);
}

/* A retry adds to the same log: after two laps the held lines are still oldest first. */
static void check_ring(void)
{
    VisitLog log = {.output = keep_output};
    for (int i = 0; i <= 2 * VISIT_LOG_LINES; i++) {
        visit_log_show(&log, "%d", i);
    }
    for (int i = 0; i < VISIT_LOG_LINES; i++) {
        char expected[VISIT_LOG_WIDTH];
        snprintf(expected, sizeof expected, "%d", VISIT_LOG_LINES + 1 + i);
        const char *line = visit_log_shown(&log, i);
        check(line != nullptr && strcmp(line, expected) == 0, "line %d after the visit log fills twice", i);
    }
    check(visit_log_shown(&log, VISIT_LOG_LINES) == nullptr, "the visit log holds only its last lines");
}

/* The line a client prints of itself says its build and whether its devtools are on, and is kept, not
   shown: it is for whoever reads the log. */
static void check_client_line(void)
{
    output[0] = '\0';
    VisitLog log = {.output = keep_output};
    visit_log_client(&log, "0123456789-abcdef01", true);
    visit_log_client(&log, "dev", false);
    check(strcmp(output, "client: build 0123456789-abcdef01, devtools on\nclient: build dev, devtools off\n") == 0,
          "the client's line: %s", output);
    check(visit_log_shown(&log, 0) == nullptr, "the client's line is not shown to the player");
}

void visit_log_checks(void)
{
    check_client_line();
    check_declines();
    check_ring();
}
