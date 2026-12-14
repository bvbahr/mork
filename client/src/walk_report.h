#ifndef MORK_CLIENT_WALK_REPORT_H
#define MORK_CLIENT_WALK_REPORT_H

#include <stddef.h>
#include <stdint.h>

#include "mork_core.h"

/* What a scripted player's walk and predicted builds came to over a visit, for the runs that judge
   the cost of walking and building predicted (frame-players.sh `walk` and `eyes`): the server's
   own word of where the player went, the replays counted before the player first moved and after
   (so that a run whose player stood still, or whose replays were never compared, shows it), and
   the predicted-builds summary line (`walk_report_builds_text`). The moving part is read from the
   first word that tells the player at a speed (MORK_WALK_MOVING_SPEED), the stationary part is
   everything before; a visit that walks on, as a script's does, has no stationary part after.
   Reads the view only; counts nothing on its own. */

/* The longest the report's text is, both lines. */
constexpr size_t WALK_REPORT_TEXT = 1024;
/* The longest the predicted-builds summary line is, with its end; walk_report_test.c holds the bound. */
constexpr size_t WALK_REPORT_BUILDS_TEXT = 640;

typedef struct WalkReport {
    /* The tick of the last word read, and where it said the player is; 0 until the first. */
    uint64_t told_tick;
    MorkPosition told_at;
    /* The moving part, from when `moving` is set: the tick the moving span starts from (the word before the
       first moving word, or its own tick if none preceded it), the replays counted until just before that
       first moving word, and the path the server's words walked from it, in metres. */
    bool moving;
    uint64_t moving_from_tick;
    MorkPredictionCounts before;
    double path_metres;
    /* The words read from the first moving one on. */
    uint64_t moving_words;
    /* What the view said of the walk as of the last frame read: a session's end clears it, and a visit's report
       is written after the session ended. */
    MorkPrediction last;
} WalkReport;

/* Reads the view's word of the player, once a frame after the pump: a new tick's word adds the path
   it walked from the word before, once the player has been seen to move, and the view's walk is kept as the
   last the player was in the world for. */
void walk_report_observe(WalkReport *report, const MorkView *view);

/* The two lines the visit ends with, `walk moving: ...` and `walk stationary: ...`, each ending in a
   newline, written as the text of at most `capacity` bytes with its end; the length written, or 0 when
   they do not fit. The counts are the last read less what was counted before the player first moved, so a
   run in which it never did has no moving line figures but zeroes. The largest correction and the most
   steps one replay took are the visit's, as those two are not counts to take a difference of. */
size_t walk_report_text(const WalkReport *report, char *out, size_t capacity);

/* The predicted-builds summary line `builds predicted: ...`, ending in a newline, written as text of at
   most `capacity` bytes with its end; the length written, or 0 when it does not fit. Reports sent,
   judgements, outcomes, rollbacks, mispredictions, missed outcomes, overlay jobs, shown remeshes,
   shown-slot high-water and wait counts/lengths so frame-eyes reads predicted-build cost apart. */
size_t walk_report_builds_text(const MorkBuildCounts *builds, char *out, size_t capacity);

#endif
